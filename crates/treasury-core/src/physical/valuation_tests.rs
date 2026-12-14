use super::*;
use rust_decimal::MathematicalOps;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn model(rule: Rule) -> Model {
    Model {
        currency: "BRL".into(),
        purchase_date: d("2024-01-01"),
        initial_cost: 50_000_000,
        capital: vec![],
        appraisals: vec![],
        rule,
        sale: None,
    }
}

fn table(pct: Decimal, from: (i32, u32), months: u32) -> IndexTable {
    let mut rates = vec![];
    let (mut y, mut m) = from;
    for _ in 0..months {
        rates.push(MonthlyRate {
            year: y,
            month: m,
            pct,
            estimated: false,
        });
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
    }
    IndexTable { rates }
}

#[test]
fn index_correction_of_cost_and_improvements() {
    // 1% a month for 12 months: factor 1.01^12.
    let mut m = model(Rule::Index {
        name: "IGP-M".into(),
        table: table(dec!(1), (2024, 1), 24),
    });
    let e = m.value_at(d("2025-01-01"));
    let f = dec!(1.01).powi(12);
    assert_eq!(e.value, inflation::adjust(50_000_000, f));
    assert_eq!(e.basis, ValueBasis::Automatic);
    assert!(e.estimated);
    assert!(e.formula.contains("IGP-M"), "{}", e.formula);
    // An improvement 6 months earlier corrects by 1.01^6 and goes into the cost.
    m.capital.push((d("2024-07-01"), 10_000_000));
    let e2 = m.value_at(d("2025-01-01"));
    assert_eq!(
        e2.value,
        inflation::adjust(50_000_000, f) + inflation::adjust(10_000_000, dec!(1.01).powi(6))
    );
    assert_eq!(m.cost_basis(d("2025-01-01")), 60_000_000);
    assert_eq!(m.cost_basis(d("2024-06-30")), 50_000_000);
}

#[test]
fn index_without_recent_months_is_estimated_with_note() {
    let m = model(Rule::Index {
        name: "INCC".into(),
        table: table(dec!(0.5), (2024, 1), 6),
    });
    let e = m.value_at(d("2025-01-01"));
    assert_eq!(e.value, inflation::adjust(50_000_000, dec!(1.005).powi(6)));
    assert!(e.estimated);
    assert!(e.formula.contains("publicado até 06/2024"), "{}", e.formula);
    // No data: stays at cost, estimated.
    let empty = model(Rule::Index {
        name: "INCC".into(),
        table: IndexTable::default(),
    });
    let e = empty.value_at(d("2025-01-01"));
    assert_eq!(e.value, 50_000_000);
    assert!(e.estimated && e.formula.contains("sem dados"));
}

#[test]
fn appraisal_anchors_the_estimate() {
    let mut m = model(Rule::Index {
        name: "IPCA".into(),
        table: table(dec!(1), (2024, 1), 24),
    });
    m.appraisals.push(Appraisal {
        date: d("2025-01-01"),
        value: 70_000_000,
        source: "laudo".into(),
    });
    let on = m.value_at(d("2025-01-01"));
    assert_eq!(on.value, 70_000_000);
    assert_eq!(on.basis, ValueBasis::Appraisal);
    assert!(!on.estimated);
    // After the appraisal, corrects from it.
    let after = m.value_at(d("2025-04-01"));
    assert_eq!(
        after.value,
        inflation::adjust(70_000_000, dec!(1.01).powi(3))
    );
    assert_eq!(after.anchor_value, 70_000_000);
    assert!(after.source.contains("laudo"));
    // Before the appraisal, the anchor is the cost.
    assert_eq!(m.value_at(d("2024-01-01")).value, 50_000_000);
    // No rule: the appraisal holds, and the later improvement goes in at cost (estimated).
    m.rule = Rule::Flat;
    m.capital.push((d("2025-02-01"), 5_000_000));
    let flat = m.value_at(d("2025-06-01"));
    assert_eq!(flat.value, 75_000_000);
    assert!(flat.estimated);
    assert!(flat.formula.contains("pelo custo"), "{}", flat.formula);
}

#[test]
fn vehicle_declining_balance() {
    let m = model(Rule::Declining {
        rate_pct: dec!(12),
        fipe: false,
    });
    // Two years (731 days) at 12% a year.
    let e = m.value_at(d("2026-01-01"));
    let years = Decimal::from(731) / dec!(365.25);
    let expected = inflation::adjust(50_000_000, pow_dec(dec!(0.88), years));
    assert_eq!(e.value, expected);
    assert!(
        (e.value - 38_720_000).abs() < 20_000,
        "≈ 0.88² × 500k: {}",
        e.value
    );
    assert!(e.formula.contains("12% a.a."), "{}", e.formula);
}

#[test]
fn straight_line_until_residual() {
    let m = model(Rule::StraightLine {
        life_years: 5,
        residual_pct: dec!(10),
    });
    let half = m.value_at(d("2026-07-02"));
    // 2.5 years of 5: loses 45% (half of 90%).
    assert!((half.value - 27_500_000).abs() < 10_000, "{}", half.value);
    let end = m.value_at(d("2035-01-01"));
    assert_eq!(end.value, 5_000_000, "stops at the residual");
}

#[test]
fn flat_without_appraisal_is_cost_and_sale_zeroes() {
    let mut m = model(Rule::Flat);
    let e = m.value_at(d("2025-01-01"));
    assert_eq!(e.basis, ValueBasis::Cost);
    assert_eq!(e.value, 50_000_000);
    assert!(e.estimated);
    assert_eq!(m.value_at(d("2023-12-31")).basis, ValueBasis::NotOwned);
    m.sale = Some((d("2025-06-01"), 60_000_000));
    assert_eq!(m.value_at(d("2025-05-31")).value, 50_000_000);
    let sold = m.value_at(d("2025-06-01"));
    assert_eq!((sold.value, sold.basis), (0, ValueBasis::Sold));
}

#[test]
fn formula_follows_the_locale() {
    use crate::i18n::{Locale, set_current};
    let m = model(Rule::Declining {
        rate_pct: dec!(12),
        fipe: false,
    });
    set_current(Locale::En);
    let en = m.value_at(d("2025-01-01"));
    set_current(Locale::PtBr);
    assert!(
        en.formula.starts_with(
            "acquisition cost of R$500,000.00 on Jan 1, 2024 depreciated at 12% a year"
        ),
        "{}",
        en.formula
    );
    assert_eq!(en.source, "depreciation of 12% a year");
    let pt = m.value_at(d("2025-01-01"));
    assert!(
        pt.formula
            .starts_with("custo de aquisição de R$ 500.000,00 em 01/01/2024 depreciado a 12% a.a."),
        "{}",
        pt.formula
    );
}
