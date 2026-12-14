use super::*;
use crate::time::parse_date;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

fn rule<'a>(e: &'a Estimate, id: &str) -> &'a Rule {
    e.rules.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn formula_by_ias_brackets() {
    // 20 years or less: 2% per year.
    assert_eq!(formula(100_000, 20), 40_000);
    // 30 years and RR of €1,500 (≈ 2.79 IAS): 1.1 IAS × 2.3% + 0.9 IAS × 2.25% + rest ×
    // 2.2%, × 30.
    let ias: f64 = 537.13;
    let rr = 1500.0;
    let expected = (1.1 * ias * 0.023 + 0.9 * ias * 0.0225 + (rr - 2.0 * ias) * 0.022) * 30.0;
    assert_eq!(formula(150_000, 30), (expected * 100.0).round() as i64);
    // The overall rate stops at 40 years.
    assert_eq!(formula(150_000, 45), formula(150_000, 40));
}

#[test]
fn normal_age_with_bonus_and_penalty() {
    // Born in 1970 with 30 years of career today, contributing until 67 (2037): normal age
    // from 2027 on, 66 years and 11 months; career of ~40.6 years then → the
    // personal one stays the same (it only drops above 40 full years: 41 → 4 months).
    let i = Input {
        birth_date: Some("1970-04-01".into()),
        contribution_years: 30.0,
        reference_salary: 150_000,
        contribute_until_age: Some(67),
        started_before_17: None,
    };
    let e = estimate(&i, None, 67, d("2026-10-21")).unwrap();
    assert_eq!(e.system, "pt_ss");
    assert_eq!(e.payments_per_year, 14);
    let n = rule(&e, "pt_normal");
    assert_eq!(n.eligible_date.as_deref(), Some("2037-03-01"));
    assert_eq!(n.monthly_at_eligibility, Some(formula(150_000, 40)));
    // Early retirement: 40 years of career at 66 years and ~7 months, 5 months before the
    // personal age (−2.5%) and with the sustainability factor (at 60 she had only ~33 years).
    let f = rule(&e, "pt_flex");
    assert_eq!(f.eligible_age.map(|a| a.floor()), Some(66.0));
    let expected = formula(150_000, 40) as f64 * 0.975 * TABLE.sustainability;
    assert_eq!(f.monthly_at_eligibility, Some(expected.round() as i64));
    // Asking at 67: 1 month of 1% bonus (40 years of career).
    assert_eq!(e.chosen.as_deref(), Some("pt_normal"));
    assert_eq!(e.start_age, Some(67));
    assert_eq!(
        e.monthly,
        Some((formula(150_000, 40) as f64 * 1.01).round() as i64)
    );
}

#[test]
fn short_career_needs_15_years_and_gets_the_minimum() {
    let i = Input {
        birth_date: Some("1975-01-15".into()),
        contribution_years: 10.0,
        reference_salary: 60_000,
        contribute_until_age: Some(57),
        started_before_17: None,
    };
    // 51 years old today, stops at 57: 15 years of career. 2% × 15 × €600 = €180 <
    // minimum of €357.80 (15 to 20 years).
    let e = estimate(&i, None, 57, d("2026-10-21")).unwrap();
    let n = rule(&e, "pt_normal");
    assert_eq!(n.monthly_at_eligibility, Some(TABLE.minimum[0]));
    let mut short = i.clone();
    short.contribute_until_age = Some(53);
    let e = estimate(&short, None, 53, d("2026-10-21")).unwrap();
    assert!(e.rules.iter().all(|r| r.eligible_date.is_none()));
}
