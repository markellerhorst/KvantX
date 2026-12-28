//! The scientific engine: from a run and a method to chromatograms, peak boundaries and areas.
//!
//! The engine knows nothing about the user interface, about file formats or about external
//! converters. Its input is a run ([`MzData`]), the targets and the [`AnalysisSettings`]; its output
//! is plain data. A reader that produces a run, native or conversion-backed, can be replaced without
//! touching anything in here.

use super::xic::{self, PrecursorFilter};
use super::{integration, peaks};
use crate::domain::settings::AnalysisSettings;
use crate::domain::types::Basis;
use crate::domain::{Analyte, MzData};
use std::fmt;

/// Name of the engine, recorded with results.
pub const ENGINE_NAME: &str = "kvantx-analysis";

/// Version of the engine, recorded with results.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Everything the engine needs to analyse one run.
pub struct AnalysisInput<'a> {
    /// The measured data.
    pub run: &'a MzData,
    /// The targets, in the order of the results.
    pub targets: &'a [Analyte],
    /// The effective settings.
    pub settings: &'a AnalysisSettings,
    /// Retention-time shift of this run in minutes (added to the retention times).
    pub rt_shift: f64,
    /// Boundaries set by hand for each target; they replace peak finding.
    pub manual: &'a [Option<(f64, f64)>],
}

/// Why a product-ion extraction was not restricted to the precursor of the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnconstrainedReason {
    /// The setting is off.
    SwitchedOff,
    /// The target has no precursor m/z.
    NoPrecursorDefined,
}

/// How specific an extracted trace is for its target. It is shown with every result, so that a trace
/// that could contain another precursor's fragments is never mistaken for a precursor-specific one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Specificity {
    /// The MS1 signal at the precursor m/z; no fragmentation is involved.
    Ms1Precursor,
    /// Product ions of all MS2 scans, whatever their precursor: another precursor that gives the same
    /// fragment contributes to the trace.
    ProductIonOnly(UnconstrainedReason),
    /// Only MS2 scans whose isolation window contains the precursor of the target were used.
    PrecursorConstrained {
        /// Scans used.
        scans_used: usize,
        /// Scans left out because they fragmented another precursor.
        scans_other_precursor: usize,
        /// Scans left out because they record no precursor (their assignment cannot be verified).
        scans_without_precursor: usize,
    },
}

impl Specificity {
    /// One line for the user interface and reports.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Specificity::Ms1Precursor => "MS1 signal at the precursor m/z".to_string(),
            Specificity::ProductIonOnly(UnconstrainedReason::SwitchedOff) => {
                "product ions of all MS2 scans (precursor restriction switched off): not precursor-specific".to_string()
            }
            Specificity::ProductIonOnly(UnconstrainedReason::NoPrecursorDefined) => {
                "product ions of all MS2 scans (the target has no precursor m/z): not precursor-specific".to_string()
            }
            Specificity::PrecursorConstrained { scans_used, scans_other_precursor, scans_without_precursor } => format!(
                "precursor-constrained: {scans_used} scans used, {scans_other_precursor} of another precursor and {scans_without_precursor} without precursor metadata left out"
            ),
        }
    }
}

/// The result for one target in one run.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetResult {
    /// One extracted-ion chromatogram `[time, intensity]` per ion (the precursor for the MS1 signal).
    pub traces: Vec<Vec<[f64; 2]>>,
    /// Integration window in minutes; `None` if no peak was found.
    pub boundaries: Option<(f64, f64)>,
    /// Retention time of the apex if the peak was found automatically.
    pub apex: Option<f64>,
    /// Whether the boundaries were given by hand.
    pub manual: bool,
    /// Integrated area of every trace (intensity times seconds); zeros without boundaries.
    pub areas: Vec<f64>,
    /// How specific the traces are for the target.
    pub specificity: Specificity,
}

/// The results for every target of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct AnalysisResult {
    /// One entry per target, in the order of the input.
    pub targets: Vec<TargetResult>,
}

