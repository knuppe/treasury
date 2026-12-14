use super::*;
use rust_decimal_macros::dec;

#[test]
fn parses_cotahist_lines() {
    let z = fixtures::zip(
        "20261013",
        &[
            ("02", "PETR4", 3855, 216_425_115_200),
            ("12", "HGLG11", 15634, 290_610_229),
            ("96", "PETR4F", 3850, 1_000),
            ("78", "PETRJ400", 120, 5_000),
        ],
    );
    let q = parse_zip(&z).unwrap();
    assert_eq!(q.len(), 2, "fractional and options are left out");
    assert_eq!(q[0].ticker, "PETR4");
    assert_eq!(q[0].close, dec!(38.55));
    assert_eq!(q[0].volume, dec!(2164251152));
    assert_eq!(q[0].date.to_string(), "2026-10-13");
    assert_eq!(q[1].close, dec!(156.34));
    assert_eq!(
        daily_url(NaiveDate::from_ymd_opt(2026, 10, 9).unwrap()),
        "https://bvmf.bmfbovespa.com.br/InstDados/SerHist/COTAHIST_D09102026.ZIP"
    );
}
