use super::*;

const SAMPLE: &str = r#"{"results":[{"symbol":"PETR4","regularMarketPrice":50.0,"priceEarnings":5.0,
      "financialData":{"totalCash":100,"ebitda":200,"totalDebt":500,"currentRatio":0.85,"returnOnAssets":0.1,
        "returnOnEquity":0.277,"freeCashflow":105,"totalRevenue":548,"operatingMargins":0.34,"profitMargins":0.24},
      "defaultKeyStatistics":{"priceToBook":1.53,"enterpriseToEbitda":4.98},
      "dividendsData":{"cashDividends":[
        {"rate":2.0,"label":"DIVIDENDO","exDate":"2026-08-24T03:00:00.000Z"},
        {"rate":1.5,"label":"JCP","exDate":"2026-03-01T03:00:00.000Z"},
        {"rate":9.0,"label":"DIVIDENDO","exDate":"2025-01-02T03:00:00.000Z"}]}}]}"#;

#[test]
fn parses_quote_with_modules_and_dividends() {
    let s = parse("petr4", SAMPLE.as_bytes(), "2026-10-16T00:00:00Z").unwrap();
    assert_eq!(s.ticker, "PETR4");
    let m = |k: &str| s.metrics[k];
    assert!((m("roe") - 0.277).abs() < 1e-12);
    assert!((m("net_debt_ebitda") - 2.0).abs() < 1e-12);
    assert!((m("earnings_to_price") - 0.2).abs() < 1e-12);
    assert!((m("fcf_margin") - 105.0 / 548.0).abs() < 1e-12);
    // DY: dividends of the 12 months up to the last one (2.0 + 1.5) ÷ 50.
    assert!((m("dy") - 0.07).abs() < 1e-12);
    assert_eq!(s.dividends.len(), 3);
    assert!(parse("X", br#"{"message":"token invalido"}"#, "t").is_err());
}

#[test]
fn usage_quote_and_renames() {
    let u = parse_usage(
        br#"{"usage":{"planName":"Free","planLimit":15000,"currentUsage":1248,"remainingUsage":13752,
                "usageWindow":{"type":"billing-cycle","start":"2026-10-01T00:00:00.000Z","end":"2026-11-01T00:00:00.000Z"}},
                "requestedAt":"x","took":1}"#,
    )
    .unwrap();
    assert_eq!(u.plan.as_deref(), Some("free"));
    assert_eq!((u.limit, u.current), (Some(15000), 1248));
    assert!(parse_usage(br#"{"error":true,"message":"Token invalido"}"#).is_err());
    // Quote: the date is the trading day in B3's time zone (04:42 UTC = 01:42 in Brasília).
    let q = parse_quote_v2(
        br#"{"results":[{"symbol":"PETR4","data":{"currency":"BRL","regularMarketPrice":57.75,
                "regularMarketTime":"2026-10-22T04:42:09.000Z"}}]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!(q.date, NaiveDate::from_ymd_opt(2026, 10, 22).unwrap());
    assert_eq!(q.price, 57.75);
    let q = parse_quote_v2(
        br#"{"results":[{"symbol":"X","data":{"regularMarketPrice":10.0,
            "regularMarketTime":"2026-10-22T02:00:00.000Z"}}]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!(q.date, NaiveDate::from_ymd_opt(2026, 10, 21).unwrap());
    assert!(parse_quote_v2(br#"{"results":[]}"#).unwrap().is_none());
    let r = parse_resolve(
        br#"{"results":[{"requestedSymbol":"ELET3","symbol":"AXIA3","changed":true,"status":"renamed","effectiveDate":"2025-11-10"},
              {"requestedSymbol":"TAEE11","symbol":"TAEE11","changed":false,"status":"active","effectiveDate":null}]}"#,
    )
    .unwrap();
    assert_eq!(
        r,
        vec![Renamed {
            from: "ELET3".into(),
            to: "AXIA3".into(),
            effective: Some("2025-11-10".into())
        }]
    );
    assert!(resolve_url(&["elet3".into(), "TAEE11".into()]).ends_with("symbols=ELET3,TAEE11"));
}

#[test]
fn plan_and_budget() {
    let mut s = BrapiState::default();
    assert_eq!(s.quota(), FREE_QUOTA);
    assert!(!s.paid());
    assert!(s.stale(chrono::Utc::now()));
    s.plan = Some("startup".into());
    s.plan_limit = Some(150_000);
    s.used = 100;
    s.since_check = 5;
    s.checked_at = Some(chrono::Utc::now().to_rfc3339());
    assert!(s.paid());
    assert_eq!(s.used_now(), 105);
    assert!(!s.stale(chrono::Utc::now()));
    // Window of the renewed quota: reads again.
    s.window_end = Some((chrono::Utc::now() - chrono::Duration::minutes(1)).to_rfc3339());
    assert!(s.stale(chrono::Utc::now()));
}
