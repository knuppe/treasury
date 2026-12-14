use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}
fn ev(date: &str, kind: &str, amount: Decimal, source: &str) -> DivEvent {
    DivEvent {
        date: d(date),
        kind: kind.into(),
        amount,
        source: source.into(),
    }
}
fn b3(list: &[(&str, &str, Decimal)]) -> Official {
    Official {
        cash: list
            .iter()
            .map(|(dt, k, a)| ev(dt, k, *a, SOURCE))
            .collect(),
        events: vec![],
        capital: vec![],
    }
}

#[test]
fn agreeing_sources_are_not_material() {
    let today = d("2026-10-16");
    // B3: dividend + JCP on the same record date (Friday); Yahoo adds both on the ex date
    // (Monday); Fundamentus lists them separately on the record date.
    let off = b3(&[
        ("2026-08-21", "dividend", dec!(0.47156696)),
        ("2026-08-21", "jcp", dec!(0.67407131)),
        ("2026-06-01", "jcp", dec!(0.35048636)),
        ("2026-06-01", "jcp", dec!(0.35048636)),
    ]);
    let other = vec![
        ev("2026-08-24", "dividend", dec!(1.14563827), "yahoo"),
        ev("2026-06-02", "dividend", dec!(0.70097272), "yahoo"),
    ];
    let c = check("PETR4", &off, &other, today);
    assert_eq!(c.matched, 2, "{c:#?}");
    assert!(!c.material);
    assert_eq!(c.reference, "agenda");
    assert_eq!(c.diff_12m, Some(0.0));
    assert_eq!(c.items[0].b3_kinds.as_deref(), Some("dividend + jcp"));
}

#[test]
fn flags_value_differences_and_one_sided_events() {
    let today = d("2026-10-16");
    let off = b3(&[
        ("2026-09-30", "fii_income", dec!(1.17)),
        ("2026-08-31", "fii_income", dec!(1.17)),
        ("2026-07-31", "fii_income", dec!(1.17)),
        ("2026-06-30", "fii_income", dec!(1.10)),
        ("2026-06-30", "amortization", dec!(2)),
    ]);
    let other = vec![
        ev("2026-09-30", "fii_income", dec!(1.17), "fundamentus"),
        ev("2026-08-31", "fii_income", dec!(1.25), "fundamentus"), // wrong amount
        // July missing
        ev("2026-06-30", "fii_income", dec!(1.10), "fundamentus"),
        ev("2026-06-30", "other", dec!(2), "fundamentus"), // amortization
        ev("2026-07-15", "fii_income", dec!(0.5), "fundamentus"), // does not exist at B3
        // Before B3's start: does not count.
        ev("2025-01-31", "fii_income", dec!(1.0), "fundamentus"),
    ];
    let off = Official {
        cash: off.cash,
        events: vec![],
        capital: vec![],
    };
    let mut off2 = off.clone();
    off2.cash
        .push(ev("2026-05-29", "fii_income", dec!(1.1), SOURCE));
    let c = check("HGLG11", &off2, &other, today);
    assert_eq!(c.matched, 3, "{c:#?}");
    assert_eq!(c.value_diffs, 1);
    assert_eq!(c.only_b3, 2, "31/07 and 29/05");
    assert_eq!(c.only_other, 1);
    assert!(c.material);
    assert_eq!(c.reference, "b3");
    let vd = c
        .items
        .iter()
        .find(|i| i.status == DividendCheckStatus::ValueDiff)
        .unwrap();
    assert_eq!(vd.b3_date.as_deref(), Some("2026-08-31"));
    assert!((vd.diff.unwrap() - 0.08 / 1.17).abs() < 1e-9);
    // 12 months: B3 and the schedule without amortization.
    assert_eq!(c.b3_12m.as_deref(), Some("5.71"));
}

