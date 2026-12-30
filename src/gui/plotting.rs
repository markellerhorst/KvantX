//! Geometry and data helpers of the plots.
//!
//! Finding the data point or peak nearest to the cursor, the zoom window, the mouse-wheel
//! scaling and the text of a scan. None of this draws anything, so it can be tested without a
//! window; the plots in [`crate::app`] call these functions.

use crate::domain::MzData;
pub use crate::domain::types::Boundary;
use crate::support::fmt;
use egui_plot::{PlotBounds, PlotPoint};

/// Shared plot navigation. Drag state is scoped to the individual plot ID.
pub(crate) fn navigate(plot: &mut egui_plot::PlotUi<'_>, blocked: bool) -> bool {
    use eframe::egui::{self, PointerButton};
    use egui_plot::{PlotPoints, Polygon};

    let response = plot.response().clone();
    let ctx = response.ctx.clone();
    let id = response.id.with("rectangle_start");
    let frame = *plot.transform().frame();
    let (pointer, origin, scroll, shift, dt) = ctx.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.press_origin(),
            i.smooth_scroll_delta(),
            i.modifiers.shift,
            i.stable_dt,
        )
    });
    let bounds = plot.plot_bounds();
    let (lo, hi) = (bounds.min(), bounds.max());
    let (xw, yw) = (hi[0] - lo[0], hi[1] - lo[1]);
    let mut changed = false;
    let axis_id = response.id.with("axis_drag");
    let axis_at = |p: egui::Pos2| {
        if p.x >= frame.left()
            && p.x <= frame.right()
            && p.y > frame.bottom()
            && p.y < frame.bottom() + 40.0
        {
            Some(0_u8)
        } else if p.y >= frame.top()
            && p.y <= frame.bottom()
            && p.x < frame.left()
            && p.x > frame.left() - 100.0
        {
            Some(1_u8)
        } else {
            None
        }
    };
    let (pressed, down, delta) = ctx.input(|i| {
        (
            i.pointer.button_pressed(PointerButton::Primary),
            i.pointer.button_down(PointerButton::Primary),
            i.pointer.delta(),
        )
    });
    if pressed {
        if let Some(axis) = pointer.and_then(axis_at) {
            ctx.data_mut(|d| d.insert_temp(axis_id, axis));
        } else {
            ctx.data_mut(|d| d.remove::<u8>(axis_id));
        }
    }
    let axis_drag = ctx.data(|d| d.get_temp::<u8>(axis_id));
    if down
        && !pressed
        && let (Some(axis), Some(p)) = (axis_drag, pointer)
    {
        let pivot = plot.transform().value_from_position(frame.clamp(p));
        let (mut x0, mut x1, mut y0, mut y1) = (lo[0], hi[0], lo[1], hi[1]);
        if shift {
            let movement = if axis == 0 { -delta.x } else { delta.y };
            let factor = (f64::from(movement.clamp(-40.0, 40.0)) * 0.008).exp();
            if axis == 0 {
                (x0, x1) = scale_range(x0, x1, pivot.x, factor);
            } else {
                (y0, y1) = scale_range(y0, y1, pivot.y, factor);
            }
        } else if axis == 0 {
            let movement = -f64::from(delta.x) * xw / f64::from(frame.width().max(1.0));
            x0 += movement;
            x1 += movement;
        } else {
            let movement = f64::from(delta.y) * yw / f64::from(frame.height().max(1.0));
            y0 += movement;
            y1 += movement;
        }
        if delta != egui::Vec2::ZERO
            && [x0, x1, y0, y1].iter().all(|v| v.is_finite())
            && x1 > x0
            && y1 > y0
        {
            plot.set_plot_bounds(PlotBounds::from_min_max([x0, y0], [x1, y1]));
            changed = true;
        }
    }
    if !down {
        ctx.data_mut(|d| d.remove::<u8>(axis_id));
    }
    let mut start = ctx.data(|d| d.get_temp::<[f64; 2]>(id));
    if response.drag_started_by(PointerButton::Primary)
        && !blocked
        && !shift
        && let Some(p) = origin.filter(|p| frame.contains(*p))
    {
        let v = plot.transform().value_from_position(p);
        start = Some([v.x, v.y]);
        ctx.data_mut(|d| d.insert_temp(id, [v.x, v.y]));
    }
    if let Some(p) = pointer {
        if response.dragged_by(PointerButton::Primary) && start.is_some() && !blocked {
            // Expand gradually at the edge while the pointer is outside the data frame.
            let step = (f64::from(dt).min(0.05) * 0.45 / 3.0).exp();
            let (mut x0, mut x1, mut y0, mut y1) = (lo[0], hi[0], lo[1], hi[1]);
            if p.x < frame.left() {
                x0 = x1 - xw * step;
            }
            if p.x > frame.right() {
                x1 = x0 + xw * step;
            }
            if p.y < frame.top() {
                y1 = y0 + yw * step;
            }
            if p.y > frame.bottom() {
                y0 = y1 - yw * step;
            }
            if [x0, x1, y0, y1] != [lo[0], hi[0], lo[1], hi[1]] {
                plot.set_plot_bounds(PlotBounds::from_min_max([x0, y0], [x1, y1]));
                ctx.request_repaint();
            }
            if let Some([sx, sy]) = start {
                let end = plot.transform().value_from_position(frame.clamp(p));
                plot.polygon(
                    Polygon::new(
                        "",
                        PlotPoints::from(vec![[sx, sy], [end.x, sy], [end.x, end.y], [sx, end.y]]),
                    )
                    .fill_color(egui::Color32::from_rgba_unmultiplied(100, 150, 255, 35))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::LIGHT_BLUE)),
                );
            }
        } else if start.is_none()
            && !ctx.input(|i| i.pointer.any_down())
            && (scroll.x != 0.0 || scroll.y != 0.0)
        {
            let x_axis = axis_at(p) == Some(0);
            let y_axis = axis_at(p) == Some(1);
            let inside = frame.contains(p) && response.hovered();
            if x_axis || y_axis || inside {
                let d = if scroll.y != 0.0 { scroll.y } else { scroll.x } as f64;
                let d = d.clamp(-40.0, 40.0);
                let pivot = plot.transform().value_from_position(frame.clamp(p));
                let (mut x0, mut x1, mut y0, mut y1) = (lo[0], hi[0], lo[1], hi[1]);
                if inside || shift {
                    let factor = (-d * 0.0008).exp();
                    if inside || x_axis {
                        (x0, x1) = scale_range(x0, x1, pivot.x, factor);
                    }
                    if inside || y_axis {
                        (y0, y1) = scale_range(y0, y1, pivot.y, factor);
                    }
                } else if x_axis {
                    let delta = -d * 0.0015 * xw;
                    x0 += delta;
                    x1 += delta;
                } else if y_axis {
                    let delta = -d * 0.0015 * yw;
                    y0 += delta;
                    y1 += delta;
                }
                if [x0, x1, y0, y1].iter().all(|v| v.is_finite()) && x1 > x0 && y1 > y0 {
                    plot.set_plot_bounds(PlotBounds::from_min_max([x0, y0], [x1, y1]));
                    changed = true;
                }
            }
        }
    }
    if response.drag_stopped_by(PointerButton::Primary)
        || (!ctx.input(|i| i.pointer.primary_down()) && start.is_some())
    {
        if let (Some([sx, sy]), Some(p)) = (start, pointer) {
            let end = plot.transform().value_from_position(frame.clamp(p));
            if end.x < sx && end.y > sy {
                plot.set_auto_bounds(egui::Vec2b::new(true, true));
                changed = true;
            } else if end.x > sx
                && end.y < sy
                && let Some((lo, hi)) = zoom_box([sx, sy], [end.x, end.y], xw, yw)
            {
                plot.set_plot_bounds(PlotBounds::from_min_max(lo, hi));
                changed = true;
            }
        }
        ctx.data_mut(|d| d.remove::<[f64; 2]>(id));
    }
    changed
}

