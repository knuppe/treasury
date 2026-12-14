use chrono::Datelike;

use super::*;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn a_table_is_valid_through_january_of_the_next_year() {
    assert!(!is_outdated(2026, d(2026, 12, 31)));
    assert!(!is_outdated(2026, d(2027, 1, 31)));
    assert!(is_outdated(2026, d(2027, 2, 1)));
    assert!(is_outdated(2025, d(2027, 6, 1)));
}

#[test]
fn every_registered_table_has_a_name_a_year_and_a_source() {
    let today = crate::time::today_local();
    for t in all() {
        assert!(
            crate::i18n::has_key(crate::i18n::Locale::PtBr, t.label_key),
            "{}",
            t.key
        );
        assert!(!t.source.is_empty(), "{}", t.key);
        // No table may be more than a year ahead of the calendar (typo).
        assert!(t.year <= today.year() + 1, "{}: {}", t.key, t.year);
    }
}

#[test]
fn only_the_tables_of_the_family_country_are_reported() {
    let t = crate::reports::fixture::new_db();
    let conn = t.db.conn();
    // Brazilian family: INSS and the employer charges, and only after the deadline.
    let year = crate::goals::inss::TABLE.year;
    assert_eq!(crate::tax_burden::employer::data().year, year);
    assert!(outdated(conn, d(year, 12, 1)).is_empty());
    let late = outdated(conn, d(year + 1, 3, 1));
    assert_eq!(late.len(), 2, "{late:?}");
    assert_eq!(late[0].key, "inss");
    assert_eq!(late[0].year, year);
    assert_eq!(late[0].label, "INSS (piso e teto)");
    assert_eq!(late[1].key, "employer_charges");
}
