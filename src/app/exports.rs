//! Export of results, figures and data.

use crate::app::state::{App, Capture, ExportKind, WEIGHTS};
use crate::domain::types::{Basis, Kind, Mode};
use crate::formats::csv;
use crate::formats::png;
use crate::formats::svg::{self, SvgPlot};
use crate::support::audit;
use eframe::egui;

impl App {
    /// Formats the results as a rectangular UTF-8 CSV.
    pub fn results_csv(&self) -> String {
        let curve = self.settings.mode == Mode::Curve;
        // The UTF-8 BOM helps Excel recognize non-ASCII names.
        let mut o = String::from("\u{feff}");
        o += "file,sha256,type,level,rt_shift_min,analyte,start_min,end_min,area_quant_int_s,manual,ion_ratios,calc_conc,flags,raw_response,blank_response,corrected_response,export_utc,user,quantification,signal,tolerance,tolerance_unit,rt_window_min,weighting,baseline_subtraction,ion_ratio_tol_pct,conc_units,blank_subtraction,rt_alignment_on,max_shift_min,alignment_reference,cal_slope,cal_intercept,cal_r2,cal_n,cal_min,cal_max\r\n";
        let exported = audit::iso_now();
        let reference = self
            .samples
            .get(self.align_ref)
            .map(|s| s.data.name.as_str())
            .unwrap_or("");
        for (s, sm) in self.samples.iter().enumerate() {
            for (a, an) in self.analytes.iter().enumerate() {
                let c = &sm.cells[a];
                let ratios = (1..c.areas.len())
                    .map(|i| {
                        if c.areas[0] > 0.0 {
                            format!("{:.3}", c.areas[i] / c.areas[0])
                        } else {
                            "n/a".into()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let response = self.response_components(s, a).ok();
                let number = |v: Option<f64>| {
                    v.map(|x| format!("{x:.8e}"))
                        .unwrap_or_else(|| "n/a".into())
                };
                let fit = if curve {
                    self.fits.get(a).copied().flatten()
                } else {
                    None
                };
                let concentration = fit
                    .filter(|_| c.found)
                    .and_then(|f| f.estimate(response?.corrected));
                let fields = vec![
                    csv::text_field(&sm.data.name),
                    sm.data.sha256.clone(),
                    sm.kind.label().into(),
                    if sm.kind == Kind::Standard && curve && c.conc > 0.0 {
                        c.conc.to_string()
                    } else {
                        String::new()
                    },
                    format!("{:.4}", sm.rt_shift),
                    csv::text_field(&an.name),
                    format!("{:.4}", c.start),
                    format!("{:.4}", c.end),
                    format!("{:.1}", c.areas[0]),
                    c.manual.to_string(),
                    csv::text_field(&ratios),
                    concentration
                        .map(|v| format!("{v:.4}"))
                        .unwrap_or_else(|| "n/a".into()),
                    csv::text_field(&self.flags(s, a)),
                    number(self.raw_response_of(s, a).ok()),
                    number(response.map(|r| r.blank)),
                    number(response.map(|r| r.corrected)),
                    exported.clone(),
                    csv::text_field(&self.audit.user),
                    if curve {
                        "standard curve"
                    } else {
                        "areas only"
                    }
                    .into(),
                    if self.settings.basis == Basis::Ms1 {
                        "MS1 precursor area"
                    } else {
                        "MS2 product-ion area"
                    }
                    .into(),
                    self.settings.tol.to_string(),
                    if self.settings.tol_ppm { "ppm" } else { "Da" }.into(),
                    self.settings.rt_win.to_string(),
                    csv::text_field(WEIGHTS[self.settings.weighting as usize]),
                    self.settings.baseline.to_string(),
                    self.settings.ratio_tol.to_string(),
                    csv::text_field(&self.settings.units),
                    self.settings.blank_subtraction.key().into(),
                    self.settings.align_on.to_string(),
                    self.settings.align_max.to_string(),
                    csv::text_field(reference),
                    number(fit.map(|f| f.m)),
                    number(fit.map(|f| f.b)),
                    number(fit.map(|f| f.r2)),
                    fit.map(|f| f.n.to_string()).unwrap_or_default(),
                    number(fit.map(|f| f.lo)),
                    number(fit.map(|f| f.hi)),
                ];
                o += &fields.join(",");
                o += "\r\n";
            }
        }
        o
    }

    /// Writes the results and, when selected, the matching log.
    pub(crate) fn export(&mut self) -> Result<(), String> {
        let o = self.results_csv();
        let path = self.export_path().with_extension("csv");
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&path, o).map_err(|e| e.to_string())?;
        self.audit.log("EXPORT", &path.display().to_string());
        if self.export_log {
            let log = path.with_extension("log");
            std::fs::write(&log, self.audit.as_text())
                .map_err(|e| format!("CSV saved, but log export failed: {e}"))?;
        }
        Ok(())
    }

    /// Exports the current processing history on request.
    pub(crate) fn export_history_dialog(&mut self) {
        let name = self
            .project_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "processing".into());
        if let Some(path) = self
            .dialog()
            .set_title("Export processing history")
            .add_filter("Log", &["log"])
            .set_file_name(format!("{name}.log"))
            .save_file()
        {
            match std::fs::write(&path, self.audit.as_text()) {
                Ok(()) => self.status = format!("Saved {}", path.display()),
                Err(e) => self.status = format!("History export failed: {e}"),
            }
        }
    }

    /// Lets the user pick the results file in a file dialog.
    pub(crate) fn choose_out_path(&mut self) -> bool {
        let current = self.export_path();
        let mut d = self
            .dialog()
            .set_title("Select analysis output file")
            .add_filter("CSV", &["csv"]);
        if let Some(dir) = current.parent()
            && dir.is_dir()
        {
            d = d.set_directory(dir);
        }
        d = d.set_file_name(
            current
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "results.csv".into()),
        );
        if let Some(path) = d.save_file() {
            self.out_path = path.with_extension("csv").to_string_lossy().to_string();
            true
        } else {
            false
        }
    }

