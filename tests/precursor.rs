//! Precursor-aware extraction: fragments of another precursor must not contribute to a target.

use kvantx::analysis::engine::{AnalysisEngine, Specificity, UnconstrainedReason};
use kvantx::analysis::integration;
use kvantx::analysis::xic::{self, PrecursorFilter, PrecursorMatch};
use kvantx::domain::settings::AnalysisSettings;
use kvantx::domain::types::Basis;
use kvantx::domain::{Analyte, MzData, Spectrum};
use kvantx::formats::mzml;
use kvantx::support::testkit;

const FRAGMENT: f64 = 100.0;

fn scan(
    i: usize,
    precursor: Option<f64>,
    isolation: Option<(f32, f32)>,
    intensity: f32,
) -> Spectrum {
    Spectrum {
        rt: i as f64 * 0.01,
        scan: i as u32 + 1,
        mz: vec![FRAGMENT, 150.0],
        inten: vec![intensity, 10.0],
        precursor,
        isolation,
    }
}

/// 600 MS2 scans: even scans fragment precursor A (300.0) and show a Gaussian peak of the fragment at
/// 3.0 min; odd scans fragment precursor B (400.0) and show the SAME fragment m/z as a constant interference.
fn interfered_run(extra_without_precursor: usize) -> MzData {
    let mut spectra: Vec<Spectrum> = (0..600)
        .map(|i| {
            let rt = i as f64 * 0.01;
            if i % 2 == 0 {
                let gauss = 1000.0 * (-0.5 * ((rt - 3.0) / 0.1).powi(2)).exp();
                scan(i, Some(300.0), None, gauss as f32)
            } else {
                scan(i, Some(400.0), None, 5000.0)
            }
        })
        .collect();
    for k in 0..extra_without_precursor {
        spectra.push(scan(600 + k, None, None, 700.0));
    }
    MzData {
        spectra,
        ..MzData::default()
    }
}

fn target() -> Analyte {
    Analyte {
        name: "A".into(),
        rt: Some(3.0),
        ions: vec![FRAGMENT],
        precursor: Some(300.0),
        internal_standard: None,
        internal_standard_min_area: None,
    }
}

fn settings() -> AnalysisSettings {
    AnalysisSettings {
        tol: 10.0,
        tol_ppm: true,
        basis: Basis::Ms2,
        ..AnalysisSettings::default()
    }
}

#[test]
fn another_precursor_with_the_same_fragment_is_excluded() {
    let run = interfered_run(0);
    let window = Some((2.8, 3.2));
    let on = AnalysisEngine::analyze_target(&run, &target(), &settings(), 0.0, window).unwrap();
    let off_settings = AnalysisSettings {
        precursor_constraint: false,
        ..settings()
    };
    let off = AnalysisEngine::analyze_target(&run, &target(), &off_settings, 0.0, window).unwrap();

    // the independent reference: the scans of precursor A only
    let reference: Vec<[f64; 2]> = run
        .spectra
        .iter()
        .filter(|s| s.precursor == Some(300.0))
        .map(|s| [s.rt, f64::from(s.inten[0])])
        .collect();
    let expected = integration::integrate(&reference, 2.8, 3.2, true);
    assert!(
        (on.areas[0] - expected).abs() <= 1e-9 * expected,
        "{} vs {}",
        on.areas[0],
        expected
    );
    assert!(
        off.areas[0] > 5.0 * on.areas[0],
        "the interference dominates without the restriction: {} vs {}",
        off.areas[0],
        on.areas[0]
    );

    assert_eq!(
        on.specificity,
        Specificity::PrecursorConstrained {
            scans_used: 300,
            scans_other_precursor: 300,
            scans_without_precursor: 0
        }
    );
    assert_eq!(
        off.specificity,
        Specificity::ProductIonOnly(UnconstrainedReason::SwitchedOff)
    );
    assert!(off.specificity.label().contains("not precursor-specific"));
}

#[test]
fn excluded_scans_are_omitted_not_set_to_zero() {
    let run = interfered_run(0);
    let r = AnalysisEngine::analyze_target(&run, &target(), &settings(), 0.0, None).unwrap();
    assert_eq!(r.traces[0].len(), 300);
    assert!(
        r.traces[0]
            .windows(2)
            .all(|w| ((w[1][0] - w[0][0]) - 0.02).abs() < 1e-9),
        "no gaps filled with zeros"
    );
    let (start, end) = r.boundaries.expect("the peak of precursor A is found");
    assert!(start < 3.0 && 3.0 < end);
}

