# `.kvantx` project format — revised specification

**Status:** Proposal for review; not yet implemented or frozen. This specification replaces the earlier draft. There are no released projects to migrate.

**Current scope:** LC-MS/MS data from Thermo Fisher RAW (conversion-backed through an optional ThermoRawFileParser installation) and mzML (read directly by KvantX). The schema may leave carefully defined extension points, but it must not claim support for other vendors or techniques.

## 1. Design principles

1. A project is one portable file containing the analysis state, audit history and, optionally, copies of original source data.
2. Keep four concepts separate: **method** (what is being measured), **samples/injections/datasets** (what was measured), **processing/provenance** (how it was processed), and **integrations/review** (what was concluded).
3. An absent value or `null` means unknown or not supplied. Readers must not silently invent scientifically meaningful defaults. A processing step that requires a missing value must stop with an actionable explanation.
4. Scientific values are typed, finite, unit-aware and validated. UI-only state is separate and may be ignored by older compatible readers.
5. All project content is untrusted. Hashes detect accidental corruption and some unauthorized changes; a local hash chain is not a digital signature and does not provide authenticity against someone able to rewrite the file.
6. The format must support streaming large payloads. Do not load embedded RAW files or the entire project payload into memory just to open or save a project.
7. Project saving must preserve the previous valid project if a save fails before the new file is committed.

## 2. Container format — layout version 1

```text
offset  size  content
0       8     magic: "KVANTX" 0x00 0x01
8       8     M: manifest byte length (u64, little-endian)
16      32    SHA-256 of the exact manifest bytes
48      M     UTF-8 JSON manifest
48+M    P     concatenated embedded payloads, with no gaps
```

The final byte of the 8-byte magic identifies the container layout version. The manifest contains a `payloads` table. Each entry has `id`, `length`, `sha256` and `offset`, where `offset` is relative to the beginning of the payload section. Payload offsets must be consecutive, starting at zero. The reader verifies that the final payload ends exactly at the end of the project file. No trailing data is permitted.

### 2.1 Resource limits

The following are hard limits for schema 1. Implementations must also enforce aggregate limits and the manifest byte limit; individual list limits must not be treated as permission to create their full Cartesian product.

| Resource | Limit |
|---|---:|
| Manifest | 16 MiB |
| One embedded payload | 32 GiB |
| All embedded payloads | 64 GiB |
| Payloads | 2,000 |
| Datasets | 2,000 |
| Samples | 2,000 |
| Injections | 2,000 |
| Targets | 2,000 |
| Integrations in total | 100,000 |
| Transitions per target | 64 |
| JSON nesting depth | 32 |
| Text field | 8,192 UTF-8 bytes unless a narrower limit is specified |

The writer must refuse a project that exceeds any limit. The reader must check all lengths and offsets using checked `u64` arithmetic and compare them with the actual file size before allocating, seeking or reading. Convert to `usize` only after a checked conversion. Hash payloads incrementally.

The audit-entry count must also be bounded by the manifest limit. The writer must reserve sufficient manifest space for the rest of the project and refuse a save that would exceed 16 MiB; it must not silently discard old audit entries.

### 2.2 Open and integrity-check sequence

The reader performs these checks in order:

1. Validate header, magic, supported layout version and manifest length against the file size and configured limits.
2. Read the manifest bytes and verify their SHA-256.
3. Strictly parse UTF-8 JSON.
4. Validate the schema and every field.
5. Validate payload table IDs, lengths, offsets, aggregate sizes and references.
6. Stream-verify every embedded payload SHA-256 before that payload can be used for analysis.

A corrupt embedded payload marks its owning dataset `corrupt` and unusable. Other independently valid datasets may remain available, but the project must show a persistent, explicit warning and affected reports must identify excluded datasets. Never silently omit a corrupt dataset from a batch result.

A non-embedded source is verified (file size and SHA-256) immediately before first use in a session and again if the application has reason to believe it may have changed. A verified status is not permanent proof that the external file cannot subsequently change.

## 3. Manifest schema 1

The manifest is UTF-8 JSON. Duplicate keys are errors at every nesting level. Unknown keys are errors, except inside explicitly designated `info` objects, which are non-scientific free-form metadata and must never affect analysis. Adding a key elsewhere requires a schema increment.

All numbers must be finite. Integer fields must be parsed without lossy floating-point conversion. Strings must be valid Unicode. Arrays and strings have explicit size limits.

### 3.1 Top level

