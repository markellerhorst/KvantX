//! The format-reader interface: what a reader can do, and how a file becomes a run.
//!
//! A reader turns one kind of input into the vendor-neutral run that the scientific engine analyses.
//! It reports what it can extract and what it cannot, validates what it read, and records how the data
//! came in (directly, or through an external converter). The scientific engine never calls a reader and
//! never depends on a converter; a conversion-backed reader can be replaced by a native one without
//! touching the analysis.
//!
//! Implemented: Thermo RAW (conversion-backed, through ThermoRawFileParser) and mzML (read by KvantX).
//! No other reader exists; none is announced.

use super::input::{self, InputFormat};
use super::{mzml, rawconv};
use crate::domain::MzData;
use crate::domain::run::{self, ReaderRef, RunInfo, SourceFile};
use crate::domain::types::{ImportInfo, ImportRoute};
use std::path::Path;

/// What a reader can and cannot do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReaderCapabilities {
    /// Stable identifier, recorded with every import.
    pub id: &'static str,
    /// Version of the reader's behavior.
    pub version: u32,
    /// The format it reads.
    pub format: InputFormat,
    /// Whether the data are produced by an external converter (not native parsing).
    pub conversion_backed: bool,
    /// The external program it needs, if any.
    pub requires_tool: Option<&'static str>,
    /// What it extracts into the run.
    pub extracts: &'static [&'static str],
    /// What the format may contain but this reader does not extract (yet).
    pub not_extracted: &'static [&'static str],
}

/// Settings of one import.
#[derive(Clone, Debug, Default)]
pub struct ImportContext {
    /// Location of the external converter as configured by the user (empty: search the known places).
    pub converter_path: String,
    /// Name to show for the run instead of the file name (a file taken out of a project is a temporary copy).
    pub display_name: Option<String>,
    /// SHA-256 of the file if it is already known, which saves reading a large file again.
    pub known_sha256: Option<String>,
}

/// A run with its provenance, summary and diagnostics.
#[derive(Debug)]
pub struct Imported {
    /// The measured data.
    pub data: MzData,
    /// Where they came from and what is known about them.
    pub info: RunInfo,
}

/// A reader of one input format.
pub trait FormatReader: Sync {
    /// What the reader can and cannot do.
    fn capabilities(&self) -> &'static ReaderCapabilities;

    /// Reads the file at `path`.
    ///
    /// # Errors
    ///
    /// Returns a message if the file cannot be read, converted or parsed, or contains no usable scans.
    fn read(&self, path: &Path, context: &ImportContext) -> Result<Imported, String>;
}

const MZML_CAPABILITIES: ReaderCapabilities = ReaderCapabilities {
    id: "mzml-native",
    version: 1,
    format: InputFormat::Mzml,
    conversion_backed: false,
    requires_tool: None,
    extracts: &[
        "MS1 and MS2 spectra",
        "retention times",
        "precursor m/z of MS2 scans",
        "isolation-window offsets (when the file records them)",
        "total-ion and base-peak chromatograms",
    ],
    not_extracted: &[
        "polarity",
        "profile or centroid flag",
        "instrument metadata",
        "Numpress compression",
    ],
};

const THERMO_CAPABILITIES: ReaderCapabilities = ReaderCapabilities {
    id: "thermo-raw-via-thermorawfileparser",
    version: 1,
    format: InputFormat::ThermoRaw,
    conversion_backed: true,
    requires_tool: Some("ThermoRawFileParser"),
    extracts: &[
        "MS1 and MS2 spectra",
        "retention times",
        "precursor m/z of MS2 scans",
        "isolation-window offsets (when the file records them)",
        "total-ion and base-peak chromatograms",
    ],
    not_extracted: &[
        "polarity",
        "profile or centroid flag",
        "instrument metadata",
        "acquisition method",
    ],
};

/// The reader for mzML files.
pub struct MzmlReader;

/// The reader for Thermo RAW files; it runs ThermoRawFileParser and reads its mzML output.
pub struct ThermoRawReader;

