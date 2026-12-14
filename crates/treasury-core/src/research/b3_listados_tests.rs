use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

fn known(list: &[(&str, Option<&str>)]) -> Vec<Known> {
    list.iter()
        .map(|(t, k)| Known {
            ticker: t.to_string(),
            share_kind: k.map(str::to_string),
        })
        .collect()
}

#[test]
fn urls_are_base64_json_without_slashes() {
    let u = company_url("PETR");
    let arg = u.rsplit('/').next().unwrap();
    let json = base64::engine::general_purpose::STANDARD
        .decode(arg)
        .unwrap();
    assert_eq!(
        String::from_utf8(json).unwrap(),
        r#"{"issuingCompany":"PETR","language":"pt-br"}"#
    );
    assert!(u.starts_with(
        "https://sistemaswebb3-listados.b3.com.br/listedCompaniesProxy/CompanyCall/GetListedSupplementCompany/"
    ));
    // Name with an accent and characters that would generate "/" or "+" in base64.
    for name in ["SÃO MARTINHO", "A?B>C~D", "PETROBRAS"] {
        let u = cash_url(name, 2);
        let arg = u.rsplit('/').next().unwrap();
        assert!(!arg.contains('+'), "{u}");
        let back: serde_json::Value = serde_json::from_slice(
            &base64::engine::general_purpose::STANDARD
                .decode(arg)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(back["tradingName"], name);
        assert_eq!(back["pageSize"], 120);
        assert_eq!(back["pageNumber"], 2);
    }
    let f = fund_url("HGLG");
    let back = base64::engine::general_purpose::STANDARD
        .decode(f.rsplit('/').next().unwrap())
        .unwrap();
    assert_eq!(
        String::from_utf8(back).unwrap(),
        r#"{"cnpj":"0","identifierFund":"HGLG","typeFund":7}"#
    );
}

#[test]
fn reads_capital_shares_and_completes_the_registry() {
    let json = r#"[{"code":"VALE","tradingName":"VALE","totalNumberShares":"4.439.159.764",
            "numberCommonShares":"4.439.159.764","numberPreferredShares":"0","cashDividends":[],"stockDividends":[]}]"#;
    let s = parse_company(json.as_bytes()).unwrap().unwrap();
    assert_eq!(
        s.shares,
        Some(CapitalShares {
            total: Decimal::from(4_439_159_764u64),
            on: Decimal::from(4_439_159_764u64),
            pn: Decimal::ZERO,
        })
    );
    // Without the totals (older answers): none.
    let s = parse_company(br#"[{"code":"PETR","cashDividends":[]}]"#)
        .unwrap()
        .unwrap();
    assert_eq!(s.shares, None);
    // BTG: the FCA had "000000" as the code; the B3 registry lists the three classes.
    let detail = crate::assets::lookup::B3Detail {
        isins: vec![
            ("BPAC3".into(), "BRBPACACNOR7".into()),
            ("BPAC5".into(), "BRBPACACNPA0".into()),
            ("BPAC11".into(), "BRBPACUNT006".into()),
            ("BPAC11".into(), "BRBPACUNT006".into()),
        ],
        ..Default::default()
    };
    let secs = detail_securities("30306294000145", &detail, Some("1 ON E 2 PNA"));
    let kinds: Vec<(&str, Option<&str>, Option<&str>)> = secs
        .iter()
        .map(|s| {
            (
                s.ticker.as_str(),
                s.share_kind.as_deref(),
                s.unit_composition.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("BPAC3", Some("ON"), None),
            ("BPAC5", Some("PN"), None),
            ("BPAC11", Some("UNIT"), Some("1 ON E 2 PNA")),
        ]
    );
    assert!(secs.iter().all(|s| s.active && s.source == "b3_detail"));
}

#[test]
fn parses_company_fund_and_history() {
    let s = parse_company(fixtures::COMPANY_PETR.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(s.code, "PETR");
    assert_eq!(s.trading_name.as_deref(), Some("PETROBRAS"));
    assert_eq!(s.cash.len(), 7);
    assert_eq!(s.cash[0].value, dec!(0.47156696));
    assert_eq!(s.cash[0].ex_date, d("2026-08-21"));
    assert_eq!(s.cash[0].pay_date, Some(d("2026-12-21")));
    assert_eq!(s.cash[0].approved_on, Some(d("2026-08-06")));
    assert_eq!(s.stock.len(), 1);
    assert_eq!(s.stock[0].factor, dec!(100));
    assert_eq!(parse_company(b"[]").unwrap(), None);
    assert!(parse_company(b"<html>").is_err());

    let f = parse_fund(fixtures::FUND_HGLG.as_bytes()).unwrap().unwrap();
    assert_eq!(f.code, "HGLG");
    assert_eq!(f.trading_name.as_deref(), Some("FII HGLG PAX"));
    assert_eq!(f.cash.len(), 4);
    assert_eq!(parse_fund(b"null").unwrap(), None);

    let page = fixtures::cash_page(
        3,
        &[
            ("ON", "JRS CAP PROPRIO", "21/08/2026", "0,67407131"),
            ("UNT", "DIVIDENDO", "15/05/2026", "1.234,5"),
        ],
    );
    let p = parse_cash_page(page.as_bytes()).unwrap();
    assert_eq!(p.total_pages, 3);
    assert_eq!(p.rows.len(), 2);
    assert_eq!(p.rows[1].value, dec!(1234.5));
    assert_eq!(p.rows[1].share, "UNT");
    assert_eq!(p.rows[0].pay_date, None);
    // Page too large: the API returns everything null.
    let empty = parse_cash_page(
        br#"{"page":{"pageNumber":1,"pageSize":500,"totalRecords":null,"totalPages":null},"results":[]}"#,
    )
    .unwrap();
    assert_eq!(empty, CashPage::default());
    assert_eq!(parse_br_date("31/12/9999"), None);
    assert_eq!(parse_num("205.431.960.490,52"), Some(dec!(205431960490.52)));
}

#[test]
fn kinds_and_multipliers() {
    assert_eq!(cash_kind("JRS CAP PROPRIO", false), "jcp");
    assert_eq!(cash_kind("DIVIDENDO", false), "dividend");
    assert_eq!(cash_kind("RENDIMENTO", true), "fii_income");
    assert_eq!(cash_kind("RENDIMENTO", false), "other");
    assert_eq!(cash_kind("AMORTIZACAO", true), "amortization");
    assert_eq!(cash_kind("RESTITUICAO CAPITAL", false), "amortization");
    assert_eq!(stock_kind("DESDOBRAMENTO"), "split");
    assert_eq!(stock_kind("GRUPAMENTO"), "reverse_split");
    assert_eq!(stock_kind("BONIFICACAO"), "bonus");
    assert_eq!(multiplier("split", dec!(100)), Some(dec!(2)));
    assert_eq!(multiplier("split", dec!(900)), Some(dec!(10)));
    assert_eq!(multiplier("bonus", dec!(5)), Some(dec!(1.05)));
    assert_eq!(multiplier("reverse_split", dec!(0.1)), Some(dec!(0.1)));
    assert_eq!(multiplier("other", dec!(3)), None);
}

#[test]
fn maps_share_types_to_tickers() {
    let k = known(&[
        ("TAEE3", Some("ON")),
        ("TAEE4", Some("PN")),
        ("TAEE11", Some("UNIT")),
        ("USIM5", Some("PN")),
        ("USIM3", Some("ON")),
        ("BBDC4", None),
        ("ABCD3", Some("ON")),
        ("XPTO11", Some("CTF")),
    ]);
    assert_eq!(share_class("BRTAEECDAM10"), Some("UNT"));
    assert_eq!(share_class("BRPETRACNOR9"), Some("ON"));
    assert_eq!(share_class("BRUSIMACNPA6"), Some("PNA"));
    assert_eq!(share_class("BRHGLGR26M17"), None, "subscription receipt");
    assert_eq!(share_class("BRPETRDBS036"), None, "debenture");
    assert_eq!(ticker_for("TAEE", "ON", &k).as_deref(), Some("TAEE3"));
    assert_eq!(ticker_for("TAEE", "PN", &k).as_deref(), Some("TAEE4"));
    assert_eq!(ticker_for("TAEE", "UNT", &k).as_deref(), Some("TAEE11"));
    assert_eq!(
        ticker_for("TAEE", "BRTAEECDAM10", &k).as_deref(),
        Some("TAEE11")
    );
    assert_eq!(ticker_for("USIM", "PNA", &k).as_deref(), Some("USIM5"));
    assert_eq!(ticker_for("USIM", "PN", &k), None, "USIM4 does not exist");
    assert_eq!(ticker_for("USIM", "PNB", &k), None);
    assert_eq!(
        ticker_for("BBDC", "BRBBDCACNPR8", &k).as_deref(),
        Some("BBDC4")
    );
    assert_eq!(
        ticker_for("XPTO", "BRXPTOCTF001", &k).as_deref(),
        Some("XPTO11")
    );
    assert_eq!(ticker_for("NADA", "ON", &k), None);
    assert_eq!(code_of("PETR4").as_deref(), Some("PETR"));
    assert_eq!(code_of("TAEE11").as_deref(), Some("TAEE"));
    assert_eq!(code_of("B3SA3").as_deref(), Some("B3SA"));
    assert_eq!(code_of("AAPL"), None);
    assert_eq!(code_of("PETR4F"), None);

    let s = parse_company(fixtures::COMPANY_PETR.as_bytes())
        .unwrap()
        .unwrap();
    let k = known(&[("PETR3", Some("ON")), ("PETR4", Some("PN"))]);
    let rows = map_cash("PETR", &s.cash, &k, false);
    assert_eq!(rows.len(), 6, "the debenture is left out");
    assert_eq!(rows[2].ticker, "PETR4");
    assert_eq!(rows[5].kind, "other");
    let ev = map_stock("PETR", &s.stock, &k);
    assert_eq!(ev[0].ticker, "PETR3");
    assert_eq!(ev[0].kind, "split");
}

#[test]
fn rolling_plan_registered_first_then_oldest_with_daily_budget() {
    let now = Utc::now();
    let ago = |h: i64| now - chrono::Duration::hours(h);
    let t = |code: &str, reg: bool| Target {
        code: code.into(),
        fund: false,
        registered: reg,
    };
    let targets = vec![
        t("PETR", true),
        t("ITUB", true),
        t("AAAA", false),
        t("BBBB", false),
        t("CCCC", false),
        t("DDDD", false),
        t("EEEE", false),
        t("FFFF", false),
    ];
    let mut log = HashMap::new();
    let put = |log: &mut HashMap<String, LogEntry>, k: &str, h: i64, st: &str| {
        log.insert(
            format!("cia:{k}"),
            LogEntry {
                at: ago(h),
                status: st.into(),
            },
        );
    };
    put(&mut log, "PETR", 2, "ok"); // registered, queried recently
    put(&mut log, "ITUB", 21, "ok"); // registered, overdue
    put(&mut log, "AAAA", 100, "ok");
    put(&mut log, "BBBB", 30, "ok");
    put(&mut log, "CCCC", 30, "error"); // error over a day ago: tries again
    put(&mut log, "DDDD", 30, "not_found"); // non-existent: only after a week
    // EEEE and FFFF never queried.
    let codes = |v: Vec<Target>| v.into_iter().map(|t| t.code).collect::<Vec<_>>();
    assert_eq!(
        codes(plan_batch(&targets, &log, now, 3, false)),
        vec!["ITUB", "EEEE", "FFFF", "AAAA"]
    );
    assert_eq!(
        codes(plan_batch(&targets, &log, now, 10, false)),
        vec!["ITUB", "EEEE", "FFFF", "AAAA", "BBBB", "CCCC"]
    );
    assert_eq!(
        codes(plan_batch(&targets, &log, now, 0, true)),
        vec!["ITUB", "PETR"],
        "forced: all registered"
    );
    // The day's batch already used: two universe queries in the last 20 h.
    put(&mut log, "EEEE", 1, "ok");
    put(&mut log, "FFFF", 1, "ok");
    assert_eq!(
        codes(plan_batch(&targets, &log, now, 3, false)),
        vec!["ITUB", "AAAA"]
    );
    assert_eq!(default_batch(300), 60);
    assert_eq!(default_batch(600), 86);
    // History: registered only, once (error, after a day).
    assert!(history_due(&t("ITUB", true), &log, now));
    assert!(!history_due(&t("AAAA", false), &log, now));
    log.insert(
        "hist:ITUB".into(),
        LogEntry {
            at: ago(2),
            status: "error".into(),
        },
    );
    assert!(!history_due(&t("ITUB", true), &log, now));
    log.insert(
        "hist:ITUB".into(),
        LogEntry {
            at: ago(200),
            status: "ok".into(),
        },
    );
    assert!(!history_due(&t("ITUB", true), &log, now));
}
