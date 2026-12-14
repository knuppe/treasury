use super::*;

#[test]
fn normalizes_descriptions() {
    assert_eq!(
        normalize_description("PAG*Padaria São João  123456789"),
        "pag padaria sao joao"
    );
    assert_eq!(normalize_description("Uber   *Trip"), "uber trip");
    assert_eq!(
        fingerprint("2026-10-01", -1000, "UBER *TRIP"),
        fingerprint("2026-10-01", -1000, "uber trip")
    );
    assert_ne!(
        fingerprint("2026-10-01", -1000, "uber"),
        fingerprint("2026-10-02", -1000, "uber")
    );
}

#[test]
fn validates_splits() {
    let s = |a| SplitInput {
        category_id: None,
        member_id: None,
        amount: a,
        notes: None,
    };
    assert!(validate_splits(-1000, &[s(-600), s(-400)], "BRL").is_ok());
    assert!(validate_splits(-1000, &[s(-600), s(-300)], "BRL").is_err());
    assert!(validate_splits(-1000, &[s(-1100), s(100)], "BRL").is_err());
    assert!(validate_splits(-1000, &[s(-1000)], "BRL").is_err());
    assert!(validate_splits(-1000, &[], "BRL").is_ok());
}
