use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn parses_tickers() {
    let m = parse_company_tickers(
        br#"{"0":{"cik_str":320193,"ticker":"AAPL","title":"Apple Inc."},"1":{"cik_str":1067983,"ticker":"BRK-B","title":"Berkshire"}}"#,
    )
    .unwrap();
    assert_eq!(m["AAPL"].cik, 320193);
    assert_eq!(m[&normalize_ticker("brk.b")].cik, 1067983);
    assert_eq!(
        facts_url(320193),
        "https://data.sec.gov/api/xbrl/companyfacts/CIK0000320193.json"
    );
    assert!(parse_company_tickers(b"[]").is_err());
}

#[test]
fn parses_companyfacts_with_candidates_and_dedup() {
    let (name, facts) = parse_companyfacts(&fixtures::companyfacts()).unwrap();
    assert_eq!(name, "Example Corp");
    let get = |item: &str, pt: PeriodType, end: &str| {
        facts
            .iter()
            .find(|f| f.item == item && f.period_type == pt && f.end == d(end))
            .map(|f| f.value)
    };
    // 2023: `Revenues` comes first in the preference.
    assert_eq!(
        get(items::REVENUE, PeriodType::Annual, "2023-12-31"),
        Some(dec!(800))
    );
    assert_eq!(
        get(items::REVENUE, PeriodType::Annual, "2025-12-31"),
        Some(dec!(1200))
    );
    // 6-month cumulative, with the restated comparative (filed last).
    assert_eq!(
        get(items::REVENUE, PeriodType::Ytd, "2025-06-30"),
        Some(dec!(560))
    );
    // The standalone quarter (April–June) does not become cumulative.
    assert_eq!(
        facts
            .iter()
            .filter(|f| f.item == items::REVENUE && f.period_type == PeriodType::Ytd)
            .count(),
        2
    );
    assert_eq!(
        get(items::CAPEX, PeriodType::Annual, "2025-12-31"),
        Some(dec!(-90))
    );
    assert_eq!(
        get(items::GROSS_DEBT, PeriodType::Instant, "2026-06-30"),
        Some(dec!(560))
    );
    assert_eq!(
        get(items::CASH, PeriodType::Instant, "2026-06-30"),
        Some(dec!(320))
    );
    assert_eq!(
        get(items::SHARES, PeriodType::Instant, "2026-07-20"),
        Some(dec!(100))
    );
    assert_eq!(
        get(items::DPS_DECLARED, PeriodType::Annual, "2025-12-31"),
        Some(dec!(1.04))
    );
    let ltm = super::super::periods::ltm_at(&facts, items::REVENUE, d("2026-06-30")).unwrap();
    assert_eq!(ltm.value, dec!(1340), "1200 + 700 − 560");
    assert!(facts.iter().all(|f| f.source == "sec_companyfacts"));
    assert!(
        facts
            .iter()
            .find(|f| f.item == items::SHARES)
            .unwrap()
            .currency
            == "shares"
    );
}

#[test]
fn company_without_any_debt_concept_gets_zero_gross_debt() {
    let row = |end: &str, val: &str| {
        format!(
            "{{\"end\":\"{end}\",\"val\":{val},\"accn\":\"0000000001-26\",\"fy\":2026,\"fp\":\"Q2\",\"form\":\"10-Q\",\"filed\":\"2026-08-01\"}}"
        )
    };
    let c = |name: &str, rows: Vec<String>| {
        format!(
            "\"{name}\":{{\"label\":\"x\",\"description\":\"x\",\"units\":{{\"USD\":[{}]}}}}",
            rows.join(",")
        )
    };
    let gaap = [
        c(
            "CashAndCashEquivalentsAtCarryingValue",
            vec![row("2026-06-30", "300"), row("2025-12-31", "250")],
        ),
        // Liability on only one of the dates: the other has no debt (zero cannot be asserted).
        c("Liabilities", vec![row("2026-06-30", "120")]),
    ];
    let body = format!(
        "{{\"cik\":1,\"entityName\":\"Sem Dívida\",\"facts\":{{\"us-gaap\":{{{}}}}}}}",
        gaap.join(",")
    );
    let (_, facts) = parse_companyfacts(body.as_bytes()).unwrap();
    let debt: Vec<_> = facts
        .iter()
        .filter(|f| f.item == items::GROSS_DEBT)
        .map(|f| (f.end, f.value))
        .collect();
    assert_eq!(debt, vec![(d("2026-06-30"), dec!(0))]);
}
