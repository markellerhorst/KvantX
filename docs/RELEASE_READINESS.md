# Release readiness

## Scope

KvantX 0.3.0 supports targeted LC-MS analysis of mzML and Thermo RAW through the
optional external ThermoRawFileParser. QC remains a sample classification.
Real-data evaluation and laboratory validation are deferred.

## Build and verification

Run on each supported platform:

```powershell
cargo fmt --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
```

Record the Rust version, operating system, application version and outcomes.
Verify the release executable opens, plots render, figure exports work and
projects round-trip. Include light and dark themes and resized panes in the
manual review. GUI plot sizing, chromatogram rendering and MS2 stick display
have passed the user's manual verification.

## Release materials

- Review README, architecture, methods, import and project-format documentation.
- Include the license and third-party notices with distributions.
- Generate and review the dependency license inventory for the exact release lockfile.
- Keep private instrument data and the external RAW converter outside the distribution.
- Record known limitations and remaining verification in the release notes.
- Record the version and artifact locations after building each platform.

## Limitations

No analytical or regulatory validation is claimed. mzML encodings and metadata
supported by the reader are documented in [IMPORT_AND_READERS.md](IMPORT_AND_READERS.md).
The peak finder can merge unresolved shoulders and bridge gaps. Calibration
outside the fitted range is flagged. QC acceptance criteria and trend monitoring
are outside this release's scope.

Use the [scientific verification protocol](SCIENTIFIC_VALIDATION.md) for the
separate real-data and laboratory evaluation.

## Current verification record

On Windows, formatting, `cargo check`, strict all-target Clippy and the release
build completed successfully. The targeted scientific, calibration, spectrum,
settings and plotting tests passed. The full test suite and macOS release build
remain to be confirmed for the final release candidate.

Calibration level summaries expose sample SD on the RSD label and excluded or
unavailable replicate counts on the sample-count label. These are inspection
aids and do not impose new acceptance limits.

The dependency license inventory for the exact release lockfile and the final
distribution review remain outstanding. External-data evaluation is deferred.
