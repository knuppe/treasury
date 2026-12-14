use super::*;
use crate::time::parse_date;
use rust_decimal_macros::dec;

#[test]
fn reads_effr() {
    let body = r#"{ "refRates": [ { "effectiveDate": "2026-10-16", "type": "EFFR" ,"percentRate": 3.88 ,"targetRateFrom": 3.75 }, { "effectiveDate": "2026-10-15", "type": "EFFR" ,"percentRate": 3.87 } ] }"#;
    let v = parse_rates(body).unwrap();
    assert_eq!(
        v,
        vec![
            (parse_date("2026-10-15").unwrap(), dec!(3.87)),
            (parse_date("2026-10-16").unwrap(), dec!(3.88)),
        ]
    );
    assert!(parse_rates("{}").is_err());
}
