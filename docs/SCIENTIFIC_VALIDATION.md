# Scientific verification protocol

KvantX is intended for research use. Synthetic tests verify software behavior
under specified conditions. Analytical validation requires independent
laboratory evidence and is deferred until after release readiness.

## Synthetic verification

Run `cargo test` and review failures before release. Relevant test groups
include `analysis_peaks`, `scientific_edges`, `engine`, `precursor`, `quant`,
`app_calibration` and `app_spectrum`.

| Area | Expected evidence |
|---|---|
| Extraction | Paired unsorted masses, duplicate masses, inclusive bounds, invalid arrays and tolerances |
| Integration | Interpolated boundaries, time units, linear baseline, negative corrected area, invalid intervals |
| Peak finding | Noise, drift, flat tops, asymmetric and overlapping peaks, irregular sampling and gaps |
| Calibration | Linear reference calculations for each weighting, invalid levels, residuals and range limits |
| Internal standards | Missing and insufficient responses, ratio calculation and persisted assignments |
| Blanks | Off by default, explicit mean rule, missing or invalid blank responses |
| Alignment | Known synthetic shifts and correct shift direction |

Passing shape tests establish bounded outputs, not reliable separation of
overlapping peaks. Review unexpected detections and missed peaks independently.

## Deferred real-data evaluation

Use the private dataset layout in [testdata/README.md](testdata/README.md).
Record dataset identifiers, source provenance, settings, software version and
the exact test commands. Run the explicitly ignored real-data tests locally.
Keep private files and identifying results outside the repository.

Where independent references exist, compare extracted traces, integration
boundaries, areas, calibration estimates and retention-time shifts against
those references. Record units, differences and the pre-established acceptance
criteria. Mark comparisons without independent references as unevaluated.

## Laboratory validation

Define the intended use and acceptance criteria with the laboratory before
testing. Evaluate selectivity, precision, accuracy, range, carryover and other
method-specific characteristics as appropriate. Record deviations and reviewer
decisions separately. Peak-detection SNR is not LOD or LOQ.
