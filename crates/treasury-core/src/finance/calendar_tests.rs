use super::*;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn easter_dates() {
    assert_eq!(easter(2024), d("2024-03-31"));
    assert_eq!(easter(2025), d("2025-04-20"));
    assert_eq!(easter(2026), d("2026-04-05"));
    assert_eq!(easter(2027), d("2027-03-28"));
}

#[test]
fn holidays_2026() {
    let h: Vec<NaiveDate> = national_holidays(2026)
        .into_iter()
        .map(|(d, _)| d)
        .collect();
    for s in [
        "2026-02-16",
        "2026-02-17",
        "2026-04-03",
        "2026-06-04",
        "2026-11-20",
    ] {
        assert!(h.contains(&d(s)), "{s}");
    }
    assert!(!is_business_day(d("2026-10-12")));
    assert!(is_business_day(d("2026-10-14")));
    assert!(!is_business_day(d("2026-10-17")), "Saturday");
}

#[test]
fn business_days_in_a_year() {
    // 2026: 261 weekdays − 12 holidays on weekdays = 249.
    assert_eq!(business_days_between(d("2025-12-31"), d("2026-12-31")), 249);
    assert_eq!(
        business_days_between(d("2026-10-09"), d("2026-10-13")),
        1,
        "Friday → Tuesday with a holiday on Monday"
    );
    assert_eq!(business_days_between(d("2026-10-13"), d("2026-10-09")), -1);
    assert_eq!(next_business_day(d("2026-10-10")), d("2026-10-13"));
    assert_eq!(business_days_between(d("2026-10-14"), d("2026-10-14")), 0);
}
