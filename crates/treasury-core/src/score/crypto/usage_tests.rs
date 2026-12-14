use super::super::defillama::{self, tests as fixtures};
use super::*;

fn rules() -> (Vec<String>, Vec<String>) {
    (vec!["CEX".into(), "Chain".into()], vec!["Bridge".into()])
}

fn coins(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn fees_revenue_and_value_locked_go_to_the_right_coin() {
    let chains = defillama::parse_chains(
        br#"[{"gecko_id":"ethereum","tvl":3.6e10,"tokenSymbol":"ETH","name":"Ethereum"},{"gecko_id":"hyperliquid","tvl":2.2e9,"tokenSymbol":"HYPE","name":"Hyperliquid L1"}]"#,
    )
    .unwrap();
    let rows = defillama::parse_fees(fixtures::FEES.as_bytes()).unwrap();
    let protocols = defillama::parse_protocols(fixtures::PROTOCOLS.as_bytes()).unwrap();
    let (pe, te) = rules();
    let r = Rules {
        protocol_exclude: &pe,
        tvl_exclude: &te,
    };
    let cs = coins(&[
        ("ethereum", "Ethereum"),
        ("hyperliquid", "Hyperliquid"),
        ("aave", "Aave"),
        ("uniswap", "Uniswap"),
        ("lido-dao", "Lido DAO"),
        ("okb", "OKB"),
        ("pepe", "Pepe"),
    ]);
    let u = by_coin(&chains, &rows, &rows, &protocols, &cs, &r);
    // A network gets its fees; nothing of the protocols that run on it.
    assert_eq!(u["ethereum"].chain_fees, Some(1.7e8));
    assert_eq!(u["ethereum"].protocol_revenue, None);
    // Aave V3 has no token id, but shares the group with Aave V2, which has.
    assert_eq!(u["aave"].protocol_revenue, Some(8.3e7));
    assert_eq!(u["aave"].protocol_tvl, Some(8.0e7 + 1.5e10));
    // Uniswap: no id anywhere, matched by the name of the group.
    assert_eq!(u["uniswap"].protocol_revenue, Some(5.2e7));
    assert_eq!(u["uniswap"].protocol_tvl, Some(1.2e9));
    // Network and protocol at once; the bridge's value is in transit, not locked.
    assert_eq!(u["hyperliquid"].chain_fees, Some(9.0e6));
    assert_eq!(u["hyperliquid"].protocol_revenue, Some(6.6e8));
    assert_eq!(u["hyperliquid"].protocol_tvl, None);
    // The id DefiLlama gives wins over the name ("Lido" ≠ "Lido DAO").
    assert_eq!(u["lido-dao"].protocol_tvl, Some(1.6e10));
    // An exchange's reserves are not a protocol of its token; a coin without use data
    // is left out.
    assert!(!u.contains_key("okb") && !u.contains_key("pepe"));
}

#[test]
fn a_name_that_fits_two_groups_or_two_coins_matches_nothing() {
    let protocols = defillama::parse_protocols(
        br#"[{"id":"1","name":"Sky","category":"Dexs","tvl":10},{"id":"2","name":"Sky Lending","parentProtocol":"parent#sky","category":"CDP","tvl":20},{"id":"3","name":"Orca","category":"Dexs","tvl":30},{"id":"4","name":"Mixed A","gecko_id":"a","parentProtocol":"parent#mixed","category":"Dexs","tvl":40},{"id":"5","name":"Mixed B","gecko_id":"b","parentProtocol":"parent#mixed","category":"Dexs","tvl":50}]"#,
    )
    .unwrap();
    let (pe, te) = rules();
    let r = Rules {
        protocol_exclude: &pe,
        tvl_exclude: &te,
    };
    // "Sky" names a protocol and a group: no match. Two coins called Orca: no match.
    let cs = coins(&[
        ("sky", "Sky"),
        ("orca", "Orca"),
        ("orca-2", "Orca"),
        ("a", "A"),
        ("b", "B"),
    ]);
    let u = by_coin(&[], &[], &[], &protocols, &cs, &r);
    // A group whose protocols name two different tokens belongs to neither.
    assert!(u.is_empty(), "{u:?}");
    // One coin, one group: matched.
    let one = by_coin(&[], &[], &[], &protocols, &coins(&[("orca", "Orca")]), &r);
    assert_eq!(one["orca"].protocol_tvl, Some(30.0));
}
