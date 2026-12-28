//! Extraction of ion chromatograms from spectra.

use crate::domain::Spectrum;

/// Invalid scientific input for ion extraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XicError {
    InvalidWindow,
    ArrayLengthMismatch,
    NonFiniteValue,
    NonFiniteSum,
}

/// Sum all intensities in an inclusive mass window, independent of mass ordering.
/// Duplicate masses are separate measured entries and are summed.
pub fn try_intensity_near(
    mz: &[f64],
    inten: &[f32],
    target: f64,
    tol: f64,
) -> Result<f64, XicError> {
    let (lo, hi) = (target - tol, target + tol);
    if !target.is_finite()
        || target <= 0.0
        || !tol.is_finite()
        || tol < 0.0
        || !lo.is_finite()
        || !hi.is_finite()
    {
        return Err(XicError::InvalidWindow);
    }
    if mz.len() != inten.len() {
        return Err(XicError::ArrayLengthMismatch);
    }
    let (mut sum, mut correction) = (0.0f64, 0.0f64);
    for (&mass, &intensity) in mz.iter().zip(inten) {
        if !mass.is_finite() || !intensity.is_finite() {
            return Err(XicError::NonFiniteValue);
        }
        if mass >= lo && mass <= hi {
            let value = f64::from(intensity);
            let next = sum + value;
            correction += if sum.abs() >= value.abs() {
                (sum - next) + value
            } else {
                (value - next) + sum
            };
            sum = next;
        }
    }
    let result = sum + correction;
    if !result.is_finite() {
        return Err(XicError::NonFiniteSum);
    }
    Ok(result)
}

/// Checked extraction from every scan.
pub fn try_extract(spectra: &[Spectrum], mz: f64, tol: f64) -> Result<Vec<[f64; 2]>, XicError> {
    try_intensity_near(&[], &[], mz, tol)?;
    spectra
        .iter()
        .map(|s| {
            if !s.rt.is_finite() {
                return Err(XicError::NonFiniteValue);
            }
            Ok([s.rt, try_intensity_near(&s.mz, &s.inten, mz, tol)?])
        })
        .collect()
}

/// Summed intensity within +-tol of mz for every MS2 scan -> (rt, intensity)
#[must_use]
pub fn extract(spectra: &[Spectrum], mz: f64, tol: f64) -> Vec<[f64; 2]> {
    try_extract(spectra, mz, tol).unwrap_or_else(|_| vec![[f64::NAN, f64::NAN]])
}

/// Compatibility entry point. Invalid input returns NaN. Prefer [`try_intensity_near`].
#[must_use]
pub fn intensity_near(mz: &[f64], inten: &[f32], target: f64, tol: f64) -> f64 {
    try_intensity_near(mz, inten, target, tol).unwrap_or(f64::NAN)
}

/// How a scan is checked against the precursor of a target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrecursorFilter {
    /// The precursor m/z of the target.
    pub mz: f64,
    /// Half-width in Da of the window around the recorded precursor for scans without an isolation window.
    pub fallback_tol_da: f64,
}

/// The verdict of a [`PrecursorFilter`] for one scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrecursorMatch {
    /// The target precursor lies inside the isolation window of the scan.
    Matches,
    /// The scan records no precursor: it cannot be assigned to the target and is not used.
    NoPrecursorRecorded,
    /// The scan fragmented another precursor.
    OtherPrecursor,
}

impl PrecursorFilter {
    /// Checks one scan: the window is the recorded isolation window around the recorded precursor, or
    /// the recorded precursor +- `fallback_tol_da` if the file records no window.
    #[must_use]
    pub fn check(&self, spectrum: &Spectrum) -> PrecursorMatch {
        let Some(recorded) = spectrum.precursor.filter(|p| p.is_finite()) else {
            return PrecursorMatch::NoPrecursorRecorded;
        };
        let (lower, upper) = match spectrum.isolation {
            Some((lo, hi)) if lo.is_finite() && hi.is_finite() => (f64::from(lo), f64::from(hi)),
            _ => (self.fallback_tol_da, self.fallback_tol_da),
        };
        if self.mz >= recorded - lower && self.mz <= recorded + upper {
            PrecursorMatch::Matches
        } else {
            PrecursorMatch::OtherPrecursor
        }
    }
}

/// A trace that only contains the scans of one precursor, with the count of the scans that were left out.
#[derive(Clone, Debug, PartialEq)]
pub struct FilteredTrace {
    /// `[time, intensity]` of the scans that matched. Scans of other precursors are omitted, not set to zero.
    pub trace: Vec<[f64; 2]>,
    /// Number of scans used.
    pub used: usize,
    /// Number of scans left out because they record no precursor.
    pub no_precursor: usize,
    /// Number of scans left out because they fragmented another precursor.
    pub other_precursor: usize,
}

/// Checked extraction from scans that fragmented the precursor of `filter`.
pub fn try_extract_for_precursor(
    spectra: &[Spectrum],
    mz: f64,
    tol: f64,
    filter: PrecursorFilter,
) -> Result<FilteredTrace, XicError> {
    try_intensity_near(&[], &[], mz, tol)?;
    if !filter.mz.is_finite()
        || filter.mz <= 0.0
        || !filter.fallback_tol_da.is_finite()
        || filter.fallback_tol_da < 0.0
    {
        return Err(XicError::InvalidWindow);
    }
    let mut out = FilteredTrace {
        trace: Vec::new(),
        used: 0,
        no_precursor: 0,
        other_precursor: 0,
    };
    for s in spectra {
        match filter.check(s) {
            PrecursorMatch::Matches => {
                if !s.rt.is_finite() {
                    return Err(XicError::NonFiniteValue);
                }
                out.used += 1;
                out.trace
                    .push([s.rt, try_intensity_near(&s.mz, &s.inten, mz, tol)?]);
            }
            PrecursorMatch::NoPrecursorRecorded => out.no_precursor += 1,
            PrecursorMatch::OtherPrecursor => out.other_precursor += 1,
        }
    }
    Ok(out)
}

/// Compatibility entry point. Invalid input produces a NaN trace point.
#[must_use]
pub fn extract_for_precursor(
    spectra: &[Spectrum],
    mz: f64,
    tol: f64,
    filter: PrecursorFilter,
) -> FilteredTrace {
    try_extract_for_precursor(spectra, mz, tol, filter).unwrap_or(FilteredTrace {
        trace: vec![[f64::NAN, f64::NAN]],
        used: 0,
        no_precursor: 0,
        other_precursor: 0,
    })
}