| Key | Type | Required | Meaning |
|---|---|---:|---|
| `format` | text | yes | `"kvantx-project"` |
| `schema` | integer | yes | `1`; larger versions are refused |
| `saved_utc` | ISO 8601 UTC text | yes | Save time |
| `operator` | text or `null` | no | Optional attribution; no user identity is required by default |
| `producer` | object | yes | Application and analysis-engine identity |
| `method` | object | yes | Effective analytical method, §3.2 |
| `datasets` | list | yes | Logical source datasets, §3.5 |
| `samples` | list | yes | Material/sample definitions, §3.4 |
| `injections` | list | yes | Individual acquisitions, §3.4 |
| `integrations` | list | yes | Per-injection/per-target state, §3.6 |
| `processing` | object | yes | Effective processing provenance and optional snapshots, §3.8 |
| `payloads` | list | yes | Embedded payload table |
| `audit` | object | yes | Embedded audit history, §5 |
| `ui` | object | no | Zoom, theme and panel layout only |
| `info` | object | no | Free-form notes; never used for scientific decisions |

`producer` contains `application`, `version`, `engine: {name, version}` and `algorithms`, identifying the algorithm implementations used to create the project/results. The effective algorithm settings belong in `method` and `processing`, not merely in version labels.

### 3.2 `method` — effective analytical method

The method records the effective settings actually used. Do not rely on undocumented application defaults.

| Key | Type | Required | Meaning |
|---|---|---:|---|
| `name` | text or `null` | no | User-facing method name |
| `signal` | `ms2_product_ion` or `ms1_precursor` | yes | Signal used for quantification |
| `mass_tolerance` | `{value > 0, unit: "ppm" or "Da"}` | yes | Default extraction tolerance; target may override |
| `rt_window_min` | positive number or `null` | no | Half-width around expected RT; `null` means no RT restriction |
| `concentration_unit` | text or `null` | no | Default concentration unit |
| `quantification` | `external_calibration`, `internal_standard_calibration` or `areas_only` | yes | Quantification strategy |
| `calibration` | object or `null` | conditional | Required unless `areas_only` |
| `ion_ratio` | object or `null` | no | Qualifier/quantifier evaluation configuration |
| `peak_finder` | object | yes | Algorithm ID, version and effective parameters |
| `baseline` | object | yes | Baseline model and effective parameters |
| `alignment` | object or `null` | no | Alignment configuration; `null` means not used |
| `targets` | list | yes | Target definitions, §3.3 |

`calibration` schema 1 supports `model: "linear"`, `weighting: "none" | "1/x" | "1/x^2"`, and an explicit blank policy. The blank policy must distinguish at least `exclude_from_fit` and `include_as_zero_standard`. Blank subtraction/correction is a separate operation and must not be inferred from this setting. If blank subtraction is implemented, it must have its own explicit model, parameters and provenance. Do not silently subtract blank response.

For `internal_standard_calibration`, the calibration response is the analyte response divided by its assigned internal-standard response. The project must record which internal standard is assigned to each analyte and the effective calibration settings. An internal-standard response ratio without a calibration curve is not, by itself, a concentration calculation.

`ion_ratio` identifies how qualifier-to-quantifier ratios are evaluated. Define whether tolerance is relative percent or absolute ratio difference; schema 1 uses relative percent and must state the denominator/reference convention. Missing expected ratios or insufficient qualifying data means `not_evaluated`, not a pass.

`peak_finder.parameters`, `baseline` and `alignment` must use typed, validated values with explicit units. Unknown parameters are not accepted in schema 1.

### 3.3 `targets` — analyte and internal-standard definitions

Targets are definitions only; per-injection outcomes belong in `integrations`.

| Key | Type | Required | Meaning |
|---|---|---:|---|
| `id` | unique text | yes | Stable identifier used by references |
| `name` | text | yes | Display name |
| `role` | `analyte` or `internal_standard` | yes | Target role |
| `internal_standard` | target ID or `null` | no | Assigned IS for an analyte |
| `polarity` | `positive`, `negative` or `null` | no | Ionization polarity |
| `acquisition_mode` | enum or `null` | no | `srm_mrm`, `dda_ms2`, `dia_ms2`, `ms1_full_scan`, or `sim` |
| `expected_rt_min` | non-negative number or `null` | no | Expected retention time |
| `rt_tolerance_min` | positive number or `null` | no | Overrides method RT window |
| `mass_tolerance` | tolerance object or `null` | no | Overrides method tolerance |
| `precursor` | object or `null` | conditional | `{mz > 0, isolation_width_mz > 0 or null}` |
| `transitions` | list | conditional | Product-ion transitions |
| `concentration_unit` | text or `null` | no | Overrides method unit |

