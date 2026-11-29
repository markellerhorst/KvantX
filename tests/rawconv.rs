//! The version text of the converter: short, or none.

use kvantx::formats::rawconv::version_line;

#[test]
fn short_version_lines_are_accepted() {
    assert_eq!(version_line("1.4.4\n").as_deref(), Some("1.4.4"));
    assert_eq!(
        version_line("ThermoRawFileParser 1.4.4").as_deref(),
        Some("ThermoRawFileParser 1.4.4")
    );
    assert_eq!(
        version_line("\n\n  v2.0.0-dev  \n").as_deref(),
        Some("v2.0.0-dev")
    );
}

#[test]
fn usage_text_is_never_taken_for_a_version() {
    let usage = "ThermoRawFileParser.exe usage:\n  -h, --help\n  -i, --input=VALUE\n  -o, --output=VALUE\n  -f, --format=VALUE\n";
    assert_eq!(version_line(usage), None);
    assert_eq!(
        version_line("Usage: ThermoRawFileParser [options] 1.4.4"),
        None
    );
    assert_eq!(version_line("-h, --help 1"), None);
    assert_eq!(version_line(""), None);
    assert_eq!(version_line("no digits here"), None);
    assert_eq!(
        version_line(&"1".repeat(200)),
        None,
        "an overlong line is not a version"
    );
}
