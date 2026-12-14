use super::*;
use crate::time::parse_date;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

fn rule<'a>(e: &'a Estimate, id: &str) -> &'a Rule {
    e.rules.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn pia_formula_matches_the_ssa_example() {
    // SSA example with the 2026 bend points ($1,286 and $7,749): AIME of $5,825 →
    // PIA of $2,609.80. With the 2027 ones ($1,340 and $8,077): 90% × 1,340 + 32% × 4,485.
    assert_eq!(pia_of(582_500), 264_120);
    // Below the first bend point: 90%.
    assert_eq!(pia_of(100_000), 90_000);
}

#[test]
fn full_age_and_claim_factors() {
    assert_eq!(full_retirement_months(1954), 66 * 12);
    assert_eq!(full_retirement_months(1957), 66 * 12 + 6);
    assert_eq!(full_retirement_months(1960), 67 * 12);
    // At 62 with full age 67: 60 months early → 30% less (SSA).
    assert!((claim_factor(-60) - 0.70).abs() < 1e-9);
    // Full age 66: 48 months early → 25% less.
    assert!((claim_factor(-48) - 0.75).abs() < 1e-9);
    // At 70 with full age 67: 36 months × 2/3% = 24% more.
    assert!((claim_factor(36) - 1.24).abs() < 1e-9);
}

#[test]
fn rules_at_62_full_age_and_70() {
    let i = Input {
        birth_date: Some("1975-06-15".into()),
        pia: Some(250_000),
        aime: None,
        credits: None,
        work_until_age: None,
    };
    let e = estimate(&i, None, 65, d("2026-10-21")).unwrap();
    assert_eq!(e.system, "us_ssa");
    assert_eq!(e.payments_per_year, 12);
    assert_eq!(rule(&e, "early").monthly_at_eligibility, Some(175_000));
    assert_eq!(
        rule(&e, "full").eligible_date.as_deref(),
        Some("2042-06-15")
    );
    assert_eq!(rule(&e, "full").monthly_at_eligibility, Some(250_000));
    assert_eq!(rule(&e, "delayed").monthly_at_eligibility, Some(310_000));
    // Stop at 65: claim at 65, 24 months before full age → 13.3% less.
    assert_eq!(e.chosen.as_deref(), Some("plan_age"));
    assert_eq!(e.start_age, Some(65));
    assert_eq!(e.monthly, Some(216_666));
}

#[test]
fn without_40_credits_there_is_no_benefit() {
    let i = Input {
        birth_date: Some("1990-01-10".into()),
        pia: Some(150_000),
        aime: None,
        credits: Some(12),
        work_until_age: Some(38),
    };
    // 36 years old today, stops at 38: 12 + 8 = 20 credits < 40.
    let e = estimate(&i, None, 38, d("2026-10-21")).unwrap();
    assert!(e.rules.iter().all(|r| r.eligible_date.is_none()));
    assert_eq!(e.monthly, None);
}
