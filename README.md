<h1 align="center">KvantX</h1>

<p align="center"><img src="img/kvantx-ico.png" width="140" alt="KvantX logo"></p>

<p align="center"><b>Scientific Quantification Engine</b><br><em>Targeted analytical data. Reproducible quantification.</em></p>

<p align="center">
  <a href="https://github.com/markellerhorst/KvantX/actions/workflows/ci.yml"><img src="https://github.com/markellerhorst/KvantX/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
</p>

KvantX is a fast, light-weight desktop program (Windows, macOS) for **targeted quantification of LC-MS/MS data** from Thermo `.raw` and mzML files.
You provide a target table (compound, retention time, diagnostic ions); KvantX extracts the chromatograms, integrates the peaks and reports **integrated areas**
or **concentrations from standard curves** measured in the same project. Integration boundaries can be corrected by hand, with a reason that is written to a hash-chained audit trail.

> For method development, research and routine targeted analysis. KvantX offers data-integrity features (audit trail, file hashes, reasons for manual changes)
> but is **not validated or certified** for GxP / 21 CFR Part 11 use.

## Features
![KvantX screenshot analyze pane](img/app_screenshot_analyze.png)
![KvantX screenshot calibration pane](img/app_screenshot_calibration.png)
![KvantX screenshot results pane](img/app_screenshot_results.png)

- Import of `.raw` (through ThermoRawFileParser) and **mzML**; data stays in memory
- Several targets per project, each with its own standard curve; replicates, per-point exclusion, areas-only mode, results matrix
- **Two peak-finding methods** (legacy and adaptive) to choose from, and manual boundaries per file with a reason
- Quantify on the **MS2 product-ion area** or the **MS1 precursor area**; ion-ratio checks; retention-time alignment
- New analyses default to **areas only, MS1**. Standard-curve quantification and MS2 remain available in Analysis settings.
- Optional internal-standard response ratios and mean-of-all-blanks subtraction. Blank subtraction is off by default; raw, blank and corrected responses are exported.
- Precursor-aware MS2 extraction checks isolation windows when available and uses a configurable fallback window.
- Dockable panels (files, chromatogram, compound information, MS2 spectrum), light / dark / system theme, savable window layouts, zoom with Ctrl +/-/0
- Hover read-out, shared plot navigation, quick extracted-ion chromatogram for any m/z, and export of figures (PNG, SVG) and data (CSV). The editable chromatogram shows the integrated area in amber with the target name in the legend. Boundary reset and extraction details sit beside the boundary and reason controls.

All plots support dragging down-right to zoom into a rectangle and up-left to reset. Dragging beyond the plot edge gradually expands the view. Scroll over the plot to zoom around the cursor. Scroll or drag on an axis to move along it, or hold Shift while scrolling or dragging to zoom that axis. Click the integrated-area legend entry to hide or show its fill.

The rectangle follows the pointer directly. When dragged outside the plot, the view expands at one-third of the original edge-expansion speed.

Chromatogram legends stay in the upper-right corner of the plot and use the same font size as the retention-time axis label.
- Calibration residuals can be saved from their right-click menu. The displayed MS2 scan is marked on the chromatogram, and the marker is omitted from figure exports.
- Arrow keys navigate files or scans and repeat when held.
- Undo / redo, versioned `.kvantx` projects (see [Project format](docs/PROJECT_FORMAT.md)) that store input hashes, settings, manual changes with reasons and the processing history, and can embed the raw files
- Results export as a UTF-8 CSV table with column headers. The checkbox beside Export also saves the processing history as a matching `.log` file, off by default. History can be exported separately from the File menu or Audit trail window.

## Releases

Platform packages can be built through the tag-triggered GitHub release
workflow. See the [Changelog](CHANGELOG.md) for release notes and [Publishing a release](docs/RELEASING.md) for the version tag,
draft publication process and available packages.

