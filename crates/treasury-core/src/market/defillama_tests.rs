use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

#[test]
fn midnight_points_close_the_day_before() {
    // 2026-11-17 00:01 UTC, 2026-11-18 00:01 UTC and 2026-11-18 15:00 UTC.
    let body = r#"{"coins":{"coingecko:exemplo":{"symbol":"EXM","confidence":0.99,"prices":[
            {"timestamp":1794873660,"price":100.5},{"timestamp":1794960060,"price":101.25},
            {"timestamp":1795014000,"price":99.0},{"timestamp":1795014001,"price":0}]}}}"#;
    let rows = bars(&parse(body).unwrap());
    let got: Vec<(NaiveDate, Decimal)> = rows.iter().map(|r| (r.date, r.close)).collect();
    assert_eq!(
        got,
        vec![
            (d("2026-11-16"), dec!(100.5)),
            (d("2026-11-17"), dec!(101.25)),
            (d("2026-11-18"), dec!(99)),
        ]
    );
    assert!(parse("{}").is_err());
    assert!(chart_url("bitcoin", d("2026-01-01"), 370).ends_with("&span=370&period=1d"));
}

#[test]
fn current_prices_by_id_skip_low_confidence_and_zero() {
    let body = r#"{"coins":{
            "coingecko:exemplo":{"price":100.123456789,"symbol":"EXM","timestamp":1795963795,"confidence":0.99},
            "coingecko:duvidosa":{"price":3.0,"symbol":"DUV","timestamp":1795963795,"confidence":0.2},
            "coingecko:zerada":{"price":0,"symbol":"ZER","timestamp":1795963795,"confidence":0.99},
            "ethereum:0xabc":{"price":1.0,"symbol":"OUT","timestamp":1795963795,"confidence":0.99}}}"#;
    let got = parse_current(body).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(
        got["exemplo"],
        Current {
            price: dec!(100.12345679),
            timestamp: 1795963795
        }
    );
    assert!(parse_current("{}").is_err());
    assert_eq!(
        current_url(&["bitcoin".into(), "tether".into()]),
        "https://coins.llama.fi/prices/current/coingecko:bitcoin,coingecko:tether"
    );
}

/// `TREASURY_LIVE=1 cargo test -p treasury-core --lib live_defillama_current -- --ignored`
#[test]
#[ignore]
fn live_defillama_current() {
    if std::env::var("TREASURY_LIVE").is_err() {
        return;
    }
    let got = fetch_current(&["bitcoin".into(), "tether".into()]).unwrap();
    eprintln!("{got:?}");
    assert!(got["bitcoin"].price > dec!(1000));
    assert!((got["tether"].price - dec!(1)).abs() < dec!(0.05));
}

/// A dust price rounds to zero at the eight places kept: it is refused, not stored as zero.
#[test]
fn a_dust_price_is_refused() {
    let body = r#"{"coins":{"coingecko:poeira":{"price":0.000000001,"symbol":"PO","timestamp":1795014000,"confidence":0.99},
            "coingecko:exemplo":{"price":0.00000002,"symbol":"EXM","timestamp":1795014000,"confidence":0.99}}}"#;
    let got = parse_current(body).unwrap();
    assert_eq!(got.keys().collect::<Vec<_>>(), vec!["exemplo"]);
    assert_eq!(got["exemplo"].price, dec!(0.00000002));
    assert!(bars(&[(1795014000, 0.000000001)]).is_empty());
}

/// `TREASURY_LIVE=1 cargo test -p treasury-core --lib live_defillama_prices -- --ignored`
#[test]
#[ignore]
fn live_defillama_prices() {
    if std::env::var("TREASURY_LIVE").is_err() {
        return;
    }
    let today = chrono::Utc::now().date_naive();
    let rows = fetch("bitcoin", today - chrono::Duration::days(500), today).unwrap();
    eprintln!("{} dias, último {:?}", rows.len(), rows.last());
    assert!(rows.len() > 480);
}
