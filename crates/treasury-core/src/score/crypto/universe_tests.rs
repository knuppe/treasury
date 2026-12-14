use super::*;

#[test]
fn the_universe_leaves_stablecoins_and_excluded_categories_out() {
    let rows = coingecko::parse_top_markets(coingecko::tests::TOP.as_bytes()).unwrap();
    let none = BTreeSet::new();
    // Tether is a stablecoin by the methodology's own symbols, even without any list.
    let all = select(&rows, &none, &none, 10);
    assert_eq!(
        all.iter().map(|c| c.symbol.as_str()).collect::<Vec<_>>(),
        ["BTC", "AAVE"]
    );
    assert_eq!(all[0].market_cap_usd, 1.2e12);
    let excluded: BTreeSet<String> = ["aave".to_string()].into_iter().collect();
    assert_eq!(select(&rows, &excluded, &none, 10).len(), 1);
    let stables: BTreeSet<String> = ["bitcoin".to_string()].into_iter().collect();
    assert_eq!(select(&rows, &none, &stables, 10)[0].id, "aave");
    assert_eq!(select(&rows, &none, &none, 1).len(), 1);
    // Two coins with the same symbol: the larger one (first in the list) keeps it.
    let mut twice = rows.clone();
    twice.push(coingecko::Coin {
        id: "aave-fake".into(),
        symbol: "AAVE".into(),
        name: "Fake".into(),
        market_cap_usd: Some(1.0),
        ..Default::default()
    });
    assert_eq!(select(&twice, &none, &none, 10).len(), 2);
}