## Build
Requirements: [Rust](https://rustup.rs) 1.95 or newer (edition 2024), as required by the GUI libraries. On Windows the *Visual Studio Build Tools* ("Desktop development with C++"); on macOS the Xcode command-line tools.

```powershell
git clone https://github.com/markellerhorst/KvantX
cd KvantX
cargo run --release          # or: cargo build --release  -> target/release/KvantX(.exe)
cargo test --no-fail-fast                           # synthetic tests (what CI runs)
cargo test --test real_data -- --ignored           # local tests with private data in testData/ (docs/testdata/README.md)
```

**Thermo `.raw` files** are read by the separate program [ThermoRawFileParser](https://github.com/CompOmics/ThermoRawFileParser/releases) (CompOmics, Apache-2.0).
Thermo import is therefore **conversion-backed**, not native RAW parsing; mzML files are read by KvantX itself. The converter is **not part of KvantX** and never bundled: unzip a release to `tools/ThermoRawFileParser<anything>/` (found automatically) or set its location under
*Settings → Preferences*. The framework-dependent builds need the **.NET 8 runtime**. mzML files need no converter.

## How to use
0. A dialog asks for the m/z window (default 5 ppm), the default saving folder, the integration method (default Savitzky-Golay based *Adaptive*), your user name and whether projects embed the raw files. It opens at the first start (with the location of ThermoRawFileParser) and for every new project; it is pre-filled from your last session.
1. Drop a target table (`.csv`) and your `.raw` / `.mzML` files onto the window (an example is in `examples/target_table_example.csv`). Imported files are sorted alphabetically, ignoring case. Adding more files sorts the entire list again.
2. For concentrations, select standard-curve mode in Analysis settings. In **Calibration setup**, select files in the table with Ctrl/Shift and edit a target concentration cell to apply the value to the selection. Optionally assign internal standards or enable blank subtraction in Analysis settings.
3. **Analyze** workspace: check the integrated peaks (drag the boundary lines if needed, give a reason), select the signal and peak method under *Settings → Analysis settings*.
4. **Results** workspace or *Export*: areas and concentrations with flags. Select **Also export .log** beside Export to write a log alongside the CSV. Save the project as `.kvantx` to retain the embedded history. Use *File → Export processing history (.log)* to export it separately.

The results CSV uses comma separators, quoted text where needed, UTF-8 with a BOM and one header row. Settings and calibration parameters are included as columns. Spreadsheet installations configured for a different list separator may require selecting comma in their CSV import dialog.

`calc_conc` includes finite extrapolated concentrations. Check `flags` for `outside cal range` before using those estimates.

QC is a sample classification. QC files are processed like unknowns and are excluded from calibration fits. Dedicated QC acceptance rules and trend monitoring are not implemented.

**Target table** (`name,rt_min,precursor_ion,product_ions`): `rt_min` is in minutes or
`n/a`. The `precursor_ion` column contains the precursor m/z. Product ions are separated
by `;`, with the **quantifier first**. Leave `precursor_ion` empty if unavailable.
```csv
name,rt_min,precursor_ion,product_ions
Antipyrine,25.95,189.1019,161.1072;131.0732;59.0500
```

Settings (tolerance, RT window, methods, signal, zoom) are remembered for the next session and saved in every project; they can also be saved to a separate file and reset to the defaults (*Settings* menu).

## How quantification works
Formulas are written in LaTeX, which GitHub renders (the offline README window of the program shows the LaTeX source).

**1. Extracted-ion chromatogram.** For every scan $s$ (MS2 scans in product-ion mode, MS1 scans in precursor mode) at time $t_s$, the intensity is the sum over the peaks $k$ of the scan that lie inside the mass window around the target m/z $m_0$:

$$I(t_s)=\sum_{k:\ |m_k-m_0|\le\Delta m} I_{s,k},\qquad \Delta m = m_0\cdot \mathrm{ppm}\cdot 10^{-6}\quad(\text{or }\Delta m\text{ given directly in Da}).$$

The quantifier is the first product ion (or the precursor); the other ions are qualifiers and share the boundaries of the quantifier.

**2. Peak finding** (choose under *Settings → Analysis settings*; one peak per target and file).

*Legacy.* The apex $`i^{*}=\arg\max_i I_i`$ is searched within $`t_{\mathrm{RT}}\pm w`$ (in the whole run if the RT is `n/a`). The boundaries are the first points on each side where $`I<0.05\,I_{i^{*}}`$ or where the signal rises on two consecutive points.

*Adaptive* (Savitzky-Golay, noise and derivative based). With intensities $y_i$ and the sampling interval $\Delta t$:

$$\tilde y_i=\frac{-2y_{i-3}+3y_{i-2}+6y_{i-1}+7y_i+6y_{i+1}+3y_{i+2}-2y_{i+3}}{21}\qquad\text{(quadratic, 7 points)}$$

$$d_i=\frac{1}{28\,\Delta t}\sum_{j=-3}^{3} j\,y_{i+j}\qquad\text{(slope of the same fit)}$$

$$\hat\sigma=\frac{1.4826\,\mathrm{MAD}(y-\tilde y)}{\sqrt{2/3}},\qquad \mathrm{MAD}(r)=\mathrm{median}_i\,\bigl|r_i-\mathrm{median}(r)\bigr|$$

Candidates are the local maxima of $\tilde y$ inside the RT window, ranked by prominence. The boundaries are where the slope returns to the noise level, with the threshold

$$\theta=\max\!\left(\frac{3\hat\sigma}{\sqrt{28}\,\Delta t},\ 0.01\max_i|d_i|\right):$$

the start is the first point left of the apex with $d\le\theta$ after the rising flank ($d>\theta$), the end the first point right of it with $d\ge-\theta$ after the falling flank. This also stops at the valley between overlapping peaks. A peak is accepted if $\tilde y_{\mathrm{apex}}-B(t_{\mathrm{apex}})\ge 5\,\hat\sigma$, where $B$ is the straight line through the boundary points. This signal-to-noise threshold is a detection heuristic, **not** a limit of detection or quantification.

*Manual.* Boundaries typed or dragged; a reason is required and logged; they override either method for that file.

**3. Integration** (trapezoid rule on retention times in seconds, boundaries $a$ and $b$ interpolated; area in intensity $\cdot$ s):

$$A=\sum_i \tfrac12\,(I_i+I_{i+1})\,(t_{i+1}-t_i),\qquad A_{\mathrm{net}}=A-\int_a^b B(t)\,dt,\quad B(t)=I(a)+\frac{I(b)-I(a)}{b-a}\,(t-a).$$

The adaptive method always subtracts the straight baseline $B$; for the legacy method it is an option.

**4. Calibration** (mode *Standard curve*, one per target and signal). The points are the concentration $x_i$ and the quantifier area $y_i$ of the included standards (at least two levels). Weighted least squares for $y=mx+b$ with weights $w_i=1$, $1/x_i$ or $1/x_i^2$:

$$\bar x_w=\frac{\sum_i w_i x_i}{\sum_i w_i},\quad \bar y_w=\frac{\sum_i w_i y_i}{\sum_i w_i},\quad m=\frac{\sum_i w_i\,(x_i-\bar x_w)(y_i-\bar y_w)}{\sum_i w_i\,(x_i-\bar x_w)^2},\quad b=\bar y_w-m\,\bar x_w$$

$$x=\frac{A-b}{m},\qquad R^2=1-\frac{\sum_i (y_i-\hat y_i)^2}{\sum_i (y_i-\bar y)^2}\ \ (\text{unweighted}).$$

Flags: *ND* (no peak), *outside cal range*, *PEAK IN BLANK*, *accuracy > 15 %* of a back-calculated standard, *ion ratio fail* (qualifier/quantifier area outside the mean ratio of the standards $\pm$ the tolerance), *manual* (hand-set boundaries).

**5. Retention-time alignment** (optional). The shift of a run is the lag with the highest cross-correlation of its high-pass filtered total-ion chromatogram $s$ with that of the reference run $r$, limited to $\pm\tau_{\max}$:

$$\hat\tau=\mathrm{arg\,max}_{|\tau|\le\tau_{\max}}\ \sum_t r(t)\,s(t+\tau).$$

## Status and limits
- KvantX is **not analytically validated**. Software tests establish software behavior on synthetic data, not analytical validity.
- Supported inputs: Thermo RAW (through the external ThermoRawFileParser) and mzML. No other vendor or technique is supported yet.
- The detection threshold (signal-to-noise 5) is a peak-detection heuristic, not a limit of detection or quantification. R² alone does not establish calibration quality.
- CI runs synthetic tests only. Tests with real instrument data run locally (`tests/real_data.rs`); no analytical result has been asserted against real data yet.

## Development principles
- **Follow the [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html)**: documented items, module-qualified calls, no glob imports; `cargo fmt` (100 columns) before every commit.
- **Avoid external libraries** and prefer a clean, tested re-implementation: SHA-256, zlib, base64, PNG/SVG writers, the mzML reader, the JSON reader and writer of the project format, the regression and the peak finders are part of this repository.
  Only the GUI (`eframe`/`egui`, `egui_plot`), native file dialogs (`rfd`) and the Windows icon resource (`winresource`) are external.
- **Fast, light-weight and minimalist**: one small executable, no database, no background services, a clean interface without decoration.
- **Layered and testable**: the calculations know nothing about the interface; every layer is tested in `tests/`. See [ARCHITECTURE.md](ARCHITECTURE.md).
- Hostile input is expected: no `unsafe`, bounded decoders, checked lengths, no shell. ThermoRawFileParser is looked up only in the preferences, `$THERMO_RAW_FILE_PARSER` and `tools/`.

## Verification and release
See the [scientific verification protocol](docs/SCIENTIFIC_VALIDATION.md) and
[release readiness checklist](docs/RELEASE_READINESS.md). External-data and
laboratory validation remain separate from software verification.

## Credits
- Program development with help from Claude Sonnet 5.5 Medium and ChatGPT Luna 6 Medium.
- Application icon created with help from Google Gemini.
- [ThermoRawFileParser](https://github.com/CompOmics/ThermoRawFileParser) (CompOmics, Apache-2.0), used as an external program; Thermo RawFileReader libraries are subject to Thermo's license.
- [egui / eframe / egui_plot](https://github.com/emilk/egui) (MIT / Apache-2.0), [rfd](https://github.com/PolyMeilex/rfd) (MIT), `winresource` (MIT), see `THIRD_PARTY_NOTICES.md`.
- Application icon `img/kvantx-ico.*`.
- KvantX is released under the MIT license (`LICENSE`).
