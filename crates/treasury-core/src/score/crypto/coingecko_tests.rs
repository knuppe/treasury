use super::*;

pub(crate) const COIN: &str = r#"{"id":"bitcoin","symbol":"btc","name":"Bitcoin","categories":["Smart Contract Platform","Layer 1 (L1)","FTX Holdings"],"genesis_date":"2009-01-03","market_cap_rank":1,"watchlist_portfolio_users":2000000,"market_data":{"current_price":{"usd":80000.0},"ath":{"usd":126000.0},"ath_change_percentage":{"usd":-36.5},"market_cap":{"usd":1600000000000.0},"market_cap_rank":1,"fully_diluted_valuation":{"usd":1680000000000.0},"total_volume":{"usd":40000000000.0},"total_supply":19900000.0,"max_supply":21000000.0,"circulating_supply":19900000.0},"developer_data":{"forks":36000,"stars":73000,"commit_count_4_weeks":120}}"#;
pub(crate) const STABLE: &str = r#"{"id":"tether","symbol":"usdt","name":"Tether","categories":["Stablecoins","USD Stablecoin"],"genesis_date":null,"market_cap_rank":3,"market_data":{"current_price":{"usd":0.9994},"ath":{"usd":1.32},"ath_change_percentage":{"usd":-24.4},"market_cap":{"usd":183000000000.0},"fully_diluted_valuation":{"usd":183000000000.0},"total_volume":{"usd":90000000000.0},"total_supply":183000000000.0,"max_supply":null,"circulating_supply":183000000000.0},"developer_data":{"stars":0,"commit_count_4_weeks":0}}"#;

#[test]
fn parses_coin_markets_and_chart() {
    let c = parse_coin(COIN.as_bytes()).unwrap();
    assert_eq!(c.id, "bitcoin");
    assert_eq!(c.symbol, "BTC");
    assert_eq!(c.rank, Some(1.0));
    assert_eq!(c.genesis_date, NaiveDate::from_ymd_opt(2009, 1, 3));
    assert!((c.ath_drawdown.unwrap() - 0.365).abs() < 1e-12);
    assert_eq!(c.max_supply, Some(21_000_000.0));
    assert_eq!(c.commits_4w, Some(120.0));
    assert!(!is_stablecoin(&c));
    let t = parse_coin(STABLE.as_bytes()).unwrap();
    assert!(is_stablecoin(&t));
    assert_eq!(t.max_supply, None);
    assert_eq!(t.genesis_date, None);
    // Two "ETH": the one with the larger market cap wins.
    let m = br#"[{"id":"ethereum","symbol":"eth","market_cap":3e11},{"id":"eth-fake","symbol":"eth","market_cap":5},{"id":"bitcoin","symbol":"btc","market_cap":1.6e12}]"#;
    let ids = parse_markets(m).unwrap();
    assert_eq!(
        ids,
        vec![
            ("BTC".to_string(), "bitcoin".to_string()),
            ("ETH".into(), "ethereum".into())
        ]
    );
    // Supply: 100 → 102 units (market cap ÷ price) in 365 days.
    let day = 86_400_000i64;
    let chart = format!(
        r#"{{"prices":[[0,10.0],[{a},20.0]],"market_caps":[[0,1000.0],[{a},2040.0]],"total_volumes":[]}}"#,
        a = 365 * day
    );
    let (d, g) = parse_supply_growth(chart.as_bytes()).unwrap().unwrap();
    assert!((g - 0.02).abs() < 1e-12);
    assert_eq!(d, NaiveDate::from_ymd_opt(1971, 1, 1).unwrap());
    assert!(parse_coin(b"{}").is_err());
}

pub(crate) const TOP: &str = r#"[{"id":"bitcoin","symbol":"btc","name":"Bitcoin","current_price":60000.0,"market_cap":1.2e12,"market_cap_rank":1,"fully_diluted_valuation":1.26e12,"total_volume":3.0e10,"circulating_supply":19900000.0,"total_supply":19900000.0,"max_supply":21000000.0,"ath":126000.0,"ath_change_percentage":-52.4},{"id":"tether","symbol":"usdt","name":"Tether","current_price":1.0,"market_cap":1.8e11,"market_cap_rank":3,"fully_diluted_valuation":1.8e11,"total_volume":9.0e10,"circulating_supply":1.8e11,"total_supply":1.8e11,"max_supply":null,"ath":1.32,"ath_change_percentage":-24.4},{"id":"aave","symbol":"aave","name":"Aave","current_price":92.0,"market_cap":1.4e9,"market_cap_rank":34,"fully_diluted_valuation":1.47e9,"total_volume":2.0e8,"circulating_supply":15200000.0,"total_supply":16000000.0,"max_supply":16000000.0,"ath":661.0,"ath_change_percentage":-86.1},{"id":"no-cap","symbol":"x","name":"X","market_cap":null}]"#;

#[test]
fn parses_the_top_list_and_category_ids() {
    let top = parse_top_markets(TOP.as_bytes()).unwrap();
    // The row without a market value is left out; the order of the file is kept.
    assert_eq!(
        top.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["bitcoin", "tether", "aave"]
    );
    assert_eq!(top[0].symbol, "BTC");
    assert_eq!(top[0].rank, Some(1.0));
    assert_eq!(top[0].max_supply, Some(21_000_000.0));
    assert!((top[0].ath_drawdown.unwrap() - 0.524).abs() < 1e-12);
    assert_eq!(top[1].max_supply, None);
    // What only the coin's own page has stays empty.
    assert!(top[2].categories.is_empty() && top[2].commits_4w.is_none());
    let ids = parse_market_ids(TOP.as_bytes()).unwrap();
    assert!(ids.contains("tether") && ids.contains("no-cap"));
    assert!(parse_top_markets(b"{}").is_err());
    assert!(top_markets_url().contains("per_page=250"));
    assert!(category_url("stablecoins").contains("category=stablecoins"));
}

#[test]
#[ignore = "rede: CoinGecko"]
fn live_coingecko() {
    let body = ureq::get(&coin_url("bitcoin"))
        .header("User-Agent", crate::research::net::DEFAULT_USER_AGENT)
        .call()
        .unwrap()
        .body_mut()
        .read_to_vec()
        .unwrap();
    let c = parse_coin(&body).unwrap();
    assert!(c.market_cap_usd.unwrap() > 1e11, "{c:?}");
}
