use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

fn terms(pct: Decimal, spread_pct: Decimal, spread: Spread) -> Terms {
    Terms {
        series: "cdi",
        pct,
        spread_pct,
        spread,
        lag: 0,
    }
}

/// Constant CDI of 14.90% a.a. (0.05501% a.d.) on every day.
fn flat(from: &str, to: &str, daily: Decimal) -> BTreeMap<NaiveDate, Decimal> {
    let mut m = BTreeMap::new();
    let mut x = d(from);
    while x <= d(to) {
        if is_business_day(x) {
            m.insert(x, daily);
        }
        x = x.succ_opt().unwrap();
    }
    m
}

#[test]
fn index_factor_counts_business_days_start_inclusive_end_exclusive() {
    // 2026-03-02 (Mon) to 2026-04-01 (Wed): 22 business days, no national holiday.
    let rates = flat("2026-02-20", "2026-04-30", dec!(0.05501));
    let t = terms(dec!(100), dec!(0), Spread::Exp252);
    let (f, du, est) = index_factor(&rates, dec!(0), &t, d("2026-03-02"), d("2026-04-01"));
    assert_eq!(du, 22);
    assert!(!est);
    // (1.0005501)^22 = 1.01216... with daily truncation.
    let expected = (0..22).fold(Decimal::ONE, |a, _| {
        (a * dec!(1.0005501)).round_dp_with_strategy(16, RoundingStrategy::ToZero)
    });
    assert_eq!(f, expected.round_dp(8));
}

#[test]
fn percent_of_cdi_and_spreads() {
    let rates = flat("2026-02-20", "2026-04-30", dec!(0.05501));
    let (s, e) = (d("2026-03-02"), d("2026-04-01"));
    // 120% of CDI: daily factor 1 + 0.05501% × 1.2.
    let t = terms(dec!(120), dec!(0), Spread::Exp252);
    let (f120, _, _) = index_factor(&rates, dec!(0), &t, s, e);
    let (f100, _, _) = index_factor(
        &rates,
        dec!(0),
        &terms(dec!(100), dec!(0), Spread::Exp252),
        s,
        e,
    );
    assert!(f120 > f100);
    // Exponential spread of 2% a.a. over 22 business days: 1.02^(22/252).
    let t2 = terms(dec!(100), dec!(2), Spread::Exp252);
    let sp = spread_factor(&t2, 22, s, e);
    assert!((sp.to_f64().unwrap() - 1.02f64.powf(22.0 / 252.0)).abs() < 1e-8);
    // Linear 360 over 30 calendar days: 1 + 0.02 × 30/360.
    let t3 = terms(dec!(100), dec!(2), Spread::Lin360);
    assert_eq!(spread_factor(&t3, 22, s, e), dec!(1.001666667));
}

#[test]
fn missing_days_use_last_rate_and_mark_estimated() {
    let rates = flat("2026-02-20", "2026-03-10", dec!(0.05501));
    let t = terms(dec!(100), dec!(0), Spread::Exp252);
    let (f, du, est) = index_factor(&rates, dec!(0), &t, d("2026-03-02"), d("2026-04-01"));
    let (full, _, _) = index_factor(
        &flat("2026-02-20", "2026-04-30", dec!(0.05501)),
        dec!(0),
        &t,
        d("2026-03-02"),
        d("2026-04-01"),
    );
    assert_eq!(du, 22);
    assert!(est);
    assert_eq!(f, full);
}

#[test]
fn lag_uses_earlier_business_day() {
    let mut rates = flat("2026-02-20", "2026-04-30", dec!(0.05));
    rates.insert(d("2026-02-27"), dec!(0.10)); // Friday before the period
    let mut t = terms(dec!(100), dec!(0), Spread::Exp252);
    let (no_lag, _, _) = index_factor(&rates, dec!(0), &t, d("2026-03-02"), d("2026-03-03"));
    t.lag = 1;
    let (lag1, _, _) = index_factor(&rates, dec!(0), &t, d("2026-03-02"), d("2026-03-03"));
    assert_eq!(no_lag, dec!(1.0005));
    assert_eq!(lag1, dec!(1.001));
}

#[test]
fn due_dates_roll_to_next_business_day() {
    // 2026-11-15 is a Sunday (a holiday the day before does not count): moves to 2026-11-16.
    let v = due_dates(d("2026-10-15"), 2);
    assert_eq!(v, vec![d("2026-10-15"), d("2026-11-16")]);
}