/// Yahoo and Fundamentus with the same payout count once (Yahoo adds up the day; the ex
/// date is one trading day later); a date from only one source enters; amortization stays
/// out of the DY.
#[test]
fn agenda_counts_each_distribution_once() {
    let other = vec![
        ev("2026-09-30", "fii_income", dec!(0.82), "fundamentus"),
        ev("2026-08-31", "fii_income", dec!(0.82), "fundamentus"),
        ev("2025-12-30", "fii_income", dec!(0.82), "fundamentus"),
        ev("2025-12-30", "fii_income", dec!(2.03), "fundamentus"),
        ev("2026-07-15", "other", dec!(5), "fundamentus"), // amortization
        ev("2026-10-01", "dividend", dec!(0.82), "yahoo"),
        ev("2026-09-01", "dividend", dec!(0.82), "yahoo"),
        ev("2025-12-31", "dividend", dec!(2.85), "yahoo"),
        ev("2026-07-31", "dividend", dec!(0.82), "yahoo"), // only on Yahoo
    ];
    let merged = merge_agenda(&other);
    assert_eq!(merged.len(), 6, "{merged:#?}");
    let (pts, _) = agenda_points(&other);
    let sum: Decimal = pts.iter().map(|p| p.amount).sum();
    assert_eq!(sum, dec!(0.82) * dec!(4) + dec!(2.03));
    let off = b3(&[
        ("2026-09-30", "fii_income", dec!(0.82)),
        ("2026-08-31", "fii_income", dec!(0.82)),
        ("2026-07-31", "fii_income", dec!(0.82)),
        ("2025-12-30", "fii_income", dec!(0.82)),
        ("2025-12-30", "fii_income", dec!(2.03)),
    ]);
    let c = check("XPLG11", &off, &other, d("2026-10-16"));
    assert_eq!(c.diff_12m, Some(0.0), "{c:#?}");
}

/// Income paid before an amortization is scaled to the capital left in the share.
#[test]
fn distributions_scaled_by_capital_returned() {
    let today = d("2026-10-27");
    let mut off = b3(&[
        ("2025-12-30", "fii_income", dec!(15.30)),
        ("2026-04-07", "amortization", dec!(76.50)),
        ("2026-09-30", "fii_income", dec!(0.10)),
    ]);
    // Share at 80 on the amortization's record date: (80 − 76.50) ÷ 80 left.
    off.capital.push((d("2026-04-07"), dec!(0.04375)));
    let pts = off.points(today);
    assert_eq!(pts[0].amount, dec!(15.30) * dec!(0.04375));
    assert_eq!(pts[1].amount, dec!(0.10));
    assert_eq!(off.capital_returned(today), vec![d("2026-04-07")]);
    assert!(b3_source(&off, today, "B3".into()).contains("07/04/2026"));
}

#[test]
fn split_explains_per_share_difference() {
    let today = d("2026-10-16");
    let mut off = b3(&[("2026-03-10", "dividend", dec!(1.0))]);
    off.events.push(StockEvent {
        date: d("2026-05-04"),
        kind: "split".into(),
        multiplier: dec!(2),
    });
    // Yahoo adjusts for the split; Fundamentus shows the value of the time.
    let other = vec![
        ev("2026-03-11", "dividend", dec!(0.5), "yahoo"),
        ev("2026-03-10", "dividend", dec!(1.0), "fundamentus"),
    ];
    let c = check("ABCD3", &off, &other, today);
    assert_eq!(c.matched, 2, "{c:#?}");
    let y = c
        .items
        .iter()
        .find(|i| i.other_source.as_deref() == Some("yahoo"))
        .unwrap();
    assert!(y.note.as_deref().unwrap().contains("já corrige"));
    assert_eq!(y.b3_adjusted.as_deref(), Some("0.5"));
    let f = c
        .items
        .iter()
        .find(|i| i.other_source.as_deref() == Some("fundamentus"))
        .unwrap();
    assert!(f.note.as_deref().unwrap().contains("não corrige"));
    // The indicators series stays per today's share; the schedule's sum (Yahoo + Fundamentus
    // of the same payout) is double: material divergence.
    assert_eq!(off.points(today)[0].amount, dec!(0.5));
    assert!(c.material, "{c:#?}");
    assert_eq!(c.diff_12m, Some(2.0));
    assert_eq!(bdays_apart(d("2026-02-13"), d("2026-02-18")), 3, "Carnival");
    // Only Yahoo (which adjusts): the 12-month sum matches the adjusted B3.
    let only_yahoo: Vec<DivEvent> = other
        .iter()
        .filter(|e| e.source == "yahoo")
        .cloned()
        .collect();
    let c = check("ABCD3", &off, &only_yahoo, today);
    assert!(!c.material, "{c:#?}");
    // Only Fundamentus (values of the time): the note explains the 12-month difference.
    let only_f: Vec<DivEvent> = other
        .iter()
        .filter(|e| e.source == "fundamentus")
        .cloned()
        .collect();
    let c = check("ABCD3", &off, &only_f, today);
    assert!(c.material);
    assert!(
        c.notes.iter().any(|n| n.contains("valores da época")),
        "{c:#?}"
    );
}
