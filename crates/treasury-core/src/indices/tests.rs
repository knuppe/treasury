use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn ipca_factor_and_official_replaces_estimate() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    upsert_values(
        c,
        "ipca",
        &[
            (d("2026-01-01"), dec!(0.5), false),
            (d("2026-02-01"), dec!(1.0), true),
        ],
        "test",
    )
    .unwrap();
    let f = deflator_factor(c, Deflator::Ipca, d("2026-01-01"), d("2026-03-01"))
        .unwrap()
        .unwrap();
    assert_eq!(f.factor, dec!(1.005) * dec!(1.01));
    assert!(f.estimated);
    // Official replaces estimated; estimated does not replace official.
    upsert_values(c, "ipca", &[(d("2026-02-01"), dec!(0.8), false)], "bcb").unwrap();
    upsert_values(c, "ipca", &[(d("2026-02-01"), dec!(9.9), true)], "focus").unwrap();
    let f = deflator_factor(c, Deflator::Ipca, d("2026-01-01"), d("2026-03-01"))
        .unwrap()
        .unwrap();
    assert_eq!(f.factor, dec!(1.005) * dec!(1.008));
    assert!(!f.estimated);
    assert!(
        deflator_factor(c, Deflator::Ipca, d("2026-01-01"), d("2026-06-01"))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        deflator_factor(c, Deflator::None, d("2020-01-01"), d("2026-01-01"))
            .unwrap()
            .unwrap()
            .factor,
        Decimal::ONE
    );
}

#[test]
fn level_based_deflators() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    upsert_values(
        c,
        "us_cpi",
        &[
            (d("2026-01-01"), dec!(320), false),
            (d("2026-02-01"), dec!(321.6), false),
        ],
        "fred",
    )
    .unwrap();
    let f = deflator_factor(c, Deflator::UsCpi, d("2026-01-01"), d("2026-02-01"))
        .unwrap()
        .unwrap();
    assert_eq!(f.factor, dec!(1.005));
}

#[test]
fn country_deflator_follows_reference_country() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    upsert_values(
        c,
        "ipca",
        &[
            (d("2026-01-01"), dec!(0.5), false),
            (d("2026-02-01"), dec!(1.0), false),
        ],
        "bcb",
    )
    .unwrap();
    // Brazil (default): identical to IPCA.
    let (from, to) = (d("2026-01-10"), d("2026-02-20"));
    assert_eq!(
        deflator_factor(c, Deflator::Country, from, to).unwrap(),
        deflator_factor(c, Deflator::Ipca, from, to).unwrap()
    );
    assert_eq!(
        Deflator::Country.resolve(c).unwrap().as_deref(),
        Some("ipca")
    );
    let ipca_before = deflator_factor(c, Deflator::Ipca, from, to).unwrap();

    // Portugal: HICP (level); without HICP in the period, falls back to the World Bank.
    catalog::set_reference_country(c, Some("PT")).unwrap();
    assert_eq!(
        Deflator::Country.resolve(c).unwrap().as_deref(),
        Some("hicp_pt")
    );
    assert!(
        deflator_factor(c, Deflator::Country, d("2026-01-01"), d("2026-02-01"))
            .unwrap()
            .is_none()
    );
    upsert_values(
        c,
        "wb_cpi_pt",
        &[
            (d("2025-12-01"), dec!(200), true),
            (d("2026-01-01"), dec!(201), true),
            (d("2026-02-01"), dec!(202), true),
        ],
        "worldbank:PT",
    )
    .unwrap();
    let wb = deflator_factor(c, Deflator::Country, d("2026-01-01"), d("2026-02-01"))
        .unwrap()
        .unwrap();
    assert!(wb.estimated);
    assert_eq!(wb.factor.round_dp(6), (dec!(202) / dec!(201)).round_dp(6));
    // World Bank lagging: the last data point is before the window and is projected by the
    // last monthly change (up to 24 months); the old deflator's US CPI does not project.
    let late = deflator_factor(c, Deflator::Country, d("2026-09-01"), d("2026-10-01"))
        .unwrap()
        .unwrap();
    assert!(late.estimated);
    assert_eq!(late.factor.round_dp(6), (dec!(202) / dec!(201)).round_dp(6));
    assert!(
        deflator_factor(c, Deflator::Country, d("2028-09-01"), d("2028-10-01"))
            .unwrap()
            .is_none()
    );
    upsert_values(
        c,
        "hicp_pt",
        &[
            (d("2026-01-01"), dec!(100), false),
            (d("2026-02-01"), dec!(101), false),
        ],
        "ecb:HICP/M.PT.N.000000.4D0.INX",
    )
    .unwrap();
    let f = deflator_factor(c, Deflator::Country, d("2026-01-01"), d("2026-02-01"))
        .unwrap()
        .unwrap();
    assert_eq!(f.factor, dec!(1.01));
    assert!(!f.estimated);
    // The earlier deflators do not change with the country.
    assert_eq!(
        deflator_factor(c, Deflator::Ipca, from, to).unwrap(),
        ipca_before
    );
    assert_eq!(
        serde_json::to_string(&Deflator::Country).unwrap(),
        "\"country\""
    );
}
