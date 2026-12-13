//! The reader interface, import provenance and the diagnostics of an import.

mod common;

use common::tmp_dir;
use kvantx::domain::run::{self, AcquisitionSummary, Severity};
use kvantx::domain::types::ImportRoute;
use kvantx::formats::input::InputFormat;
use kvantx::formats::reader::{self, ImportContext, MzmlReader};
use kvantx::support::{sha256, testkit};

#[test]
fn every_reader_states_what_it_extracts_and_what_it_does_not() {
    let mut ids = Vec::new();
    for r in reader::readers() {
        let c = r.capabilities();
        assert!(!c.extracts.is_empty());
        assert!(
            c.not_extracted.contains(&"polarity"),
            "{}: missing features are listed, not hidden",
            c.id
        );
        assert_eq!(reader::reader_for(c.format).capabilities().id, c.id);
        ids.push(c.id);
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 2, "identifiers are unique");
    let thermo = reader::reader_for(InputFormat::ThermoRaw).capabilities();
    assert!(thermo.conversion_backed && thermo.requires_tool == Some("ThermoRawFileParser"));
    let mzml = reader::reader_for(InputFormat::Mzml).capabilities();
    assert!(!mzml.conversion_backed && mzml.requires_tool.is_none());
}

#[test]
fn an_mzml_import_records_its_provenance_and_summary() {
    let dir = tmp_dir("reader_mzml");
    let bytes = testkit::synthetic_mzml(0.0, 1.0);
    let path = dir.join("run.mzML");
    std::fs::write(&path, &bytes).unwrap();
    let imported = reader::import(&path, &ImportContext::default()).unwrap();
    let info = &imported.info;
    assert_eq!(info.import.route, ImportRoute::Direct);
    assert_eq!(info.reader.id, "mzml-native");
    assert!(info.import.detail.contains("mzml-native"));
    assert_eq!(info.source.name, "run.mzML");
    assert_eq!(info.source.size_bytes, bytes.len() as u64);
    assert_eq!(info.source.sha256, sha256::sha256_hex(&bytes));
    assert_eq!(info.summary.ms2_scans, imported.data.spectra.len());
    assert_eq!(info.summary.ms1_scans, imported.data.ms1.len());
    assert_eq!(
        info.summary.ms2_with_precursor, info.summary.ms2_scans,
        "the synthetic run records every precursor"
    );
    assert!(
        info.diagnostics
            .iter()
            .all(|d| d.severity == Severity::Info),
        "{:?}",
        info.diagnostics
    );
    assert!(info.summary.rt_range_min.is_some_and(|(lo, hi)| lo < hi));
    let from_memory = MzmlReader::from_bytes("run.mzML", &bytes).unwrap();
    assert_eq!(from_memory.info.source, info.source);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_display_name_replaces_the_file_name_and_unsupported_files_are_refused() {
    let dir = tmp_dir("reader_name");
    let path = dir.join("temporary_copy.mzML");
    std::fs::write(&path, testkit::synthetic_mzml(0.0, 1.0)).unwrap();
    let context = ImportContext {
        display_name: Some("original.raw".into()),
        ..ImportContext::default()
    };
    let imported = reader::import(&path, &context).unwrap();
    assert_eq!(imported.data.name, "original.raw");
    assert_eq!(imported.info.source.name, "original.raw");
    let junk = dir.join("junk.mzML");
    std::fs::write(&junk, b"not an mzML file").unwrap();
    let err = reader::import(&junk, &ImportContext::default()).unwrap_err();
    assert!(err.contains("not a supported input"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn diagnostics_follow_from_the_summary() {
    let healthy = AcquisitionSummary {
        ms1_scans: 10,
        ms2_scans: 20,
        ms2_with_precursor: 20,
        rt_range_min: Some((0.0, 10.0)),
    };
    assert!(run::diagnose(&healthy).is_empty());
    let none = run::diagnose(&AcquisitionSummary::default());
    assert_eq!(
        (none.len(), none[0].severity, none[0].code),
        (1, Severity::Error, "NO_SCANS")
    );
    let no_ms2 = run::diagnose(&AcquisitionSummary {
        ms2_scans: 0,
        ms2_with_precursor: 0,
        ..healthy
    });
    assert!(
        no_ms2
            .iter()
            .any(|d| d.code == "NO_MS2" && d.severity == Severity::Warning)
    );
    let no_ms1 = run::diagnose(&AcquisitionSummary {
        ms1_scans: 0,
        ..healthy
    });
    assert!(
        no_ms1
            .iter()
            .any(|d| d.code == "NO_MS1" && d.severity == Severity::Info)
    );
    let partial = run::diagnose(&AcquisitionSummary {
        ms2_with_precursor: 15,
        ..healthy
    });
    let d = partial
        .iter()
        .find(|d| d.code == "MS2_PRECURSOR_MISSING")
        .expect("reported");
    assert!(d.message.starts_with("5 of 20"), "{}", d.message);
    assert!(
        run::diagnose(&AcquisitionSummary {
            rt_range_min: Some((3.0, 3.0)),
            ..healthy
        })
        .iter()
        .any(|d| d.code == "SINGLE_RETENTION_TIME")
    );
    assert!(
        run::diagnose(&AcquisitionSummary {
            rt_range_min: None,
            ..healthy
        })
        .iter()
        .any(|d| d.code == "NO_RETENTION_TIMES")
    );
}
