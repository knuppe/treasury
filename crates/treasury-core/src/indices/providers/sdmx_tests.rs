use super::*;
use crate::time::parse_date;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn ecb_hicp_monthly_index() {
    let v = parse_csv(include_str!("fixtures/ecb_hicp.csv")).unwrap();
    assert_eq!(v.len(), 4);
    assert_eq!(v[0], (d("2026-06-01"), dec!(104.12)));
    assert_eq!(v[3], (d("2026-09-01"), dec!(105.08)));
}

#[test]
fn ecb_full_csv_with_metadata_columns() {
    // Reference exchange rate (full format, with quoted titles and commas).
    let v = parse_csv(include_str!("fixtures/ecb_est.csv")).unwrap();
    assert!(!v.is_empty());
    assert!(v.iter().all(|(_, x)| *x > dec!(0) && *x < dec!(10)));
    assert_eq!(v.first().unwrap().0, d("2026-10-09"));
}

#[test]
fn ecb_exchange_rates() {
    // Two currencies in the same response: the collection asks for one series at a time; here
    // it only checks that valid rows are read and sorted.
    let v = parse_csv(include_str!("fixtures/ecb_exr.csv")).unwrap();
    assert_eq!(v.len(), 2, "repeated dates become a single point");
}

#[test]
fn oecd_cpi_unsorted_rows() {
    let v = parse_csv(include_str!("fixtures/oecd_cpi.csv")).unwrap();
    assert_eq!(
        v.iter().map(|(d, _)| *d).collect::<Vec<_>>(),
        vec![
            d("2026-05-01"),
            d("2026-06-01"),
            d("2026-07-01"),
            d("2026-08-01")
        ]
    );
    assert_eq!(v[3].1, dec!(116.4783));
}

#[test]
fn empty_and_invalid() {
    assert!(parse_csv("").unwrap().is_empty());
    assert!(
        parse_csv("KEY,TIME_PERIOD,OBS_VALUE\nX,1987-01,\n")
            .unwrap()
            .is_empty()
    );
    assert!(parse_csv("<html>blocked</html>").is_err());
    assert!(parse_csv("NoRecordsFound").is_err());
    assert!(parse_csv("A,B\n1,2\n").is_err());
}
