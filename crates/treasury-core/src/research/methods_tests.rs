use super::*;

fn row(t: &str, class: AssetClass, sector: &str, m: &[(&str, f64)]) -> UniverseRow {
    UniverseRow {
        ticker: t.into(),
        asset_id: None,
        issuer_id: None,
        name: format!("{t} S.A."),
        class,
        sector: Some(sector.into()),
        segment: None,
        currency: "BRL".into(),
        metrics: m.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        score_band: None,
        red_flags: None,
    }
}

#[test]
fn every_recipe_loads_with_its_texts() {
    let all = list();
    assert_eq!(all.len(), 5);
    for m in &all {
        assert_eq!(m.version, VERSION);
        assert!(!m.name.starts_with("nucleo-"), "{}", m.name);
        assert!(!m.criteria.is_empty());
        for c in &m.criteria {
            if let Some(a) = &c.adapted {
                assert!(!a.starts_with("nucleo-"), "{a}");
            }
        }
    }
}

#[test]
fn magic_formula_sums_both_ranks_and_skips_financials() {
    let r = recipe("magic_formula").unwrap();
    let liq = ("liquidity", 5e6);
    let universe = vec![
        row(
            "AAAA3",
            AssetClass::StockBr,
            "Varejo",
            &[liq, ("earnings_yield", 0.20), ("magic_roc", 0.10)],
        ),
        row(
            "BBBB3",
            AssetClass::StockBr,
            "Varejo",
            &[liq, ("earnings_yield", 0.10), ("magic_roc", 0.40)],
        ),
        row(
            "CCCC3",
            AssetClass::StockBr,
            "Varejo",
            &[liq, ("earnings_yield", 0.15), ("magic_roc", 0.30)],
        ),
        row(
            "BANC4",
            AssetClass::StockBr,
            "Bancos",
            &[liq, ("earnings_yield", 0.5), ("magic_roc", 0.9)],
        ),
        row(
            "ILIQ3",
            AssetClass::StockBr,
            "Varejo",
            &[
                ("liquidity", 1e3),
                ("earnings_yield", 0.9),
                ("magic_roc", 0.9),
            ],
        ),
        row(
            "NEGA3",
            AssetClass::StockBr,
            "Varejo",
            &[liq, ("earnings_yield", -0.1), ("magic_roc", 0.3)],
        ),
    ];
    let run = run_on(&r, &universe, "2026-10-27");
    assert_eq!(
        run.evaluated, 4,
        "bank and illiquid are left out before the criteria"
    );
    // EY: A 1, C 2, B 3; ROC: B 1, C 2, A 3 → sums A 4, B 4, C 4 → tie broken by ticker.
    let order: Vec<&str> = run.rows.iter().map(|x| x.ticker.as_str()).collect();
    assert_eq!(order, ["AAAA3", "BBBB3", "CCCC3"]);
    assert_eq!(run.rows[0].order_value, Some(4.0));
}

#[test]
fn graham_checks_product_and_percentile_and_explains_what_failed() {
    let r = recipe("graham_defensivo").unwrap();
    let base = |pl: f64, cap: f64| {
        vec![
            ("liquidity", 5e6),
            ("market_cap", cap),
            ("current_ratio", 2.5),
            ("loss_years_10y", 0.0),
            ("dividend_years", 12.0),
            ("eps_growth_10y", 0.5),
            ("pl", pl),
            ("pvp", 1.2),
            ("graham_upside", 0.3),
        ]
    };
    let universe = vec![
        row("GOOD3", AssetClass::StockBr, "Indústria", &base(10.0, 9e9)),
        row("CARO3", AssetClass::StockBr, "Indústria", &base(20.0, 8e9)),
        row("PEQU3", AssetClass::StockBr, "Indústria", &base(8.0, 1e8)),
    ];
    let run = run_on(&r, &universe, "2026-10-27");
    assert_eq!(
        run.rows
            .iter()
            .map(|x| x.ticker.as_str())
            .collect::<Vec<_>>(),
        ["GOOD3"]
    );
    let (checked, _) = evaluate(&r, &universe);
    let caro = &checked.iter().find(|(u, _)| u.ticker == "CARO3").unwrap().1;
    let failed: Vec<&str> = caro
        .iter()
        .filter(|c| !c.passed)
        .map(|c| c.id.as_str())
        .collect();
    // Mid-universe (percentile 50 < 67), P/E 20 > 15 and P/E × P/B = 24 > 22.5.
    assert_eq!(failed, ["tamanho", "pl", "pl_pvp"]);
    let pl_pvp = caro.iter().find(|c| c.id == "pl_pvp").unwrap();
    assert_eq!(pl_pvp.actual, Some(24.0));
    let pequena = &checked.iter().find(|(u, _)| u.ticker == "PEQU3").unwrap().1;
    assert!(pequena.iter().any(|c| c.id == "tamanho" && !c.passed));
}

#[test]
fn optional_criteria_pass_without_data() {
    let r = recipe("fii_desconto").unwrap();
    let universe = vec![row(
        "FUND11",
        AssetClass::Fii,
        "Fundos imobiliários",
        &[
            ("liquidity", 1e6),
            ("pvp", 0.9),
            ("dy", 0.10),
            ("holders", 20000.0),
        ],
    )];
    let run = run_on(&r, &universe, "2026-10-27");
    assert_eq!(run.passing, 1);
    assert!(
        run.rows[0]
            .checks
            .iter()
            .any(|c| c.id == "vacancia" && c.missing && c.passed)
    );
}
