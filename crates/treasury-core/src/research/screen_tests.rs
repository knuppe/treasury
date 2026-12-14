use super::*;
use serde_json::json;

fn row(t: &str, class: AssetClass, sector: &str, m: &[(&str, f64)]) -> UniverseRow {
    UniverseRow {
        ticker: t.into(),
        asset_id: (t == "AAAA3").then(|| "a1".to_string()),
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

fn universe() -> Vec<UniverseRow> {
    vec![
        row(
            "AAAA3",
            AssetClass::StockBr,
            "Energia Elétrica",
            &[
                ("pl", 5.0),
                ("dy", 0.09),
                ("roe", 0.20),
                ("liquidity", 5e6),
                ("market_cap", 1e9),
            ],
        ),
        row(
            "BBBB4",
            AssetClass::StockBr,
            "Bancos",
            &[
                ("pl", 8.0),
                ("dy", 0.07),
                ("roe", 0.18),
                ("liquidity", 9e7),
                ("market_cap", 9e10),
            ],
        ),
        row(
            "CCCC3",
            AssetClass::StockBr,
            "Varejo",
            &[
                ("pl", -3.0),
                ("dy", 0.0),
                ("liquidity", 2e5),
                ("market_cap", 5e8),
            ],
        ),
        row(
            "DDDD3",
            AssetClass::StockBr,
            "Energia Elétrica",
            &[
                ("pl", 12.0),
                ("dy", 0.04),
                ("roe", 0.11),
                ("liquidity", 1e6),
                ("market_cap", 3e9),
            ],
        ),
        row(
            "FIII11",
            AssetClass::Fii,
            "Fundos imobiliários",
            &[("pvp", 0.9), ("dy", 0.11), ("liquidity", 3e6)],
        ),
    ]
}

fn q(v: serde_json::Value) -> ScreenQuery {
    serde_json::from_value(v).unwrap()
}

#[test]
fn screener_and_or_and_groups() {
    let u = universe();
    let none = HashSet::new();
    let run = |query: ScreenQuery| -> Vec<String> {
        validate(&query).unwrap();
        u.iter()
            .filter(|r| matches(r, &query, &none, &none))
            .map(|r| r.ticker.clone())
            .collect()
    };
    // AND: P/E < 10 and DY ≥ 6%.
    let and = q(
        json!({"conditions": [{"field": "pl", "op": "lt", "value": 10}, {"field": "dy", "op": "gte", "value": 0.06}]}),
    );
    assert_eq!(run(and.clone()), vec!["AAAA3", "BBBB4"]);
    assert_eq!(
        describe(&and),
        "P/L < 10 E Dividend yield (12 meses) ≥ 0.06"
    );
    // OR.
    let or = q(
        json!({"logic": "or", "conditions": [{"field": "pl", "op": "gt", "value": 10}, {"field": "class", "op": "eq", "value": "fii"}]}),
    );
    assert_eq!(run(or), vec!["DDDD3", "FIII11"]);
    // (P/E between 0 and 10 AND sector contains "energia") OR (P/B < 1).
    let groups = q(json!({"logic": "or", "groups": [
        {"conditions": [{"field": "pl", "op": "between", "value": [0, 10]}, {"field": "sector", "op": "contains", "value": "ENERGIA"}]},
        {"conditions": [{"field": "pvp", "op": "lt", "value": 1}]}
    ]}));
    assert_eq!(run(groups.clone()), vec!["AAAA3", "FIII11"]);
    assert!(describe(&groups).contains(") OU ("));
    // Missing metric does not pass a comparison; `missing` finds it.
    assert_eq!(
        run(q(
            json!({"conditions": [{"field": "roe", "op": "missing"}]})
        )),
        vec!["CCCC3", "FIII11"]
    );
    assert_eq!(
        run(q(
            json!({"conditions": [{"field": "ticker", "op": "in", "value": ["bbbb4", "XXXX3"]}]})
        )),
        vec!["BBBB4"]
    );
    // Readable errors.
    for bad in [
        json!({"conditions": [{"field": "nao_existe", "op": "gt", "value": 1}]}),
        json!({"conditions": [{"field": "pl", "op": "gt", "value": "dez"}]}),
        json!({"conditions": [{"field": "pl", "op": "between", "value": [1]}]}),
        json!({"conditions": [{"field": "sector", "op": "gt", "value": 1}]}),
        json!({"groups": [{"conditions": []}]}),
    ] {
        assert!(validate(&q(bad.clone())).is_err(), "{bad}");
    }
}

#[test]
fn universe_filter() {
    let u = universe();
    let none = HashSet::new();
    let f = UniverseFilter {
        classes: Some(vec![AssetClass::StockBr]),
        sectors: Some(vec!["energia eletrica".into()]),
        min_liquidity: Some(2e6),
        ..Default::default()
    };
    let hits: Vec<&str> = u
        .iter()
        .filter(|r| passes(r, &f, &none))
        .map(|r| r.ticker.as_str())
        .collect();
    assert_eq!(hits, vec!["AAAA3"]);
    let mine: HashSet<String> = ["a1".to_string()].into();
    let f = UniverseFilter {
        only_mine: Some(true),
        ..Default::default()
    };
    assert_eq!(u.iter().filter(|r| passes(r, &f, &mine)).count(), 1);
}

#[test]
fn tag_counts_are_faceted_by_the_screen() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE asset (id TEXT, ticker TEXT, archived INTEGER);
             CREATE TABLE trade (asset_id TEXT);
             CREATE TABLE watchlist_item (asset_id TEXT);",
    )
    .unwrap();
    let rows = universe();
    let run = |q: serde_json::Value| {
        run_screen(
            &conn,
            &rows,
            "2026-10-30",
            &ScreenArgs {
                filters: Some(serde_json::from_value(q).unwrap()),
                limit: Some(1),
                ..Default::default()
            },
        )
        .unwrap()
    };
    let n = |r: &ScreenResult, k: &str| r.tag_counts.get(k).copied().unwrap_or(0);
    // High DY: AAAA3, BBBB4 and the FII (10% for FII); of the three, two have high ROE.
    let r = run(json!({"logic": "and", "conditions": [], "groups": [], "tags": ["dy_alto"]}));
    assert_eq!(r.total, 3);
    assert_eq!(r.items.len(), 1, "the limit does not cut the counts");
    assert_eq!((n(&r, "dy_alto"), n(&r, "roe_alto")), (3, 2));
    assert_eq!(n(&r, "divida_baixa"), 0);
    // Two tagged: the two give the total of the slice.
    let r = run(json!({"logic": "and", "conditions": [], "groups": [],
        "tags": ["dy_alto", "roe_alto"]}));
    assert_eq!(r.total, 2);
    assert_eq!((n(&r, "dy_alto"), n(&r, "roe_alto")), (2, 2));
    // The universe slice (sector) also applies to the counts.
    let r = run(json!({"logic": "and", "conditions": [], "groups": [],
        "universe": {"sectors": ["Bancos"]}, "tags": ["dy_alto"]}));
    assert_eq!((r.total, n(&r, "dy_alto"), n(&r, "roe_alto")), (1, 1, 1));
}
