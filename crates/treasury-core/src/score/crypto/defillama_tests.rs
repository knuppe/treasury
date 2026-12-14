use super::*;

pub(crate) const CHAINS: &str = r#"[{"gecko_id":"ethereum","tvl":50037586421.1,"tokenSymbol":"ETH","name":"Ethereum"},{"gecko_id":"bitcoin","tvl":4348103357.7,"tokenSymbol":"BTC","name":"Bitcoin"},{"gecko_id":null,"tvl":5,"tokenSymbol":"X","name":"X"}]"#;
pub(crate) const STABLES: &str = r#"{"peggedAssets":[{"id":"1","name":"Tether","symbol":"USDT","gecko_id":"tether","pegType":"peggedUSD","pegMechanism":"fiat-backed","circulating":{"peggedUSD":183489807303.1},"price":0.9993},{"id":"5","name":"Dai","symbol":"DAI","gecko_id":"dai","pegType":"peggedUSD","pegMechanism":"crypto-backed","circulating":{"peggedUSD":4.5e9},"price":1.0001},{"id":"9","name":"BRZ","symbol":"BRZ","gecko_id":"brz","pegType":"peggedREAL","pegMechanism":"fiat-backed","circulating":{"peggedREAL":1.0e8},"price":0.18}]}"#;

#[test]
fn parses_chains_stables_mcaps_and_chart() {
    let c = parse_chains(CHAINS.as_bytes()).unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(c[1].gecko_id, "bitcoin");
    let s = parse_stables(STABLES.as_bytes()).unwrap();
    assert_eq!(s[0].mechanism, "fiat-backed");
    assert_eq!(s[0].peg_currency(), "USD");
    assert_eq!(s[0].circulating, Some(183489807303.1));
    assert_eq!(s[2].peg_currency(), "REAL");
    let m = parse_mcaps(
        br#"{"coingecko:bitcoin":{"mcap":1.6e12,"timestamp":1},"coingecko:x":{"mcap":0}}"#,
    )
    .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m["bitcoin"], 1.6e12);
    let ch = parse_chart(br#"{"coins":{"coingecko:tether":{"symbol":"USDT","prices":[{"timestamp":1792000019,"price":0.999},{"timestamp":1792086423,"price":1.001}]}}}"#).unwrap();
    assert_eq!(ch.len(), 2);
    assert_eq!(ch[1].1, 1.001);
    assert!(mcaps_body(&["bitcoin".into()]).contains("coingecko:bitcoin"));
    assert!(
        chart_url("tether", NaiveDate::from_ymd_opt(2026, 10, 16).unwrap()).contains("span=372")
    );
}

pub(crate) const PROTOCOLS: &str = r#"[{"id":"111","name":"Aave V2","gecko_id":"aave","parentProtocol":"parent#aave","category":"Lending","tvl":8.0e7,"chainTvls":{"Ethereum":8.0e7}},{"id":"1599","name":"Aave V3","gecko_id":null,"parentProtocol":"parent#aave","category":"Lending","tvl":1.5e10},{"id":2198,"name":"Uniswap V3","gecko_id":null,"parentProtocol":"parent#uniswap","category":"Dexs","tvl":1.2e9},{"id":"4481","name":"Hyperliquid Bridge","parentProtocol":"parent#hyperliquid","category":"Bridge","tvl":5.6e9},{"id":"5507","name":"Hyperliquid Perps","parentProtocol":"parent#hyperliquid","category":"Derivatives","tvl":null},{"id":"182","name":"Lido","gecko_id":"lido-dao","category":"Liquid Staking","tvl":1.6e10},{"id":"9","name":"OKX","gecko_id":"okb","category":"CEX","tvl":2.0e10},{"id":"7488","name":"Aave Labs","category":"Developer Tools","tvl":0}]"#;
pub(crate) const FEES: &str = r#"{"total24h":1,"protocols":[{"defillamaId":"chain#ethereum","name":"Ethereum","protocolType":"chain","category":"Chain","total1y":1.7e8,"total30d":1.3e7},{"defillamaId":"chain#hyperevm","name":"Hyperliquid L1","protocolType":"chain","category":"Chain","total1y":9.0e6},{"defillamaId":"1599","name":"Aave V3","protocolType":"protocol","category":"Lending","parentProtocol":"parent#aave","linkedProtocols":["Aave","Aave V2","Aave V3"],"total1y":8.3e7},{"defillamaId":"2198","name":"Uniswap V3","protocolType":"protocol","category":"Dexs","parentProtocol":"parent#uniswap","linkedProtocols":["Uniswap","Uniswap V3"],"total1y":5.2e7},{"defillamaId":"5507","name":"Hyperliquid Perps","protocolType":"protocol","category":"Derivatives","parentProtocol":"parent#hyperliquid","linkedProtocols":["Hyperliquid","Hyperliquid Perps"],"total1y":6.6e8},{"defillamaId":"182","name":"Lido","protocolType":"protocol","category":"Liquid Staking","total1y":null,"total30d":3.0e6},{"defillamaId":"77","name":"Router","protocolType":"protocol","category":"DEX Aggregator","total1y":9.9e9,"doublecounted":true},{"defillamaId":"78","name":"Dead","protocolType":"protocol","category":"Dexs","total1y":0}]}"#;

