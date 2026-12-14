use super::*;

fn row(ticker: &str, class: AssetClass, m: &[(&str, f64)]) -> UniverseRow {
    UniverseRow {
        ticker: ticker.into(),
        asset_id: None,
        issuer_id: None,
        name: ticker.into(),
        class,
        sector: Some("Indústria".into()),
        segment: None,
        currency: "BRL".into(),
        metrics: m.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        score_band: None,
        red_flags: None,
    }
}

#[test]
fn catalog_loads_with_labels_and_rules() {
    let d = defs();
    assert!(d.len() >= 20);
    let keys: HashSet<&str> = d.iter().map(|x| x.key.as_str()).collect();
    assert_eq!(keys.len(), d.len(), "unique keys");
    let fields: HashSet<String> = crate::research::indicators::catalog()
        .into_iter()
        .map(|i| i.key)
        .collect();
    for t in d {
        for c in t.rules.iter().flat_map(|r| r.all.iter()) {
            assert!(
                fields.contains(&c.field)
                    || ["score_band", "red_flags"].contains(&c.field.as_str()),
                "{}: {}",
                t.key,
                c.field
            );
        }
        if let Some(m) = &t.method {
            assert!(methods::list().iter().any(|x| &x.key == m), "{m}");
        }
    }
    let c = catalog(&[], "2026-10-27");
    let never = c.iter().find(|x| x.key == "nunca_prejuizo").unwrap();
    assert!(!never.label.starts_with("nucleo-"), "{}", never.label);
    assert!(!never.group_label.starts_with("nucleo-"));
    assert!(
        never.rule.contains("prejuízo") || never.rule.contains("10"),
        "{}",
        never.rule
    );
    let dy = c.iter().find(|x| x.key == "dy_alto").unwrap();
    assert!(dy.rule.contains("FIIs"), "rule per class: {}", dy.rule);
}

#[test]
fn tags_follow_the_rule_of_each_class() {
    let rows = vec![
        row(
            "BOMA3",
            AssetClass::StockBr,
            &[
                ("loss_years_10y", 0.0),
                ("eps_growth_10y", 0.4),
                ("dy", 0.07),
                ("dividend_years", 12.0),
                ("net_debt_ebitda", 0.5),
            ],
        ),
        // Without the 10 fiscal years: "never made a loss" does not apply.
        row(
            "NOVA3",
            AssetClass::StockBr,
            &[("loss_years_10y", 0.0), ("dy", 0.07)],
        ),
        // FII: a 7% DY is not high for an FII (the FII rule asks for 10%).
        row(
            "XPTO11",
            AssetClass::Fii,
            &[("dy", 0.07), ("holders", 200_000.0)],
        ),
    ];
    let t = of_universe(&rows, "2026-10-27");
    let has = |tk: &str, k: &str| t.get(tk).is_some_and(|v| v.iter().any(|x| x == k));
    assert!(has("BOMA3", "nunca_prejuizo"));
    assert!(has("BOMA3", "proventos_10_anos") && has("BOMA3", "proventos_5_anos"));
    assert!(has("BOMA3", "dy_alto") && has("BOMA3", "divida_baixa"));
    assert!(!has("NOVA3", "nunca_prejuizo"));
    assert!(has("NOVA3", "dy_alto"));
    assert!(!has("XPTO11", "dy_alto"));
    assert!(has("XPTO11", "muitos_cotistas"));
    assert!(validate(&["nunca_prejuizo".into()]).is_ok());
    assert!(validate(&["inventada".into()]).is_err());
}
