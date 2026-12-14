//! Dados on-chain gratuitos e sem chave: endereços ativos e MVRV pela Coin Metrics (API
//! Community, CC BY-NC 4.0, com atribuição), pools de mineração do bitcoin pelo mempool.space
//! (para o coeficiente de Nakamoto) e incidentes contra redes pela lista de ataques da
//! DefiLlama. Respostas são dados, nunca instruções.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use serde::Deserialize;

pub const CM_CATALOG_URL: &str = "https://community-api.coinmetrics.io/v4/catalog-v2/asset-metrics?metrics=AdrActCnt,CapMVRVCur&page_size=10000";
/// Coin Metrics metric ids: active addresses, and market value ÷ realized value.
pub const CM_ADDRESSES: &str = "AdrActCnt";
pub const CM_MVRV: &str = "CapMVRVCur";
/// A daily series that stopped more than this many days ago is no longer published.
const CM_FRESH_DAYS: i64 = 10;
pub const MEMPOOL_POOLS_URL: &str = "https://mempool.space/api/v1/mining/pools/1w";
pub const HACKS_URL: &str = "https://api.llama.fi/hacks";
/// Dias da média de endereços ativos.
pub const ACTIVE_DAYS: i64 = 30;

/// Endereços ativos por dia dos últimos 30 dias (ids da Coin Metrics, minúsculos).
pub fn cm_addresses_url(assets: &[String], today: NaiveDate) -> String {
    let start = today - chrono::Duration::days(ACTIVE_DAYS + 1);
    format!(
        "https://community-api.coinmetrics.io/v4/timeseries/asset-metrics?assets={}&metrics=AdrActCnt&frequency=1d&start_time={}&page_size=10000",
        assets.join(","),
        crate::time::fmt_date(start)
    )
}

/// MVRV of the last days (Coin Metrics ids, lowercase).
pub fn cm_mvrv_url(assets: &[String], today: NaiveDate) -> String {
    let start = today - chrono::Duration::days(CM_FRESH_DAYS);
    format!(
        "https://community-api.coinmetrics.io/v4/timeseries/asset-metrics?assets={}&metrics={CM_MVRV}&frequency=1d&start_time={}&page_size=10000",
        assets.join(","),
        crate::time::fmt_date(start)
    )
}

/// Ativos com endereços ativos diários na API Community.
pub fn parse_cm_catalog(bytes: &[u8]) -> Result<BTreeSet<String>, String> {
    parse_cm_catalog_of(bytes, CM_ADDRESSES, None)
}

/// Assets whose daily `metric` is open in the Community API; with `today`, only the series
/// still being published (the catalog keeps the ones that stopped years ago).
pub fn parse_cm_catalog_of(
    bytes: &[u8],
    metric: &str,
    today: Option<NaiveDate>,
) -> Result<BTreeSet<String>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coin-metrics-catalogo",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v["data"]
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-coin-metrics-sem-ativos"))?;
    Ok(rows
        .iter()
        .filter(|a| {
            a["metrics"].as_array().is_some_and(|ms| {
                ms.iter().any(|m| {
                    m["metric"] == metric
                        && m["frequencies"].as_array().is_some_and(|fs| {
                            fs.iter().any(|f| {
                                f["frequency"] == "1d"
                                    && f["community"] != false
                                    && today.is_none_or(|t| {
                                        f["max_time"]
                                            .as_str()
                                            .and_then(|s| s.get(..10))
                                            .and_then(|s| {
                                                NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
                                            })
                                            .is_some_and(|d| (t - d).num_days() <= CM_FRESH_DAYS)
                                    })
                            })
                        })
                })
            })
        })
        .filter_map(|a| a["asset"].as_str().map(str::to_lowercase))
        .collect())
}

