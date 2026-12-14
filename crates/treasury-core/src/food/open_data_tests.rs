use super::*;

/// Made-up response in the API v2 format.
const BODY: &str = r#"{"status":1,"code":"7890000000024","product":{
        "product_name_pt":"Biscoito Exemplo Recheado","brands":"Marca Exemplo, Outra",
        "quantity":"130 g","categories_tags":["en:snacks","en:biscuits"],"nova_group":4,
        "nutriscore_grade":"E","allergens_tags":["en:gluten","en:milk"],"traces_tags":["en:soybeans"],
        "labels_tags":[],"last_modified_t":1790000000,
        "nutriments":{"energy-kcal_100g":480,"sugars_100g":32,"added-sugars_100g":30,
          "saturated-fat_100g":9.5,"sodium_100g":0.32,"proteins_100g":6,"fiber_100g":"2,1"}}}"#;

#[test]
fn parses_the_api_answer() {
    let d = parse("07890000000024", BODY, "2026-10-22T10:00:00.000Z");
    assert!(d.found);
    assert_eq!(d.name.as_deref(), Some("Biscoito Exemplo Recheado"));
    assert_eq!(d.brand.as_deref(), Some("Marca Exemplo"));
    assert_eq!(d.nova, Some(4));
    assert_eq!(d.nutriscore.as_deref(), Some("e"));
    assert_eq!(d.per.as_deref(), Some("100g"));
    assert_eq!(d.sodium_mg, Some(320.0));
    assert_eq!(d.fiber, Some(2.1));
    assert_eq!(d.allergens, vec!["gluten", "milk"]);
    assert_eq!(d.categories, vec!["snacks", "biscuits"]);
    assert_eq!(
        d.page_url.as_deref(),
        Some("https://world.openfoodfacts.org/product/7890000000024")
    );
    let none = parse("07890000000024", r#"{"status":0}"#, "x");
    assert!(!none.found && none.name.is_none());
}
