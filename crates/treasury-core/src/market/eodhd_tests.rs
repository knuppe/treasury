use super::*;
use rust_decimal_macros::dec;

const EOD: &str = r#"[{"date":"2026-08-28","open":295.05,"high":297.28,"low":295.05,"close":297.04,"adjusted_close":277.9465,"volume":4458400},
        {"date":"2026-08-31","open":74.5,"high":75.0,"low":74.0,"close":74.25,"adjusted_close":74.25,"volume":9000000}]"#;
const DIV: &str = r#"[{"date":"2026-05-11","declarationDate":"2026-04-30","recordDate":"2026-05-11","paymentDate":"2026-05-14","period":"Quarterly","value":0.0675,"unadjustedValue":0.27,"currency":"USD"}]"#;
const SPLITS: &str = r#"[{"date":"2026-08-31","split":"4.000000/1.000000"},{"date":"2020-01-02","split":"1.000000/10.000000"}]"#;

#[test]
fn joins_prices_dividends_and_splits() {
    let s = parse("EXEM.US", EOD, DIV, SPLITS).unwrap();
    assert_eq!(s.bars.len(), 2);
    assert_eq!(s.bars[0].close, dec!(297.04));
    // The dividend is the one paid on the date, not the one adjusted for the later split.
    assert_eq!(s.dividends[0].amount, dec!(0.27));
    assert_eq!(s.splits[0].factor, dec!(4));
    assert_eq!(s.splits[1].factor, dec!(0.1));
    // London quotes in pence and pays dividends in pence (GBX): everything becomes pounds.
    let l = parse(
        "EXEM.LSE",
        EOD,
        &DIV.replace(r#""currency":"USD""#, r#""currency":"GBX""#),
        "[]",
    )
    .unwrap();
    assert_eq!(l.bars[0].close, dec!(2.9704));
    assert_eq!(l.dividends[0].amount, dec!(0.0027));
    assert_eq!(
        parse("X.US", "Unauthenticated", "[]", "[]").unwrap_err(),
        "Unauthenticated"
    );
    assert_eq!(symbol("brk.b", "US"), "BRK-B.US");
    assert_eq!(exchange_code("TSE"), Some("TSE"));
    assert_eq!(exchange_code("SGX"), None);
}
