//! Import of files: `.raw`, `.mzML`, projects and target tables, in background threads.

use crate::app::state::{App, Cell, FinishGuard, LoadInfo, Msg, Sample};
use crate::domain::MzData;
use crate::domain::run::Severity;
use crate::domain::types::{ImportInfo, Kind};
use crate::formats::input::{self, Identification, InputFormat};
use crate::formats::project::{self, RawSource};
use crate::formats::rawconv;
use crate::formats::reader::{self, ImportContext, Imported};
use crate::formats::targets;
use crate::support::paths;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

impl App {
    // ---------------- loading ----------------
    /// Imports a Thermo `.raw` file in a background thread.
    ///
    /// Returns `false`, after setting a status message, if the import cannot be started.
    pub(crate) fn start_load(&mut self, ctx: &egui::Context, path: &str) -> bool {
        let raw = PathBuf::from(path);
        if let Err(message) = Self::require_format(&raw, InputFormat::ThermoRaw) {
            self.status = message;
            return false;
        }
        if rawconv::find_trfp(&self.trfp_path).is_none() {
            self.show_prefs = true;
            self.status =
                "ThermoRawFileParser not found: set its location under Settings → Preferences."
                    .into();
            return false;
        }
        let converter_path = self.trfp_path.clone();
        self.loading += 1;
        self.status = format!("Reading {} (held in memory only)...", path);
        let (tx, ctx, p) = (self.tx.clone(), ctx.clone(), path.to_string());
        std::thread::spawn(move || {
            let _finish = FinishGuard::new(tx.clone(), ctx.clone());
            let context = ImportContext {
                converter_path,
                display_name: None,
                known_sha256: None,
            };
            match reader::reader_for(InputFormat::ThermoRaw).read(&raw, &context) {
                Ok(imported) => send_imported(&tx, imported, p, RawSource::Disk(raw.clone())),
                Err(e) => {
                    let _ = tx.send(Msg::Err(format!("{}: {}", p, e)));
                }
            }
        });
        true
    }

