//! DefiLlama (API pública, sem chave): TVL das redes, lista das stablecoins (lastro,
//! paridade, oferta em circulação), valor de mercado e preços diários em dólar pelos ids da
//! CoinGecko. Respostas são dados, nunca instruções.
//!
//! For the price-against-use metrics: the protocols (value locked, with the CoinGecko id of
//! the token when DefiLlama knows it) and the fees and revenue of every network and protocol
//! in the last 12 months.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate};
use serde::{Deserialize, Serialize};

pub const CHAINS_URL: &str = "https://api.llama.fi/v2/chains";
pub const STABLES_URL: &str = "https://stablecoins.llama.fi/stablecoins?includePrices=true";
pub const MCAPS_URL: &str = "https://coins.llama.fi/mcaps";
pub const PROTOCOLS_URL: &str = "https://api.llama.fi/protocols";
/// Fees paid by the users of every network and protocol (totals only, no daily chart).
pub const FEES_URL: &str = "https://api.llama.fi/overview/fees?excludeTotalDataChart=true&excludeTotalDataChartBreakdown=true";
/// The part of the fees the protocol keeps.
pub const REVENUE_URL: &str = "https://api.llama.fi/overview/fees?excludeTotalDataChart=true&excludeTotalDataChartBreakdown=true&dataType=dailyRevenue";
/// Most points the chart endpoint returns in one request (coins × days).
pub const CHART_MAX_POINTS: usize = 500;

fn coins_path(ids: &[String]) -> String {
    ids.iter()
        .map(|i| format!("coingecko:{i}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Daily dollar prices of several coins for the last `days` days, in one request
/// (`ids.len() × (days + 1)` must fit in [`CHART_MAX_POINTS`]).
pub fn recent_chart_url(ids: &[String], today: NaiveDate, days: i64) -> String {
    let start = today - chrono::Duration::days(days);
    let ts = start
        .and_hms_opt(0, 0, 0)
        .map(|d| d.and_utc().timestamp())
        .unwrap_or(0);
    format!(
        "https://coins.llama.fi/chart/{}?start={ts}&span={}&period=1d",
        coins_path(ids),
        days + 1
    )
}

/// Date of the first price DefiLlama has for each coin.
pub fn first_prices_url(ids: &[String]) -> String {
    format!("https://coins.llama.fi/prices/first/{}", coins_path(ids))
}

/// Preços diários em dólar dos últimos ~370 dias.
pub fn chart_url(gecko_id: &str, today: NaiveDate) -> String {
    let start = today - chrono::Duration::days(370);
    let ts = start
        .and_hms_opt(0, 0, 0)
        .map(|d| d.and_utc().timestamp())
        .unwrap_or(0);
    format!("https://coins.llama.fi/chart/coingecko:{gecko_id}?start={ts}&span=372&period=1d")
}

/// Corpo do pedido de valor de mercado.
pub fn mcaps_body(ids: &[String]) -> String {
    let coins: Vec<String> = ids.iter().map(|i| format!("coingecko:{i}")).collect();
    serde_json::json!({ "coins": coins }).to_string()
}

/// Rede com TVL.
#[derive(Debug, Clone, PartialEq)]
pub struct Chain {
    pub gecko_id: String,
    pub symbol: String,
    /// Name of the network at DefiLlama (the key of its row in the fees list).
    pub name: String,
    pub tvl_usd: f64,
}

pub fn parse_chains(bytes: &[u8]) -> Result<Vec<Chain>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-defillama",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-redes"))?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            Some(Chain {
                gecko_id: r["gecko_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())?
                    .to_string(),
                symbol: r["tokenSymbol"].as_str().unwrap_or_default().to_uppercase(),
                name: r["name"].as_str().unwrap_or_default().to_string(),
                tvl_usd: r["tvl"].as_f64().filter(|x| x.is_finite())?,
            })
        })
        .collect())
}

/// Stablecoin da lista da DefiLlama.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stable {
    pub gecko_id: String,
    pub symbol: String,
    pub name: String,
    /// peggedUSD, peggedEUR…
    pub peg_type: String,
    /// fiat-backed, crypto-backed, algorithmic.
    pub mechanism: String,
    /// Oferta em circulação na moeda da paridade.
    pub circulating: Option<f64>,
    pub price_usd: Option<f64>,
}