/// One trace of a chromatogram plot.
pub struct Series {
    /// Legend text.
    pub name: String,
    /// Points `[retention time, intensity]`, sorted by time.
    pub data: Vec<[f64; 2]>,
    /// Index into the color palette.
    pub ci: usize,
    /// Whether this is the trace of the current file (drawn thicker).
    pub cur: bool,
    /// Index of the file the trace belongs to.
    pub file: usize,
    /// 1 if the points index the MS1 scan list of the file, 2 for the MS2 scan list.
    pub level: u8,
    /// Name of the file, for the read-out.
    pub fname: String,
    /// Description of the trace (target and m/z), for the read-out.
    pub desc: String,
    /// Factor applied for display (100/maximum when normalized, otherwise 1).
    pub scale: f64,
}

/// The data point nearest to the cursor in a chromatogram plot.
pub struct Hover {
    /// Index of the file.
    pub file: usize,
    /// Retention time of the point.
    pub rt: f64,
    /// Intensity of the point (unscaled).
    pub y: f64,
    /// Display scale of its trace.
    pub scale: f64,
    /// Index of the point in the trace, which is also the index of the scan.
    pub idx: usize,
    /// 1 for an MS1 trace, 2 for an MS2 trace.
    pub level: u8,
    /// Name of the file.
    pub fname: String,
    /// Description of the trace.
    pub desc: String,
}

/// Point of any series closest to the cursor: nearest in time, then the trace whose intensity is closest to the cursor.
pub fn nearest_hover(series: &[Series], px: f64, py: f64, width: f64) -> Option<Hover> {
    let mut best: Option<(f64, Hover)> = None;
    for s in series {
        if s.data.is_empty() {
            continue;
        }
        let j = s.data.partition_point(|p| p[0] < px);
        let (c0, c1) = (j.saturating_sub(1), j.min(s.data.len() - 1));
        let bj = if (s.data[c1][0] - px).abs() < (s.data[c0][0] - px).abs() {
            c1
        } else {
            c0
        };
        let p = s.data[bj];
        if width > 0.0 && (p[0] - px).abs() > 0.05 * width {
            continue;
        }
        let dy = (p[1] * s.scale - py).abs();
        if best.as_ref().map(|b| dy < b.0).unwrap_or(true) {
            best = Some((
                dy,
                Hover {
                    file: s.file,
                    rt: p[0],
                    y: p[1],
                    scale: s.scale,
                    idx: bj,
                    level: s.level,
                    fname: s.fname.clone(),
                    desc: s.desc.clone(),
                },
            ));
        }
    }
    best.map(|b| b.1)
}

