//! Identification of input data by its content.
//!
//! A file is recognised by its signature, not by its name: file names and extensions are only
//! supplementary evidence and are reported when they disagree with the content. Directories are
//! recognised as such but not supported yet (some vendor formats are whole directories). Nothing is
//! guessed: when the content matches no supported format the result says so and lists the evidence.

use std::io::Read;
use std::path::Path;

/// Number of bytes at the start of a file that are examined.
const SNIFF_BYTES: usize = 8192;

/// A supported input format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputFormat {
    /// A Thermo Fisher RAW file (read through the external ThermoRawFileParser).
    ThermoRaw,
    /// An mzML file (read by KvantX itself).
    Mzml,
}

impl InputFormat {
    /// Name for messages.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            InputFormat::ThermoRaw => "Thermo RAW",
            InputFormat::Mzml => "mzML",
        }
    }
}

/// What was found out about an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identification {
    /// The format, or `None` if the content matches no supported format.
    pub format: Option<InputFormat>,
    /// The evidence, in plain words, for messages and for the import record.
    pub evidence: Vec<String>,
}

/// The wide-character text `Finnigan` that follows the two magic bytes of a Thermo RAW file.
const THERMO_SIGNATURE: &[u8; 16] = b"F\0i\0n\0n\0i\0g\0a\0n\0";

/// Identifies the format of the first bytes of a file (without looking at its name).
#[must_use]
pub fn sniff(head: &[u8]) -> Identification {
    let mut evidence = Vec::new();
    if head.len() >= 18 && head[0] == 0x01 && head[1] == 0xA1 && &head[2..18] == THERMO_SIGNATURE {
        evidence.push("Thermo RAW signature (Finnigan header)".to_string());
        return Identification {
            format: Some(InputFormat::ThermoRaw),
            evidence,
        };
    }
    if head.starts_with(&[0x1f, 0x8b]) {
        evidence.push("gzip archive: unpack it first, archives are not supported yet".to_string());
        return Identification {
            format: None,
            evidence,
        };
    }
    if head.starts_with(b"PK\x03\x04") {
        evidence.push("zip archive: unpack it first, archives are not supported yet".to_string());
        return Identification {
            format: None,
            evidence,
        };
    }
    let text = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let text = text.trim_ascii_start();
    if text.starts_with(b"<") {
        let found = |needle: &[u8]| text.windows(needle.len()).any(|w| w == needle);
        if found(b"<mzML") || found(b"<indexedmzML") {
            evidence.push("XML with an mzML root element".to_string());
            return Identification {
                format: Some(InputFormat::Mzml),
                evidence,
            };
        }
        evidence.push("XML, but not mzML".to_string());
        return Identification {
            format: None,
            evidence,
        };
    }
    evidence.push("no signature of a supported format".to_string());
    Identification {
        format: None,
        evidence,
    }
}

/// Identifies the file or folder `path`.
///
/// # Errors
///
/// Returns a message if the path cannot be read.
pub fn identify(path: &Path) -> Result<Identification, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    if meta.is_dir() {
        return Ok(Identification {
            format: None,
            evidence: vec!["a folder: folder-based data formats are not supported yet".to_string()],
        });
    }
    let mut head = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(SNIFF_BYTES as u64).read_to_end(&mut head))
        .map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut found = sniff(&head);
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase);
    match (found.format, extension.as_deref()) {
        (Some(InputFormat::ThermoRaw), Some(e)) if e != "raw" => {
            found.evidence.push(format!(
                "the extension .{e} is unusual for Thermo RAW; the content decides"
            ));
        }
        (Some(InputFormat::Mzml), Some(e)) if e != "mzml" => {
            found.evidence.push(format!(
                "the extension .{e} is unusual for mzML; the content decides"
            ));
        }
        (None, Some("raw")) => found
            .evidence
            .push("the extension is .raw, but the content is not a Thermo RAW file".to_string()),
        (None, Some("mzml")) => found
            .evidence
            .push("the extension is .mzML, but the content is not mzML".to_string()),
        _ => {}
    }
    Ok(found)
}
