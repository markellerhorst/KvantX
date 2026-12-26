# Methods: extraction, peak finding and integration

This page states what the code does, its assumptions and limits. It is not a validation: synthetic tests show that the software does what is written here, not that the results are analytically valid.

## Extracted-ion chromatograms (`analysis::xic`)
For every scan the intensities of the peaks inside the mass window around the target m/z are summed (binary search on the sorted m/z array). The window is `ppm * m/z * 1e-6` or a fixed number of Da. A scan without a peak in the window gives intensity 0.

## Precursor-aware MS2 extraction
- **What the file records.** mzML gives the selected-ion m/z (MS:1000744) or, if that is missing, the isolation-window target (MS:1000827), and optionally the offsets of the window (MS:1000828, MS:1000829). The offsets are read when both are present.
- **The rule.** A scan belongs to a target when the target precursor lies inside the isolation window around the recorded precursor. Without recorded offsets the window is the recorded precursor +- *precursor window* (setting, default 0.5 Da).
- **Scans that do not belong are omitted** from the trace (they are not set to zero, which would turn the trace into a sawtooth). Scans that record no precursor cannot be assigned and are omitted too; their number is reported.
- **It is always visible.** Every result carries its `Specificity`: precursor-constrained (with the counts used / left out for another precursor / left out for missing metadata), or *product ions of all MS2 scans, not precursor-specific* (setting off, or the target has no precursor). The boundary editor shows it.
- **Limits.** The recorded precursor of a data-dependent scan is the selected ion, which can differ slightly from the compound's exact m/z; isolation windows that are wide compared with the spacing of two precursors cannot separate them. Matching a precursor and a fragment does not prove the identity of a compound.

## Sampling
The Savitzky-Golay smoothing and slope of the adaptive peak finder use fixed coefficients and therefore assume equal time intervals. A trace whose intervals are not all within 10 % of the median interval is resampled to the median interval by linear interpolation before peak finding (gaps are bridged by straight lines, and noise between neighboring points becomes correlated). A trace with fewer than two points, non-finite values or times that do not increase has no peak. Integration always uses the original points.

## Integration (`analysis::integration`)
Trapezoid rule on retention times in seconds, boundaries interpolated linearly, area in intensity times seconds. An interval that is reversed, empty or not finite has area 0. Duplicate times have no width. A window that extends beyond the data counts only what was measured. With baseline correction the area under the straight line through the boundary values is subtracted; the result can be negative and is reported as it is. The engine refuses traces with non-finite values.
