//! Results CSV layout and quoting.

mod common;

#[test]
fn csv_includes_flagged_extrapolated_concentrations() {
    use kvantx::app::{Kind, Mode};

    let mut app = common::app();
    common::targets(&mut app);
    for (i, level) in [1.0, 2.0, 4.0, 8.0].into_iter().enumerate() {
        common::add(&mut app, i, 0.0, level);
        if i < 3 {
            app.samples[i].kind = Kind::Standard;
            app.samples[i].cells[0].conc = level;
        }
    }
    app.refit(0);
    let expected = app.fits[0]
        .unwrap()
        .estimate(app.response_of(3, 0).unwrap())
        .unwrap();
    assert!(app.conc_of(3, 0).is_none());
    let csv = app.results_csv();
    let mut lines = csv.trim_start_matches('\u{feff}').lines();
    let headers: Vec<_> = lines.next().unwrap().split(',').collect();
    let row: Vec<_> = lines.nth(3).unwrap().split(',').collect();
    assert_eq!(
        row[headers.iter().position(|h| *h == "calc_conc").unwrap()],
        format!("{expected:.4}")
    );
    assert!(row[headers.iter().position(|h| *h == "flags").unwrap()].contains("outside cal range"));

    app.settings.mode = Mode::Areas;
    let csv = app.results_csv();
    let row: Vec<_> = csv.lines().last().unwrap().split(',').collect();
    assert_eq!(
        row[headers.iter().position(|h| *h == "calc_conc").unwrap()],
        "n/a"
    );
}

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
