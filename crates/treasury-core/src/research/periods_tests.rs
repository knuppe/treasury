use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn f(item: &str, pt: PeriodType, start: &str, end: &str, v: Decimal, doc: &str) -> Fact {
    Fact {
        item: item.into(),
        period_type: pt,
        start: (!start.is_empty()).then(|| d(start)),
        end: d(end),
        value: v,
        currency: "BRL".into(),
        source: "cvm".into(),
        document: doc.into(),
        priority: 2,
    }
}

#[test]
fn ltm_from_dfp_and_itr() {
    let r = items::REVENUE;
    let facts = vec![
        f(
            r,
            PeriodType::Annual,
            "2025-01-01",
            "2025-12-31",
            dec!(1000),
            "DFP 2025",
        ),
        f(
            r,
            PeriodType::Ytd,
            "2026-01-01",
            "2026-06-30",
            dec!(600),
            "ITR 2T26",
        ),
        f(
            r,
            PeriodType::Ytd,
            "2025-01-01",
            "2025-06-30",
            dec!(450),
            "ITR 2T26 comparativo",
        ),
        f(
            r,
            PeriodType::Ytd,
            "2026-01-01",
            "2026-03-31",
            dec!(280),
            "ITR 1T26",
        ),
        f(
            r,
            PeriodType::Ytd,
            "2025-01-01",
            "2025-03-31",
            dec!(200),
            "ITR 1T25",
        ),
        f(
            r,
            PeriodType::Ytd,
            "2025-01-01",
            "2025-09-30",
            dec!(720),
            "ITR 3T25",
        ),
    ];
    assert_eq!(
        reference_date(&facts),
        Some(d("2026-06-30")),
        "no profit, falls back to revenue"
    );
    let ltm = ltm_at(&facts, r, d("2026-06-30")).unwrap();
    // 1000 + 600 − 450 = 1150
    assert_eq!(ltm.value, dec!(1150));
    assert_eq!(ltm.period_type, PeriodType::Ltm);
    assert_eq!(ltm.start, Some(d("2025-07-01")));
    assert!(ltm.document.contains("DFP 2025") && ltm.document.contains("ITR 2T26"));
    // Fiscal year end: LTM is the fiscal year itself.
    assert_eq!(
        ltm_at(&facts, r, d("2025-12-31")).unwrap().value,
        dec!(1000)
    );
    // Without the comparative, there is no LTM.
    assert!(ltm_at(&facts[..2], r, d("2026-06-30")).is_none());

    let q = quarterly(&facts, r);
    let labels: Vec<(&str, Decimal)> = q.iter().map(|q| (q.label.as_str(), q.value)).collect();
    assert_eq!(
        labels,
        vec![
            ("1T25", dec!(200)),
            ("2T25", dec!(250)),
            ("3T25", dec!(270)),
            ("4T25", dec!(280)),
            ("1T26", dec!(280)),
            ("2T26", dec!(320)),
        ]
    );
}

#[test]
fn compute_ltm_uses_latest_reference() {
    let n = items::NET_INCOME;
    let facts = vec![
        f(
            n,
            PeriodType::Annual,
            "2025-01-01",
            "2025-12-31",
            dec!(100),
            "DFP",
        ),
        f(
            n,
            PeriodType::Ytd,
            "2026-01-01",
            "2026-03-31",
            dec!(30),
            "ITR",
        ),
        f(
            n,
            PeriodType::Ytd,
            "2025-01-01",
            "2025-03-31",
            dec!(20),
            "ITR",
        ),
        f(
            items::CFO,
            PeriodType::Annual,
            "2025-01-01",
            "2025-12-31",
            dec!(90),
            "DFP",
        ),
        f(
            items::EQUITY,
            PeriodType::Instant,
            "",
            "2026-03-31",
            dec!(500),
            "ITR",
        ),
    ];
    let ltm = compute_ltm(&facts);
    assert_eq!(ltm.len(), 2);
    let ni = ltm.iter().find(|f| f.item == n).unwrap();
    assert_eq!((ni.value, ni.end), (dec!(110), d("2026-03-31")));
    // The CFO with no ITR keeps the last fiscal year.
    let cfo = ltm.iter().find(|f| f.item == items::CFO).unwrap();
    assert_eq!((cfo.value, cfo.end), (dec!(90), d("2025-12-31")));
    assert!(cfo.document.starts_with("último exercício"));
    // An old fiscal year (item that stopped being reported) does not become LTM.
    let mut old = facts.clone();
    old.push(f(
        items::DIVIDENDS_DECLARED,
        PeriodType::Annual,
        "2018-01-01",
        "2018-12-31",
        dec!(5),
        "DFP 2018",
    ));
    assert!(
        compute_ltm(&old)
            .iter()
            .all(|f| f.item != items::DIVIDENDS_DECLARED)
    );
    assert_eq!(
        instant_at(&facts, items::EQUITY, d("2026-10-01"))
            .unwrap()
            .value,
        dec!(500)
    );
}

#[test]
fn cagr_needs_positive_ends() {
    let g = cagr(dec!(100), dec!(161.051), 5).unwrap();
    assert!((g - 0.10).abs() < 1e-9);
    assert!(cagr(dec!(-1), dec!(10), 5).is_none());
    assert!(cagr(dec!(10), dec!(0), 5).is_none());
}
