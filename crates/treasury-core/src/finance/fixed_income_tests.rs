use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn cdi_day_factor_reference() {
    assert_eq!(cdi_day_factor(dec!(0.055131), dec!(100)), dec!(1.00055131));
    assert_eq!(cdi_day_factor(dec!(0.055131), dec!(110)), dec!(1.000606441));
}

#[test]
fn daily_from_annual() {
    // 14.90% p.a. ≈ 0.05513% p.d. (base 252)
    let r = daily_from_annual_252(dec!(14.90));
    assert!((r - dec!(0.05513)).abs() < dec!(0.00001), "{r}");
}

#[test]
fn accrues_over_business_days_with_gaps() {
    // Friday Oct 9, 2026 → Tuesday Oct 13, 2026: only Oct 13 is a business day (Oct 12 is a
    // holiday).
    let rates = vec![(d("2026-10-09"), dec!(0.05)), (d("2026-10-13"), dec!(0.06))];
    let (v, est) = accrue_cdi(
        dec!(1000),
        &rates,
        dec!(100),
        d("2026-10-09"),
        d("2026-10-13"),
    );
    assert_eq!(v, dec!(1000.6000));
    assert!(!est);
    // No rate for Oct 14: uses the last one and marks it estimated.
    let (v2, est2) = accrue_cdi(
        dec!(1000),
        &rates,
        dec!(100),
        d("2026-10-09"),
        d("2026-10-14"),
    );
    assert!(est2);
    assert!(v2 > v);
}

#[test]
fn prefixed_one_year_of_business_days() {
    // 252 business days at 10% p.a. = exactly 10%.
    let start = d("2025-12-31");
    let mut end = start;
    while business_days_between(start, end) < 252 {
        end = end.succ_opt().unwrap();
    }
    let v = prefixed_value(dec!(1000), dec!(10), start, end);
    assert!((v - dec!(1100)).abs() < dec!(0.0000001), "{v}");
}

#[test]
fn regressive_tables() {
    assert_eq!(ir_rate(1), dec!(0.225));
    assert_eq!(ir_rate(181), dec!(0.200));
    assert_eq!(ir_rate(720), dec!(0.175));
    assert_eq!(ir_rate(721), dec!(0.150));
    assert_eq!(iof_rate(1), dec!(0.96));
    assert_eq!(iof_rate(29), dec!(0.03));
    assert_eq!(iof_rate(30), dec!(0));
    let r = net_redemption(dec!(1000), dec!(1010), 10, false);
    assert_eq!(r.iof, dec!(6.60)); // 10 × 66%
    assert_eq!(r.ir, dec!(0.77)); // (10 − 6.60) × 22.5% = 0.765 → 0.77
    assert_eq!(r.net, dec!(1002.63));
    let lci = net_redemption(dec!(1000), dec!(1010), 10, true);
    assert_eq!(lci.net, dec!(1010));
}