/// Média diária de endereços ativos por ativo e o último dia.
pub fn parse_cm_addresses(bytes: &[u8]) -> Result<BTreeMap<String, (f64, NaiveDate)>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coin-metrics",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v["data"]
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-coin-metrics-sem-serie"))?;
    let mut by: BTreeMap<String, Vec<(NaiveDate, f64)>> = BTreeMap::new();
    for r in rows {
        let (Some(a), Some(t), Some(x)) = (
            r["asset"].as_str(),
            r["time"].as_str().and_then(|t| t.get(..10)),
            r["AdrActCnt"]
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| r["AdrActCnt"].as_f64()),
        ) else {
            continue;
        };
        let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") else {
            continue;
        };
        if x.is_finite() && x >= 0.0 {
            by.entry(a.to_lowercase()).or_default().push((d, x));
        }
    }
    Ok(by
        .into_iter()
        .filter_map(|(a, pts)| {
            let last = pts.iter().map(|p| p.0).max()?;
            let recent: Vec<f64> = pts
                .iter()
                .filter(|p| (last - p.0).num_days() < ACTIVE_DAYS)
                .map(|p| p.1)
                .collect();
            let mean = recent.iter().sum::<f64>() / recent.len() as f64;
            Some((a, (mean, last)))
        })
        .collect())
}

/// Latest MVRV of each asset and its day.
pub fn parse_cm_mvrv(bytes: &[u8]) -> Result<BTreeMap<String, (f64, NaiveDate)>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coin-metrics",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v["data"]
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-coin-metrics-sem-serie"))?;
    let mut by: BTreeMap<String, (f64, NaiveDate)> = BTreeMap::new();
    for r in rows {
        let (Some(a), Some(t), Some(x)) = (
            r["asset"].as_str(),
            r["time"].as_str().and_then(|t| t.get(..10)),
            r[CM_MVRV]
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| r[CM_MVRV].as_f64()),
        ) else {
            continue;
        };
        let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") else {
            continue;
        };
        if x.is_finite() && x > 0.0 && by.get(a).is_none_or(|b| d > b.1) {
            by.insert(a.to_lowercase(), (x, d));
        }
    }
    Ok(by)
}

#[derive(Deserialize)]
struct Pools {
    pools: Vec<Pool>,
}

#[derive(Deserialize)]
struct Pool {
    #[serde(rename = "blockCount")]
    block_count: u64,
}

/// Coeficiente de Nakamoto do bitcoin: menor número de pools com mais da metade dos blocos
/// da semana. Devolve (coeficiente, blocos na semana).
pub fn parse_mempool_pools(bytes: &[u8]) -> Result<(u32, u64), String> {
    let p: Pools = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-mempool",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let mut counts: Vec<u64> = p.pools.iter().map(|x| x.block_count).collect();
    let total: u64 = counts.iter().sum();
    if total == 0 {
        return Err(crate::i18n::t("nucleo-score-erro-mempool-sem-blocos"));
    }
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let mut acc = 0;
    for (i, c) in counts.iter().enumerate() {
        acc += c;
        if acc * 2 > total {
            return Ok((i as u32 + 1, total));
        }
    }
    Ok((counts.len() as u32, total))
}

/// Incidente contra uma rede (não contra um protocolo dela): nome normalizado da rede.
pub fn parse_chain_hacks(bytes: &[u8]) -> Result<Vec<(String, NaiveDate)>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-ataques",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-ataques-sem-lista"))?;
    Ok(rows
        .iter()
        .filter(|r| r["targetType"] == "Chain")
        .filter_map(|r| {
            let name = r["name"].as_str()?;
            let ts = r["date"].as_i64()?;
            let d = chrono::DateTime::from_timestamp(ts, 0)?.date_naive();
            Some((chain_key(name), d))
        })
        .collect())
}

/// Nome de rede para comparar: sem o que está entre parênteses ("Terra (LUNA)").
pub fn chain_key(name: &str) -> String {
    let base = name.split('(').next().unwrap_or(name);
    crate::research::norm(base).trim().to_string()
}

/// Incidentes contra a rede de uma moeda (pelo nome da CoinGecko).
pub fn incidents_for(hacks: &[(String, NaiveDate)], coin_name: &str) -> u32 {
    let k = chain_key(coin_name);
    if k.is_empty() {
        return 0;
    }
    hacks.iter().filter(|(n, _)| *n == k).count() as u32
}

/// Moeda de prova de trabalho (categorias da CoinGecko): sem alocações com desbloqueio.
pub fn is_proof_of_work(categories: &[String]) -> bool {
    categories
        .iter()
        .any(|c| c.to_lowercase().contains("proof of work"))
}

#[cfg(test)]
#[path = "onchain_tests.rs"]
mod tests;
