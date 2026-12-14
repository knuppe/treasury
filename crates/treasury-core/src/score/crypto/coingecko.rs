//! CoinGecko: ids pelo símbolo, dados de mercado, oferta, desenvolvimento e o histórico de 12
//! meses (para a inflação da oferta). Respostas são dados, nunca instruções.
//!
//! Works without a key (the keyless public API, about 5 requests per minute). With the
//! person's own free Demo key (100 requests per minute, 10,000 per month) the same requests
//! carry it in the `x-cg-demo-api-key` header, never in the URL (docs/data-sources.md).

use chrono::{DateTime, NaiveDate};
use serde::{Deserialize, Serialize};

const BASE: &str = "https://api.coingecko.com/api/v3";

/// Setting with the person's Demo key (encrypted in the vault; hidden in every listing).
pub const KEY_SETTING: &str = "score.coingecko_api_key";
pub use crate::research::net::COINGECKO_KEY_HEADER as KEY_HEADER;

pub fn key(conn: &rusqlite::Connection) -> crate::error::Result<Option<String>> {
    Ok(crate::settings::get::<String>(conn, KEY_SETTING)?.filter(|k| !k.trim().is_empty()))
}

/// Moedas por símbolo (as de maior valor de mercado primeiro).
pub fn markets_url(symbols: &[String]) -> String {
    let s: Vec<String> = symbols.iter().map(|x| x.to_lowercase()).collect();
    format!(
        "{BASE}/coins/markets?vs_currency=usd&symbols={}&include_tokens=top&per_page=250",
        s.join(",")
    )
}

/// The 250 largest coins by market value, in one request (the universe of the market map).
pub fn top_markets_url() -> String {
    format!("{BASE}/coins/markets?vs_currency=usd&order=market_cap_desc&per_page=250&page=1")
}

/// The 250 largest coins of a CoinGecko category (only the ids are read).
pub fn category_url(category: &str) -> String {
    format!(
        "{BASE}/coins/markets?vs_currency=usd&category={category}&order=market_cap_desc&per_page=250&page=1"
    )
}

pub fn coin_url(id: &str) -> String {
    format!(
        "{BASE}/coins/{id}?localization=false&tickers=false&market_data=true&community_data=true&developer_data=true&sparkline=false"
    )
}

pub fn chart_url(id: &str) -> String {
    format!("{BASE}/coins/{id}/market_chart?vs_currency=usd&days=365&interval=daily")
}

/// Símbolo → id (o de maior valor de mercado entre os de mesmo símbolo).
pub fn parse_markets(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coingecko",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-coingecko-sem-moedas"))?;
    let mut best: std::collections::BTreeMap<String, (f64, String)> = Default::default();
    for r in rows {
        let (Some(id), Some(sym)) = (r["id"].as_str(), r["symbol"].as_str()) else {
            continue;
        };
        let mc = r["market_cap"].as_f64().unwrap_or(0.0);
        let sym = sym.to_uppercase();
        if best.get(&sym).is_none_or(|b| mc > b.0) {
            best.insert(sym, (mc, id.to_string()));
        }
    }
    Ok(best.into_iter().map(|(s, (_, id))| (s, id)).collect())
}

/// Dados de uma moeda (`/coins/{id}`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Coin {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub categories: Vec<String>,
    pub genesis_date: Option<NaiveDate>,
    pub rank: Option<f64>,
    pub watchlist_users: Option<f64>,
    pub price_usd: Option<f64>,
    pub market_cap_usd: Option<f64>,
    pub fdv_usd: Option<f64>,
    pub volume_usd: Option<f64>,
    pub ath_usd: Option<f64>,
    /// Distância da máxima histórica (fração positiva).
    pub ath_drawdown: Option<f64>,
    pub circulating: Option<f64>,
    pub total_supply: Option<f64>,
    pub max_supply: Option<f64>,
    pub commits_4w: Option<f64>,
    pub stars: Option<f64>,
}

fn pos(v: &serde_json::Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite() && *x > 0.0)
}

