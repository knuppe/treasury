use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

fn fact(item: &str, pt: PeriodType, end: &str, v: Decimal) -> Fact {
    Fact {
        item: item.into(),
        period_type: pt,
        start: None,
        end: d(end),
        value: v,
        currency: "BRL".into(),
        source: "cvm_fii_trimestral".into(),
        document: format!("Informe trimestral FII {end} v1"),
        priority: 2,
    }
}

/// Four quarters of an invented fund: rent 1000, interest 100, expenses −200, result 900,
/// declared 850; the last quarter also sold a property with a gain of 400.
fn facts() -> Vec<Fact> {
    let mut v = vec![];
    for end in ["2025-12-31", "2026-03-31", "2026-06-30", "2026-09-30"] {
        let sale = end == "2026-09-30";
        let q = |item: &str, x: Decimal| fact(item, PeriodType::Quarter, end, x);
        v.push(q(items::FII_RENT_REVENUE, dec!(1000)));
        v.push(q(items::FII_SECURITIES_INCOME, dec!(100)));
        v.push(q(items::FII_EXPENSES, dec!(-200)));
        v.push(q(items::FII_FEES_PAID, dec!(-120.5)));
        v.push(q(
            items::FII_RECURRING_RESULT,
            if sale { dec!(1300) } else { dec!(900) },
        ));
        v.push(q(items::FII_DECLARED_INCOME, dec!(850)));
        if sale {
            v.push(q(items::FII_SALES_RESULT, dec!(400)));
        }
    }
    let mut m = fact(
        items::FII_SHARES,
        PeriodType::Month,
        "2026-10-31",
        dec!(1000),
    );
    m.document = "Informe mensal FII 2026-10 v1".into();
    v.push(m);
    v.push(fact(
        items::FII_ACQ_OBLIGATIONS,
        PeriodType::Month,
        "2026-10-31",
        dec!(12345.678),
    ));
    v
}

#[test]
fn lines_by_quarter_and_for_twelve_months() {
    let v = build(
        &facts(),
        &|e| Some(fmt_date(e + chrono::Duration::days(45))),
        d("2026-11-24"),
    );
    assert_eq!(v.quarters.len(), 4);
    let last = v.last_quarter.as_ref().unwrap();
    assert_eq!(
        (last.start.as_str(), last.end.as_str()),
        ("2026-07-01", "2026-09-30")
    );
    assert_eq!(last.filed_at.as_deref(), Some("2026-11-14"));
    assert_eq!(last.document, "Informe trimestral FII 2026-09-30 v1");
    let l = &last.lines;
    assert_eq!(l.result, Some(130_000));
    assert_eq!(l.sales_result, Some(40_000));
    assert_eq!(l.result_ex_sales, Some(90_000));
    assert_eq!(l.other, Some(0), "1300 − 1000 − 100 − 400 + 200");
    assert_eq!(l.fees_paid, Some(-12_050));
    assert_eq!(l.liquidity_income, None);
    assert_eq!(l.result_per_unit.as_deref(), Some("1.3"));
    assert_eq!(l.declared_per_unit.as_deref(), Some("0.85"));
    let y = v.last_12_months.as_ref().unwrap();
    assert_eq!(
        (y.from.as_str(), y.to.as_str()),
        ("2025-10-01", "2026-09-30")
    );
    assert_eq!(y.lines.result, Some(400_000));
    assert_eq!(y.lines.sales_result, Some(40_000), "only one quarter sold");
    assert_eq!(y.lines.result_ex_sales, Some(360_000));
    assert_eq!(y.lines.declared_income, Some(340_000));
    assert_eq!(y.lines.rent_revenue, Some(400_000));
    assert_eq!(y.lines.liquidity_income, None, "never reported");
    // Same coverage as the score: 4000 ÷ 3400; without the sale 3600 ÷ 3400.
    let c = v.coverage.as_ref().unwrap();
    assert!((c.value - 4000.0 / 3400.0).abs() < 1e-9);
    assert!((c.ex_sales.unwrap() - 3600.0 / 3400.0).abs() < 1e-9);
    assert_eq!(c.period_end, "2026-09-30");
    assert_eq!(
        v.acquisition_obligations
            .as_ref()
            .map(|a| (a.amount, a.month.as_str())),
        Some((1_234_568, "2026-10-31"))
    );
    assert_eq!(v.units.as_deref(), Some("1000"));
    assert_eq!(v.data_date.as_deref(), Some("2026-09-30"));
    assert!(
        v.source_url
            .as_deref()
            .unwrap()
            .ends_with("inf_trimestral_fii_2026.zip")
    );
    // 400 of 4000 = 10%: not above the threshold, no note about sales.
    assert_eq!(v.notes.len(), 2);
}

#[test]
fn a_gap_in_the_quarters_means_no_twelve_months() {
    let f: Vec<Fact> = facts()
        .into_iter()
        .filter(|f| f.end != d("2026-03-31"))
        .collect();
    let v = build(&f, &|_| None, d("2026-11-24"));
    assert_eq!(v.quarters.len(), 3);
    assert!(v.last_12_months.is_none());
    assert!(v.coverage.is_none());
    assert_eq!(v.notes.len(), 3);
}

#[test]
fn material_sales_get_a_note() {
    let mut f = facts();
    for x in f.iter_mut().filter(|x| x.item == items::FII_SALES_RESULT) {
        x.value = dec!(800);
    }
    for x in f
        .iter_mut()
        .filter(|x| x.item == items::FII_RECURRING_RESULT && x.end == d("2026-09-30"))
    {
        x.value = dec!(1700);
    }
    let v = build(&f, &|_| None, d("2026-11-24"));
    assert_eq!(v.notes.len(), 3, "{:?}", v.notes);
    assert!(v.notes[1].contains("18%"), "{}", v.notes[1]);
}