For `ms2_product_ion`, each target must have 1–64 transitions and exactly one `quantifier`; remaining transitions are `qualifier`. Each transition contains `role`, `product_mz > 0`, `expected_ratio` or `null`, `ratio_tolerance` or `null`, and `collision_energy_ev` or `null`. The ratio convention is qualifier response divided by quantifier response. `expected_ratio` is meaningful only for a qualifier.

For `ms1_precursor`, the target must define a precursor m/z and must not require product-ion transitions. The reader must reject contradictory signal/target/acquisition combinations. For precursor-constrained MS2 extraction, precursor/isolation metadata must be available from the acquisition data; missing metadata must be reported and must not be represented as precursor-specific extraction.

An analyte may reference one internal-standard target only when the selected quantification strategy uses internal standards. An internal-standard target cannot itself be assigned another internal standard. Reject unknown references, self-references and cycles.

### 3.4 Samples and injections

A **sample** represents material; an **injection** represents one acquisition of that material. This separation supports replicates and reinjections without inferring relationships from filenames.

`samples[]` contains:
- `id` — unique identifier.
- `name` — text or `null`.
- `type` — `blank`, `standard`, `qc`, `unknown` or `null`.
- `replicate_group` — text or `null`.
- `batch` — text or `null`.
- `level` — `{label}` or `null`.
- `amounts` — list of target-specific concentrations/acceptance information.

`amounts[]` contains:
- `target` — target ID.
- `role` — `calibration_standard` or `qc_nominal`.
- `concentration` — `{value >= 0, unit}`.
- `acceptance` — `{low, high}` in the same unit, or `null`; only for QC.

`injections[]` contains:
- `id` — unique identifier.
- `sample` — sample ID.
- `dataset` — dataset ID.
- `order` — positive integer or `null`.
- `acquired_utc` — ISO 8601 UTC text or `null`.

Sample type, level and amounts are set only by explicit user action or by trustworthy instrument metadata. They are never inferred from filenames. If metadata is ambiguous, leave the field `null` and ask the user. Validate that standards have the required calibration concentrations and that QC acceptance limits are ordered and use compatible units. A blank is not automatically a zero-concentration calibration point.

### 3.5 `datasets` — logical source data

A dataset may contain one or more related source files. A future schema may add directory-based datasets; schema 1 implements file sets only.

`datasets[]` contains:
- `id` — unique identifier.
- `format` — `thermo-raw` or `mzml`.
- `kind` — `file_set`.
- `files` — list of original source files.
- `import` — reader and conversion provenance.

Each `files[]` entry contains:
- `role` — `original`.
- `name` — original filename.
- `path_hint` — last known path; a hint, never file identity.
- `size_bytes` — original size.
- `sha256` — SHA-256 of the original file.
- `payload` — embedded payload ID or `null`.

Each `import` contains:
- `route` — `direct` or `conversion`.
- `reader` — `{id, version}`.
- `conversion` — `null` for direct reading; otherwise `{tool, tool_version, tool_sha256 or null, arguments, performed_utc, converted_format, converted_size_bytes, converted_sha256}`.
- `diagnostics` — list of text.
- `unsupported_features` — list of text.

For Thermo RAW, the original RAW file remains the identified source and may be embedded. ThermoRawFileParser output is an intermediate representation, not an original file. If conversion output is temporary, record its hash, size, format, converter identity/version and parameters; do not claim native RAW reading. If conversion is repeated and produces different output, report the difference rather than silently treating it as identical.

Every payload must be referenced by exactly one original file entry, and every non-null `files[].payload` must resolve to exactly one payload. Reject duplicate IDs, orphan payloads, multiple references to one payload and inconsistent file/payload sizes or hashes.

### 3.6 `integrations` — per-injection, per-target state

Each integration contains:
- `injection` — injection ID.
- `target` — target ID.
- `peak_found` — boolean.
- `start_min`, `end_min` — finite minutes or `null`.
- `manual` — boolean.
- `manual_reason` — text or `null`.
- `use_for_calibration` — boolean.
- `review` — `{status, flags}`.

