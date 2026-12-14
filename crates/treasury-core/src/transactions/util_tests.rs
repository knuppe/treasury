use super::*;

#[test]
fn rounding_and_cleaning() {
    assert_eq!(div_round(10, 4), 3);
    assert_eq!(div_round(-10, 4), -3);
    assert_eq!(div_round(9, 4), 2);
    assert_eq!(div_round(-9, 4), -2);
    assert_eq!(div_round(7, 7), 1);
    assert_eq!(clean_opt(Some("  ".into())), None);
    assert_eq!(clean_opt(Some(" a ".into())), Some("a".into()));
    assert!(clean_name("   ", "da conta").is_err());
    assert_eq!(date_text("2026-10-14"), "14/10/2026");
    assert_eq!(
        dedup_ids(&["a".into(), "b".into(), "a".into()]),
        vec!["a".to_string(), "b".to_string()]
    );
}
