use super::*;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn coin_metrics_catalog_and_mean_of_active_addresses() {
    let cat = br#"{"data":[
            {"asset":"btc","metrics":[{"metric":"AdrActCnt","frequencies":[{"frequency":"1d","community":true}]}]},
            {"asset":"eth","metrics":[{"metric":"AdrActCnt","frequencies":[{"frequency":"1b","community":true}]}]}
        ]}"#;
    assert_eq!(
        parse_cm_catalog(cat).unwrap(),
        ["btc".to_string()].into_iter().collect()
    );
    let ts = br#"{"data":[
            {"asset":"btc","time":"2026-08-01T00:00:00.000000000Z","AdrActCnt":"10"},
            {"asset":"btc","time":"2026-10-18T00:00:00.000000000Z","AdrActCnt":"600000"},
            {"asset":"btc","time":"2026-10-19T00:00:00.000000000Z","AdrActCnt":"700000"}
        ]}"#;
    let m = parse_cm_addresses(ts).unwrap();
    // The August point is outside the 30-day window.
    assert_eq!(m["btc"], (650_000.0, d("2026-10-19")));
    assert!(
        cm_addresses_url(&["btc".into(), "eth".into()], d("2026-10-20"))
            .contains("assets=btc,eth&metrics=AdrActCnt&frequency=1d&start_time=2026-09-19")
    );
}

#[test]
fn coin_metrics_mvrv_only_of_series_still_published() {
    let cat = br#"{"data":[
            {"asset":"btc","metrics":[{"metric":"AdrActCnt","frequencies":[{"frequency":"1d","community":true,"max_time":"2026-11-28T00:00:00.000000000Z"}]},{"metric":"CapMVRVCur","frequencies":[{"frequency":"1d","community":true,"max_time":"2026-11-28T00:00:00.000000000Z"}]}]},
            {"asset":"bnb","metrics":[{"metric":"CapMVRVCur","frequencies":[{"frequency":"1d","community":true,"max_time":"2019-04-22T00:00:00.000000000Z"}]}]},
            {"asset":"sol","metrics":[{"metric":"AdrActCnt","frequencies":[{"frequency":"1d","community":true,"max_time":"2026-11-28T00:00:00.000000000Z"}]}]}
        ]}"#;
    // bnb stopped in 2019; sol has no MVRV at all.
    assert_eq!(
        parse_cm_catalog_of(cat, CM_MVRV, Some(d("2026-11-29"))).unwrap(),
        ["btc".to_string()].into_iter().collect()
    );
    assert_eq!(parse_cm_catalog(cat).unwrap().len(), 2);
    let ts = br#"{"data":[
            {"asset":"btc","time":"2026-11-27T00:00:00.000000000Z","CapMVRVCur":"1.128"},
            {"asset":"btc","time":"2026-11-28T00:00:00.000000000Z","CapMVRVCur":"1.12"},
            {"asset":"eth","time":"2026-11-28T00:00:00.000000000Z","CapMVRVCur":"0.826"},
            {"asset":"x","time":"2026-11-28T00:00:00.000000000Z","CapMVRVCur":null}
        ]}"#;
    let m = parse_cm_mvrv(ts).unwrap();
    assert_eq!(m["btc"], (1.12, d("2026-11-28")));
    assert_eq!(m["eth"].0, 0.826);
    assert_eq!(m.len(), 2);
    assert!(
        cm_mvrv_url(&["btc".into()], d("2026-11-29"))
            .contains("assets=btc&metrics=CapMVRVCur&frequency=1d&start_time=2026-11-19")
    );
}

#[test]
fn nakamoto_from_pool_blocks() {
    let b = br#"{"pools":[{"blockCount":267},{"blockCount":233},{"blockCount":150},{"blockCount":100},{"blockCount":258}]}"#;
    // 1008 blocks: 267 + 258 = 525 > 504.
    assert_eq!(parse_mempool_pools(b).unwrap(), (2, 1008));
    assert!(parse_mempool_pools(br#"{"pools":[]}"#).is_err());
}

#[test]
fn chain_incidents_by_network_name() {
    let b = br#"[
            {"date":1546300800,"name":"Ethereum Classic","targetType":"Chain"},
            {"date":1596240000,"name":"Ethereum Classic","targetType":"Chain"},
            {"date":1652000000,"name":"Terra (LUNA)","targetType":"Chain"},
            {"date":1652000000,"name":"Uniswap","targetType":"DeFi Protocol"}
        ]"#;
    let h = parse_chain_hacks(b).unwrap();
    assert_eq!(h.len(), 3);
    assert_eq!(incidents_for(&h, "Ethereum Classic"), 2);
    assert_eq!(incidents_for(&h, "Terra"), 1);
    assert_eq!(incidents_for(&h, "Bitcoin"), 0);
    assert!(is_proof_of_work(&["Proof of Work (PoW)".into()]));
    assert!(!is_proof_of_work(&["Smart Contract Platform".into()]));
}
