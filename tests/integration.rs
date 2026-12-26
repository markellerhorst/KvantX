//! Numerical integration: conventions and edge cases.

use kvantx::analysis::integration::integrate;

const S: f64 = 60.0; // retention times are minutes, areas are intensity times seconds

#[test]
fn a_constant_signal_integrates_to_height_times_width() {
    let x: Vec<[f64; 2]> = (0..=20).map(|i| [i as f64 * 0.5, 2.0]).collect();
    assert!((integrate(&x, 2.0, 7.0, false) - 2.0 * 5.0 * S).abs() < 1e-9);
}

#[test]
fn linear_signals_are_exact_on_irregular_sampling_and_at_interpolated_boundaries() {
    let times = [0.0, 0.3, 1.1, 1.5, 3.0];
    let x: Vec<[f64; 2]> = times.iter().map(|&t| [t, 2.0 * t]).collect();
    assert!((integrate(&x, 0.0, 3.0, false) - 9.0 * S).abs() < 1e-9);
    assert!(
        (integrate(&x, 0.5, 2.0, false) - (4.0 - 0.25) * S).abs() < 1e-9,
        "boundaries between points are interpolated"
    );
}

#[test]
fn scaling_the_intensity_or_the_time_scales_the_area() {
    let x: Vec<[f64; 2]> = (0..=40)
        .map(|i| {
            [
                i as f64 * 0.05,
                (-((i as f64 * 0.05 - 1.0) / 0.2).powi(2)).exp() * 100.0,
            ]
        })
        .collect();
    let base = integrate(&x, 0.0, 2.0, false);
    let doubled: Vec<[f64; 2]> = x.iter().map(|p| [p[0], 2.0 * p[1]]).collect();
    assert!((integrate(&doubled, 0.0, 2.0, false) - 2.0 * base).abs() < 1e-9 * base);
    let stretched: Vec<[f64; 2]> = x.iter().map(|p| [2.0 * p[0], p[1]]).collect();
    assert!((integrate(&stretched, 0.0, 4.0, false) - 2.0 * base).abs() < 1e-9 * base);
}

#[test]
fn an_interval_that_is_reversed_empty_or_not_finite_has_no_area() {
    let x: Vec<[f64; 2]> = (0..=10).map(|i| [i as f64, 5.0]).collect();
    for baseline in [false, true] {
        assert_eq!(integrate(&x, 7.0, 3.0, baseline), 0.0, "reversed");
        assert_eq!(integrate(&x, 4.0, 4.0, baseline), 0.0, "empty");
        assert_eq!(integrate(&x, f64::NAN, 4.0, baseline), 0.0);
        assert_eq!(integrate(&x, 0.0, f64::INFINITY, baseline), 0.0);
    }
}

#[test]
fn too_few_points_have_no_area_and_duplicates_have_no_width() {
    assert_eq!(integrate(&[], 0.0, 1.0, false), 0.0);
    assert_eq!(integrate(&[[0.5, 3.0]], 0.0, 1.0, false), 0.0);
    let duplicated = [[0.0, 1.0], [1.0, 1.0], [1.0, 1.0], [2.0, 1.0]];
    assert!((integrate(&duplicated, 0.0, 2.0, false) - 2.0 * S).abs() < 1e-9);
}

#[test]
fn an_interval_beyond_the_data_only_counts_what_was_measured() {
    let x: Vec<[f64; 2]> = (0..=10).map(|i| [i as f64, 1.0]).collect();
    assert!((integrate(&x, 5.0, 12.0, false) - 5.0 * S).abs() < 1e-9);
    assert_eq!(integrate(&x, 20.0, 30.0, false), 0.0);
}

#[test]
fn a_baseline_corrected_area_can_be_negative_and_is_reported_as_it_is() {
    let dip = [[0.0, 5.0], [1.0, 1.0], [2.0, 5.0]];
    assert!((integrate(&dip, 0.0, 2.0, false) - 6.0 * 2.0 * 0.5 * 60.0).abs() < 1e-9);
    let net = integrate(&dip, 0.0, 2.0, true);
    assert!((net - (360.0 - 600.0)).abs() < 1e-9, "{net}");
    assert!(net < 0.0);
}

#[test]
fn a_straight_baseline_is_removed_exactly() {
    let x: Vec<[f64; 2]> = (0..=20)
        .map(|i| [i as f64 * 0.1, 10.0 + 3.0 * i as f64 * 0.1])
        .collect();
    assert!(
        integrate(&x, 0.0, 2.0, true).abs() < 1e-9,
        "a pure ramp has no net area"
    );
}