There must be at most one integration for each (`injection`, `target`) pair. If `peak_found` is true, both boundaries are required and `start_min < end_min`. If false, boundaries must be `null`. If `manual` is true, `manual_reason` must be non-empty; otherwise it must be `null`.

`review.status` is one of `auto_accepted`, `auto_flagged`, `manually_reviewed`, `manually_modified`, `rejected` or `not_evaluated`. Each flag contains a stable `code` and explanatory `reason`. Review status must be consistent with the stored state: for example, a manually modified integration must have `manual: true`. `not_evaluated` must not be interpreted as accepted.

### 3.7 `ui`

Contains only non-scientific presentation state such as zoom, theme and panel layout. A reader may ignore the entire object. No value in `ui` may alter calculations.

### 3.8 `processing` — reproducibility

Contains:
- `engine: {name, version}`.
- `algorithms`: IDs and versions for XIC extraction, peak detection, integration, baseline, calibration, alignment and ion-ratio evaluation.
- `effective_settings`: the complete settings actually used, including resolved values and units.
- `computed_utc`.
- Optional `results_snapshot`.

A snapshot contains compact per-injection/per-target historical values such as area, retention time, concentration, units, response ratio and flags, plus the engine/algorithm versions that produced them. Snapshots are reference records only (`authoritative: false`); they are never substituted for current calculations.

**Recommendation:** write a compact snapshot by default after a successful analysis, with a user preference to omit it where project size or privacy requires. Never silently overwrite a historical snapshot. When opening with a different engine or algorithm version, notify the user, recompute using the current implementation when requested/appropriate, and allow comparison with the historical snapshot.

## 4. Source integrity and relinking

| State | Meaning | Behavior |
|---|---|---|
| `verified` | File/payload size and SHA-256 match | Available for analysis |
| `corrupt` | Embedded payload fails verification | Dataset unavailable; visible warning |
| `missing` | External file is not found at `path_hint` | Dataset unavailable until relinked |
| `modified` | External file exists but hash/size differs | Dataset unavailable until resolved |
| `not_checked` | External file has not yet been verified this session | Verify before first use |

Relinking is explicit. If the selected file hash matches, update the path and audit `SOURCE_RELINKED` with old path, new path and hash. If it differs, show both hashes and require an explicit replacement action plus a non-empty reason. Audit `SOURCE_REPLACED` with old/new hashes and reason. Mark the dataset replaced and invalidate affected integrations/results; they become `not_evaluated` until reprocessed and reviewed. Never silently substitute a different file.

## 5. Audit history

Audit history is stored inside the project manifest; there is no project-adjacent audit sidecar.

`audit` contains `format`, `count`, `head` and `entries`. Each entry contains `seq`, `time_utc`, `actor` (text or `null`), `action`, `detail`, `prev` and `hash`.

Entries use contiguous sequence numbers beginning at 1. Hashing must use an unambiguous canonical encoding. **Do not concatenate delimiter-separated free text.** Use a specified length-prefixed UTF-8 encoding for each field (with an explicit null marker for `actor`), fixed-width big-endian sequence number, and the previous hash bytes. Publish test vectors so independent implementations can verify the calculation. The genesis previous hash is a fixed documented constant.

On open, verify:
- Sequence numbers are contiguous.
- Every `prev` matches the preceding entry hash.
- Every entry hash recomputes.
- `count` equals the entry count.
- `head` equals the final hash (or the genesis constant for an empty history).

A missing or invalid audit history marks the project **audit broken**. The project may be opened for inspection and analysis, but the warning must persist in the project and every relevant report. KvantX must not automatically append a new entry or silently restart the chain.

Recovery requires an explicit user action. Preserve the original damaged audit bytes/representation as a recovery record where possible, record the reason and time, and begin a clearly separate new chain with an explicit discontinuity marker. Never claim continuity with the damaged history. If the original audit data cannot be preserved, explain that limitation and do not pretend the recovery is equivalent to an intact audit trail.

A session working log may support crash recovery, but it is not part of the project audit history and must never be merged automatically. Orphaned session logs are presented to the user for an explicit decision.

This mechanism detects accidental damage and some edits; because the audit and its head are in the same editable file, it is not tamper-proof and is not 21 CFR Part 11 or GxP compliance.

## 6. Atomic save and recovery

Saving must be atomic on each supported operating system. A generic rename-over-existing-file instruction is insufficient because replacement semantics differ across operating systems.

