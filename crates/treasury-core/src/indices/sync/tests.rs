use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn parses_sources() {
    let sgs = parse_sgs_json(
        r#"[{"data":"01/08/2026","valor":"-0.32"},{"data":"01/09/2026","valor":"0.82"}]"#,
    )
    .unwrap();
    assert_eq!(
        sgs,
        vec![
            (d("2026-08-01"), dec!(-0.32)),
            (d("2026-09-01"), dec!(0.82))
        ]
    );
    let fred =
        parse_fred_csv("observation_date,CPIAUCSL\n2026-08-01,334.131\n2026-09-01,.\n").unwrap();
    assert_eq!(fred, vec![(d("2026-08-01"), dec!(334.131))]);
    let ptax = parse_ptax_json(
        r#"{"value":[{"cotacaoCompra":5.2,"cotacaoVenda":5.21,"dataHoraCotacao":"2026-10-01 10:10:11.5","tipoBoletim":"Abertura"},
                         {"cotacaoCompra":5.3,"cotacaoVenda":5.31,"dataHoraCotacao":"2026-10-01 13:09:00.1","tipoBoletim":"Fechamento"}]}"#,
    )
    .unwrap();
    assert_eq!(
        ptax,
        vec![PtaxQuote {
            date: d("2026-10-01"),
            buy: dec!(5.3),
            sell: dec!(5.31)
        }]
    );
    let focus = parse_focus_json(
        r#"{"value":[{"Data":"2026-10-09","DataReferencia":"10/2026","Mediana":0.30},
                         {"Data":"2026-10-02","DataReferencia":"10/2026","Mediana":0.40},
                         {"Data":"2026-10-09","DataReferencia":"11/2026","Mediana":0.25}]}"#,
    )
    .unwrap();
    assert_eq!(
        focus,
        vec![(d("2026-10-01"), dec!(0.30)), (d("2026-11-01"), dec!(0.25))]
    );
    assert!(parse_sgs_json("<html>").is_err());
    let with_nulls = parse_sgs_json(
        r#"[{"data":"01/08/2001","valor":null},{"data":"01/12/2001","valor":"324300744"}]"#,
    )
    .unwrap();
    assert_eq!(with_nulls, vec![(d("2001-12-01"), dec!(324300744))]);
    let fred = parse_fred_json(r#"{"observations":[{"date":"2026-08-01","value":"334.131"},{"date":"2026-09-01","value":"."}]}"#).unwrap();
    assert_eq!(fred, vec![(d("2026-08-01"), dec!(334.131))]);
    assert!(parse_fred_json(r#"{"error_code":400,"error_message":"Bad Request"}"#).is_err());
}

#[test]
fn plan_apply_and_estimates() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    let today = d("2026-10-14");
    let p = plan(c, today).unwrap();
    let ipca = p.series.iter().find(|i| i.series_id == "ipca").unwrap();
    assert_eq!(ipca.from, d(MONTHLY_START));
    assert!(p.fx.iter().any(|f| f.currency == "USD"));

    let fetched = Fetched {
        series: vec![
            (
                ipca.clone(),
                Ok(vec![
                    (d("2026-08-01"), dec!(-0.32)),
                    (d("2026-09-01"), dec!(0.82)),
                ]),
            ),
            (
                p.series
                    .iter()
                    .find(|i| i.series_id == "cdi")
                    .unwrap()
                    .clone(),
                Err("rede indisponível".into()),
            ),
        ],
        fx: vec![(
            p.fx[0].clone(),
            Ok(vec![PtaxQuote {
                date: d("2026-10-13"),
                buy: dec!(5.40),
                sell: dec!(5.41),
            }]),
        )],
        focus: Ok(vec![(d("2026-10-01"), dec!(0.30))]),
        ..Default::default()
    };
    let r = apply(c, &fetched, today).unwrap();
    assert!(!r.ok, "the CDI failure shows up in the report");
    assert_eq!(
        r.series
            .iter()
            .find(|s| s.series_id == "ipca")
            .unwrap()
            .last_date
            .as_deref(),
        Some("2026-09-01")
    );
    assert_eq!(r.ipca_estimated_months, 1);
    let pts = crate::indices::points(c, "ipca", d("2026-10-01"), d("2026-10-01")).unwrap();
    assert_eq!(pts[0].value, dec!(0.30));
    assert!(pts[0].estimated);
    // PTAX sell becomes the default conversion rate.
    let conv = crate::fx::convert(c, 10000, "USD", "BRL", "2026-10-14")
        .unwrap()
        .unwrap();
    assert_eq!(conv.amount, 54100);
    // The next plan restarts from the last official month (revisions) and from the next FX day.
    let p2 = plan(c, today).unwrap();
    assert_eq!(
        p2.series
            .iter()
            .find(|i| i.series_id == "ipca")
            .unwrap()
            .from,
        d("2026-09-01")
    );
    assert_eq!(
        p2.fx.iter().find(|f| f.currency == "USD").unwrap().from,
        d("2026-10-14")
    );
}

/// In Brazil, a currency without PTAX comes from the ECB and reaches the real by crossing
/// through the euro.
#[test]
fn currencies_without_ptax_come_from_the_ecb_through_the_euro() {
    use crate::accounts::AccountKind;
    let mut fx = crate::transactions::testkit::Fx::new();
    let today = d("2026-10-14");
    let ids = |c: &Connection| -> Vec<String> {
        plan(c, today)
            .unwrap()
            .series
            .into_iter()
            .map(|i| i.series_id)
            .collect()
    };
    assert!(!ids(fx.conn()).iter().any(|i| i.starts_with("fx_eur_")));
    fx.account("Conta em Hong Kong", AccountKind::Checking, "HKD", 0);
    // With PTAX (dollar) or without ECB (new Taiwan dollar), nothing changes.
    fx.account("Conta nos EUA", AccountKind::Checking, "USD", 0);
    fx.account("Conta em Taiwan", AccountKind::Checking, "TWD", 0);
    let got = ids(fx.conn());
    let ecb: Vec<&String> = got.iter().filter(|i| i.starts_with("fx_eur_")).collect();
    assert_eq!(ecb, ["fx_eur_hkd"]);

    // 1 EUR = 9 HKD (ECB) and 1 EUR = 6.30 BRL (PTAX): 900 HKD = 100 EUR = 630 BRL.
    let c = fx.conn();
    super::super::providers::mirror_fx(
        c,
        "fx_eur_hkd",
        DataProvider::Ecb,
        &[(d("2026-10-13"), dec!(9), false)],
    )
    .unwrap();
    c.execute(
        "INSERT INTO fx_rate (id, base, quote, date, rate, source, fetched_at, created_at, updated_at)
             VALUES ('t1', 'EUR', 'BRL', '2026-10-13', '6.30', 'bcb_ptax_venda', 'x', 'x', 'x')",
        [],
    )
    .unwrap();
    let conv = crate::fx::convert(c, 90000, "HKD", "BRL", "2026-10-14")
        .unwrap()
        .unwrap();
    assert_eq!(conv.amount, 63000);
    assert_eq!(conv.source.as_deref(), Some("ecb_ref × bcb_ptax_venda"));
}

#[test]
fn plan_follows_reference_country() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    let today = d("2026-10-14");
    // Brazil: exactly the usual series (BCB, FRED, Yahoo and the IPCA by IBGE group).
    let br = plan(c, today).unwrap();
    assert!(br.series.iter().all(|i| {
        ["bcb_sgs:", "fred:", "yahoo:", "ibge_sidra:"]
            .iter()
            .any(|p| i.source.starts_with(p))
    }));
    let legacy: i64 = c
        .query_row(
            "SELECT count(*) FROM index_series WHERE source LIKE 'bcb_sgs:%' OR source LIKE 'fred:%' OR source LIKE 'yahoo:%' OR source LIKE 'ibge_sidra:%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(br.series.len() as i64, legacy);

    crate::indices::catalog::set_reference_country(c, Some("PT")).unwrap();
    let pt = plan(c, today).unwrap();
    let ids: Vec<&str> = pt.series.iter().map(|i| i.series_id.as_str()).collect();
    for id in ["ipca", "cdi", "hicp_pt", "wb_cpi_pt", "estr", "fx_eur_usd"] {
        assert!(ids.contains(&id), "{id} not in the plan: {ids:?}");
    }
    assert!(!ids.contains(&"cpi_jp"));
    let hicp = pt
        .series
        .iter()
        .find(|i| i.series_id == "hicp_pt")
        .unwrap()
        .clone();
    let wb = pt
        .series
        .iter()
        .find(|i| i.series_id == "wb_cpi_pt")
        .unwrap()
        .clone();
    let fx = pt
        .series
        .iter()
        .find(|i| i.series_id == "fx_eur_usd")
        .unwrap()
        .clone();
    let estr = pt
        .series
        .iter()
        .find(|i| i.series_id == "estr")
        .unwrap()
        .clone();

    let fetched = Fetched {
        marked: vec![
            (
                hicp.clone(),
                Ok(vec![
                    (d("2026-08-01"), dec!(104.07), false),
                    (d("2026-09-01"), dec!(105.08), false),
                ]),
            ),
            (wb, Ok(vec![(d("2025-07-01"), dec!(150), true)])),
            (fx, Ok(vec![(d("2026-10-13"), dec!(1.1188), false)])),
            (estr, Err("BCE fora do ar".into())),
        ],
        ..Default::default()
    };
    let r = apply(c, &fetched, today).unwrap();
    assert!(!r.ok);
    let wbr = r
        .series
        .iter()
        .find(|s| s.series_id == "wb_cpi_pt")
        .unwrap();
    assert_eq!(
        wbr.last_date.as_deref(),
        Some("2025-07-01"),
        "estimated only"
    );
    assert!(crate::indices::points(c, "wb_cpi_pt", d("2025-01-01"), today).unwrap()[0].estimated);
    // Exchange rates mirrored for conversions outside the real.
    let conv = crate::fx::convert(c, 10000, "EUR", "USD", "2026-10-14")
        .unwrap()
        .unwrap();
    assert_eq!(conv.amount, 11188);
    // Provider status: ECB with an error (€STR), Eurostat out of use.
    let st = crate::indices::api::providers_status(c).unwrap();
    let ecb = st.iter().find(|p| p.info.id == DataProvider::Ecb).unwrap();
    assert_eq!(ecb.status, "error");
    assert!(ecb.error.as_deref().unwrap().contains("BCE fora do ar"));
    assert_eq!(ecb.last_date.as_deref(), Some("2026-10-13"));
    let es = st
        .iter()
        .find(|p| p.info.id == DataProvider::Eurostat)
        .unwrap();
    assert_eq!(es.status, "idle");
    // Monthly series from the new providers are always downloaded whole; daily ones stay.
    let p2 = plan(c, today).unwrap();
    let h2 = p2.series.iter().find(|i| i.series_id == "hicp_pt").unwrap();
    assert_eq!(h2.from, d(MONTHLY_START));
    let f2 = p2
        .series
        .iter()
        .find(|i| i.series_id == "fx_eur_usd")
        .unwrap();
    assert_eq!(f2.from, d("2026-10-14"));
    // The new €STR collection clears the error.
    let ok = Fetched {
        marked: vec![(
            p2.series
                .iter()
                .find(|i| i.series_id == "estr")
                .unwrap()
                .clone(),
            Ok(vec![(d("2026-10-13"), dec!(2.439), false)]),
        )],
        ..Default::default()
    };
    apply(c, &ok, today).unwrap();
    let st = crate::indices::api::providers_status(c).unwrap();
    assert_eq!(
        st.iter()
            .find(|p| p.info.id == DataProvider::Ecb)
            .unwrap()
            .status,
        "ok"
    );
}

/// Real collection of some countries' series (without the usual ones) and the deflator:
/// `cargo test -p treasury-core -- --ignored live_country_sync --nocapture`.
#[test]
#[ignore = "usa a rede"]
fn live_country_sync() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    let today = today_local();
    let only = std::env::var("TREASURY_LIVE_COUNTRIES").unwrap_or_default();
    for country in ["PT", "PL", "JP", "CA", "GB", "NZ", "US", "AR"] {
        if !only.is_empty() && !only.split(',').any(|c| c == country) {
            continue;
        }
        crate::indices::catalog::set_reference_country(c, Some(country)).unwrap();
        let mut p = plan(c, today).unwrap();
        p.series
            .retain(|i| DataProvider::of_source(&i.source).is_some_and(|(pr, _)| !pr.is_legacy()));
        p.fx.clear();
        let f = fetch(&p);
        let r = apply(c, &f, today).unwrap();
        for s in &r.series {
            println!(
                "{country} {:<14} {:>5} novos, até {:?} {}",
                s.series_id,
                s.written,
                s.last_date,
                s.error.as_deref().unwrap_or("")
            );
        }
        let f12 = crate::indices::deflator_factor(
            c,
            crate::indices::Deflator::Country,
            add_months(today, -12),
            today,
        )
        .unwrap();
        println!("{country}: inflação 12 meses = {f12:?}");
        // Argentina: the World Bank did not publish 2025 and the projection stops at 24 months.
        assert!(
            f12.is_some() || country == "AR",
            "{country} has no deflator"
        );
    }
}

#[test]
#[ignore = "usa a rede: cargo test -- --ignored live_fetch"]
fn live_fetch() {
    let today = today_local();
    let p = Plan {
        series: vec![PlanItem {
            series_id: "ipca".into(),
            source: "bcb_sgs:433".into(),
            from: add_months(today, -6),
            to: today,
        }],
        fx: vec![FxPlan {
            currency: "USD".into(),
            from: add_months(today, -1),
            to: today,
        }],
        ipca_last_official: None,
        fred_api_key: None,
        focus: true,
    };
    let f = fetch(&p);
    assert!(f.series[0].1.as_ref().unwrap().len() >= 4);
    assert!(!f.fx[0].1.as_ref().unwrap().is_empty());
    assert!(!f.focus.unwrap().is_empty());
}
