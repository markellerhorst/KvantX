# KvantX — Product Vision and Development North Star

## 1. Vision

KvantX is a portable, easy-to-use platform for chromatographic data analysis and quantitative research, designed primarily for university laboratories, research groups and analytical chemistry education.

Its purpose is to make quantitative analysis accessible without sacrificing scientific transparency or control.

**Simple enough for students. Powerful enough for researchers. Designed to grow into industrial applications.**

## 2. The core user experience

The central workflow should be as simple as possible:

1. **Import data:** Drag and drop original instrument files, folders or supported datasets. KvantX identifies supported formats and extracts the analytical data automatically.
2. **Define targets:** Drag and drop a target CSV defining the analytes to identify and quantify, including relevant precursor/product ions, retention times, tolerances and optional internal-standard assignments.
3. **Automatic analysis:** KvantX extracts chromatograms, identifies peaks, integrates signals, applies calibration and quantification settings, and evaluates available quality indicators.
4. **Review:** Present concentrations, chromatograms, calibration curves, integration boundaries, warnings and quality indicators in an intuitive workspace.
5. **Export:** Produce clear quantitative results, figures and reproducible project files.

The target CSV should remain a focused analyte definition, not become a complicated laboratory information or instrument configuration system. Missing scientific parameters must be identified explicitly rather than silently guessed.

## 3. Research usability and scientific capabilities

KvantX should provide:

- Reliable chromatogram extraction and visualization, including TIC, XIC, MS1/MS2 and SIM/SRM/MRM where supported.
- Configurable peak detection, smoothing, baseline correction, integration and retention-time alignment.
- External-standard and internal-standard quantification.
- Calibration models, weighting, residuals, back-calculated concentrations and uncertainty indicators.
- Support for blanks, standards, QC samples, unknowns and replicates.
- Batch processing and comparison of samples.
- Interactive chromatogram and spectrum inspection, manual integration and traceable corrections.
- Clear warnings for poor peaks, missing signals, interfering ions, unsuitable calibration and questionable results.
- Flexible CSV, spreadsheet, graphical and machine-readable exports.

Automation should handle routine work, while researchers retain control over scientifically relevant decisions.

## 4. An educational tool, not a black box

Teaching and understanding analytical chemistry should be an important differentiator.

Students should be able to explore:
- How mass extraction and precursor/product transitions work.
- How retention time and ion ratios contribute to identification.
- How peak detection and integration boundaries affect calculated areas.
- How baseline correction and noise influence measurements.
- How calibration models and weighting affect concentrations.
- How internal standards compensate for variability.
- How blanks, replicates and QC samples reveal analytical problems.

Provide explanations, visual annotations, adjustable parameters and comparisons between automatic and manual processing. Where possible, show students how changing a parameter changes the analytical result.

The interface should be approachable for beginners without restricting experienced users.

## 5. Scientific reliability and reproducibility

Every result should be traceable to its original input data, target definition, processing settings, software version and relevant algorithm versions.

Preserve original data, calculate file hashes, record conversion provenance, maintain project versioning and document manual changes.

Algorithms should be tested using synthetic datasets, independent reference calculations and representative real instrument data. Clearly distinguish software verification, synthetic testing, real-data evaluation and laboratory validation.

Never present a plausible numerical result as proof of analytical validity. Expose uncertainty, missing metadata and limitations rather than hiding them.

## 6. Portability and extensibility

KvantX should be a self-contained desktop application wherever reasonably possible, with minimal external dependencies and no mandatory cloud services.

Use native Rust implementations for open formats and scientific functionality where practical. Keep external vendor tools optional and transparent.

The initial implementation focuses on Thermo Fisher LC-MS RAW and LC-MS mzML. Build a vendor- and detector-independent architecture that can later accommodate additional vendors and techniques, including other mass spectrometry and chromatographic detectors, without destabilizing the scientific engine.

## 7. Future industrial readiness

Do not burden the initial research application with enterprise complexity. Instead, establish foundations that allow future expansion:

- Reproducible, versioned methods and analysis settings.
- Traceable, tamper-evident audit records.
- Reliable project integrity and recovery.
- Documented software and algorithm changes.
- Clear separation of original data, derived data and results.

If future industrial use requires it, add formal validation support, controlled user access, electronic signatures, approval workflows and applicable regulatory controls.

Relevant future frameworks may include ICH Q2(R2), ICH Q14, 21 CFR Part 11, EU GMP Annex 11, ALCOA+ principles, ISO/IEC 17025 and GAMP 5. These are potential design and qualification considerations, not certifications claimed by the software.

## 8. Guiding principle

**KvantX should make quantitative chromatographic analysis easier to perform, easier to understand and easier to reproduce.**

Prioritize research usefulness, scientific correctness, educational value and portability today, while building an architecture that can support broader industrial applications tomorrow.