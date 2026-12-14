use super::*;
use rust_decimal_macros::dec;

const SAMPLE: &str = r#"{"chart":{"result":[{"meta":{"currency":"BRL","gmtoffset":-10800,"priceHint":2},
      "timestamp":[1791205200,1791291600,1791378000],
      "indicators":{"quote":[{"open":[10.0,10.2,null],"high":[10.5,10.4,null],"low":[9.9,10.0,null],
                              "close":[10.10000038,10.29999924,null],"volume":[1000,2000,null]}],
                    "adjclose":[{"adjclose":[9.8,10.0,null]}]},
      "events":{"splits":{"1791291600":{"date":1791291600,"numerator":2,"denominator":1}},
                "dividends":{"1791205200":{"amount":0.25,"date":1791205200}}}}],"error":null}}"#;

#[test]
fn parses_and_undoes_split_adjustment() {
    let s = parse(SAMPLE).unwrap();
    assert_eq!(s.currency.as_deref(), Some("BRL"));
    assert_eq!(s.bars.len(), 2, "a bar with no close is discarded");
    // 1st bar is before the 2:1 split → real price = 10.10 × 2.
    assert_eq!(s.bars[0].close, dec!(20.2));
    assert_eq!(s.bars[1].close, dec!(10.3));
    assert_eq!(s.splits[0].factor, dec!(2));
    assert_eq!(
        s.dividends[0].amount,
        dec!(0.5),
        "dividend goes back to the date's base"
    );
    assert_eq!(s.bars[0].date.to_string(), "2026-10-05");
}

#[test]
fn reports_errors() {
    assert!(parse(r#"{"chart":{"result":null,"error":{"code":"Not Found"}}}"#).is_err());
    assert!(parse("<html>").is_err());
}
