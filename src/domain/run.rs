//! What is known about an imported run besides its measured data.
//!
//! The data themselves are an [`MzData`]. A [`RunInfo`] adds where they came from, how they were
//! imported, a summary of the acquisition computed from the data, and the diagnostics of the import,
//! so that nothing about the trustworthiness of the data is lost on the way in.

use super::spectrum::MzData;
use super::types::ImportInfo;

/// How serious a diagnostic is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Worth knowing, no consequence for the analysis.
    Info,
    /// Some analyses are limited or impossible for this run.
    Warning,
    /// The run cannot be used.
    Error,
}

/// One finding about an imported run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// How serious it is.
    pub severity: Severity,
    /// Stable short code for tests and reports.
    pub code: &'static str,
    /// Explanation for the user.
    pub message: String,
}

/// The original input file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// File name without folders.
    pub name: String,
    /// Size in bytes.
    pub size_bytes: u64,
    /// SHA-256 of the file (64 lowercase hexadecimal digits).
    pub sha256: String,
}

/// The reader that produced a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReaderRef {
    /// Stable identifier of the reader.
    pub id: &'static str,
    /// Version of the reader's behavior.
    pub version: u32,
}

/// Counts computed from the data of a run.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct AcquisitionSummary {
    /// Number of MS1 scans.
    pub ms1_scans: usize,
    /// Number of MS2 scans.
    pub ms2_scans: usize,
    /// How many of the MS2 scans record a precursor m/z.
    pub ms2_with_precursor: usize,
    /// First and last retention time in minutes, if there are scans.
    pub rt_range_min: Option<(f64, f64)>,
}

/// Provenance, summary and diagnostics of an imported run.
#[derive(Clone, Debug, PartialEq)]
pub struct RunInfo {
    /// The original input file.
    pub source: SourceFile,
    /// Direct reading or conversion, with the details.
    pub import: ImportInfo,
    /// The reader that produced the data.
    pub reader: ReaderRef,
    /// Counts computed from the data.
    pub summary: AcquisitionSummary,
    /// Findings about the import.
    pub diagnostics: Vec<Diagnostic>,
}

/// Computes the summary of a run from its data.
#[must_use]
pub fn summarize(data: &MzData) -> AcquisitionSummary {
    let times = data
        .spectra
        .iter()
        .map(|s| s.rt)
        .chain(data.ms1.iter().map(|s| s.rt))
        .filter(|t| t.is_finite());
    let rt_range_min = times.fold(None, |range: Option<(f64, f64)>, t| match range {
        None => Some((t, t)),
        Some((lo, hi)) => Some((lo.min(t), hi.max(t))),
    });
    AcquisitionSummary {
        ms1_scans: data.ms1.len(),
        ms2_scans: data.spectra.len(),
        ms2_with_precursor: data
            .spectra
            .iter()
            .filter(|s| s.precursor.is_some())
            .count(),
        rt_range_min,
    }
}

/// The findings that follow from a summary. Pure, so that it can be tested with any numbers.
#[must_use]
pub fn diagnose(summary: &AcquisitionSummary) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let mut add = |severity, code, message: String| {
        found.push(Diagnostic {
            severity,
            code,
            message,
        })
    };
    if summary.ms1_scans + summary.ms2_scans == 0 {
        add(
            Severity::Error,
            "NO_SCANS",
            "the file contains no scans".to_string(),
        );
        return found;
    }
    if summary.ms2_scans == 0 {
        add(
            Severity::Warning,
            "NO_MS2",
            "no MS2 scans: product-ion quantification is not possible with this file".to_string(),
        );
    }
    if summary.ms1_scans == 0 {
        add(Severity::Info, "NO_MS1", "no MS1 scans: the MS1 signal and the MS1-based retention-time alignment are not available".to_string());
    }
    if summary.ms2_scans > 0 && summary.ms2_with_precursor < summary.ms2_scans {
        let missing = summary.ms2_scans - summary.ms2_with_precursor;
        add(
            Severity::Warning,
            "MS2_PRECURSOR_MISSING",
            format!(
                "{missing} of {} MS2 scans record no precursor m/z: extraction cannot be restricted to a precursor for them",
                summary.ms2_scans
            ),
        );
    }
    match summary.rt_range_min {
        None => add(
            Severity::Warning,
            "NO_RETENTION_TIMES",
            "no scan has a finite retention time".to_string(),
        ),
        Some((lo, hi)) if hi <= lo => add(
            Severity::Warning,
            "SINGLE_RETENTION_TIME",
            "all scans have the same retention time".to_string(),
        ),
        Some(_) => {}
    }
    found
}
