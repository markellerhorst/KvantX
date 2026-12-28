//! Results CSV layout and quoting.

mod common;

#[test]
fn results_are_a_single_utf8_table_with_consistent_columns() {
    let mut app = common::app();
    common::targets(&mut app);
    common::add(&mut app, 0, 0.0, 1.0);
    app.analytes[0].name = "Morphine, \"A\" µ".into();
    let csv = app.results_csv();
    assert!(csv.starts_with("\u{feff}file,sha256,"));
    let lines: Vec<_> = csv
        .trim_start_matches('\u{feff}')
        .split("\r\n")
        .filter(|s| !s.is_empty())
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[1].contains("\"Morphine, \"\"A\"\" µ\""));
    fn columns(line: &str) -> usize {
        let mut quoted = false;
        let mut count = 1;
        for ch in line.chars() {
            match ch {
                '"' => quoted = !quoted,
                ',' if !quoted => count += 1,
                _ => {}
            }
        }
        count
    }
    assert_eq!(columns(lines[0]), columns(lines[1]));
    assert!(lines[0].contains("cal_slope"));
}