/// Why an analysis could not be carried out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnalysisError {
    /// A setting is outside its valid range.
    InvalidSettings(String),
    /// The input data are inconsistent.
    InvalidInput(String),
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalysisError::InvalidSettings(m) => write!(f, "invalid settings: {m}"),
            AnalysisError::InvalidInput(m) => write!(f, "invalid input: {m}"),
        }
    }
}

impl std::error::Error for AnalysisError {}

/// The engine. It has no state; every function is a pure calculation.
pub struct AnalysisEngine;

impl AnalysisEngine {
    /// Whether areas are integrated above a straight baseline: the setting, or required by the peak finder.
    #[must_use]
    pub fn effective_baseline(settings: &AnalysisSettings) -> bool {
        settings.baseline || peaks::finder(settings.peak_method).subtracts_baseline()
    }

    /// Half-width of the mass window in Da at `mz`.
    #[must_use]
    pub fn tol_da(settings: &AnalysisSettings, mz: f64) -> f64 {
        if settings.tol_ppm {
            mz * settings.tol * 1e-6
        } else {
            settings.tol
        }
    }

    /// The m/z values that are extracted for a target: its product ions, or its precursor for the MS1 signal
    /// (0 if the target has no precursor, which extracts nothing).
    #[must_use]
    pub fn trace_mz(basis: Basis, target: &Analyte) -> Vec<f64> {
        match basis {
            Basis::Ms2 => target.ions.clone(),
            Basis::Ms1 => vec![target.precursor.unwrap_or(0.0)],
        }
    }

    /// The precursor restriction that applies to `target` with these settings, if any.
    #[must_use]
    pub fn precursor_filter(
        settings: &AnalysisSettings,
        target: &Analyte,
    ) -> Option<PrecursorFilter> {
        if settings.basis != Basis::Ms2 || !settings.precursor_constraint {
            return None;
        }
        target.precursor.map(|mz| PrecursorFilter {
            mz,
            fallback_tol_da: settings.precursor_tol_da,
        })
    }

    fn validate_settings(settings: &AnalysisSettings) -> Result<(), AnalysisError> {
        if !(settings.tol.is_finite() && settings.tol > 0.0) {
            return Err(AnalysisError::InvalidSettings(
                "the m/z tolerance must be a positive number".into(),
            ));
        }
        if !(settings.rt_win.is_finite() && settings.rt_win > 0.0) {
            return Err(AnalysisError::InvalidSettings(
                "the retention-time window must be a positive number".into(),
            ));
        }
        if !(settings.precursor_tol_da.is_finite() && settings.precursor_tol_da > 0.0) {
            return Err(AnalysisError::InvalidSettings(
                "the precursor window must be a positive number".into(),
            ));
        }
        Ok(())
    }

