use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn savings_follows_the_central_bank_rule() {
    assert!((savings_rate(0.15) - 0.061_677_8).abs() < 1e-6);
    assert!((savings_rate(0.07) - 0.049).abs() < 1e-12);
}

#[test]
fn references_come_from_the_collected_series_with_their_dates() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    // Nothing collected: everything empty (the calculator asks for the rate).
    assert_eq!(references(c).unwrap(), RateReferences::default());

    let months: Vec<_> = (1..=12)
        .map(|m| (d(&format!("2026-{m:02}-01")), dec!(0.4), false))
        .collect();
    crate::indices::upsert_values(c, "ipca", &months, "bcb").unwrap();
    // The Focus projection after the last official one does not count.
    crate::indices::upsert_values(c, "ipca", &[(d("2027-01-01"), dec!(9), true)], "focus").unwrap();
    crate::indices::upsert_values(c, "cdi", &[(d("2026-10-30"), dec!(0.055131), false)], "bcb")
        .unwrap();
    crate::indices::upsert_values(
        c,
        "selic_meta",
        &[(d("2026-09-18"), dec!(15), false)],
        "bcb",
    )
    .unwrap();
    let r = references(c).unwrap();
    let inf = r.inflation_12m.expect("12-month IPCA");
    assert_eq!(inf.series_id, "ipca");
    assert_eq!(inf.date, "2026-12-01");
    assert!(
        (inf.rate - (1.004_f64.powi(12) - 1.0)).abs() < 1e-6,
        "{}",
        inf.rate
    );
    let cdi = r.cdi.expect("CDI");
    assert_eq!(cdi.date, "2026-10-30");
    assert!((cdi.rate - 0.149).abs() < 0.001, "{}", cdi.rate);
    let selic = r.policy_rate.expect("Selic");
    assert!((selic.rate - 0.15).abs() < 1e-12);
    assert_eq!(selic.date, "2026-09-18");
    assert!((r.savings.unwrap().rate - 0.061_677_8).abs() < 1e-6);
}
