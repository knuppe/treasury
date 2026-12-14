use super::*;

fn data(per: &str) -> OpenData {
    OpenData {
        gtin: "07890000000024".into(),
        found: true,
        per: Some(per.into()),
        added_sugars: Some(10.0),
        saturated_fat: Some(6.5),
        sodium_mg: Some(320.0),
        allergens: vec!["gluten".into(), "milk".into()],
        traces: vec!["soybeans".into()],
        ..OpenData::default()
    }
}

#[test]
fn anvisa_limits_and_restrictions() {
    assert_eq!(high_in(&data("100g"), "BR"), vec!["saturated_fat"]);
    // Beverage: half the limits.
    assert_eq!(
        high_in(&data("100ml"), "BR"),
        vec!["added_sugar", "saturated_fat", "sodium"]
    );
    assert!(high_in(&data("100g"), "US").is_empty());
    let d = data("100g");
    assert_eq!(conflicts(&d, "gluten"), Some(false));
    assert_eq!(conflicts(&d, "soybeans"), Some(true));
    assert_eq!(conflicts(&d, "peanuts"), None);
    assert_eq!(conflicts(&d, "vegan"), Some(false));
    assert_eq!(conflicts(&d, "vegetarian"), None);
}
