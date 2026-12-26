//! Smoothing, derivatives and noise estimation of chromatographic traces.
//!
//! The Savitzky-Golay filter (Savitzky and Golay, Anal. Chem. 36 (1964) 1627) fits a quadratic
//! polynomial to a moving window by least squares. Its coefficients are fixed numbers, so the
//! filter is a plain weighted sum. The window has 7 points. The traces are treated as evenly
//! spaced; the spacing of real traces varies slightly with the scan cycle, which this ignores.

/// Half-width of the 7-point window.
const HALF: usize = 3;

/// Smoothing coefficients for a quadratic polynomial over 7 points: `(-2, 3, 6, 7, 6, 3, -2) / 21`.
const SMOOTH: [f64; 7] = [-2.0, 3.0, 6.0, 7.0, 6.0, 3.0, -2.0];

/// First-derivative coefficients for a quadratic polynomial over 7 points: `(-3 ... 3) / 28`
/// per sampling interval.
const DERIVATIVE: [f64; 7] = [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0];

/// Savitzky-Golay smoothed copy of the intensities `y`; the first and last three points are
/// copied unchanged.
#[must_use]
pub fn smooth(y: &[f64]) -> Vec<f64> {
    let mut out = y.to_vec();
    if y.len() <= 2 * HALF {
        return out;
    }
    for i in HALF..y.len() - HALF {
        let window = &y[i - HALF..=i + HALF];
        out[i] = window
            .iter()
            .zip(SMOOTH.iter())
            .map(|(v, c)| v * c)
            .sum::<f64>()
            / 21.0;
    }
    out
}

/// Savitzky-Golay first derivative of the trace `x` (`[time, intensity]`) in intensity per
/// minute; zero in the first and last three points.
#[must_use]
pub fn derivative(x: &[[f64; 2]]) -> Vec<f64> {
    let mut out = vec![0.0; x.len()];
    if x.len() <= 2 * HALF {
        return out;
    }
    for i in HALF..x.len() - HALF {
        let dt = (x[i + HALF][0] - x[i - HALF][0]) / (2 * HALF) as f64;
        if dt > 0.0 {
            let slope: f64 = (0..7)
                .map(|j| x[i + j - HALF][1] * DERIVATIVE[j])
                .sum::<f64>()
                / 28.0;
            out[i] = slope / dt;
        }
    }
    out
}

/// Median of `v` (0 for an empty slice).
#[must_use]
pub fn median(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

/// Robust noise level of a trace: `1.4826 * MAD / sqrt(2/3)` of the residuals `y - smooth(y)`.
///
/// `MAD = median(|r - median(r)|)`; the factor 1.4826 makes it equal to the standard deviation
/// for normally distributed values. The residuals of the 7-point filter have only `2/3` of the
/// variance of the noise itself, which the last factor corrects. A peak hardly changes the median,
/// so unlike the standard deviation this estimate is not inflated by the peaks in the trace.
#[must_use]
pub fn noise_sigma(y: &[f64], smoothed: &[f64]) -> f64 {
    let residual: Vec<f64> = y.iter().zip(smoothed.iter()).map(|(a, b)| a - b).collect();
    let m = median(&residual);
    let deviations: Vec<f64> = residual.iter().map(|r| (r - m).abs()).collect();
    1.4826 * median(&deviations) / (2.0f64 / 3.0).sqrt()
}

/// How regularly a trace is sampled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uniformity {
    /// Every interval is within 10 % of the median interval.
    Uniform,
    /// Intervals vary more: the fixed-coefficient filters above would be wrong.
    Irregular,
    /// Fewer than two points, a non-finite value, or times that do not strictly increase.
    Invalid,
}

fn intervals(trace: &[[f64; 2]]) -> Vec<f64> {
    trace.windows(2).map(|w| w[1][0] - w[0][0]).collect()
}

/// Classifies the sampling of `trace` (`[time, intensity]`).
#[must_use]
pub fn classify_sampling(trace: &[[f64; 2]]) -> Uniformity {
    if trace.len() < 2 || trace.iter().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
        return Uniformity::Invalid;
    }
    let dts = intervals(trace);
    if dts.iter().any(|d| *d <= 0.0) {
        return Uniformity::Invalid;
    }
    let median = median(&dts);
    if dts.iter().all(|d| (d - median).abs() <= 0.1 * median) {
        Uniformity::Uniform
    } else {
        Uniformity::Irregular
    }
}

/// Resamples an irregularly sampled trace to a uniform grid with the median interval, by linear
/// interpolation, so that the fixed-coefficient filters apply. Gaps are bridged by straight lines
/// (no data are invented beyond that), and noise between neighboring points becomes correlated.
/// `None` for an invalid trace or a grid of more than 200 000 points.
#[must_use]
pub fn resample_uniform(trace: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    if classify_sampling(trace) == Uniformity::Invalid {
        return None;
    }
    let step = median(&intervals(trace));
    let first = trace[0][0];
    let n = ((trace[trace.len() - 1][0] - first) / step).round() as usize + 1;
    if n > 200_000 {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let t = first + i as f64 * step;
        while j + 2 < trace.len() && trace[j + 1][0] < t {
            j += 1;
        }
        let ([x0, y0], [x1, y1]) = (trace[j], trace[j + 1]);
        let y = if t <= x0 {
            y0
        } else if t >= x1 {
            y1
        } else {
            y0 + (y1 - y0) * (t - x0) / (x1 - x0)
        };
        out.push([t, y]);
    }
    Some(out)
}
