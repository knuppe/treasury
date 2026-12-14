use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn series() -> Vec<MonthlyRate> {
    vec![
        MonthlyRate {
            year: 2026,
            month: 1,
            pct: dec!(0.50),
            estimated: false,
        },
        MonthlyRate {
            year: 2026,
            month: 2,
            pct: dec!(1.00),
            estimated: false,
        },
        MonthlyRate {
            year: 2026,
            month: 3,
            pct: dec!(0.20),
            estimated: true,
        },
    ]
}

#[test]
fn whole_months_compound() {
    let f = accumulated_factor(&series(), d("2026-01-01"), d("2026-03-01")).unwrap();
    assert_eq!(f.factor, dec!(1.005) * dec!(1.01));
    assert!(!f.estimated);
}

#[test]
fn partial_months_pro_rata_and_estimated_flag() {
    let f = accumulated_factor(&series(), d("2026-01-16"), d("2026-03-16")).unwrap();
    let expected = super::super::pow_dec(dec!(1.005), dec!(16) / dec!(31))
        * dec!(1.01)
        * super::super::pow_dec(dec!(1.002), dec!(15) / dec!(31));
    assert!((f.factor - expected).abs() < dec!(0.0000000001));
    assert!(f.estimated);
    // Month missing from the series.
    assert!(accumulated_factor(&series(), d("2026-01-01"), d("2026-05-01")).is_none());
    assert_eq!(
        accumulated_factor(&series(), d("2026-02-01"), d("2026-02-01"))
            .unwrap()
            .factor,
        Decimal::ONE
    );
}

#[test]
fn half_month_split_is_consistent() {
    // Splitting the interval does not change the total factor.
    let a = accumulated_factor(&series(), d("2026-01-10"), d("2026-02-20"))
        .unwrap()
        .factor;
    let b = accumulated_factor(&series(), d("2026-01-10"), d("2026-01-25"))
        .unwrap()
        .factor
        * accumulated_factor(&series(), d("2026-01-25"), d("2026-02-20"))
            .unwrap()
            .factor;
    assert!((a - b).abs() < dec!(0.0000000001));
}

#[test]
fn m2_levels_and_adjust() {
    let levels = vec![(d("2026-01-31"), dec!(1000)), (d("2026-02-28"), dec!(1010))];
    assert_eq!(
        level_factor(&levels, d("2026-01-31"), d("2026-02-28")).unwrap(),
        dec!(1.01)
    );
    let mid = level_factor(&levels, d("2026-01-31"), d("2026-02-14")).unwrap();
    assert!(mid > Decimal::ONE && mid < dec!(1.01));
    assert!(level_factor(&levels, d("2025-12-01"), d("2026-02-28")).is_none());
    assert_eq!(adjust(10000, dec!(1.0456)), 10456);
}
