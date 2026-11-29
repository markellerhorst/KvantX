//! Identification of input data by its content.

mod common;

use common::tmp_dir;
use kvantx::formats::input::{self, InputFormat};

/// The first bytes of a Thermo RAW file: two magic bytes and `Finnigan` in wide characters.
fn thermo_header() -> Vec<u8> {
    let mut v = vec![0x01, 0xA1];
    v.extend(b"F\0i\0n\0n\0i\0g\0a\0n\0");
    v.extend(vec![0u8; 200]);
    v
}

#[test]
fn thermo_raw_is_recognised_by_its_signature() {
    let id = input::sniff(&thermo_header());
    assert_eq!(id.format, Some(InputFormat::ThermoRaw));
    assert!(id.evidence[0].contains("Finnigan"));
    assert_eq!(
        input::sniff(&thermo_header()[..17]).format,
        None,
        "a truncated header is not enough"
    );
    let mut wrong = thermo_header();
    wrong[2] = b'X';
    assert_eq!(input::sniff(&wrong).format, None);
}

#[test]
fn mzml_is_recognised_with_and_without_declaration_bom_and_index() {
    for text in [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\">",
        "<mzML>",
        "  \n\t<indexedmzML xmlns=\"x\"><mzML>",
        "<?xml version=\"1.0\"?><!-- a comment --><mzML version=\"1.1.0\">",
    ] {
        assert_eq!(
            input::sniff(text.as_bytes()).format,
            Some(InputFormat::Mzml),
            "{text}"
        );
    }
    let mut with_bom = b"\xEF\xBB\xBF".to_vec();
    with_bom.extend(b"<mzML>");
    assert_eq!(input::sniff(&with_bom).format, Some(InputFormat::Mzml));
}

#[test]
fn everything_else_is_not_guessed() {
    assert_eq!(
        input::sniff(b"<html><body>hello</body></html>").format,
        None
    );
    assert_eq!(input::sniff(b"name,rt,ions\nA,1,100\n").format, None);
    assert_eq!(input::sniff(b"").format, None);
    assert_eq!(input::sniff(&[0u8; 100]).format, None);
    let gz = input::sniff(&[0x1f, 0x8b, 8, 0]);
    assert_eq!(gz.format, None);
    assert!(gz.evidence[0].contains("archive"));
    assert!(input::sniff(b"PK\x03\x04rest").evidence[0].contains("zip"));
}

#[test]
fn the_content_decides_not_the_name() {
    let dir = tmp_dir("identify");
    let write = |name: &str, bytes: &[u8]| {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    };
    let raw_as_txt = write("data.txt", &thermo_header());
    let id = input::identify(&raw_as_txt).unwrap();
    assert_eq!(id.format, Some(InputFormat::ThermoRaw));
    assert!(
        id.evidence.iter().any(|e| e.contains("unusual")),
        "{:?}",
        id.evidence
    );

    let mzml_as_raw = write("a.raw", b"<mzML></mzML>");
    let id = input::identify(&mzml_as_raw).unwrap();
    assert_eq!(id.format, Some(InputFormat::Mzml));

    let fake_raw = write("fake.raw", b"this is not a raw file");
    let id = input::identify(&fake_raw).unwrap();
    assert_eq!(id.format, None);
    assert!(
        id.evidence.iter().any(|e| e.contains(".raw")),
        "{:?}",
        id.evidence
    );

    let fake_mzml = write("fake.mzML", b"hello");
    assert_eq!(input::identify(&fake_mzml).unwrap().format, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn folders_are_recognised_but_not_supported_and_missing_paths_are_errors() {
    let dir = tmp_dir("identify_dir");
    let id = input::identify(&dir).unwrap();
    assert_eq!(id.format, None);
    assert!(id.evidence[0].contains("folder"));
    assert!(input::identify(&dir.join("does-not-exist.raw")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
