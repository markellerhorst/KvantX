//! The scientific engine: analysis of a run without any user interface.

use kvantx::analysis::engine::{AnalysisEngine, AnalysisError, AnalysisInput};
use kvantx::domain::settings::AnalysisSettings;
use kvantx::domain::types::{Basis, PeakMethod};
use kvantx::domain::{Analyte, MzData};
use kvantx::formats::mzml;
use kvantx::support::testkit;

fn run() -> MzData {
    mzml::parse_bytes("synthetic.raw", &testkit::synthetic_mzml(0.0, 1.0))
        .expect("the synthetic run parses")
}

fn target() -> Analyte {
    Analyte {
        name: "Synth".into(),
        rt: Some(5.0),
        ions: vec![150.0, 250.0],
        precursor: None,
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
fn both_peak_methods_find_the_peak_and_integrate_every_ion() {
    for method in PeakMethod::ALL {
        let s = AnalysisSettings {
            peak_method: method,
            ..settings()
        };
        let r = AnalysisEngine::analyze_target(&run(), &target(), &s, 0.0, None).unwrap();
        let (start, end) = r
            .boundaries
            .unwrap_or_else(|| panic!("{method:?} finds no peak"));
        assert!(start < 5.0 && 5.0 < end, "{method:?}: {start}..{end}");
        assert_eq!(r.areas.len(), 2);
        assert!(r.areas.iter().all(|a| *a > 0.0));
        assert!(!r.manual && r.apex.is_some());
    }
}

#[test]
fn manual_boundaries_replace_peak_finding() {
    let r = AnalysisEngine::analyze_target(&run(), &target(), &settings(), 0.0, Some((4.9, 5.1)))
        .unwrap();
    assert_eq!(r.boundaries, Some((4.9, 5.1)));
    assert!(r.manual && r.apex.is_none());
    assert!(r.areas[0] > 0.0);
}

#[test]
fn the_retention_time_shift_moves_the_trace() {
    let plain = AnalysisEngine::analyze_target(&run(), &target(), &settings(), 0.0, None).unwrap();
    let mut shifted_target = target();
    shifted_target.rt = Some(5.3);
    let shifted =
        AnalysisEngine::analyze_target(&run(), &shifted_target, &settings(), 0.3, None).unwrap();
    assert!((shifted.traces[0][0][0] - plain.traces[0][0][0] - 0.3).abs() < 1e-12);
    let (start, end) = shifted
        .boundaries
        .expect("the peak is found at the shifted time");
    assert!(start < 5.3 && 5.3 < end);
}

#[test]
fn the_ms1_signal_without_a_precursor_extracts_nothing() {
    let s = AnalysisSettings {
        basis: Basis::Ms1,
        ..settings()
    };
    let r = AnalysisEngine::analyze_target(&run(), &target(), &s, 0.0, None).unwrap();
    assert_eq!(r.traces.len(), 1);
    assert_eq!(r.boundaries, None);
    assert_eq!(r.areas, vec![0.0]);
}

#[test]
fn targets_are_analysed_independently() {
    let absent = Analyte {
        name: "Absent".into(),
        rt: None,
        ions: vec![999.9],
        precursor: None,
        internal_standard: None,
        internal_standard_min_area: None,
    };
    let targets = [target(), absent];
    let s = settings();
    let data = run();
    let input = AnalysisInput {
        run: &data,
        targets: &targets,
        settings: &s,
        rt_shift: 0.0,
        manual: &[None, None],
    };
    let r = AnalysisEngine::analyze(&input).unwrap();
    assert_eq!(r.targets.len(), 2);
    assert!(r.targets[0].boundaries.is_some());
    assert_eq!(r.targets[1].boundaries, None);
    assert_eq!(r.targets[1].areas, vec![0.0]);
    assert_eq!(
        AnalysisEngine::analyze(&input).unwrap(),
        r,
        "the engine is deterministic"
    );
}

#[test]
fn invalid_settings_and_inputs_are_errors() {
    let data = run();
    let bad_tol = AnalysisSettings {
        tol: 0.0,
        ..settings()
    };
    assert!(matches!(
        AnalysisEngine::analyze_target(&data, &target(), &bad_tol, 0.0, None),
        Err(AnalysisError::InvalidSettings(_))
    ));
    let nan_window = AnalysisSettings {
        rt_win: f64::NAN,
        ..settings()
    };
    assert!(matches!(
        AnalysisEngine::analyze_target(&data, &target(), &nan_window, 0.0, None),
        Err(AnalysisError::InvalidSettings(_))
    ));
    let s = settings();
    assert!(matches!(
        AnalysisEngine::analyze_target(&data, &target(), &s, f64::NAN, None),
        Err(AnalysisError::InvalidInput(_))
    ));
    let no_ions = Analyte {
        ions: vec![],
        ..target()
    };
    assert!(matches!(
        AnalysisEngine::analyze_target(&data, &no_ions, &s, 0.0, None),
        Err(AnalysisError::InvalidInput(_))
    ));
    for window in [(5.1, 4.9), (f64::NAN, 5.0), (4.9, f64::INFINITY)] {
        assert!(
            AnalysisEngine::analyze_target(&data, &target(), &s, 0.0, Some(window)).is_err(),
            "{window:?}"
        );
    }
    let targets = [target()];
    let input = AnalysisInput {
        run: &data,
        targets: &targets,
        settings: &s,
        rt_shift: 0.0,
        manual: &[],
    };
    assert!(matches!(
        AnalysisEngine::analyze(&input),
        Err(AnalysisError::InvalidInput(_))
    ));
    assert!(
        AnalysisError::InvalidInput("x".into())
            .to_string()
            .contains("invalid input")
    );
}

#[test]
fn tolerance_and_baseline_helpers() {
    let ppm = AnalysisSettings {
        tol_ppm: true,
        tol: 10.0,
        ..AnalysisSettings::default()
    };
    assert!((AnalysisEngine::tol_da(&ppm, 500.0) - 0.005).abs() < 1e-12);
    let da = AnalysisSettings {
        tol_ppm: false,
        tol: 0.02,
        ..AnalysisSettings::default()
    };
    assert_eq!(AnalysisEngine::tol_da(&da, 500.0), 0.02);
    let legacy_without = AnalysisSettings {
        peak_method: PeakMethod::Legacy,
        baseline: false,
        ..AnalysisSettings::default()
    };
    assert!(!AnalysisEngine::effective_baseline(&legacy_without));
    let adaptive = AnalysisSettings {
        peak_method: PeakMethod::Adaptive,
        baseline: false,
        ..AnalysisSettings::default()
    };
    assert!(
        AnalysisEngine::effective_baseline(&adaptive),
        "the adaptive method always subtracts the baseline"
    );
}
