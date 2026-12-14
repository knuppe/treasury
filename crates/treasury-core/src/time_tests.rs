use super::*;

#[test]
fn add_months_clamps_to_month_end() {
    let d = parse_date("2026-01-31").unwrap();
    assert_eq!(fmt_date(add_months(d, 1)), "2026-02-28");
    assert_eq!(fmt_date(add_months(d, 13)), "2027-02-28");
    assert_eq!(
        fmt_date(add_months(parse_date("2024-01-31").unwrap(), 1)),
        "2024-02-29"
    );
    assert_eq!(fmt_date(add_months(d, -2)), "2025-11-30");
}

#[test]
fn errors_follow_the_locale() {
    use crate::i18n::{Locale, set_current};
    set_current(Locale::En);
    let date = parse_date("31/12/2026").unwrap_err().message();
    let month = parse_month("2026-13").unwrap_err().message();
    let amount = crate::money::parse_amount("abc", "BRL")
        .unwrap_err()
        .message();
    set_current(Locale::PtBr);
    assert_eq!(date, "invalid date: 31/12/2026");
    assert_eq!(month, "invalid month (use YYYY-MM): 2026-13");
    assert_eq!(amount, "invalid amount: abc");
    assert_eq!(parse_date("x").unwrap_err().message(), "data inválida: x");
}

#[test]
fn record_dates_stay_in_a_plausible_range() {
    let today = parse_date("2026-11-24").unwrap();
    let ok = |s: &str| plausible_record_date(parse_date(s).unwrap(), today);
    assert!(ok("1900-01-01"));
    assert!(ok("2026-11-24"));
    // Installments and announced payments a few years ahead.
    assert!(ok("2036-11-24"));
    // A typo in the year.
    assert!(!ok("2036-11-25"));
    assert!(!ok("2926-03-19"));
    assert!(!ok("1026-03-19"));
    assert!(!ok("0206-03-19"));
    let e = parse_record_date("2926-03-19").unwrap_err().message();
    assert_eq!(
        e,
        "data fora do intervalo aceito: 2926-03-19 (confira o ano)"
    );
    assert!(parse_record_date("19/03/2026").is_err());
    assert!(parse_record_date(&fmt_date(today_local())).is_ok());
}

#[test]
fn month_parsing() {
    assert_eq!(parse_month("2026-10").unwrap(), (2026, 10));
    assert!(parse_month("2026-13").is_err());
    assert!(parse_month("abc").is_err());
    let (a, b) = month_bounds(2026, 2);
    assert_eq!(
        (fmt_date(a).as_str(), fmt_date(b).as_str()),
        ("2026-02-01", "2026-02-28")
    );
}
