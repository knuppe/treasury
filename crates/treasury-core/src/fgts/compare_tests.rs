use super::*;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn irr_of_a_single_deposit() {
    // 1,000 becomes 1,100 in 365 days: 10% a year.
    let r = irr(&[(d("2025-01-01"), 1000.0)], d("2026-01-01"), 1100.0).unwrap();
    assert!((r - 0.10).abs() < 1e-6, "{r}");
}

#[test]
fn growth_by_monthly_rate_daily_rate_and_level() {
    // 1% a month in Jan and Feb: 1.01².
    let m = Series::new(
        SeriesKind::MonthlyRate,
        vec![(d("2025-01-01"), 1.0), (d("2025-02-01"), 1.0)],
    );
    let g = m.growth(d("2025-01-01"), d("2025-03-01"), 1.0).unwrap();
    assert!((g - 1.0201).abs() < 1e-9);
    // Half a month: 1.01^(15/31).
    let g = m.growth(d("2025-01-01"), d("2025-01-16"), 1.0).unwrap();
    assert!((g - 1.01f64.powf(15.0 / 31.0)).abs() < 1e-9);
    // Daily: two days of 0.05% at 85%.
    let c = Series::new(
        SeriesKind::DailyRate,
        vec![(d("2025-01-02"), 0.05), (d("2025-01-03"), 0.05)],
    );
    let g = c.growth(d("2025-01-02"), d("2025-01-04"), 0.85).unwrap();
    assert!((g - 1.000425f64.powi(2)).abs() < 1e-12);
    // Level: 100 → 110.
    let l = Series::new(
        SeriesKind::Level,
        vec![(d("2025-01-01"), 100.0), (d("2025-02-01"), 110.0)],
    );
    assert!((l.growth(d("2025-01-01"), d("2025-02-01"), 1.0).unwrap() - 1.1).abs() < 1e-12);
    // Flows: 1,000 in Jan and 500 in Feb, with 1% a month until March.
    let v = grown(
        &m,
        &[(d("2025-01-01"), 1000.0), (d("2025-02-01"), 500.0)],
        d("2025-03-01"),
        1.0,
    )
    .unwrap();
    assert!((v - (1020.1 + 505.0)).abs() < 1e-6);
}
