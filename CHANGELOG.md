# Changelog

## [0.4.14] - Beta

- Keep zoom rectangles under the mouse and restore normal axis dragging. The view expands more slowly when dragging beyond the plot edge.

## [0.4.12] - Beta

- Match chromatogram legend text size to the retention-time axis label.

## [0.4.11] - Beta

- Keep chromatogram legends in the upper-right corner and fit the toolbar and plot to narrow panes.

## [0.4.10] - Beta

- Export finite extrapolated concentrations in `calc_conc`, retaining the `outside cal range` flag.

## [0.4.9] - Beta

- Make unmodified axis dragging scroll and Shift-dragging zoom.
- Allow the integrated-area legend entry to hide or restore the fill.

## [0.4.8] - Beta

- Leave more space below chromatogram controls and notes to keep them visible.
- Show the amber legend entry as `Integrated Area for [target name]`.
- Support axis dragging and show integration highlighting in normalized views.

## [0.4.7] - Beta

- Use consistent zoom and scroll controls across chromatogram, spectrum, calibration and residual plots. Drag down-right to zoom and up-left to reset.

## [0.4.6] - Beta

- Slow wheel zoom and prevent it from interrupting rectangle selection.
- Place automatic-boundary controls and extraction notes beside the boundary fields.
- Distinguish integrated areas with amber highlighting and a legend entry.

## [0.4.5] - Beta

- Show a continuous integration highlight.
- Display extrapolated concentrations and per-target flags in the Results matrix and copied table.
- Use `precursor_ion` as the target-table column name and update the example table.

## [0.4.3] - Beta

- Targeted LC-MS/MS quantification from mzML and Thermo RAW files, with peak integration, areas and standard-curve concentrations.
- Project files retain processing history. Results export to CSV, with an optional matching log.
- Thermo RAW import requires the separate ThermoRawFileParser converter.
- QC acceptance rules and trend monitoring are not implemented. KvantX is not validated for GxP or 21 CFR Part 11 use.
