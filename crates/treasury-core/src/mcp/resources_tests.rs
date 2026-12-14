use super::*;

#[test]
fn parses_resource_uris() {
    assert_eq!(
        ResourceRef::parse("treasury://summary/monthly/2026-09"),
        Some(Ok(ResourceRef::MonthlySummary("2026-09".into())))
    );
    assert_eq!(
        ResourceRef::parse("treasury://budget/2026-10"),
        Some(Ok(ResourceRef::Budget("2026-10".into())))
    );
    assert!(matches!(
        ResourceRef::parse("treasury://budget/2026-13"),
        Some(Err(_))
    ));
    assert_eq!(ResourceRef::parse("treasury://portfolio"), None);
    assert_eq!(
        ResourceRef::Budget("2026-10".into()).command(),
        ("budget.get", json!({"month": "2026-10"}))
    );
}
