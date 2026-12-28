//! Numerical integration of chromatographic peaks. Times are minutes, areas intensity·seconds.

/// Failure to calculate a scientifically meaningful peak area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegrationError {
    InvalidInterval,
    InsufficientPoints,
    InvalidTrace,
    NoOverlap,
    NonFiniteResult,
}

/// Area components, all in intensity·seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub raw: f64,
    pub baseline: f64,
    pub corrected: f64,
}

/// Baseline contribution over the measured portion of an integration interval.
pub trait BaselineModel {
    fn contribution(&self, measured: &[[f64; 2]]) -> f64;
}

/// No baseline subtraction.
pub struct NoBaseline;
impl BaselineModel for NoBaseline {
    fn contribution(&self, _: &[[f64; 2]]) -> f64 {
        0.0
    }
}

/// Straight line joining the measured interval endpoints.
pub struct LinearBaseline;
impl BaselineModel for LinearBaseline {
    fn contribution(&self, measured: &[[f64; 2]]) -> f64 {
        let first = measured[0];
        let last = measured[measured.len() - 1];
        (first[1] * 0.5 + last[1] * 0.5) * (last[0] - first[0]) * 60.0
    }
}

fn y_at(x: &[[f64; 2]], t: f64) -> f64 {
    for w in x.windows(2) {
        if t >= w[0][0] && t <= w[1][0] && w[1][0] > w[0][0] {
            let f = (t - w[0][0]) / (w[1][0] - w[0][0]);
            return (1.0 - f) * w[0][1] + f * w[1][1];
        }
    }
    0.0
}

/// Integrate the measured intersection with [a,b]. Duplicate times have zero width.
/// Invalid traces and intervals are reported explicitly.
pub fn integrate_with(
    x: &[[f64; 2]],
    a: f64,
    b: f64,
    model: &dyn BaselineModel,
) -> Result<Area, IntegrationError> {
    if !a.is_finite() || !b.is_finite() || a >= b {
        return Err(IntegrationError::InvalidInterval);
    }
    if x.len() < 2 {
        return Err(IntegrationError::InsufficientPoints);
    }
    if x.iter().flatten().any(|v| !v.is_finite()) || x.windows(2).any(|w| w[1][0] < w[0][0]) {
        return Err(IntegrationError::InvalidTrace);
    }
    let lo = a.max(x[0][0]);
    let hi = b.min(x[x.len() - 1][0]);
    if lo >= hi {
        return Err(IntegrationError::NoOverlap);
    }
    let mut measured = Vec::new();
    measured.push([lo, y_at(x, lo)]);
    measured.extend(x.iter().copied().filter(|p| p[0] > lo && p[0] < hi));
    measured.push([hi, y_at(x, hi)]);
    let raw = measured
        .windows(2)
        .map(|w| (w[0][1] * 0.5 + w[1][1] * 0.5) * (w[1][0] - w[0][0]) * 60.0)
        .sum::<f64>();
    let baseline = model.contribution(&measured);
    let corrected = raw - baseline;
    if !raw.is_finite() || !baseline.is_finite() || !corrected.is_finite() {
        return Err(IntegrationError::NonFiniteResult);
    }
    Ok(Area {
        raw,
        baseline,
        corrected,
    })
}

/// Compatibility entry point. Invalid or unmeasurable intervals return zero.
/// Use [`integrate_with`] when errors and area components must be distinguished.
#[must_use]
pub fn integrate(x: &[[f64; 2]], a: f64, b: f64, baseline: bool) -> f64 {
    let model: &dyn BaselineModel = if baseline {
        &LinearBaseline
    } else {
        &NoBaseline
    };
    integrate_with(x, a, b, model).map_or(0.0, |area| area.corrected)
}

/// Outline of the area under the trace between a and b, for drawing.
#[must_use]
pub fn shade(x: &[[f64; 2]], a: f64, b: f64) -> Vec<[f64; 2]> {
    let mut p = vec![[a, 0.0], [a, y_at(x, a)]];
    p.extend(x.iter().copied().filter(|q| q[0] > a && q[0] < b));
    p.push([b, y_at(x, b)]);
    p.push([b, 0.0]);
    p
}
