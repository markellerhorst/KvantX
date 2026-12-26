# Import and readers

KvantX imports **Thermo RAW** and **mzML**. Nothing else is supported, and no other reader exists.

| Format | Reader (`id`) | Native or conversion-backed | External tool |
|---|---|---|---|
| mzML | `mzml-native` | **native**: KvantX parses the XML itself | none |
| Thermo RAW | `thermo-raw-via-thermorawfileparser` | **conversion-backed**: not native RAW parsing | ThermoRawFileParser, optional, downloaded and configured by the user |

## From a dropped file to a run
1. **Identification by content** (`formats::input`): the Thermo RAW signature or the mzML root element decides; the file name is only supplementary evidence and is reported when it disagrees. Folders and archives are recognised and refused with a reason.
2. **Reader** (`formats::reader`): the reader for the identified format produces a run (`MzData`) and a `RunInfo`: the original file (name, size, SHA-256), the route (`direct` or `conversion`), the reader and its version, a summary computed from the data (scan counts, retention-time range, MS2 scans with a precursor) and diagnostics.
3. **Diagnostics** are shown in the status bar (warnings) and written to the audit trail (`IMPORT_DIAGNOSTIC`). Examples: no MS2 scans, MS2 scans without a precursor m/z, no retention-time range.
4. The scientific engine (`analysis::engine`) receives only the run. It never calls a reader or a converter.

## Thermo RAW through ThermoRawFileParser
ThermoRawFileParser is **not part of KvantX**. Download it from <https://github.com/CompOmics/ThermoRawFileParser/releases>, unzip it to `tools/ThermoRawFileParser*/` (found automatically) or set its location under *Settings -> Preferences*; the framework-dependent builds need the .NET 8 runtime. The *Test* button shows the short version text. KvantX runs it without a console window, with a time limit for the version query, inside its own temporary folder, never through a shell. The original RAW file is never modified; the converted mzML exists only in memory. The import record names the reader, the converter and its version. Whether a native reader is possible depends on an official, redistributable SDK or a documented format; neither is assumed.

## What the readers extract
MS1 and MS2 spectra, retention times, the precursor m/z of MS2 scans, the isolation-window offsets when the file records them, total-ion and base-peak chromatograms. **Not extracted yet** (listed in `ReaderCapabilities::not_extracted` and therefore never silently assumed): polarity, the profile/centroid flag, instrument metadata, Numpress compression (mzML) and the acquisition method (RAW).

## Adding a reader
Implement `FormatReader` (identification is separate in `formats::input`), return a `RunInfo` with honest capabilities, add it to `reader_for` and `readers`, and add synthetic tests for its parsing and its failure modes. The analysis code does not change.