/// Completes an imported run: summary and diagnostics are computed from the data.
fn finish(
    data: MzData,
    source: SourceFile,
    import: ImportInfo,
    capabilities: &ReaderCapabilities,
) -> Imported {
    let summary = run::summarize(&data);
    let diagnostics = run::diagnose(&summary);
    let reader = ReaderRef {
        id: capabilities.id,
        version: capabilities.version,
    };
    Imported {
        data,
        info: RunInfo {
            source,
            import,
            reader,
            summary,
            diagnostics,
        },
    }
}

impl MzmlReader {
    /// Reads mzML from memory (for a file stored inside a project).
    ///
    /// # Errors
    ///
    /// Returns a message if the text is not valid mzML or has no usable scans.
    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Imported, String> {
        let data = mzml::parse_bytes(name, bytes)?;
        let source = SourceFile {
            name: name.to_string(),
            size_bytes: bytes.len() as u64,
            sha256: data.sha256.clone(),
        };
        let import = ImportInfo {
            route: ImportRoute::Direct,
            detail: format!(
                "reader={}/{} format=mzML (no converter)",
                MZML_CAPABILITIES.id, MZML_CAPABILITIES.version
            ),
        };
        Ok(finish(data, source, import, &MZML_CAPABILITIES))
    }
}

impl FormatReader for MzmlReader {
    fn capabilities(&self) -> &'static ReaderCapabilities {
        &MZML_CAPABILITIES
    }

    fn read(&self, path: &Path, context: &ImportContext) -> Result<Imported, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        let name = context
            .display_name
            .clone()
            .unwrap_or_else(|| file_name(path));
        Self::from_bytes(&name, &bytes)
    }
}

impl FormatReader for ThermoRawReader {
    fn capabilities(&self) -> &'static ReaderCapabilities {
        &THERMO_CAPABILITIES
    }

    fn read(&self, path: &Path, context: &ImportContext) -> Result<Imported, String> {
        let converter = rawconv::find_trfp(&context.converter_path).ok_or_else(|| {
            "ThermoRawFileParser was not found. Set its location under Settings -> Preferences or unzip it to the tools folder.".to_string()
        })?;
        let sha256 = match &context.known_sha256 {
            Some(hash) => hash.clone(),
            None => rawconv::hash_file(path)?,
        };
        let size_bytes = std::fs::metadata(path)
            .map_err(|e| format!("{}: {}", path.display(), e))?
            .len();
        let converted = rawconv::convert_in_memory(&converter, path)?;
        let name = context
            .display_name
            .clone()
            .unwrap_or_else(|| file_name(path));
        let data = mzml::parse_bytes(&name, &converted.mzml)?;
        let import = ImportInfo {
            route: ImportRoute::Conversion,
            detail: format!(
                "reader={}/{} {}",
                THERMO_CAPABILITIES.id, THERMO_CAPABILITIES.version, converted.detail
            ),
        };
        Ok(finish(
            data,
            SourceFile {
                name,
                size_bytes,
                sha256,
            },
            import,
            &THERMO_CAPABILITIES,
        ))
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

/// The reader for a format.
#[must_use]
pub fn reader_for(format: InputFormat) -> &'static dyn FormatReader {
    match format {
        InputFormat::Mzml => &MzmlReader,
        InputFormat::ThermoRaw => &ThermoRawReader,
    }
}

/// All readers, for listing their capabilities.
#[must_use]
pub fn readers() -> [&'static dyn FormatReader; 2] {
    [&MzmlReader, &ThermoRawReader]
}

/// Identifies `path` by its content and reads it with the matching reader.
///
/// # Errors
///
/// Returns a message with the evidence if the content matches no supported format, or the error of the reader.
pub fn import(path: &Path, context: &ImportContext) -> Result<Imported, String> {
    let identified = input::identify(path)?;
    match identified.format {
        Some(format) => reader_for(format).read(path, context),
        None => Err(format!(
            "{}: not a supported input ({})",
            path.display(),
            identified.evidence.join("; ")
        )),
    }
}
