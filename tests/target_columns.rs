use kvantx::formats::targets::parse_table;

#[test]
fn example_has_separate_precursor_and_products() {
    let targets = parse_table(include_str!("../examples/target_table_example.csv")).unwrap();
    assert_eq!(targets.len(), 1);
    let target = &targets[0];
    assert_eq!(target.name, "Antipyrine");
    assert_eq!(target.rt, Some(25.95));
    assert_eq!(target.precursor, Some(189.1019));
    assert_eq!(target.ions, vec![161.1072, 131.0732, 59.0500]);
}

#[test]
fn invalid_column_values_are_reported() {
    for row in [
        "A,25.95,invalid,161.1072",
        "A,25.95,189.1019,NaN",
        "A,25.95,189.1019,",
    ] {
        assert!(parse_table(&format!("name,rt_min,precursor_ion,product_ions\n{row}")).is_err());
    }
}