#[test]
fn scans_without_a_precursor_are_counted_and_not_used() {
    let run = interfered_run(10);
    let r = AnalysisEngine::analyze_target(&run, &target(), &settings(), 0.0, None).unwrap();
    assert_eq!(
        r.specificity,
        Specificity::PrecursorConstrained {
            scans_used: 300,
            scans_other_precursor: 300,
            scans_without_precursor: 10
        }
    );
    assert!(
        r.specificity
            .label()
            .contains("10 without precursor metadata")
    );
}

#[test]
fn a_target_without_a_precursor_is_reported_as_not_precursor_specific() {
    let run = interfered_run(0);
    let no_precursor = Analyte {
        precursor: None,
        internal_standard: None,
        internal_standard_min_area: None,
        ..target()
    };
    let r = AnalysisEngine::analyze_target(&run, &no_precursor, &settings(), 0.0, None).unwrap();
    assert_eq!(
        r.specificity,
        Specificity::ProductIonOnly(UnconstrainedReason::NoPrecursorDefined)
    );
    assert_eq!(r.traces[0].len(), 600, "every scan is used");
    let ms1 = AnalysisSettings {
        basis: Basis::Ms1,
        ..settings()
    };
    let r = AnalysisEngine::analyze_target(&run, &target(), &ms1, 0.0, None).unwrap();
    assert_eq!(r.specificity, Specificity::Ms1Precursor);
}

#[test]
fn the_isolation_window_decides_when_the_file_records_it() {
    let filter = PrecursorFilter {
        mz: 300.0,
        fallback_tol_da: 0.5,
    };
    let recorded =
        |precursor: Option<f64>, isolation: Option<(f32, f32)>| scan(0, precursor, isolation, 1.0);
    assert_eq!(
        filter.check(&recorded(Some(300.4), Some((0.6, 0.6)))),
        PrecursorMatch::Matches,
        "300 lies in 299.8 to 301.0"
    );
    assert_eq!(
        filter.check(&recorded(Some(300.4), Some((0.1, 0.1)))),
        PrecursorMatch::OtherPrecursor,
        "300 lies outside 300.3 to 300.5"
    );
    assert_eq!(
        filter.check(&recorded(Some(300.4), None)),
        PrecursorMatch::Matches,
        "fallback window 0.5"
    );
    let narrow = PrecursorFilter {
        fallback_tol_da: 0.3,
        ..filter
    };
    assert_eq!(
        narrow.check(&recorded(Some(300.4), None)),
        PrecursorMatch::OtherPrecursor
    );
    assert_eq!(
        filter.check(&recorded(None, Some((1.0, 1.0)))),
        PrecursorMatch::NoPrecursorRecorded
    );
    assert_eq!(
        filter.check(&recorded(Some(f64::NAN), None)),
        PrecursorMatch::NoPrecursorRecorded
    );
    let trace = xic::extract_for_precursor(
        &[
            recorded(Some(300.0), None),
            recorded(Some(500.0), None),
            recorded(None, None),
        ],
        FRAGMENT,
        0.01,
        filter,
    );
    assert_eq!(
        (
            trace.used,
            trace.other_precursor,
            trace.no_precursor,
            trace.trace.len()
        ),
        (1, 1, 1, 1)
    );
}

#[test]
fn the_isolation_window_offsets_are_read_from_mzml() {
    let text =
        String::from_utf8(testkit::synthetic_mzml(0.0, 1.0)).expect("the synthetic file is text");
    let at = text
        .find("accession=\"MS:1000744\"")
        .expect("the synthetic run records precursors");
    let end = at + text[at..].find("/>").expect("the element ends") + 2;
    let patched = format!(
        "{}<cvParam cvRef=\"MS\" accession=\"MS:1000828\" name=\"isolation window lower offset\" value=\"0.5\"/><cvParam cvRef=\"MS\" accession=\"MS:1000829\" name=\"isolation window upper offset\" value=\"0.7\"/>{}",
        &text[..end],
        &text[end..]
    );
    let data = mzml::parse_bytes("isolation.mzML", patched.as_bytes()).unwrap();
    assert_eq!(data.spectra[0].isolation, Some((0.5, 0.7)));
    assert_eq!(
        data.spectra[1].isolation, None,
        "scans that record no window have none"
    );
}

#[test]
fn the_apex_scan_follows_the_same_rule_as_the_trace() {
    // the settings carry the precursor rule, so that both use one definition
    let s = settings();
    assert!(AnalysisEngine::precursor_filter(&s, &target()).is_some());
    assert!(
        AnalysisEngine::precursor_filter(
            &AnalysisSettings {
                precursor_constraint: false,
                ..s.clone()
            },
            &target()
        )
        .is_none()
    );
    assert!(
        AnalysisEngine::precursor_filter(
            &AnalysisSettings {
                basis: Basis::Ms1,
                ..s
            },
            &target()
        )
        .is_none()
    );
}
