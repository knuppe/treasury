use super::*;

#[test]
fn defaults_follow_the_seed_names_and_parents() {
    assert_eq!(default_group("Combustível"), Some("gasolina"));
    assert_eq!(default_group("combustivel"), Some("gasolina"));
    assert_eq!(kind_of("tax_property_ipva"), GroupKind::DirectTax);
    assert_eq!(kind_of("financial"), GroupKind::NotConsumption);
    assert_eq!(kind_of("gasolina"), GroupKind::Consumption);
    let mut nodes = HashMap::new();
    nodes.insert(
        "t".to_string(),
        CategoryNode {
            name: "Transporte".into(),
            parent_id: None,
        },
    );
    nodes.insert(
        "x".to_string(),
        CategoryNode {
            name: "Pedágio".into(),
            parent_id: Some("t".into()),
        },
    );
    let mut choices = HashMap::new();
    assert_eq!(
        resolve("x", &nodes, &choices),
        Some(("compras_diversas".into(), "parent"))
    );
    choices.insert(
        "x".to_string(),
        CategoryChoice {
            group_key: Some("gasolina".into()),
            rate: None,
        },
    );
    assert_eq!(
        resolve("x", &nodes, &choices),
        Some(("gasolina".into(), "user"))
    );
}

#[test]
fn every_seed_category_has_a_default() {
    for (name, _, children) in crate::categories::seed_expenses() {
        assert!(default_group(name).is_some(), "{name}");
        for c in *children {
            assert!(default_group(c).is_some(), "{name} › {c}");
        }
    }
}