/// Precursor m/z for display: four decimals or "n/a".
pub fn prec_str(p: Option<f64>) -> String {
    p.map(fmt::mz4).unwrap_or_else(|| "n/a".into())
}

/// The `n` most intense peaks (m/z, intensity), strongest first.
pub fn top_peaks(mz: &[f64], inten: &[f32], n: usize) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = mz
        .iter()
        .cloned()
        .zip(inten.iter().map(|&i| i as f64))
        .collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    v.truncate(n);
    v
}

/// Peak (m/z, scaled intensity) closest to the cursor: plot-normalised distance from the cursor to the peak's stem.
pub fn nearest_peak(
    mz: &[f64],
    inten: &[f32],
    scale: f64,
    px: f64,
    py: f64,
    xw: f64,
    yw: f64,
) -> Option<(f64, f64)> {
    if mz.is_empty() || xw <= 0.0 || yw <= 0.0 {
        return None;
    }
    let lo = mz.partition_point(|&m| m < px - 0.08 * xw);
    let mut best: Option<(f64, f64, f64)> = None;
    for i in lo..mz.len() {
        if mz[i] > px + 0.08 * xw {
            break;
        }
        let y = inten[i] as f64 * scale;
        let dx = (mz[i] - px).abs() / xw;
        let dy0 = if py > y {
            py - y
        } else if py < 0.0 {
            -py
        } else {
            0.0
        };
        let dy = dy0 / yw;
        let d = (dx * dx + dy * dy).sqrt();
        if best.map(|b| d < b.0).unwrap_or(true) {
            best = Some((d, mz[i], y));
        }
    }
    best.map(|b| (b.1, b.2))
}

/// "MS2 scan 123 · precursor m/z 286.1438" (or "n/a"), "MS1 scan 45".
pub fn scan_info(d: &MzData, l: u8, j: usize) -> String {
    if l == 1 {
        format!("MS1 scan {}", d.ms1.get(j).map(|x| x.scan).unwrap_or(0))
    } else {
        match d.spectra.get(j) {
            Some(x) => format!(
                "MS2 scan {} · precursor m/z {}",
                x.scan,
                prec_str(x.precursor)
            ),
            None => "MS2 scan ?".into(),
        }
    }
}

/// Description of the scan of `level` (1 or 2) that is closest in time to `rt` (retention time in the file, without any shift).
#[must_use]
pub fn scan_info_at(d: &MzData, level: u8, rt: f64) -> String {
    let scans = if level == 1 { &d.ms1 } else { &d.spectra };
    if scans.is_empty() {
        return scan_info(d, level, 0);
    }
    let after = scans.partition_point(|s| s.rt < rt).min(scans.len() - 1);
    let before = after.saturating_sub(1);
    let nearest = if (scans[after].rt - rt).abs() < (scans[before].rt - rt).abs() {
        after
    } else {
        before
    };
    scan_info(d, level, nearest)
}

/// Integration boundary closest to the pointer, if one is within `max_px` pixels.
///
/// `px_per_unit` converts the distance in plot units (minutes) to screen pixels.
pub fn nearest_boundary(
    px: f64,
    start: f64,
    end: f64,
    px_per_unit: f64,
    max_px: f64,
) -> Option<Boundary> {
    let (ds, de) = (
        (px - start).abs() * px_per_unit,
        (px - end).abs() * px_per_unit,
    );
    if ds.min(de) > max_px {
        None
    } else if ds <= de {
        Some(Boundary::Start)
    } else {
        Some(Boundary::End)
    }
}

/// Zoom window: the rectangle between the drag start and the pointer, if it is large enough to be intended (>1 % of the view in both directions).
pub fn zoom_box(start: [f64; 2], end: [f64; 2], xw: f64, yw: f64) -> Option<([f64; 2], [f64; 2])> {
    let (x0, x1) = (start[0].min(end[0]), start[0].max(end[0]));
    let (y0, y1) = (start[1].min(end[1]), start[1].max(end[1]));
    if x1 - x0 > 0.01 * xw && y1 - y0 > 0.01 * yw {
        Some(([x0, y0], [x1, y1]))
    } else {
        None
    }
}

/// True if the point lies inside the visible data area of a plot (not on the axes or outside the plot).
pub fn in_view(p: &PlotPoint, b: &PlotBounds) -> bool {
    p.x >= b.min()[0] && p.x <= b.max()[0] && p.y >= b.min()[1] && p.y <= b.max()[1]
}

/// Scales the interval [lo, hi] by `factor` around `pivot` (factor < 1 zooms in); the pivot keeps its relative position.
pub fn scale_range(lo: f64, hi: f64, pivot: f64, factor: f64) -> (f64, f64) {
    (pivot - (pivot - lo) * factor, pivot + (hi - pivot) * factor)
}