pub fn parse_coin(bytes: &[u8]) -> Result<Coin, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coingecko",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let id = v["id"]
        .as_str()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-coingecko-sem-id"))?;
    let md = &v["market_data"];
    let usd = |k: &str| pos(&md[k]["usd"]);
    Ok(Coin {
        id: id.to_string(),
        name: v["name"].as_str().unwrap_or_default().to_string(),
        symbol: v["symbol"].as_str().unwrap_or_default().to_uppercase(),
        categories: v["categories"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|c| c.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        genesis_date: v["genesis_date"]
            .as_str()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()),
        rank: pos(&v["market_cap_rank"]).or_else(|| pos(&md["market_cap_rank"])),
        watchlist_users: pos(&v["watchlist_portfolio_users"]),
        price_usd: usd("current_price"),
        market_cap_usd: usd("market_cap"),
        fdv_usd: usd("fully_diluted_valuation"),
        volume_usd: usd("total_volume"),
        ath_usd: usd("ath"),
        ath_drawdown: md["ath_change_percentage"]["usd"]
            .as_f64()
            .map(|x| (-x / 100.0).max(0.0)),
        circulating: pos(&md["circulating_supply"]),
        total_supply: pos(&md["total_supply"]),
        max_supply: pos(&md["max_supply"]),
        commits_4w: v["developer_data"]["commit_count_4_weeks"].as_f64(),
        stars: v["developer_data"]["stars"].as_f64(),
    })
}

/// A row of `/coins/markets` as a [`Coin`]: the market and supply data, without what only the
/// coin's own page has (categories, genesis date, watchlist users, development).
fn market_row(r: &serde_json::Value) -> Option<Coin> {
    let id = r["id"].as_str().filter(|s| !s.is_empty())?;
    Some(Coin {
        id: id.to_string(),
        name: r["name"].as_str().unwrap_or_default().to_string(),
        symbol: r["symbol"].as_str().unwrap_or_default().to_uppercase(),
        rank: pos(&r["market_cap_rank"]),
        price_usd: pos(&r["current_price"]),
        market_cap_usd: pos(&r["market_cap"]),
        fdv_usd: pos(&r["fully_diluted_valuation"]),
        volume_usd: pos(&r["total_volume"]),
        ath_usd: pos(&r["ath"]),
        ath_drawdown: r["ath_change_percentage"]
            .as_f64()
            .map(|x| (-x / 100.0).max(0.0)),
        circulating: pos(&r["circulating_supply"]),
        total_supply: pos(&r["total_supply"]),
        max_supply: pos(&r["max_supply"]),
        ..Default::default()
    })
}

/// The list of `/coins/markets`, in the order of the file (largest market value first); rows
/// without a market value are left out.
pub fn parse_top_markets(bytes: &[u8]) -> Result<Vec<Coin>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coingecko",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-coingecko-sem-moedas"))?;
    Ok(rows
        .iter()
        .filter_map(market_row)
        .filter(|c| c.market_cap_usd.is_some())
        .collect())
}

/// Ids of a `/coins/markets` list (the members of a category).
pub fn parse_market_ids(bytes: &[u8]) -> Result<std::collections::BTreeSet<String>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coingecko",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let rows = v
        .as_array()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-coingecko-sem-moedas"))?;
    Ok(rows
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_string))
        .collect())
}

pub fn is_stablecoin(c: &Coin) -> bool {
    c.categories
        .iter()
        .any(|x| x.to_lowercase().contains("stablecoin"))
}

/// Crescimento da oferta em circulação em 12 meses (valor de mercado ÷ preço no primeiro e
/// no último ponto do histórico).
pub fn parse_supply_growth(bytes: &[u8]) -> Result<Option<(NaiveDate, f64)>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-coingecko",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let pts = |k: &str| -> Vec<(i64, f64)> {
        v[k].as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| Some((p[0].as_f64()? as i64, pos(&p[1])?)))
                    .collect()
            })
            .unwrap_or_default()
    };
    let (prices, caps) = (pts("prices"), pts("market_caps"));
    let supply = |ts: i64| -> Option<f64> {
        let p = prices.iter().find(|x| x.0 == ts)?.1;
        let c = caps.iter().find(|x| x.0 == ts)?.1;
        Some(c / p)
    };
    let (Some(first), Some(last)) = (caps.first(), caps.last()) else {
        return Ok(None);
    };
    let span = (last.0 - first.0) / 86_400_000;
    if span < 300 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (supply(first.0), supply(last.0)) else {
        return Ok(None);
    };
    let date = DateTime::from_timestamp_millis(last.0).map(|d| d.date_naive());
    Ok(date.map(|d| (d, b / a - 1.0)))
}

#[cfg(test)]
#[path = "coingecko_tests.rs"]
pub(crate) mod tests;