1. Build the new manifest in memory, including the proposed `PROJECT_SAVED` event, then validate it by parsing and validating the serialized bytes.
2. If embedding sources, stream-copy each original file while hashing it; abort if its size/hash differs from the recorded source identity.
3. Create a unique temporary file in the same directory and on the same volume as the target, using exclusive creation.
4. Write header, manifest and payloads; flush and synchronize the temporary file.
5. Reopen the temporary file and verify header, manifest hash, schema, payload table and payload hashes.
6. Replace the destination using a platform-specific atomic replacement operation. On POSIX, use same-filesystem atomic rename semantics and synchronize the containing directory where supported. On Windows, use a documented replacement API with the required semantics; do not assume `std::fs::rename` replaces an existing destination.
7. Define the commit point precisely. Before successful replacement, the old project must remain intact. After replacement, the new project is authoritative even if a later directory-sync operation reports an error; report durability uncertainty accurately rather than claiming the old project is untouched.
8. Update in-memory state only after replacement succeeds.

On failures before replacement, remove the temporary file where possible and leave the old project untouched. On startup, identify leftover temporary files matching KvantX's naming convention, report them, and let the user inspect/delete them. Never open a temporary file as a project automatically. No backup copy is required by default, but an optional user-controlled backup is reasonable.

## 7. Schema evolution

| Change | Schema policy |
|---|---|
| Documentation-only change; new key inside `info`; new non-semantic audit action string | No schema increment |
| New scientific or structural key; new required key; new enum value; change of meaning, unit, range, type, optionality, or canonical hash rules | Increment schema |
| Container byte-layout change | Increment container layout byte |

Readers reject unknown keys and unknown enum values in schema 1, with a clear message identifying the unsupported schema/layout. There is no `.quant` compatibility and no implicit migration. A future migration must be explicit, tested and documented.

## 8. Required validation and test coverage

Every rule above must have tests. At minimum:

- Header, layout version, manifest hash, malformed UTF-8/JSON, duplicate keys, unknown keys and newer schema.
- Integer overflow, length/offset overflow, truncated header/manifest/payload, trailing bytes, payload gaps/overlaps and all resource limits.
- Corrupt embedded payload, external file missing/modified, successful relink and explicit replacement.
- Duplicate IDs, dangling references, orphan/duplicate payload references, invalid sample/target/injection relationships.
- MS1/MS2 target constraints, exactly one quantifier, qualifier ratio convention, internal-standard reference constraints and calibration requirements.
- Invalid integration boundaries, manual-reason rules and review-state consistency.
- Valid, truncated, reordered, modified and missing audit history; explicit recovery and persistent broken status.
- Interrupted writes before replacement, platform-specific replacement behavior, and preservation of the old valid project on pre-commit failure.
- Snapshot comparison across engine/algorithm versions.

Synthetic tests and CI must not require private instrument files. Local real-data tests must be separately invoked and must fail clearly when their configured test data are absent.

## 9. Design decisions and trade-offs

- **JSON manifest in a binary container:** human-inspectable metadata with large binary data streamed separately.
- **SHA-256:** one established hash primitive for manifest, payloads, source identity and audit entries. Embedded data hashing costs time but can be streamed with progress.
- **Strict unknown-key rejection:** prevents old readers silently misinterpreting new scientific fields; schema increments are acceptable while the format is young.
- **Embedded audit history:** project and history move together; manifest size limits require a bounded audit history.
- **Separate samples, injections and datasets:** supports replicates, reinjections and multi-file datasets without filename inference.
- **Recomputed results plus optional historical snapshots:** current results use the running engine; snapshots allow transparent comparison with earlier calculations.
- **No silent defaults:** effective values must be written explicitly; missing required values produce actionable errors.
- **Optional operator attribution:** privacy by default; attribution can be supplied where useful.

## 10. Implementation order after approval

1. Implement typed domain models and cross-reference validation.
2. Implement container header, manifest checksum, payload table, streaming verification and aggregate limits.
3. Implement safe, platform-specific atomic saving and recovery behavior.
4. Embed and verify audit history with explicit broken-continuity handling.
5. Implement external-source verification, relinking and explicit replacement.
6. Implement method/sample/injection/integration serialization and processing provenance.
7. Implement compact historical result snapshots and version comparison.
8. Add synthetic tests for every validation, integrity and recovery rule; add local real-data tests separately.

**Do not implement the entire proposal as one oversized change.** Deliver small, reviewable batches with complete files or precise patches, exact local test commands, and a clear statement of what has and has not been compiled or tested.
