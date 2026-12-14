use super::check_area;

#[test]
fn areas_in_both_decimal_styles() {
    let a = |s: &str| check_area(&Some(s.into())).unwrap().unwrap();
    assert_eq!(a("72.5"), "72.5");
    assert_eq!(a("72,5"), "72.5");
    assert_eq!(a("1.250,5"), "1250.5");
    assert_eq!(a("1.250"), "1250");
    assert_eq!(a("1250"), "1250");
    assert_eq!(a("1.250.000"), "1250000");
    assert!(check_area(&Some("-3".into())).is_err());
    assert!(check_area(&Some("abc".into())).is_err());
}
