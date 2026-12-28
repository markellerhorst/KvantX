//! Calibration by weighted linear regression.

/// Result of a calibration regression: `area = m * conc + b`.
#[derive(Clone, Copy)]
pub struct Fit {
    pub m: f64,
    pub b: f64,
    pub r2: f64,
    pub n: usize,
    pub lo: f64,
    pub hi: f64,
}

/// Why an area ratio cannot be used for quantification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponseError {
    MissingAnalyte,
    MissingInternalStandard,
    PoorInternalStandard,
    NonFiniteResponse,
    MissingBlank,
    InvalidBlank,
}

/// Raw response and the explicitly applied blank contribution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrectedResponse {
    pub raw: f64,
    pub blank: f64,
    pub corrected: f64,
}

/// Calculate an area response, optionally normalized to an internal standard.
/// A configured standard must have a positive area above the optional minimum.
pub fn response(
    analyte: Option<f64>,
    standard: Option<Option<f64>>,
    minimum: Option<f64>,
) -> Result<f64, ResponseError> {
    let a = analyte.ok_or(ResponseError::MissingAnalyte)?;
    if !a.is_finite() {
        return Err(ResponseError::NonFiniteResponse);
    }
    let value = match standard {
        None => a,
        Some(area) => {
            let s = area.ok_or(ResponseError::MissingInternalStandard)?;
            if !s.is_finite()
                || s <= 0.0
                || minimum.is_some_and(|m| !m.is_finite() || m <= 0.0 || s < m)
            {
                return Err(ResponseError::PoorInternalStandard);
            }
            a / s
        }
    };
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ResponseError::NonFiniteResponse)
    }
}

impl Fit {
    /// Back-calculate without extrapolating beyond the fitted concentration range.
    pub fn concentration(&self, response: f64) -> Option<f64> {
        let x = self.estimate(response)?;
        (x >= self.lo && x <= self.hi).then_some(x)
    }

    /// Unrestricted estimate for diagnostics and range flags only.
    pub fn estimate(&self, response: f64) -> Option<f64> {
        if !response.is_finite() || self.m == 0.0 {
            return None;
        }
        let x = (response - self.b) / self.m;
        x.is_finite().then_some(x)
    }

    /// Observed minus predicted response at a known concentration.
    pub fn residual(&self, concentration: f64, response: f64) -> Option<f64> {
        let r = response - (self.m * concentration + self.b);
        r.is_finite().then_some(r)
    }
}

/// Sample statistics for individual replicate responses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Replicates {
    pub n: usize,
    pub mean: f64,
    pub sd: Option<f64>,
    pub cv_percent: Option<f64>,
}

/// Reject non-finite replicates. SD uses n-1 and CV is undefined for a zero mean.
pub fn replicate_statistics(values: &[f64]) -> Option<Replicates> {
    if values.is_empty() || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (mut mean, mut m2) = (0.0, 0.0);
    for (i, &v) in values.iter().enumerate() {
        let delta = v - mean;
        mean += delta / (i + 1) as f64;
        m2 += delta * (v - mean);
    }
    let sd = (values.len() > 1).then(|| (m2 / (values.len() - 1) as f64).sqrt());
    if !mean.is_finite() || sd.is_some_and(|s| !s.is_finite()) {
        return None;
    }
    let cv_percent = sd.filter(|_| mean != 0.0).map(|s| 100.0 * s / mean.abs());
    Some(Replicates {
        n: values.len(),
        mean,
        sd,
        cv_percent,
    })
}

/// Weighted linear regression area = m*conc + b. weighting: 0 none, 1 = 1/x, 2 = 1/x^2. pts = (conc, area)
pub fn fit(pts: &[(f64, f64)], weighting: u8) -> Option<Fit> {
    if weighting > 2
        || pts.iter().any(|&(x, y)| {
            !x.is_finite() || !y.is_finite() || x < 0.0 || (weighting != 0 && x == 0.0)
        })
    {
        return None;
    }
    let mut lv: Vec<f64> = pts.iter().map(|p| p.0).collect();
    lv.sort_by(|a, b| a.total_cmp(b));
    lv.dedup();
    if lv.len() < 2 {
        return None;
    }
    // Scale weights by a common factor and center coordinates before forming products.
    let min = lv[0];
    let weight = |x: f64| match weighting {
        1 => min / x,
        2 => (min / x).powi(2),
        _ => 1.0,
    };
    let sw: f64 = pts.iter().map(|p| weight(p.0)).sum();
    let xbar = min + pts.iter().map(|p| weight(p.0) * (p.0 - min)).sum::<f64>() / sw;
    let origin = pts[0].1;
    let ybar_w = origin
        + pts
            .iter()
            .map(|p| weight(p.0) * (p.1 - origin))
            .sum::<f64>()
            / sw;
    let xx: f64 = pts.iter().map(|p| weight(p.0) * (p.0 - xbar).powi(2)).sum();
    let xy: f64 = pts
        .iter()
        .map(|p| weight(p.0) * (p.0 - xbar) * (p.1 - ybar_w))
        .sum();
    if xx <= 0.0 || !xx.is_finite() {
        return None;
    }
    let m = xy / xx;
    let b = ybar_w - m * xbar;
    if !m.is_finite() || !b.is_finite() {
        return None;
    }
    let ybar = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
    let ssr: f64 = pts.iter().map(|p| (p.1 - (m * p.0 + b)).powi(2)).sum();
    let sst: f64 = pts.iter().map(|p| (p.1 - ybar).powi(2)).sum();
    let r2 = if sst > 0.0 { 1.0 - ssr / sst } else { f64::NAN };
    Some(Fit {
        m,
        b,
        r2,
        n: pts.len(),
        lo: lv[0],
        hi: lv[lv.len() - 1],
    })
}