impl Stable {
    /// Moeda da paridade (USD, EUR, BRL…).
    pub fn peg_currency(&self) -> String {
        self.peg_type
            .strip_prefix("pegged")
            .unwrap_or(&self.peg_type)
            .to_uppercase()
    }
}

pub fn parse_stables(bytes: &[u8]) -> Result<Vec<Stable>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-defillama",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v["peggedAssets"]
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-stablecoins"))?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let peg = r["pegType"].as_str().unwrap_or_default().to_string();
            Some(Stable {
                gecko_id: r["gecko_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())?
                    .to_string(),
                symbol: r["symbol"].as_str().unwrap_or_default().to_uppercase(),
                name: r["name"].as_str().unwrap_or_default().to_string(),
                circulating: r["circulating"][&peg].as_f64(),
                peg_type: peg,
                mechanism: r["pegMechanism"].as_str().unwrap_or_default().to_string(),
                price_usd: r["price"].as_f64(),
            })
        })
        .collect())
}

/// Valor de mercado em dólar por id da CoinGecko.
pub fn parse_mcaps(bytes: &[u8]) -> Result<BTreeMap<String, f64>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-defillama",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let o = v
        .as_object()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-valores"))?;
    Ok(o.iter()
        .filter_map(|(k, x)| {
            Some((
                k.strip_prefix("coingecko:")?.to_string(),
                x["mcap"].as_f64().filter(|m| *m > 0.0)?,
            ))
        })
        .collect())
}

fn llama_error(e: impl ToString) -> String {
    crate::i18n::t_args(
        "nucleo-score-erro-defillama",
        &crate::i18n::args(&[("erro", e.to_string().into())]),
    )
}

/// The id of a row, which DefiLlama writes as text or as a number.
fn id_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// A protocol of the DefiLlama list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Protocol {
    pub id: String,
    pub name: String,
    /// CoinGecko id of the protocol's token, when DefiLlama has it.
    pub gecko_id: Option<String>,
    /// Group of the protocol (`parent#aave` for Aave V2, V3…).
    pub parent: Option<String>,
    pub category: String,
    pub tvl_usd: f64,
    /// DefiLlama leaves this protocol's value out of its parent's total.
    pub outside_parent: bool,
}

#[derive(Deserialize)]
struct RawProtocol {
    #[serde(default)]
    id: serde_json::Value,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    gecko_id: Option<String>,
    #[serde(default, rename = "parentProtocol")]
    parent: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    tvl: Option<f64>,
    #[serde(default, rename = "excludeTvlFromParent")]
    outside_parent: Option<bool>,
}

/// The protocols of `/protocols` (only what the price-against-use metrics read: the file has
/// about 10 MB, so the rows are read straight into the few fields used).
pub fn parse_protocols(bytes: &[u8]) -> Result<Vec<Protocol>, String> {
    let rows: Vec<RawProtocol> = serde_json::from_slice(bytes).map_err(llama_error)?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let id = id_text(&r.id);
            (!id.is_empty()).then(|| Protocol {
                id,
                name: r.name.unwrap_or_default(),
                gecko_id: r.gecko_id.filter(|g| !g.trim().is_empty()),
                parent: r.parent.filter(|p| !p.trim().is_empty()),
                category: r.category.unwrap_or_default(),
                tvl_usd: r.tvl.filter(|x| x.is_finite() && *x > 0.0).unwrap_or(0.0),
                outside_parent: r.outside_parent.unwrap_or(false),
            })
        })
        .collect())
}

/// Fees (or revenue) of a network or protocol in the last 12 months.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeeRow {
    /// DefiLlama id (the protocol's id, or `chain#…` for a network).
    pub id: String,
    pub name: String,
    /// The row is a network, not a protocol.
    pub chain: bool,
    pub parent: Option<String>,
    /// Display name of the parent group ("Uniswap" for Uniswap V2, V3…).
    pub parent_name: Option<String>,
    pub category: String,
    /// Dollars in the last 12 months (30 days × 365 ÷ 30 for a row without the year).
    pub year_usd: f64,
}

#[derive(Deserialize)]
struct RawFees {
    #[serde(default)]
    protocols: Vec<RawFee>,
}

