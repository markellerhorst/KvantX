use kvantx::analysis::peaks::{AdaptiveFinder, LegacyFinder, PeakFinder};
use kvantx::analysis::{calibration, integration, peaks, xic};

#[test]
fn baseline_components_and_clipped_intervals() {
    let trace = [[0.0, 5.0], [1.0, 1.0], [2.0, 5.0]];
    let a = integration::integrate_with(&trace, -1.0, 3.0, &integration::LinearBaseline).unwrap();
    assert_eq!(a.raw, 360.0);
    assert_eq!(a.baseline, 600.0);
    assert_eq!(a.corrected, -240.0);
    assert_eq!(
        integration::integrate_with(&[], 0.0, 1.0, &integration::NoBaseline),
        Err(integration::IntegrationError::InsufficientPoints)
    );
    assert_eq!(
        integration::integrate_with(
            &[[0.0, 1.0], [1.0, f64::NAN]],
            0.0,
            1.0,
            &integration::NoBaseline
        ),
        Err(integration::IntegrationError::InvalidTrace)
    );
}

#[test]
fn extraction_handles_order_duplicates_and_inclusive_edges() {
    let mz = [101.0, 100.0, 99.0, 100.0, 102.0];
    let intensity = [2.0, 3.0, 5.0, 7.0, 100.0];
    assert_eq!(
        xic::try_intensity_near(&mz, &intensity, 100.0, 1.0),
        Ok(17.0)
    );
    assert_eq!(xic::try_intensity_near(&[], &[], 100.0, 0.0), Ok(0.0));
    assert_eq!(
        xic::try_intensity_near(&mz, &[], 100.0, 1.0),
        Err(xic::XicError::ArrayLengthMismatch)
    );
    assert_eq!(
        xic::try_intensity_near(&[f64::NAN], &[1.0], 100.0, 1.0),
        Err(xic::XicError::NonFiniteValue)
    );
    assert_eq!(
        xic::try_intensity_near(&[100.0], &[f32::INFINITY], 100.0, 1.0),
        Err(xic::XicError::NonFiniteValue)
    );
    for tol in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            xic::try_intensity_near(&[], &[], 100.0, tol),
            Err(xic::XicError::InvalidWindow)
        );
    }
}

#[test]
fn large_extraction_retains_small_contributions() {
    let mut masses = vec![100.0; 100_002];
    masses[0] = 100.0;
    let mut intensities = vec![1.0f32; masses.len()];
    intensities[0] = 1e20;
    intensities[100_001] = -1e20;
    assert_eq!(
        xic::try_intensity_near(&masses, &intensities, 100.0, 0.0),
        Ok(100_000.0)
    );
}

#[test]
fn calibration_diagnostics_and_invalid_weights() {
    let f = calibration::fit(&[(1.0, 5.0), (2.0, 8.0), (4.0, 14.0)], 2).unwrap();
    assert!((f.residual(2.0, 9.0).unwrap() - 1.0).abs() < 1e-10);
    assert!(f.concentration(100.0).is_none());
    assert!(calibration::fit(&[(0.0, 0.0), (1.0, 1.0)], 1).is_none());
    assert!(calibration::fit(&[(1.0, f64::NAN), (2.0, 2.0)], 0).is_none());
    let s = calibration::replicate_statistics(&[1.0, 2.0, 3.0]).unwrap();
    assert_eq!((s.n, s.mean, s.sd), (3, 2.0, Some(1.0)));
    assert_eq!(s.cv_percent, Some(50.0));
    assert!(
        calibration::replicate_statistics(&[-1.0, 1.0])
            .unwrap()
            .cv_percent
            .is_none()
    );
}

#[test]
fn peak_shapes_have_finite_ordered_boundaries_or_no_detection() {
    let adaptive = AdaptiveFinder { min_snr: 3.0 };
    for shape in 0..6 {
        let trace: Vec<_> = (0..1000)
            .filter(|i| !(shape == 5 && (480..490).contains(i)))
            .map(|i| {
                let t = i as f64 * 0.01;
                let d = t - 5.0;
                let y = match shape {
                    0 => (-(d / 0.15).powi(2)).exp().min(0.8),
                    1 => (-(d / if d < 0.0 { 0.1 } else { 0.3 }).powi(2)).exp(),
                    2 => (-(d / if d < 0.0 { 0.3 } else { 0.1 }).powi(2)).exp(),
                    3 => (-(d / 0.12).powi(2)).exp() + 0.35 * (-((d - 0.25) / 0.1).powi(2)).exp(),
                    _ => (-(d / 0.15).powi(2)).exp(),
                };
                [
                    t,
                    1000.0 * y + 10.0 + if shape == 4 { 2.0 * t } else { 0.0 },
                ]
            })
            .collect();
        for finder in [&adaptive as &dyn PeakFinder, &LegacyFinder] {
            if let Some(p) = finder.find(&trace, Some(5.0), 0.2) {
                assert!(p.start <= p.apex && p.apex <= p.end && p.start < p.end);
            }
        }
    }
    assert!(peaks::auto_peak(&[[0.0, 1.0], [1.0, f64::NAN]], None, 1.0).is_none());
}