    /// Analyses one target in one run.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid settings or inconsistent input (no ion, non-finite shift, reversed
    /// or non-finite manual boundaries).
    pub fn analyze_target(
        run: &MzData,
        target: &Analyte,
        settings: &AnalysisSettings,
        rt_shift: f64,
        manual: Option<(f64, f64)>,
    ) -> Result<TargetResult, AnalysisError> {
        Self::validate_settings(settings)?;
        if !rt_shift.is_finite() {
            return Err(AnalysisError::InvalidInput(
                "the retention-time shift is not finite".into(),
            ));
        }
        if target.ions.is_empty() {
            return Err(AnalysisError::InvalidInput(format!(
                "target {} has no product ion",
                target.name
            )));
        }
        if let Some((start, end)) = manual {
            if !(start.is_finite() && end.is_finite() && start <= end) {
                return Err(AnalysisError::InvalidInput(format!(
                    "invalid manual boundaries for target {}",
                    target.name
                )));
            }
        }
        let spectra = if settings.basis == Basis::Ms1 {
            &run.ms1
        } else {
            &run.spectra
        };
        let mzs = Self::trace_mz(settings.basis, target);
        let (mut traces, specificity): (Vec<Vec<[f64; 2]>>, Specificity) =
            match Self::precursor_filter(settings, target) {
                Some(filter) => {
                    let mut counts = (0, 0, 0);
                    let traces = mzs
                        .iter()
                        .map(|&mz| {
                            let f = xic::try_extract_for_precursor(
                                spectra,
                                mz,
                                Self::tol_da(settings, mz),
                                filter,
                            )
                            .map_err(|e| {
                                AnalysisError::InvalidInput(format!("ion extraction: {e:?}"))
                            })?;
                            counts = (f.used, f.other_precursor, f.no_precursor);
                            Ok(f.trace)
                        })
                        .collect::<Result<Vec<_>, AnalysisError>>()?;
                    let (scans_used, scans_other_precursor, scans_without_precursor) = counts;
                    (
                        traces,
                        Specificity::PrecursorConstrained {
                            scans_used,
                            scans_other_precursor,
                            scans_without_precursor,
                        },
                    )
                }
                None if settings.basis == Basis::Ms1 && target.precursor.is_none() => {
                    (vec![Vec::new()], Specificity::Ms1Precursor)
                }
                None => {
                    let traces = mzs
                        .iter()
                        .map(|&mz| {
                            xic::try_extract(spectra, mz, Self::tol_da(settings, mz)).map_err(|e| {
                                AnalysisError::InvalidInput(format!("ion extraction: {e:?}"))
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    let specificity = if settings.basis == Basis::Ms1 {
                        Specificity::Ms1Precursor
                    } else if settings.precursor_constraint {
                        Specificity::ProductIonOnly(UnconstrainedReason::NoPrecursorDefined)
                    } else {
                        Specificity::ProductIonOnly(UnconstrainedReason::SwitchedOff)
                    };
                    (traces, specificity)
                }
            };
        if traces
            .iter()
            .flatten()
            .any(|p| !p[0].is_finite() || !p[1].is_finite())
        {
            return Err(AnalysisError::InvalidInput(
                "the run contains non-finite retention times or intensities".into(),
            ));
        }
        if rt_shift != 0.0 {
            for point in traces.iter_mut().flatten() {
                point[0] += rt_shift;
            }
        }
        let finder = peaks::finder(settings.peak_method);
        let (boundaries, apex, is_manual) = match manual {
            Some(window) => (Some(window), None, true),
            None => match finder.find(&traces[0], target.rt, settings.rt_win) {
                Some(peak) => (Some((peak.start, peak.end)), Some(peak.apex), false),
                None => (None, None, false),
            },
        };
        let baseline = Self::effective_baseline(settings);
        let model: &dyn integration::BaselineModel = if baseline {
            &integration::LinearBaseline
        } else {
            &integration::NoBaseline
        };
        let areas = traces
            .iter()
            .map(|trace| match boundaries {
                Some((start, end)) => match integration::integrate_with(trace, start, end, model) {
                    Ok(area) => Ok(area.corrected),
                    Err(
                        integration::IntegrationError::InsufficientPoints
                        | integration::IntegrationError::NoOverlap,
                    ) => Ok(0.0),
                    Err(e) => Err(AnalysisError::InvalidInput(format!(
                        "peak integration: {e:?}"
                    ))),
                },
                None => Ok(0.0),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(TargetResult {
            traces,
            boundaries,
            apex,
            manual: is_manual,
            areas,
            specificity,
        })
    }

    /// Analyses every target of a run.
    ///
    /// # Errors
    ///
    /// Returns an error if `manual` does not have one entry per target, or any error of
    /// [`AnalysisEngine::analyze_target`].
    pub fn analyze(input: &AnalysisInput<'_>) -> Result<AnalysisResult, AnalysisError> {
        if input.manual.len() != input.targets.len() {
            return Err(AnalysisError::InvalidInput(format!(
                "{} manual entries for {} targets",
                input.manual.len(),
                input.targets.len()
            )));
        }
        let targets = input
            .targets
            .iter()
            .zip(input.manual.iter())
            .map(|(target, manual)| {
                Self::analyze_target(input.run, target, input.settings, input.rt_shift, *manual)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(AnalysisResult { targets })
    }
}
