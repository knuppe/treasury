use super::*;

#[test]
fn fingerprints_and_caps() {
    assert_eq!(
        fingerprint(
            &"AB:"
                .repeat(31)
                .chars()
                .chain("AB".chars())
                .collect::<String>()
        )
        .unwrap()
        .len(),
        64
    );
    assert!(fingerprint("x").is_err());
    assert_eq!(
        imap_date(chrono::NaiveDate::from_ymd_opt(2026, 9, 19).unwrap()),
        "19-Sep-2026"
    );
}