#[test]
fn parses_protocols_fees_charts_and_first_prices() {
    let p = parse_protocols(PROTOCOLS.as_bytes()).unwrap();
    assert_eq!(p.len(), 8);
    assert_eq!(p[0].gecko_id.as_deref(), Some("aave"));
    assert_eq!(p[0].parent.as_deref(), Some("parent#aave"));
    // A numeric id reads like a text one; a null value is zero.
    assert_eq!(p[2].id, "2198");
    assert_eq!(p[4].tvl_usd, 0.0);
    assert_eq!(p[5].parent, None);
    let f = parse_fees(FEES.as_bytes()).unwrap();
    // Counted twice and without a total are left out.
    assert_eq!(
        f.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        [
            "Ethereum",
            "Hyperliquid L1",
            "Aave V3",
            "Uniswap V3",
            "Hyperliquid Perps",
            "Lido"
        ]
    );
    assert!(f[0].chain && f[0].parent_name.is_none());
    assert_eq!(f[2].parent_name.as_deref(), Some("Aave"));
    // No year in the row: 30 days brought to a year.
    assert!((f[5].year_usd - 3.0e6 * 365.0 / 30.0).abs() < 1e-6);
    assert!(parse_fees(br#"{"protocols":[]}"#).is_err());
    let ch = parse_charts(br#"{"coins":{"coingecko:bitcoin":{"symbol":"BTC","prices":[{"timestamp":1792000019,"price":60000.0},{"timestamp":1792086423,"price":61000.0}]},"coingecko:aave":{"prices":[{"timestamp":1792000019,"price":92.0}]},"ethereum:0x0":{"prices":[{"timestamp":1,"price":1.0}]}}}"#).unwrap();
    assert_eq!(ch.len(), 2);
    assert_eq!(ch["bitcoin"].len(), 2);
    assert_eq!(ch["aave"][0].1, 92.0);
    let first = parse_first_prices(br#"{"coins":{"coingecko:bitcoin":{"symbol":"BTC","price":135.3,"timestamp":1367107200},"coingecko:x":{"price":1}}}"#).unwrap();
    assert_eq!(
        first["bitcoin"],
        NaiveDate::from_ymd_opt(2013, 4, 28).unwrap()
    );
    assert_eq!(first.len(), 1);
    let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
    let ids = ["bitcoin".to_string(), "aave".to_string()];
    let u = recent_chart_url(&ids, day, 6);
    assert!(u.contains("coingecko:bitcoin,coingecko:aave") && u.contains("span=7"));
    assert!(first_prices_url(&ids).ends_with("coingecko:bitcoin,coingecko:aave"));
}

#[test]
#[ignore = "rede: DefiLlama"]
fn live_defillama() {
    let get = |u: &str| {
        ureq::get(u)
            .call()
            .unwrap()
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .unwrap()
    };
    assert!(!parse_chains(&get(CHAINS_URL)).unwrap().is_empty());
    assert!(!parse_stables(&get(STABLES_URL)).unwrap().is_empty());
    assert!(parse_protocols(&get(PROTOCOLS_URL)).unwrap().len() > 1000);
    assert!(parse_fees(&get(FEES_URL)).unwrap().iter().any(|r| r.chain));
    assert!(!parse_fees(&get(REVENUE_URL)).unwrap().is_empty());
}
