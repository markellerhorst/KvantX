# Changelog

## [0.4.12] - Beta

- Match chromatogram legend text size to the retention-time axis label.

## [0.4.11] - Beta

- Keep chromatogram legends anchored in the upper-right corner and fit plots to the pane width.
- Wrap the chromatogram toolbar when the pane is narrow.

## [0.4.10] - Beta

- Export finite extrapolated concentrations in `calc_conc`, retaining the `outside cal range` flag.

## [0.4.9] - Beta

- Make unmodified axis dragging scroll and Shift-dragging zoom.
- Allow the integrated-area legend entry to hide or restore the fill.

## [0.4.8] - Beta

- Reserve three text lines below the chromatogram footer.
- Show the amber legend entry as `Integrated Area for [target name]`.
- Add axis dragging to shared plot navigation and scale integration highlighting in normalized views.

## [0.4.7] - Beta

- Unify rectangle, wheel and axis navigation across chromatogram, spectrum, calibration and residual plots.
- Gradually expand the view when dragging beyond plot edges and reset with an up-left rectangle.
- Measure the chromatogram footer to keep controls and notes visible.

## [0.4.6] - Beta

- Slow wheel-based zoom and prevent wheel zoom while selecting a rectangle.
- Move automatic-boundary controls and extraction notes beside the boundary fields.
- Distinguish integrated areas with amber highlighting and a legend entry.

## [0.4.5] - Beta

- Render integration highlighting as a continuous, uniform fill.
- Move the automatic-boundary control above the plot.
- Display extrapolated concentrations and per-target flags in the Results matrix and copied table.
- Use `precursor_ion` as the target-table column name and update the example table.

## [0.4.3] - Beta

- Targeted LC-MS/MS quantification from mzML and Thermo RAW files, with peak integration, areas and standard-curve concentrations.
- Project files retain processing history. Results export to CSV, with an optional matching log.
- Thermo RAW import requires the separate ThermoRawFileParser converter.
- QC acceptance rules and trend monitoring are not implemented. KvantX is not validated for GxP or 21 CFR Part 11 use.
