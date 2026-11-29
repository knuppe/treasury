//! The crypto universe of the market map (Mercado › Mapa › Cripto): the largest coins by
//! market value, each with the health and the attractiveness of the crypto score.
//!
//! The list comes from one CoinGecko request a day; stablecoins and tokenized assets are left
//! out (a peg has no price attractiveness). Each coin is scored like a registered asset, from
//! the facts the collection wrote under `coingecko:<id>`; without the person's CoinGecko key
//! the universe has only the data that comes in lists (market, supply, value locked, fees,
//! on-chain), so part of the health is imputed and the coin is marked partial.
//!
//! Nothing here is an investment recommendation, and nothing about the family leaves the
//! computer: the requests ask for public lists.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{CoinKind, CryptoRegistry, coingecko, fact, issuer, keys};
use crate::error::Result;
use crate::research::store;
use crate::score::{ScoreStatus, methodology};
use crate::time::fmt_date;

pub const SETTING: &str = "score.crypto_universe";
/// The members of the excluded categories change slowly: read once a week.
pub const EXCLUDED_REFRESH_HOURS: i64 = 24 * 7;
/// Market snapshots kept for a coin that is only in the universe (the score reads the latest).
const SNAPSHOT_DAYS: i64 = 7;
/// Daily prices kept for a coin that is only in the universe.
const PRICE_DAYS: i64 = 400;

