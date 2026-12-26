//! Extraction of ion chromatograms from spectra.

use crate::domain::Spectrum;

/// Summed intensity within +-tol of mz for every MS2 scan -> (rt, intensity)
#[must_use]
pub fn extract(spectra: &[Spectrum], mz: f64, tol: f64) -> Vec<[f64; 2]> {
    spectra
        .iter()
        .map(|s| {
            let mut i = s.mz.partition_point(|&x| x < mz - tol);
            let mut sum = 0.0f64;
            while i < s.mz.len() && s.mz[i] <= mz + tol {
                sum += s.inten[i] as f64;
                i += 1;
            }
            [s.rt, sum]
        })
        .collect()
}

/// Summed intensity of all peaks within +-tol of `target` in one spectrum (m/z must be ascending).
#[must_use]
pub fn intensity_near(mz: &[f64], inten: &[f32], target: f64, tol: f64) -> f64 {
    let mut i = mz.partition_point(|&x| x < target - tol);
    let mut sum = 0.0f64;
    while i < mz.len() && mz[i] <= target + tol {
        sum += inten[i] as f64;
        i += 1;
    }
    sum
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

/// Like [`extract`], but only from the scans that fragmented the precursor of `filter`.
#[must_use]
pub fn extract_for_precursor(
    spectra: &[Spectrum],
    mz: f64,
    tol: f64,
    filter: PrecursorFilter,
) -> FilteredTrace {
    let mut out = FilteredTrace {
        trace: Vec::new(),
        used: 0,
        no_precursor: 0,
        other_precursor: 0,
    };
    for s in spectra {
        match filter.check(s) {
            PrecursorMatch::Matches => {
                out.used += 1;
                out.trace
                    .push([s.rt, intensity_near(&s.mz, &s.inten, mz, tol)]);
            }
            PrecursorMatch::NoPrecursorRecorded => out.no_precursor += 1,
            PrecursorMatch::OtherPrecursor => out.other_precursor += 1,
        }
    }
    out
}
