use super::*;
use rust_decimal_macros::dec;

/// Made-up response in the documentation's format (unadjusted prices, `divCash` on the ex date,
/// `splitFactor` 4 on a 4:1 split).
const BODY: &str = r#"[
      {"date":"2026-08-27T00:00:00.000Z","close":400.0,"high":405.0,"low":398.0,"open":401.0,"volume":1000,"adjClose":100.0,"adjHigh":101.25,"adjLow":99.5,"adjOpen":100.25,"adjVolume":4000,"divCash":0.0,"splitFactor":1.0},
      {"date":"2026-08-28T00:00:00.000Z","close":101.5,"high":102.0,"low":100.0,"open":100.5,"volume":4200,"adjClose":101.5,"adjHigh":102.0,"adjLow":100.0,"adjOpen":100.5,"adjVolume":4200,"divCash":0.0,"splitFactor":4.0},
      {"date":"2026-08-31T00:00:00.000Z","close":102.25,"high":103.0,"low":101.0,"open":101.5,"volume":3900,"adjClose":102.25,"adjHigh":103.0,"adjLow":101.0,"adjOpen":101.5,"adjVolume":3900,"divCash":0.26,"splitFactor":1.0}
    ]"#;

#[test]
fn parses_raw_prices_dividends_and_splits() {
    let s = parse(BODY).unwrap();
    assert_eq!(s.currency.as_deref(), Some("USD"));
    assert_eq!(s.bars.len(), 3);
    assert_eq!(s.bars[0].close, dec!(400));
    assert_eq!(s.bars[0].adj_close, Some(dec!(100)));
    assert_eq!(s.dividends.len(), 1);
    assert_eq!(s.dividends[0].amount, dec!(0.26));
    assert_eq!(s.dividends[0].date.to_string(), "2026-08-31");
    assert_eq!(s.splits.len(), 1);
    assert_eq!(s.splits[0].factor, dec!(4));
    assert_eq!(s.splits[0].date.to_string(), "2026-08-28");
    assert_eq!(symbol("brk.b"), "BRK-B");
    // API error (invalid key, unknown ticker) becomes its message.
    assert_eq!(
        parse(r#"{"detail":"Invalid token."}"#).unwrap_err(),
        "Invalid token."
    );
}

/// With the real key: `TREASURY_TIINGO_TOKEN=... cargo test -p treasury-core --lib
/// live_tiingo -- --ignored --nocapture`. Public numbers only in the output.
#[test]
#[ignore]
fn live_tiingo() {
    let Ok(token) = std::env::var("TREASURY_TIINGO_TOKEN") else {
        return;
    };
    let from = chrono::Utc::now().date_naive() - chrono::Duration::days(400);
    let s = fetch("AAPL", from, &token).unwrap();
    eprintln!(
        "{} barras, {} dividendos, {} desdobramentos, última {:?}",
        s.bars.len(),
        s.dividends.len(),
        s.splits.len(),
        s.bars.last()
    );
    assert!(s.bars.len() > 200 && !s.dividends.is_empty());
}
