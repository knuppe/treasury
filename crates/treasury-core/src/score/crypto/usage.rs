//! Price against use: which network fees, protocol revenue and value locked belong to each
//! coin, from the DefiLlama lists. Pure: the lists come in already parsed.
//!
//! A network's fees and value locked go to the coin DefiLlama names as the network's own
//! (`gecko_id` of `/v2/chains`). A protocol goes to a coin when DefiLlama gives the token's
//! CoinGecko id on the protocol or on another protocol of the same group (Aave V2 carries
//! `aave`, so Aave V3 and V4 follow it), or, failing that, when exactly one group has the
//! coin's name (Uniswap V2, V3 and V4 form the group "Uniswap"; the coin is "Uniswap"). A
//! name that fits more than one group is left without a match: no data is better than the
//! data of another protocol.

use std::collections::{BTreeMap, BTreeSet};

use super::defillama::{Chain, FeeRow, Protocol};

/// DefiLlama categories left out of the match (methodology, `crypto.universe`).
pub struct Rules<'a> {
    /// Rows that are not a protocol of a token: exchanges, networks, foundations.
    pub protocol_exclude: &'a [String],
    /// Value that is in transit, not in use: bridges.
    pub tvl_exclude: &'a [String],
}

/// What the lists say about the use of one coin, in dollars.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    /// Fees paid by the users of the coin's own network in 12 months.
    pub chain_fees: Option<f64>,
    /// Revenue the coin's protocol kept in 12 months.
    pub protocol_revenue: Option<f64>,
    /// Value locked in the coin's protocol, bridges left out.
    pub protocol_tvl: Option<f64>,
}

fn key(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Group of a protocol: its parent, or itself when it has none.
fn group(parent: Option<&str>, id: &str) -> String {
    parent
        .map(str::to_string)
        .unwrap_or_else(|| format!("id#{id}"))
}

/// Use data of each coin of `coins` (CoinGecko id, name); coins without any are left out.
pub fn by_coin(
    chains: &[Chain],
    fees: &[FeeRow],
    revenue: &[FeeRow],
    protocols: &[Protocol],
    coins: &[(String, String)],
    rules: &Rules<'_>,
) -> BTreeMap<String, Usage> {
    let mut out: BTreeMap<String, Usage> = BTreeMap::new();
    let wanted: BTreeSet<&str> = coins.iter().map(|(id, _)| id.as_str()).collect();
    let add = |slot: &mut Option<f64>, v: f64| {
        if v > 0.0 {
            *slot = Some(slot.unwrap_or(0.0) + v);
        }
    };

    // Networks: the fees row has the network's name, the chains list its coin.
    let chain_coin: BTreeMap<String, &str> = chains
        .iter()
        .filter(|c| !c.name.trim().is_empty())
        .map(|c| (key(&c.name), c.gecko_id.as_str()))
        .collect();
    for f in fees.iter().filter(|f| f.chain) {
        if let Some(id) = chain_coin.get(&key(&f.name))
            && wanted.contains(id)
        {
            add(
                &mut out.entry((*id).to_string()).or_default().chain_fees,
                f.year_usd,
            );
        }
    }

    // Protocols: group → coin, first by the id DefiLlama gives, then by the name.
    let excluded = |category: &str| rules.protocol_exclude.iter().any(|c| c == category);
    let mut coin_of: BTreeMap<String, String> = BTreeMap::new();
    let mut ambiguous: BTreeSet<String> = BTreeSet::new();
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in protocols.iter().filter(|p| !excluded(&p.category)) {
        let g = group(p.parent.as_deref(), &p.id);
        match &p.parent {
            // `parent#uniswap` → "uniswap" (the display name comes from the fees rows).
            Some(parent) => {
                if let Some(slug) = parent.split_once('#').map(|x| x.1) {
                    let n = names.entry(g.clone()).or_default();
                    n.insert(key(slug));
                    n.insert(key(&slug.replace('-', " ")));
                }
            }
            None => {
                names.entry(g.clone()).or_default().insert(key(&p.name));
            }
        }
        if let Some(id) = &p.gecko_id {
            match coin_of.get(&g) {
                Some(other) if other != id => {
                    ambiguous.insert(g);
                }
                _ => {
                    coin_of.insert(g, id.clone());
                }
            }
        }
    }
    for f in fees
        .iter()
        .chain(revenue)
        .filter(|f| !f.chain && !excluded(&f.category))
    {
        let g = group(f.parent.as_deref(), &f.id);
        let name = match &f.parent {
            Some(_) => f.parent_name.as_deref(),
            None => Some(f.name.as_str()),
        };
        if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
            names.entry(g).or_default().insert(key(n));
        }
    }
    for g in &ambiguous {
        coin_of.remove(g);
    }
    let mut by_name: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (g, ns) in &names {
        if coin_of.contains_key(g) || ambiguous.contains(g) {
            continue;
        }
        for n in ns {
            by_name.entry(n.as_str()).or_default().insert(g.as_str());
        }
    }
    let matched: BTreeSet<String> = coin_of.values().cloned().collect();
    let mut by_match: Vec<(String, String)> = vec![];
    for (id, name) in coins {
        if matched.contains(id) {
            continue;
        }
        let mut candidates: BTreeSet<&str> = BTreeSet::new();
        for k in [key(name), key(id)] {
            if let Some(gs) = by_name.get(k.as_str()) {
                candidates.extend(gs.iter().copied());
            }
        }
        if candidates.len() == 1
            && let Some(g) = candidates.into_iter().next()
        {
            by_match.push((g.to_string(), id.clone()));
        }
    }
    // Two coins with the name of the same group: neither gets it.
    let mut claims: BTreeMap<&str, u32> = BTreeMap::new();
    for (g, _) in &by_match {
        *claims.entry(g.as_str()).or_default() += 1;
    }
    for (g, id) in &by_match {
        if claims[g.as_str()] == 1 {
            coin_of.insert(g.clone(), id.clone());
        }
    }

    for f in revenue
        .iter()
        .filter(|f| !f.chain && !excluded(&f.category))
    {
        if let Some(id) = coin_of.get(&group(f.parent.as_deref(), &f.id))
            && wanted.contains(id.as_str())
        {
            add(
                &mut out.entry(id.clone()).or_default().protocol_revenue,
                f.year_usd,
            );
        }
    }
    let in_transit = |category: &str| rules.tvl_exclude.iter().any(|c| c == category);
    for p in protocols
        .iter()
        .filter(|p| !excluded(&p.category) && !in_transit(&p.category) && !p.outside_parent)
    {
        if let Some(id) = coin_of.get(&group(p.parent.as_deref(), &p.id))
            && wanted.contains(id.as_str())
        {
            add(
                &mut out.entry(id.clone()).or_default().protocol_tvl,
                p.tvl_usd,
            );
        }
    }
    out.retain(|_, u| *u != Usage::default());
    out
}

#[cfg(test)]
mod tests {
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
}
