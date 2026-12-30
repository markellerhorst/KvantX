# Methods: extraction, peak finding and integration

This page states what the code does, its assumptions and limits. It is not a validation: synthetic tests show that the software does what is written here, not that the results are analytically valid.

## Extracted-ion chromatograms (`analysis::xic`)
For every scan the intensities of the peaks inside the inclusive mass window around the target m/z are summed. The window is `ppm * m/z * 1e-6` or a fixed number of Da. A scan without a peak in the window gives intensity 0. The checked extraction API accepts unsorted masses, sums duplicate entries, and rejects mismatched arrays and non-finite values. It uses compensated summation and scans all entries. The compatibility API returns a NaN trace point on invalid input.

Chromatogram lines are drawn without high-resolution band aggregation so steep
changes retain their original line segments. MS2 spectra are displayed as
unfilled stick peaks. These display settings do not change extraction or integration.

## Precursor-aware MS2 extraction
- **What the file records.** mzML gives the selected-ion m/z (MS:1000744) or, if that is missing, the isolation-window target (MS:1000827), and optionally the offsets of the window (MS:1000828, MS:1000829). The offsets are read when both are present.
- **The rule.** A scan belongs to a target when the target precursor lies inside the isolation window around the recorded precursor. Without recorded offsets the window is the recorded precursor +- *precursor window* (setting, default 0.5 Da).
- **Scans that do not belong are omitted** from the trace (they are not set to zero, which would turn the trace into a sawtooth). Scans that record no precursor cannot be assigned and are omitted too; their number is reported.
- **It is always visible.** Every result carries its `Specificity`: precursor-constrained (with the counts used / left out for another precursor / left out for missing metadata), or *product ions of all MS2 scans, not precursor-specific* (setting off, or the target has no precursor). The boundary editor shows it.
- **Limits.** The recorded precursor of a data-dependent scan is the selected ion, which can differ slightly from the compound's exact m/z; isolation windows that are wide compared with the spacing of two precursors cannot separate them. Matching a precursor and a fragment does not prove the identity of a compound.

## Sampling
The Savitzky-Golay smoothing and slope of the adaptive peak finder use fixed coefficients and therefore assume equal time intervals. A trace whose intervals are not all within 10 % of the median interval is resampled to the median interval by linear interpolation before peak finding (gaps are bridged by straight lines, and noise between neighboring points becomes correlated). A trace with fewer than two points, non-finite values or times that do not increase has no peak. Integration always uses the original points.

## Integration (`analysis::integration`)
Trapezoid rule on retention times in minutes, boundaries interpolated linearly, area multiplied by 60 to give intensity times seconds. Duplicate times have no width. A window that extends beyond the data is clipped to the measured interval. The linear baseline joins the measured endpoints of that clipped interval. The checked API returns raw area, baseline contribution and corrected area separately, with explicit errors for invalid intervals, invalid traces and insufficient overlap. Negative corrected areas are preserved. The compatibility API returns zero for errors. The model assumes a straight baseline between endpoints and cannot resolve coeluting peaks or curved background.

## Calibration
Linear fits use centered coordinates and weights of 1, 1/x or 1/x². Inverse weighting requires positive concentrations. The application excludes blank samples from the fit. Residuals are observed minus predicted response. R² alone does not establish calibration quality. The Results matrix displays flagged extrapolated estimates for inspection. Other concentration reporting remains restricted to the fitted range. Replicate sample SD uses n−1 and CV is undefined at zero mean. These calculations require independent laboratory validation.

An optional internal standard uses the quantifier area of another target in the
same file. The calibration response is analyte area divided by internal-standard
area. Both peaks are integrated by the existing target workflow. A missing peak,
nonpositive standard area or standard area below the configured minimum prevents
ratio calculation. No minimum is assumed by default. These checks do not establish
isotope-dilution validation. Configure assignments under Calibration setup →
Internal standards. Assignments are stored in the project.

Blank subtraction defaults to off. The optional mean-of-all-blanks rule uses
files explicitly classified as Blank, with equal weight. Responses are first
normalized to the configured internal standard, if any. Their blank mean is
then subtracted from each nonblank response. Blank rows retain their raw
response. A missing blank or an unusable response in any selected blank prevents
correction. Negative blank responses are considered unsuitable for this rule.
Negative corrected responses are retained and flagged. Raw,
blank and corrected responses are included in result CSV exports. The rule is
stored in project settings.

The Results matrix and CSV `calc_conc` column include finite extrapolated
concentrations with an outside-calibration-range warning in `flags`. These values require particular caution.
Each target has a corresponding flags column, including in the copied matrix.

## Peak detector limitations
The legacy method uses a 5% apex threshold and local rises. The adaptive method uses smoothing, prominence and derivative thresholds. Flat tops can shift the selected apex, unresolved shoulders may merge, and edge peaks may lack sufficient context. Missing scans are bridged during resampling, so long gaps can distort boundaries. Neither method establishes chemical identity. Review boundaries for asymmetric peaks, drift and interference.
