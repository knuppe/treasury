use super::*;
use crate::time::parse_date;
use rust_decimal_macros::dec;

#[test]
fn ons_monthly_index() {
    let v = parse_ons(include_str!("fixtures/ons_cpi.json")).unwrap();
    assert_eq!(v.len(), 3);
    assert_eq!(v[2], (parse_date("2026-08-01").unwrap(), dec!(143.6)));
    assert!(parse_ons(r#"{"months":[{"date":"2026 XYZ","value":"1"}]}"#).is_err());
}

#[test]
fn boe_daily_rate() {
    let v = parse_boe_csv(include_str!("fixtures/boe_sonia.csv")).unwrap();
    assert_eq!(v[0], (parse_date("2026-10-08").unwrap(), dec!(3.7332)));
    assert_eq!(v.len(), 3);
    assert!(parse_boe_csv("<html>Access denied</html>").is_err());
}
