use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn periods_values_and_sources() {
    assert_eq!(parse_period("2026-10-13").unwrap(), d("2026-10-13"));
    assert_eq!(parse_period("2026-09").unwrap(), d("2026-09-01"));
    assert_eq!(parse_period("2026M09").unwrap(), d("2026-09-01"));
    assert_eq!(parse_period("2026-Q3").unwrap(), d("2026-07-01"));
    assert_eq!(parse_period("2025").unwrap(), d("2025-01-01"));
    assert!(parse_period("2026-Q5").is_err());
    assert!(parse_period("ontem").is_err());
    assert_eq!(parse_value(" 1.5 ").unwrap(), Some(dec!(1.5)));
    assert_eq!(parse_value("NaN").unwrap(), None);
    assert_eq!(parse_value("").unwrap(), None);
    assert_eq!(parse_value("1e-2").unwrap(), Some(dec!(0.01)));
    assert!(parse_value("x").is_err());
    assert_eq!(
        DataProvider::of_source("ecb:EXR/D.USD.EUR.SP00.A"),
        Some((DataProvider::Ecb, "EXR/D.USD.EUR.SP00.A"))
    );
    assert_eq!(
        DataProvider::of_source("bcb_sgs:433"),
        Some((DataProvider::BcbSgs, "433"))
    );
    assert_eq!(DataProvider::of_source("desconhecida:1737"), None);
    assert!(full_refresh("ecb:HICP/M.PT.N.000000.4D0.INX", "monthly"));
    assert!(!full_refresh("ecb:EXR/D.USD.EUR.SP00.A", "daily"));
    assert!(!full_refresh("fred:CPIAUCSL", "monthly"));
    assert_eq!(fx_pair("fx_eur_usd"), Some(("EUR".into(), "USD".into())));
    assert_eq!(fx_pair("estr"), None);
    assert_eq!(
        fx_pair("fx_usd_cad_boc"),
        Some(("USD".into(), "CAD".into()))
    );
    assert_eq!(
        sorted(vec![
            (d("2026-02-01"), dec!(2)),
            (d("2026-01-01"), dec!(1)),
            (d("2026-02-01"), dec!(3))
        ]),
        vec![(d("2026-01-01"), dec!(1)), (d("2026-02-01"), dec!(3))]
    );
}

#[test]
fn mirrors_fx_except_brl() {
    let dir = tempfile::tempdir().unwrap();
    let db =
        crate::storage::Db::create(&dir.path().join("t.db"), "s", crate::vault::KDF_TEST).unwrap();
    let c = db.conn();
    let vals = vec![(d("2026-10-13"), dec!(1.1188), false)];
    assert_eq!(
        mirror_fx(c, "fx_eur_usd", DataProvider::Ecb, &vals).unwrap(),
        1
    );
    assert_eq!(
        mirror_fx(c, "fx_eur_brl", DataProvider::Ecb, &vals).unwrap(),
        0
    );
    let conv = crate::fx::convert(c, 10000, "EUR", "USD", "2026-10-14")
        .unwrap()
        .unwrap();
    assert_eq!(conv.amount, 11188);
    assert_eq!(conv.source.as_deref(), Some("ecb_ref"));
    // Inverse: USD → EUR at the same rate.
    assert!(
        crate::fx::convert(c, 11188, "USD", "EUR", "2026-10-14")
            .unwrap()
            .is_some()
    );
    assert!(
        crate::fx::convert(c, 100, "EUR", "BRL", "2026-10-14")
            .unwrap()
            .is_none()
    );
}

/// One small query to each new provider (network): `cargo test -p treasury-core --
/// --ignored live_providers --nocapture`.
#[test]
#[ignore = "uses the network"]
fn live_providers() {
    let agent = super::super::sync::agent();
    let today = crate::time::today_local();
    let back = |m| crate::time::add_months(today, m);
    let cases: &[(&str, NaiveDate)] = &[
        ("ecb:EXR/D.USD.EUR.SP00.A", back(-1)),
        ("ecb:EST/B.EU000A2X2A25.WT", back(-1)),
        ("ecb:HICP/M.PT.N.000000.4D0.INX", back(-12)),
        (
            "eurostat:prc_hicp_minr?geo=PL&unit=I15&coicop18=TOTAL",
            back(-12),
        ),
        (
            "oecd:OECD.SDD.TPS,DSD_PRICES_COICOP2018@DF_PRICES_C2018_ALL,/JPN.M.N.CPI.IX._T.N._Z|OECD.SDD.TPS,DSD_PRICES@DF_PRICES_ALL,/JPN.M.N.CPI.IX._T.N._Z",
            back(-12),
        ),
        (
            "oecd:OECD.SDD.STES,DSD_STES@DF_FINMARK,/JPN.M.IR3TIB.PA._Z._Z._Z._Z.N",
            back(-12),
        ),
        ("boc:FXUSDCAD", back(-1)),
        ("boc:V41690973", back(-12)),
        ("boc:AVG.INTWO", back(-1)),
        ("ons:mm23/d7bt", back(-12)),
        ("boe:IUDSOIA", back(-1)),
        ("boe:XUDLUSS", back(-1)),
        ("worldbank:PT", back(-24)),
    ];
    let mut failed = vec![];
    for (src, from) in cases {
        match fetch(&agent, src, *from, today) {
            Ok(v) if !v.is_empty() => {
                let (ld, lv, le) = v.last().unwrap();
                println!(
                    "ok   {src}: {} points, last {ld} = {lv} (estimated: {le})",
                    v.len()
                );
            }
            Ok(_) => failed.push(format!("{src}: empty")),
            Err(e) => failed.push(format!("{src}: {e}")),
        }
    }
    assert!(failed.is_empty(), "failed: {failed:#?}");
}

#[test]
fn sidra_monthly_variation_by_group() {
    let body = r#"[{"D3C":"Mês (Código)","V":"Valor"},
            {"D3C":"202608","D3N":"agosto 2026","V":"-0.34"},
            {"D3C":"202609","D3N":"setembro 2026","V":"0.83"},
            {"D3C":"202610","D3N":"outubro 2026","V":"..."}]"#;
    let v = parse_sidra(body).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].0, NaiveDate::from_ymd_opt(2026, 8, 1).unwrap());
    assert_eq!(v[1].1.to_string(), "0.83");
    assert_eq!(
        DataProvider::of_source("ibge_sidra:7060/7170"),
        Some((DataProvider::IbgeSidra, "7060/7170"))
    );
    assert!(DataProvider::IbgeSidra.is_legacy());
}