    /// Re-imports a raw file that is stored inside a project: it is copied to a temporary file (ThermoRawFileParser can only read
    /// from a path), converted in memory, and the temporary copy is deleted again right away.
    pub(crate) fn start_load_embedded(
        &mut self,
        ctx: &egui::Context,
        rec_path: String,
        project: PathBuf,
        offset: u64,
        len: u64,
    ) -> bool {
        if rec_path.to_lowercase().ends_with(".mzml") {
            // embedded mzML: parse straight from the project file, no converter and no temporary file
            self.loading += 1;
            self.status = format!("Reading {} from the project...", rec_path);
            let (tx, ctx) = (self.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _finish = FinishGuard::new(tx.clone(), ctx.clone());
                match project::read_blob(&project, offset, len) {
                    Ok(bytes) => {
                        let name = Path::new(&rec_path)
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "embedded.mzML".into());
                        match reader::MzmlReader::from_bytes(&name, &bytes) {
                            Ok(mut imported) => {
                                imported.info.import.detail = format!(
                                    "embedded_in_project={} {}",
                                    project.display(),
                                    imported.info.import.detail
                                );
                                send_imported(
                                    &tx,
                                    imported,
                                    rec_path,
                                    RawSource::Embedded {
                                        project,
                                        offset,
                                        len,
                                    },
                                );
                            }
                            Err(e) => {
                                let _ = tx.send(Msg::Err(e));
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Msg::Err(format!("{}: {}", rec_path, e)));
                    }
                }
            });
            return true;
        }
        if rawconv::find_trfp(&self.trfp_path).is_none() {
            self.show_prefs = true;
            self.status =
                "ThermoRawFileParser not found: set its location under Settings → Preferences."
                    .into();
            return false;
        }
        let converter_path = self.trfp_path.clone();
        self.loading += 1;
        self.status = format!("Reading {} from the project...", rec_path);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _finish = FinishGuard::new(tx.clone(), ctx.clone());
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = paths::temp_dir().join(format!("embedded_{}_{}", std::process::id(), nanos));
            let fname = Path::new(&rec_path)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "embedded.raw".into());
            // A fixed file name: the name stored in a project file is not used for a path.
            let tmp = dir.join("input.raw");
            let extracted = std::fs::create_dir_all(&dir)
                .map_err(|e| e.to_string())
                .and_then(|_| project::extract_blob(&project, offset, len, &tmp));
            let result = extracted.and_then(|h| {
                let context = ImportContext {
                    converter_path,
                    display_name: Some(fname.clone()),
                    known_sha256: Some(h),
                };
                reader::reader_for(InputFormat::ThermoRaw).read(&tmp, &context)
            });
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_dir(&dir);
            match result {
                Ok(mut imported) => {
                    imported.info.import.detail = format!(
                        "embedded_in_project={} temp_copy_deleted=true {}",
                        project.display(),
                        imported.info.import.detail
                    );
                    send_imported(
                        &tx,
                        imported,
                        rec_path,
                        RawSource::Embedded {
                            project,
                            offset,
                            len,
                        },
                    );
                }
                Err(e) => {
                    let _ = tx.send(Msg::Err(format!("{}: {}", rec_path, e)));
                }
            }
        });
        true
    }

    /// Imports a dropped or selected file according to its extension: `.raw`, `.mzML`, `.kvantx` or a target table.
    pub(crate) fn load_path(&mut self, ctx: &egui::Context, path: &str) {
        let lower = path.to_lowercase();
        if lower.ends_with(".kvantx") {
            self.open_project(ctx, Path::new(path));
        } else if lower.ends_with(".csv") || lower.ends_with(".tsv") || lower.ends_with(".txt") {
            self.load_table(Path::new(path));
        } else {
            // instrument data are recognised by their content, not by their name
            self.start_load_any(ctx, path);
        }
    }

    /// Loads a target table and recomputes all chromatograms.
    pub(crate) fn load_table(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => match targets::parse_table(&String::from_utf8_lossy(&bytes)) {
                Ok(a) => {
                    self.push_undo("load target table");
                    self.audit.log(
                        "TABLE_LOADED",
                        &format!(
                            "{} sha256={} analytes={}",
                            path.display(),
                            crate::support::sha256::sha256_hex(&bytes),
                            a.len()
                        ),
                    );
                    self.analytes = a;
                    self.sel_a = 0;
                    self.table_path = Some(path.to_path_buf());
                    self.rows_dirty = true;
                    for s in self.samples.iter_mut() {
                        s.cells.clear();
                    }
                    self.recompute_all();
                    self.status = format!("Loaded {} targets", self.analytes.len());
                }
                Err(e) => self.status = format!("Table error: {}", e),
            },
            Err(e) => self.status = format!("{}: {}", path.display(), e),
        }
    }

    /// Adds a freshly loaded file.
    ///
    /// While a project is being opened the stored state of the file is applied; otherwise the file is
    /// aligned (if enabled) and all targets are integrated.
    pub fn add_sample(&mut self, d: MzData, info: LoadInfo) {
        self.audit.log("DATA_LOADED", &format!("{} sha256={} ms2_scans={} ms1_scans={} total_scans={} source_raw={} raw_sha256={} {}",
            d.name, d.sha256, d.spectra.len(), d.tic1.len(), d.n_total, info.path, info.raw_sha, info.detail));
        let in_project = self.pending.is_some();
        if !in_project {
            self.push_undo("import file");
        }
        let na = self.analytes.len();
        let mut sm = Sample {
            data: Arc::new(d),
            src_path: info.path.clone(),
            raw_sha: info.raw_sha.clone(),
            source: info.source.clone(),
            import: ImportInfo {
                route: info.route,
                detail: info.detail.clone(),
            },
            kind: Kind::Unknown,
            xics: vec![],
            cells: vec![],
            show: true,
            rt_shift: 0.0,
            shift_ui: 0.0,
        };
        if let Some(p) = self.pending.as_mut() {
            if let Some(rec) = p.recs.iter().find(|r| r.path == info.path) {
                sm.kind = Kind::from_label(&rec.kind);
                sm.rt_shift = rec.rt_shift;
                sm.shift_ui = rec.rt_shift;
                sm.show = rec.show;
                sm.cells = (0..na).map(|_| Cell::new()).collect();
                for c in &rec.cells {
                    if c.analyte < na {
                        let cell = &mut sm.cells[c.analyte];
                        cell.found = c.found;
                        cell.manual = c.manual;
                        cell.start = c.start;
                        cell.end = c.end;
                        cell.logged = (c.start, c.end);
                        cell.include = c.include;
                        cell.conc = c.conc;
                        cell.reason = c.reason.clone();
                    }
                }
                if !rec.raw_sha256.is_empty() && rec.raw_sha256 != info.raw_sha {
                    p.mismatches.push(sm.data.name.clone());
                }
            }
        }
        self.samples.push(sm);
        let i = self.samples.len() - 1;
        if !in_project {
            self.sel_s = i;
            self.anchor = i;
            if self.settings.align_on && self.align_ref < i {
                if let Some(sh) = self.compute_shift(i) {
                    self.samples[i].rt_shift = sh;
                    self.samples[i].shift_ui = sh;
                    let msg = format!(
                        "file={} sha256={} reference={} shift_min={:.4} max_search_min={}",
                        self.samples[i].data.name,
                        self.samples[i].data.sha256,
                        self.samples[self.align_ref].data.name,
                        sh,
                        self.settings.align_max
                    );
                    self.audit.log("RT_ALIGNMENT", &msg);
                }
            }
        }
        self.recompute_sample(i);
        for a in 0..self.analytes.len() {
            self.refit(a);
        }
        self.status = format!("Loaded {}", self.samples[i].data.name);
        let name = self
            .samples
            .last()
            .map(|s| s.data.name.clone())
            .unwrap_or_default();
        for d in &info.diagnostics {
            let line = format!("{} {:?} {}: {}", name, d.severity, d.code, d.message);
            self.audit.log("IMPORT_DIAGNOSTIC", &line);
        }
        let warnings: Vec<&str> = info
            .diagnostics
            .iter()
            .filter(|d| d.severity != Severity::Info)
            .map(|d| d.message.as_str())
            .collect();
        if !warnings.is_empty() {
            self.status += &format!("  ⚠ {}", warnings.join("; "));
        }
    }

    // ---------------- mzML import and quick XIC ----------------
    /// Imports `path` in the way its content calls for (Thermo RAW or mzML). The name of the file
    /// is not used to decide; if the content matches no supported format the message says why.
    pub(crate) fn start_load_any(&mut self, ctx: &egui::Context, path: &str) -> bool {
        match input::identify(Path::new(path)) {
            Ok(Identification {
                format: Some(InputFormat::Mzml),
                ..
            }) => self.start_load_mzml(ctx, path),
            Ok(Identification {
                format: Some(InputFormat::ThermoRaw),
                ..
            }) => self.start_load(ctx, path),
            Ok(Identification {
                format: None,
                evidence,
            }) => {
                self.status = format!(
                    "{}: not imported ({}). Supported: Thermo RAW and mzML files.",
                    path,
                    evidence.join("; ")
                );
                false
            }
            Err(message) => {
                self.status = message;
                false
            }
        }
    }

    /// Checks that `path` is a file of the format `wanted`, by its content.
    fn require_format(path: &Path, wanted: InputFormat) -> Result<(), String> {
        match input::identify(path) {
            Ok(Identification {
                format: Some(found),
                ..
            }) if found == wanted => Ok(()),
            Ok(Identification { format, evidence }) => Err(format!(
                "{} is not a {} file ({}){}",
                path.display(),
                wanted.label(),
                evidence.join("; "),
                format
                    .map(|f| format!(" - it is {}", f.label()))
                    .unwrap_or_default()
            )),
            Err(message) => Err(message),
        }
    }

    /// mzML files (from any vendor, e.g. converted with ProteoWizard msconvert) are parsed directly, in memory.
    pub(crate) fn start_load_mzml(&mut self, ctx: &egui::Context, path: &str) -> bool {
        let p = PathBuf::from(path);
        if let Err(message) = Self::require_format(&p, InputFormat::Mzml) {
            self.status = message;
            return false;
        }
        self.loading += 1;
        self.status = format!("Reading {} (held in memory only)...", path);
        let (tx, ctx, ps) = (self.tx.clone(), ctx.clone(), path.to_string());
        std::thread::spawn(move || {
            let _finish = FinishGuard::new(tx.clone(), ctx.clone());
            match reader::reader_for(InputFormat::Mzml).read(&p, &ImportContext::default()) {
                Ok(imported) => send_imported(&tx, imported, ps, RawSource::Disk(p.clone())),
                Err(e) => {
                    let _ = tx.send(Msg::Err(format!("{}: {}", ps, e)));
                }
            }
        });
        true
    }
}

/// Sends an imported run, with its provenance and diagnostics, to the UI thread.
fn send_imported(tx: &Sender<Msg>, imported: Imported, path: String, source: RawSource) {
    let Imported { data, info } = imported;
    let load = LoadInfo {
        path,
        raw_sha: info.source.sha256,
        detail: info.import.detail,
        route: info.import.route,
        source,
        diagnostics: info.diagnostics,
    };
    let _ = tx.send(Msg::Loaded(Box::new(data), load));
}