/// Health and attractiveness of one coin, as of the last collection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoinScore {
    pub as_of: String,
    pub status: ScoreStatus,
    pub score: Option<f64>,
    /// Band of the score, also for a partial one (the map draws a partial score hollow).
    pub band: Option<String>,
    pub confidence: f64,
    pub health: Option<f64>,
    pub attractiveness: Option<f64>,
    pub kind: CoinKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniverseCoin {
    pub id: String,
    pub symbol: String,
    pub name: String,
    pub market_cap_usd: f64,
    #[serde(default)]
    pub scored: Option<CoinScore>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Universe {
    /// Day of the list.
    pub as_of: Option<String>,
    /// When the CoinGecko list was read (RFC 3339): its data is current for 24 hours.
    pub fetched_at: Option<String>,
    /// Ids of the excluded CoinGecko categories, and when they were read.
    #[serde(default)]
    pub excluded: BTreeSet<String>,
    pub excluded_at: Option<String>,
    /// Ids of every stablecoin of the DefiLlama list.
    #[serde(default)]
    pub stables: BTreeSet<String>,
    /// The coins, largest market value first.
    #[serde(default)]
    pub coins: Vec<UniverseCoin>,
}

pub fn load(conn: &Connection) -> Result<Universe> {
    Ok(crate::settings::get(conn, SETTING)?.unwrap_or_default())
}

pub fn save(conn: &Connection, u: &Universe) -> Result<()> {
    crate::settings::set(conn, SETTING, u)
}

/// The universe out of the CoinGecko list (largest first): stablecoins and the excluded
/// categories out, the first `size` in. A symbol appears once (the larger coin keeps it).
pub fn select(
    rows: &[coingecko::Coin],
    excluded: &BTreeSet<String>,
    stables: &BTreeSet<String>,
    size: usize,
) -> Vec<UniverseCoin> {
    let known = &super::config().stablecoins;
    let mut symbols: BTreeSet<&str> = BTreeSet::new();
    rows.iter()
        .filter(|c| !excluded.contains(&c.id) && !stables.contains(&c.id))
        .filter(|c| !known.contains(&c.symbol))
        .filter(|c| !c.symbol.is_empty() && symbols.insert(c.symbol.as_str()))
        .filter_map(|c| {
            Some(UniverseCoin {
                id: c.id.clone(),
                symbol: c.symbol.clone(),
                name: c.name.clone(),
                market_cap_usd: c.market_cap_usd?,
                scored: None,
            })
        })
        .take(size)
        .collect()
}

/// Market and supply facts of one row of the list, as the coin's own page would write them.
fn market_facts(c: &coingecko::Coin, today: NaiveDate) -> Vec<crate::research::Fact> {
    let doc = format!("CoinGecko /coins/markets ({})", fmt_date(today));
    [
        (keys::MCAP, c.market_cap_usd, "USD"),
        (keys::FDV, c.fdv_usd, "USD"),
        (keys::VOLUME, c.volume_usd, "USD"),
        (keys::PRICE, c.price_usd, "USD"),
        (keys::RANK, c.rank, "count"),
        (keys::CIRCULATING, c.circulating, "count"),
        (keys::TOTAL_SUPPLY, c.total_supply, "count"),
        (keys::MAX_SUPPLY, c.max_supply, "count"),
        (keys::ATH_DRAWDOWN, c.ath_drawdown, "ratio"),
    ]
    .into_iter()
    .filter_map(|(item, v, unit)| fact(item, today, v?, unit, "coingecko", &doc))
    .collect()
}

/// Stores the day's list: the universe, the market facts of its coins and their names in the
/// registry. Coins that left the universe and are not a registered asset lose their facts.
pub fn apply_list(
    conn: &Connection,
    rows: Vec<coingecko::Coin>,
    now: &str,
    today: NaiveDate,
) -> Result<u64> {
    let mut u = load(conn)?;
    let size = super::config().universe.size;
    let mut coins = select(&rows, &u.excluded, &u.stables, size);
    // The score of a coin that stays is kept until the batch at the end of the collection.
    let before: BTreeMap<String, Option<CoinScore>> = u
        .coins
        .iter()
        .map(|c| (c.id.clone(), c.scored.clone()))
        .collect();
    for c in &mut coins {
        c.scored = before.get(&c.id).cloned().flatten();
    }
    let mut reg = super::load(conn)?;
    let registered: BTreeSet<&String> = reg.ids.values().collect();
    let chosen: BTreeSet<&str> = coins.iter().map(|c| c.id.as_str()).collect();
    for gone in before
        .keys()
        .filter(|id| !chosen.contains(id.as_str()) && !registered.contains(id))
    {
        conn.execute(
            "DELETE FROM fundamental WHERE issuer_id = ?1",
            [issuer(gone)],
        )?;
    }
    let mut n = 0;
    for c in rows.iter().filter(|c| chosen.contains(c.id.as_str())) {
        n += store::upsert_facts(conn, &issuer(&c.id), &market_facts(c, today), now)?;
    }
    for c in &coins {
        let m = reg.coins.entry(c.id.clone()).or_default();
        if m.name.is_empty() {
            m.name = c.name.clone();
        }
        if m.symbol.is_empty() {
            m.symbol = c.symbol.clone();
        }
    }
    super::save(conn, &reg)?;
    u.coins = coins;
    u.as_of = Some(fmt_date(today));
    u.fetched_at = Some(now.to_string());
    save(conn, &u)?;
    Ok(n as u64)
}

/// Ids of the universe that are not a registered asset.
fn only_in_universe(u: &Universe, reg: &CryptoRegistry) -> Vec<String> {
    let registered: BTreeSet<&String> = reg.ids.values().collect();
    u.coins
        .iter()
        .filter(|c| !registered.contains(&c.id))
        .map(|c| c.id.clone())
        .collect()
}

/// Keeps the vault small: a coin that is only in the universe keeps a week of market
/// snapshots (the score reads the latest) and the prices the metrics use.
pub fn prune(conn: &Connection, today: NaiveDate) -> Result<()> {
    let (u, reg) = (load(conn)?, super::load(conn)?);
    let snapshots = fmt_date(today - chrono::Duration::days(SNAPSHOT_DAYS));
    let prices = fmt_date(today - chrono::Duration::days(PRICE_DAYS));
    for id in only_in_universe(&u, &reg) {
        conn.execute(
            "DELETE FROM fundamental WHERE issuer_id = ?1 AND period_type = 'instant'
                AND ((item <> ?2 AND period_end < ?3) OR (item = ?2 AND period_end < ?4))",
            params![issuer(&id), keys::PRICE_DAILY, snapshots, prices],
        )?;
    }
    Ok(())
}

/// Scores one coin of the universe from what is in the vault (no quotes of the app: the
/// daily dollar prices, the same for every coin of the map).
pub fn score_coin(
    conn: &Connection,
    reg: &CryptoRegistry,
    id: &str,
    today: NaiveDate,
) -> Result<CoinScore> {
    let m = methodology();
    let cs = &m.class_segments["crypto"];
    let segment = cs.default_segment.as_str();
    let label = m.segment_label("crypto", segment, &cs.segments[segment].label);
    let e = super::evaluate_coin(conn, m, reg, Some(id), segment, &label, &[], "USD", today)?;
    let o = e.out;
    let scored = matches!(o.status, ScoreStatus::Ok | ScoreStatus::Partial);
    Ok(CoinScore {
        as_of: fmt_date(today),
        status: o.status,
        score: o.score,
        band: o.score.filter(|_| scored).map(|s| m.band(s).key.clone()),
        confidence: o.confidence,
        health: o.health,
        attractiveness: o.attractiveness,
        kind: e.kind,
    })
}

/// Scores every coin of the universe and stores the result; returns how many got a score.
pub fn score_all(conn: &Connection, today: NaiveDate) -> Result<u32> {
    let mut u = load(conn)?;
    if u.coins.is_empty() {
        return Ok(0);
    }
    let reg = super::load(conn)?;
    let mut n = 0;
    for c in &mut u.coins {
        let s = score_coin(conn, &reg, &c.id, today)?;
        n += u32::from(s.score.is_some());
        c.scored = Some(s);
    }
    save(conn, &u)?;
    Ok(n)
}

/// Label of what a coin is, in the language of the installation.
pub fn kind_label(k: CoinKind) -> String {
    crate::i18n::t(match k {
        CoinKind::Network => "nucleo-score-cripto-tipo-rede",
        CoinKind::Protocol => "nucleo-score-cripto-tipo-protocolo",
        CoinKind::Currency => "nucleo-score-cripto-tipo-moeda",
        CoinKind::Token => "nucleo-score-cripto-tipo-token",
    })
}

/// A coin on the market map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapCoin {
    pub symbol: String,
    pub name: String,
    pub asset_id: Option<String>,
    pub kind: CoinKind,
    pub health: f64,
    pub attractiveness: f64,
    pub score: Option<f64>,
    pub band: Option<String>,
    pub market_cap_usd: Option<f64>,
    /// More than 30% of the health was imputed (data that only the coin's own page has).
    pub partial: bool,
    /// Day of the market data behind the point.
    pub as_of: Option<String>,
    /// The CoinGecko data is past the 24 hours its terms give to renew what is stored.
    pub stale: bool,
}