    /// Asks for a file name, then writes the SVG at once or schedules a PNG capture of the plot rectangle.
    pub(crate) fn do_export(
        &mut self,
        kind: ExportKind,
        plot: SvgPlot,
        rect: egui::Rect,
        stem: &str,
    ) {
        let (ext, label) = if kind == ExportKind::Svg {
            ("svg", "SVG image")
        } else {
            ("png", "PNG image")
        };
        let d = self
            .dialog()
            .set_title("Save figure")
            .add_filter(label, &[ext])
            .set_file_name(format!("{}.{}", stem, ext));
        let path = match d.save_file() {
            Some(p) => p,
            None => return,
        };
        match kind {
            ExportKind::Png => {
                self.status = format!("Capturing the plot to {} ...", path.display());
                self.capture = Some(Capture {
                    rect,
                    path,
                    frames: 3,
                    sent: false,
                });
            }
            _ => match std::fs::write(&path, svg::render(&plot)) {
                Ok(_) => {
                    self.audit.log(
                        "FIGURE_EXPORTED",
                        &format!("{} ({})", path.display(), plot.title),
                    );
                    self.status = format!("Saved {}", path.display());
                }
                Err(e) => self.status = format!("Saving the figure failed: {}", e),
            },
        }
    }

    /// Two-column data export (RT/Intensity or m/z/Intensity); the suggested name says what is exported.
    pub(crate) fn save_csv(&mut self, stem: &str, text: &str) {
        let d = self
            .dialog()
            .set_title("Save data as CSV")
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("{}.csv", stem));
        let path = match d.save_file() {
            Some(p) => p,
            None => return,
        };
        match std::fs::write(&path, text) {
            Ok(_) => {
                self.audit.log("DATA_EXPORTED", &path.display().to_string());
                self.status = format!("Saved {}", path.display());
            }
            Err(e) => self.status = format!("Saving the data failed: {}", e),
        }
    }

    /// Crops the window screenshot to the plot rectangle and writes it as PNG.
    pub(crate) fn save_png(&mut self, ctx: &egui::Context, img: &egui::ColorImage, cap: Capture) {
        let ppp = ctx.pixels_per_point();
        let (iw, ih) = (img.resolution()[0], img.resolution()[1]);
        let px = |v: f32, max: usize| ((v * ppp).round().max(0.0) as usize).min(max);
        let (x0, y0, x1, y1) = (
            px(cap.rect.min.x, iw),
            px(cap.rect.min.y, ih),
            px(cap.rect.max.x, iw),
            px(cap.rect.max.y, ih),
        );
        if x1 <= x0 || y1 <= y0 {
            self.status = "Capture failed: the plot is not visible.".into();
            return;
        }
        let mut rgb = Vec::with_capacity((x1 - x0) * (y1 - y0) * 3);
        for y in y0..y1 {
            for x in x0..x1 {
                let p = img.pixels()[y * iw + x];
                rgb.extend_from_slice(&[p.r(), p.g(), p.b()]);
            }
        }
        match png::encode_rgb((x1 - x0) as u32, (y1 - y0) as u32, &rgb) {
            Ok(bytes) => match std::fs::write(&cap.path, bytes) {
                Ok(_) => {
                    self.audit
                        .log("FIGURE_EXPORTED", &cap.path.display().to_string());
                    self.status = format!("Saved {}", cap.path.display());
                }
                Err(e) => self.status = format!("Saving the figure failed: {}", e),
            },
            Err(e) => self.status = format!("PNG encoding failed: {}", e),
        }
    }

    /// Chooses the results file and exports using the toolbar's log option.
    pub(crate) fn export_results_dialog(&mut self) {
        if self.choose_out_path() {
            self.status = match self.export() {
                Ok(()) => format!("Exported {}", self.export_path().display()),
                Err(e) => format!("Export failed: {}", e),
            };
        }
    }
}
