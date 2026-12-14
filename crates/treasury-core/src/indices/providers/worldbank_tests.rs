use super::*;
use crate::time::parse_date;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn parses_annual_inflation_with_nulls() {
    let v = parse_json(include_str!("fixtures/worldbank_ar.json")).unwrap();
    // 2025 comes as null for Argentina.
    assert!(v.iter().all(|(y, _)| *y >= 2020 && *y <= 2024));
    assert!(v.iter().any(|(y, r)| *y == 2024 && *r > dec!(200)));
    assert!(
        parse_json(r#"[{"message":[{"id":"120","key":"Invalid value","value":"The provided parameter value is not valid"}]}]"#)
            .is_err()
    );
    assert!(
        parse_json(r#"[{"page":0,"pages":0,"total":0},null]"#)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn interpolates_mid_year_levels() {
    let m = annual_to_monthly(&[(2023, dec!(4)), (2024, dec!(10)), (2025, dec!(5))]);
    // Jul/2023 … Jul/2025: 25 monthly points.
    assert_eq!(m.len(), 25);
    assert_eq!(m[0], (d("2023-07-01"), dec!(100)));
    assert_eq!(m[12], (d("2024-07-01"), dec!(110)));
    assert_eq!(m[24], (d("2025-07-01"), dec!(115.5)));
    // Geometric: six months later ≈ square root of 1.10.
    let half = m[6].1;
    assert!((half - dec!(104.880885)).abs() < dec!(0.00001), "{half}");
    assert!(m.windows(2).all(|w| w[0].1 < w[1].1));
    // Gap: only the last continuous stretch counts.
    let g = annual_to_monthly(&[(2019, dec!(3)), (2021, dec!(2)), (2022, dec!(2))]);
    assert_eq!(g.first().unwrap().0, d("2021-07-01"));
    assert!(annual_to_monthly(&[]).is_empty());
    assert_eq!(annual_to_monthly(&[(2025, dec!(3))]).len(), 1);
}