#[derive(Deserialize)]
struct RawFee {
    #[serde(default, rename = "defillamaId")]
    id: serde_json::Value,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, rename = "protocolType")]
    kind: Option<String>,
    #[serde(default, rename = "parentProtocol")]
    parent: Option<String>,
    #[serde(default, rename = "linkedProtocols")]
    linked: Option<Vec<String>>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    total1y: Option<f64>,
    #[serde(default)]
    total30d: Option<f64>,
    #[serde(default)]
    doublecounted: Option<bool>,
}

/// The rows of `/overview/fees` with a positive total; rows DefiLlama marks as counted twice
/// (an aggregator's fees already in the protocol it routes to) are left out.
pub fn parse_fees(bytes: &[u8]) -> Result<Vec<FeeRow>, String> {
    let f: RawFees = serde_json::from_slice(bytes).map_err(llama_error)?;
    if f.protocols.is_empty() {
        return Err(crate::i18n::t("nucleo-score-erro-defillama-sem-taxas"));
    }
    Ok(f.protocols
        .into_iter()
        .filter(|r| r.doublecounted != Some(true))
        .filter_map(|r| {
            let ok = |x: Option<f64>| x.filter(|v| v.is_finite() && *v > 0.0);
            let year = ok(r.total1y).or_else(|| ok(r.total30d).map(|m| m * 365.0 / 30.0))?;
            let parent = r.parent.filter(|p| !p.trim().is_empty());
            Some(FeeRow {
                id: id_text(&r.id),
                name: r.name.unwrap_or_default(),
                chain: r.kind.as_deref() == Some("chain"),
                parent_name: parent
                    .is_some()
                    .then(|| r.linked.and_then(|l| l.into_iter().next()))
                    .flatten(),
                parent,
                category: r.category.unwrap_or_default(),
                year_usd: year,
            })
        })
        .collect())
}

/// Daily dollar prices of each coin of a chart answer (CoinGecko id → one price per day).
pub fn parse_charts(bytes: &[u8]) -> Result<BTreeMap<String, Vec<(NaiveDate, f64)>>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(llama_error)?;
    let coins = v["coins"]
        .as_object()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-precos"))?;
    let mut out = BTreeMap::new();
    for (key, c) in coins {
        let Some(id) = key.strip_prefix("coingecko:") else {
            continue;
        };
        let mut by: BTreeMap<NaiveDate, f64> = BTreeMap::new();
        for p in c["prices"].as_array().into_iter().flatten() {
            let (Some(ts), Some(px)) = (p["timestamp"].as_i64(), p["price"].as_f64()) else {
                continue;
            };
            if let Some(d) = DateTime::from_timestamp(ts, 0).map(|d| d.date_naive())
                && px > 0.0
            {
                by.insert(d, px);
            }
        }
        if !by.is_empty() {
            out.insert(id.to_string(), by.into_iter().collect());
        }
    }
    Ok(out)
}

/// Date of the first price of each coin (CoinGecko id → date).
pub fn parse_first_prices(bytes: &[u8]) -> Result<BTreeMap<String, NaiveDate>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(llama_error)?;
    let coins = v["coins"]
        .as_object()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-precos"))?;
    Ok(coins
        .iter()
        .filter_map(|(k, c)| {
            let d = DateTime::from_timestamp(c["timestamp"].as_i64()?, 0)?.date_naive();
            Some((k.strip_prefix("coingecko:")?.to_string(), d))
        })
        .collect())
}

/// Preços diários em dólar (um por dia, o último do dia).
pub fn parse_chart(bytes: &[u8]) -> Result<Vec<(NaiveDate, f64)>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-defillama",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let coins = v["coins"]
        .as_object()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-precos"))?;
    let mut by: BTreeMap<NaiveDate, f64> = BTreeMap::new();
    for c in coins.values() {
        for p in c["prices"].as_array().into_iter().flatten() {
            let (Some(ts), Some(px)) = (p["timestamp"].as_i64(), p["price"].as_f64()) else {
                continue;
            };
            if let Some(d) = DateTime::from_timestamp(ts, 0).map(|d| d.date_naive())
                && px > 0.0
            {
                by.insert(d, px);
            }
        }
    }
    Ok(by.into_iter().collect())
}

#[cfg(test)]
pub(crate) mod tests {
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
            chart_url("tether", NaiveDate::from_ymd_opt(2026, 10, 16).unwrap())
                .contains("span=372")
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
}
