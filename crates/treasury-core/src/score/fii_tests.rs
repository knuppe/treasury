use super::*;
use rust_decimal::Decimal;

fn q(item: &str, end: &str, v: Decimal) -> Fact {
    Fact {
        item: item.into(),
        period_type: PeriodType::Instant,
        start: None,
        end: crate::time::parse_date(end).unwrap(),
        value: v,
        currency: "ratio".into(),
        source: "cvm_fii_trimestral".into(),
        document: format!("Informe trimestral FII {end} v1"),
        priority: 2,
    }
}

/// Quarterly report without revenue per property (like XPLG11's in 2026): vacancy and
/// delinquency and largest property by area; WALT from a year earlier is left out.
#[test]
fn quarterly_without_revenue_shares() {
    let facts = vec![
        q(keys::VACANCY_PHYS, "2026-06-30", Decimal::new(165, 3)),
        q(keys::DEFAULT_RATE_AREA, "2026-06-30", Decimal::ZERO),
        q(keys::PROPERTIES, "2026-06-30", Decimal::from(30)),
        q(keys::TOP_PROPERTY, "2026-06-30", Decimal::ZERO),
        q(keys::TOP_PROPERTY_AREA, "2026-06-30", Decimal::new(8, 2)),
        q(keys::WALT, "2025-06-30", Decimal::new(38, 1)),
    ];
    let o = fii_metrics(&FiiInput {
        facts: &facts,
        today: crate::time::parse_date("2026-10-27").unwrap(),
        pvp: None,
        dy: None,
        liquidity: None,
        cdi_12m: None,
        inflation: &|_, _| None,
    });
    let m = &o.metrics;
    let vac = &m["vacancy_financial"];
    assert_eq!(vac.value, Some(0.165));
    assert!(vac.note.as_deref().unwrap().contains("área"));
    assert_eq!(m["default_rate"].value, Some(0.0));
    assert_eq!(m["properties"].value, Some(30.0));
    let top = &m["top_property_share"];
    assert_eq!(top.value, Some(0.08));
    assert!(top.note.as_deref().unwrap().contains("área"));
    for k in ["walt_years", "top_tenant_share"] {
        assert!(m[k].value.is_none(), "{k}");
        assert!(
            m[k].missing.as_deref().unwrap().contains("30/06/2026"),
            "{k}"
        );
    }
}

/// WALT with most contracts above 36 months: the value keeps the 5-year premise and the
/// note gives the share and the minimum; a sale of assets in the coverage gets a note.
#[test]
fn walt_premise_and_sales_in_the_coverage_are_explained() {
    let quarter = |item: &str, end: &str, v: i64| Fact {
        period_type: PeriodType::Quarter,
        currency: "BRL".into(),
        ..q(item, end, Decimal::from(v))
    };
    let mut facts = vec![
        q(keys::WALT, "2026-09-30", Decimal::new(44, 1)),
        q(keys::LEASE_OVER_36M, "2026-09-30", Decimal::new(8, 1)),
        q(keys::WALT_MIN, "2026-09-30", Decimal::new(28, 1)),
    ];
    for end in ["2025-12-31", "2026-03-31", "2026-06-30", "2026-09-30"] {
        facts.push(quarter(keys::RECURRING, end, 1000));
        facts.push(quarter(keys::DECLARED, end, 900));
    }
    facts.push(quarter(keys::SALES, "2026-09-30", 600));
    let o = fii_metrics(&FiiInput {
        facts: &facts,
        today: crate::time::parse_date("2026-11-24").unwrap(),
        pvp: None,
        dy: None,
        liquidity: None,
        cdi_12m: None,
        inflation: &|_, _| None,
    });
    let w = &o.metrics["walt_years"];
    assert_eq!(w.value, Some(4.4));
    let note = w.note.as_deref().unwrap();
    assert!(note.contains("80%") && note.contains("2,80"), "{note}");
    let c = &o.metrics["income_coverage"];
    assert!((c.value.unwrap() - 4000.0 / 3600.0).abs() < 1e-9);
    let note = c.note.as_deref().unwrap();
    assert!(note.contains("15%") && note.contains("0,94"), "{note}");
}
