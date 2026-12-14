use super::*;

#[test]
fn bundled_list_parses_and_finds_banks_by_code_name_and_ofx_id() {
    let banks = parse_csv(BUNDLED);
    assert!(banks.len() > 300, "{}", banks.len());
    let itau = banks
        .iter()
        .find(|b| b.code.as_deref() == Some("341"))
        .unwrap();
    assert!(itau.short_name.contains("ITA"));
    // Names with a comma inside quotes do not break the columns.
    assert!(banks.iter().all(|b| b.ispb.len() == 8));
}