/// The coins of the map: the universe with its stored scores and the family's own coins
/// that are outside it (scored now, from the vault). Stablecoins never enter.
pub fn map_coins(conn: &Connection, today: NaiveDate) -> Result<Vec<MapCoin>> {
    let (u, reg) = (load(conn)?, super::load(conn)?);
    // CoinGecko id → the registered asset (the first one, when two assets share the coin).
    let mut asset_of: BTreeMap<&str, &str> = BTreeMap::new();
    for (asset, id) in &reg.ids {
        asset_of.entry(id.as_str()).or_insert(asset.as_str());
    }
    let now = chrono::Utc::now();
    let list_stale = u
        .fetched_at
        .as_deref()
        .is_none_or(|at| super::coingecko_stale(at, now));
    let point = |c: &UniverseCoin, s: &CoinScore| {
        Some(MapCoin {
            as_of: u.as_of.clone(),
            stale: list_stale,
            symbol: c.symbol.clone(),
            name: c.name.clone(),
            asset_id: asset_of.get(c.id.as_str()).map(|a| a.to_string()),
            kind: s.kind,
            health: s.health?,
            attractiveness: s.attractiveness?,
            score: s.score,
            band: s.band.clone(),
            market_cap_usd: Some(c.market_cap_usd),
            partial: s.status == ScoreStatus::Partial,
        })
    };
    let mut out: Vec<MapCoin> = u
        .coins
        .iter()
        .filter_map(|c| point(c, c.scored.as_ref()?))
        .collect();
    let in_universe: BTreeSet<&str> = u.coins.iter().map(|c| c.id.as_str()).collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for a in crate::assets::list(conn, &Default::default())? {
        if a.class != crate::assets::AssetClass::Crypto {
            continue;
        }
        let Some(id) = reg.ids.get(&a.id) else {
            continue;
        };
        if in_universe.contains(id.as_str())
            || !seen.insert(id.as_str())
            || super::is_stablecoin(&reg, Some(id), super::symbol_of(&a).as_deref())
        {
            continue;
        }
        let s = score_coin(conn, &reg, id, today)?;
        let facts = store::load_facts(conn, &issuer(id))?;
        let cap = super::latest(&facts, keys::MCAP)
            .or_else(|| super::latest(&facts, keys::MCAP_LLAMA))
            .map(|f| crate::research::to_f64(f.value));
        let c = UniverseCoin {
            id: id.clone(),
            symbol: super::symbol_of(&a).unwrap_or_default(),
            name: a.name.clone(),
            market_cap_usd: cap.unwrap_or(0.0),
            scored: None,
        };
        if let Some(mut p) = point(&c, &s) {
            p.asset_id = Some(a.id.clone());
            p.market_cap_usd = cap;
            // The family's own coin comes from its own page, read on its own day.
            let at = reg.coins.get(id).and_then(|m| m.coingecko_at.as_deref());
            p.as_of = at.and_then(|t| t.get(..10)).map(str::to_string);
            p.stale = at.is_none_or(|t| super::coingecko_stale(t, now));
            out.push(p);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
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
}
