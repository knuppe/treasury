//! Coleta do score de cripto, dentro da coleta da análise de ativos: listas da DefiLlama
//! (redes e stablecoins), ids da CoinGecko pelo símbolo, dados de cada moeda (CoinGecko,
//! com pausa entre pedidos), preços diários em dólar e valor de mercado (DefiLlama). Cada
//! moeda no máximo uma vez por dia.
//!
//! Two sets of coins: the registered crypto assets, which always get the data of the coin's
//! own CoinGecko page, and the universe of the market map (`universe`), which comes from one
//! list a day and gets that page only with the person's own key (two requests per coin: too
//! slow without it). Prices, fees, revenue, value locked and on-chain data come in lists or
//! in batches, for both sets.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use rusqlite::Connection;

use super::{
    CryptoRegistry, REFRESH_HOURS, coingecko, defillama, fact, issuer, keys, load, local_id,
    onchain, save, symbol_of, universe, usage,
};
use crate::error::{Error, Result};
use crate::research::net::Fetched;
use crate::research::store;
use crate::research::sync::{Req, Runner, SyncItem, SyncSource, SyncStatus};
use crate::sources::{SourceId, enabled};

fn older_than(at: Option<&str>, hours: i64) -> bool {
    at.and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .is_none_or(|t| (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_hours() >= hours)
}

struct Plan {
    /// Id do ativo → símbolo.
    assets: BTreeMap<String, String>,
    cg: bool,
    llama: bool,
    cm: bool,
    mempool: bool,
}

fn plan(conn: &Connection) -> Result<Plan> {
    let mut assets = BTreeMap::new();
    for a in crate::assets::list(conn, &Default::default())? {
        if a.class == crate::assets::AssetClass::Crypto
            && let Some(s) = symbol_of(&a)
        {
            assets.insert(a.id.clone(), s);
        }
    }
    Ok(Plan {
        assets,
        cg: enabled(conn, SourceId::Coingecko),
        llama: enabled(conn, SourceId::Defillama),
        cm: enabled(conn, SourceId::CoinMetrics),
        mempool: enabled(conn, SourceId::Mempool),
    })
}

/// Resolve os ids que não precisam de rede e devolve os símbolos ainda sem id.
fn resolve_local(conn: &Connection) -> Result<Vec<String>> {
    let mut reg = load(conn)?;
    let mut missing = BTreeSet::new();
    for a in crate::assets::list(conn, &Default::default())? {
        if a.class != crate::assets::AssetClass::Crypto {
            continue;
        }
        match local_id(&a, &reg) {
            Some(id) => {
                reg.ids.insert(a.id.clone(), id);
            }
            None if !reg.ids.contains_key(&a.id) => {
                if let Some(s) = symbol_of(&a) {
                    missing.insert(s);
                }
            }
            None => {}
        }
    }
    save(conn, &reg)?;
    Ok(missing.into_iter().collect())
}

fn apply_markets(conn: &Connection, ids: Vec<(String, String)>) -> Result<u64> {
    let mut reg = load(conn)?;
    let by: BTreeMap<String, String> = ids.into_iter().collect();
    let mut n = 0;
    for a in crate::assets::list(conn, &Default::default())? {
        if a.class == crate::assets::AssetClass::Crypto
            && !reg.ids.contains_key(&a.id)
            && let Some(id) = symbol_of(&a).and_then(|s| by.get(&s))
        {
            reg.ids.insert(a.id.clone(), id.clone());
            n += 1;
        }
    }
    save(conn, &reg)?;
    Ok(n)
}

fn apply_coin(conn: &Connection, c: coingecko::Coin, now: &str, today: NaiveDate) -> Result<u64> {
    let doc = crate::i18n::t_args(
        "nucleo-score-cripto-doc-coingecko",
        &crate::i18n::args(&[
            ("id", c.id.clone().into()),
            ("data", crate::time::fmt_date(today).into()),
        ]),
    );
    let mut facts = vec![];
    let mut push = |item: &str, v: Option<f64>, cur: &str| {
        if let Some(f) = v.and_then(|x| fact(item, today, x, cur, "coingecko", &doc)) {
            facts.push(f);
        }
    };
    push(keys::MCAP, c.market_cap_usd, "USD");
    push(keys::FDV, c.fdv_usd, "USD");
    push(keys::VOLUME, c.volume_usd, "USD");
    push(keys::PRICE, c.price_usd, "USD");
    push(keys::RANK, c.rank, "count");
    push(keys::CIRCULATING, c.circulating, "count");
    push(keys::TOTAL_SUPPLY, c.total_supply, "count");
    push(keys::MAX_SUPPLY, c.max_supply, "count");
    push(keys::WATCHLIST, c.watchlist_users, "count");
    push(keys::COMMITS, c.commits_4w, "count");
    push(keys::STARS, c.stars, "count");
    push(keys::ATH_DRAWDOWN, c.ath_drawdown, "ratio");
    let n = store::upsert_facts(conn, &issuer(&c.id), &facts, now)?;
    let mut reg = load(conn)?;
    let stable = coingecko::is_stablecoin(&c);
    let m = reg.coins.entry(c.id.clone()).or_default();
    if !c.name.is_empty() {
        m.name = c.name;
    }
    if !c.symbol.is_empty() {
        m.symbol = c.symbol;
    }
    m.categories = c.categories;
    m.genesis_date = c.genesis_date.map(crate::time::fmt_date);
    m.stablecoin = stable;
    m.coingecko_at = Some(now.to_string());
    save(conn, &reg)?;
    Ok(n as u64)
}

/// The stablecoins of the DefiLlama list: every id stays out of the market map; the ones
/// the family has (by symbol or id) keep their data in the registry.
fn apply_stables(
    conn: &Connection,
    stables: Vec<defillama::Stable>,
    symbols: &BTreeSet<String>,
    now: &str,
) -> Result<u64> {
    let mut reg: CryptoRegistry = load(conn)?;
    let mut uni = universe::load(conn)?;
    uni.stables = stables.iter().map(|s| s.gecko_id.clone()).collect();
    universe::save(conn, &uni)?;
    let registered: BTreeSet<String> = reg.ids.values().cloned().collect();
    let keep = |id: &str, sym: &str| symbols.contains(sym) || registered.contains(id);
    reg.stables = stables
        .into_iter()
        .filter(|s| keep(&s.gecko_id, &s.symbol))
        .map(|s| (s.gecko_id.clone(), s))
        .collect();
    reg.lists_at = Some(now.to_string());
    let n = reg.stables.len() as u64;
    save(conn, &reg)?;
    Ok(n)
}

/// The networks of the DefiLlama list that are a coin of interest (a registered asset, by
/// symbol or id, or a coin of the market map): kept in the registry, with the value locked
/// as a fact of the coin.
fn apply_chains(
    conn: &Connection,
    chains: &[defillama::Chain],
    symbols: &BTreeSet<String>,
    now: &str,
    today: NaiveDate,
) -> Result<u64> {
    let mut reg: CryptoRegistry = load(conn)?;
    let mut wanted: BTreeSet<String> = reg.ids.values().cloned().collect();
    wanted.extend(universe::load(conn)?.coins.into_iter().map(|c| c.id));
    reg.chains = chains
        .iter()
        .filter(|c| symbols.contains(&c.symbol) || wanted.contains(&c.gecko_id))
        .map(|c| (c.gecko_id.clone(), (c.symbol.clone(), c.tvl_usd)))
        .collect();
    let mut n = 0;
    for (id, (_, tvl)) in &reg.chains {
        if let Some(f) = fact(
            keys::TVL,
            today,
            *tvl,
            "USD",
            "defillama",
            "DefiLlama /v2/chains",
        ) {
            n += store::upsert_facts(conn, &issuer(id), &[f], now)?;
        }
    }
    save(conn, &reg)?;
    Ok(n as u64)
}

fn apply_chart(conn: &Connection, id: &str, pts: Vec<(NaiveDate, f64)>, now: &str) -> Result<u64> {
    let facts: Vec<_> = pts
        .iter()
        .filter_map(|(d, p)| {
            fact(
                keys::PRICE_DAILY,
                *d,
                *p,
                "USD",
                "defillama",
                "DefiLlama coins/chart",
            )
        })
        .collect();
    let n = store::upsert_facts(conn, &issuer(id), &facts, now)?;
    let mut reg = load(conn)?;
    reg.coins.entry(id.to_string()).or_default().llama_at = Some(now.to_string());
    save(conn, &reg)?;
    Ok(n as u64)
}

/// Days between a coin's last prices and today above which the whole year is asked again.
const CHART_CATCH_UP_DAYS: i64 = 30;
/// Coins per request of first prices.
const FIRST_PRICE_CHUNK: usize = 50;

fn step_req(label: String, url: &str) -> Req<'_> {
    Req {
        source: SyncSource::Crypto,
        label,
        url,
        ua: "",
        remember: false,
    }
}

/// The list of the largest coins (and, once a week, the members of the excluded categories):
/// the universe of the market map. Returns whether CoinGecko still answers.
fn sync_universe(
    r: &mut Runner<'_>,
    cg_headers: &[(&str, &str)],
    today: NaiveDate,
    force: bool,
) -> Result<bool> {
    let uni = r.with(|c| universe::load(c))?;
    if !force && !older_than(uni.fetched_at.as_deref(), REFRESH_HOURS) {
        return Ok(true);
    }
    if force || older_than(uni.excluded_at.as_deref(), universe::EXCLUDED_REFRESH_HOURS) {
        let mut ids: BTreeSet<String> = BTreeSet::new();
        let mut complete = true;
        for cat in &super::config().universe.exclude_categories {
            let url = coingecko::category_url(cat);
            let mut got: Option<BTreeSet<String>> = None;
            let st = r.step_with(
                step_req(
                    crate::i18n::t_args(
                        "nucleo-score-cripto-passo-categoria",
                        &crate::i18n::args(&[("categoria", cat.clone().into())]),
                    ),
                    &url,
                ),
                cg_headers,
                coingecko::parse_market_ids,
                |_, set, _| {
                    let n = set.len() as u64;
                    got = Some(set);
                    Ok(n)
                },
            )?;
            match got {
                Some(set) => ids.extend(set),
                None => complete = false,
            }
            if st == SyncStatus::Error {
                // CoinGecko is not answering: the list would fail too.
                return Ok(false);
            }
        }
        // A category that did not come keeps last week's list whole (never a partial one).
        if complete {
            r.with(|c| {
                let mut u = universe::load(c)?;
                u.excluded = ids;
                u.excluded_at = Some(crate::time::now_utc());
                universe::save(c, &u)
            })?;
        }
    }
    let url = coingecko::top_markets_url();
    let st = r.step_with(
        step_req(crate::i18n::t("nucleo-score-cripto-passo-universo"), &url),
        cg_headers,
        coingecko::parse_top_markets,
        |c, rows, now| universe::apply_list(c, rows, now, today),
    )?;
    Ok(st != SyncStatus::Error)
}

/// Daily dollar prices: the whole year, one coin per request, for a coin without prices (or
/// with prices too old to catch up); the days since the last collection, many coins per
/// request, for the others.
fn sync_prices(
    r: &mut Runner<'_>,
    ids: &BTreeSet<String>,
    today: NaiveDate,
    force: bool,
) -> Result<()> {
    let reg = r.with(|c| load(c))?;
    let now = chrono::Utc::now();
    let mut whole: Vec<&String> = vec![];
    let mut recent: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for id in ids {
        let at = reg.coins.get(id).and_then(|m| m.llama_at.as_deref());
        if !force && !older_than(at, REFRESH_HOURS) {
            continue;
        }
        let days = at
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .map(|t| (now - t.with_timezone(&chrono::Utc)).num_days() + 2);
        match days {
            Some(d) if !force && d <= CHART_CATCH_UP_DAYS => {
                recent.entry(d.max(3)).or_default().push(id.clone());
            }
            _ => whole.push(id),
        }
    }
    for id in whole {
        let url = defillama::chart_url(id, today);
        let id2 = id.clone();
        r.step(
            step_req(
                crate::i18n::t_args(
                    "nucleo-score-cripto-passo-precos",
                    &crate::i18n::args(&[("id", id.clone().into())]),
                ),
                &url,
            ),
            defillama::parse_chart,
            |c, pts, now| apply_chart(c, &id2, pts, now),
        )?;
    }
    for (days, list) in recent {
        let per_request = (defillama::CHART_MAX_POINTS / (days as usize + 1)).max(1);
        for chunk in list.chunks(per_request) {
            let url = defillama::recent_chart_url(chunk, today, days);
            r.step(
                step_req(
                    crate::i18n::t_args(
                        "nucleo-score-cripto-passo-precos-lote",
                        &crate::i18n::args(&[("n", (chunk.len() as i64).into())]),
                    ),
                    &url,
                ),
                defillama::parse_charts,
                |c, mut by, now| {
                    let mut n = 0;
                    // A coin the answer left out is marked as read too: asked again tomorrow.
                    for id in chunk {
                        n += apply_chart(c, id, by.remove(id).unwrap_or_default(), now)?;
                    }
                    Ok(n)
                },
            )?;
        }
    }
    Ok(())
}

/// Fees, revenue and value locked of each coin (three DefiLlama lists, once a day), and the
/// date of the first price of the coins without a genesis date.
fn sync_usage(
    r: &mut Runner<'_>,
    chains: Option<Vec<defillama::Chain>>,
    ids: &BTreeSet<String>,
    today: NaiveDate,
    force: bool,
) -> Result<()> {
    let reg = r.with(|c| load(c))?;
    let coins: Vec<(String, String)> = ids
        .iter()
        .filter_map(|id| {
            let m = reg.coins.get(id)?;
            (!m.stablecoin && !reg.stables.contains_key(id) && !m.name.trim().is_empty())
                .then(|| (id.clone(), m.name.clone()))
        })
        .collect();
    if coins.is_empty() {
        return Ok(());
    }
    // First prices: only asked once per coin (the date does not change).
    let ageless: Vec<String> = coins
        .iter()
        .filter(|(id, _)| {
            reg.coins
                .get(id)
                .is_some_and(|m| m.genesis_date.is_none() && m.first_price.is_none())
        })
        .map(|(id, _)| id.clone())
        .collect();
    for chunk in ageless.chunks(FIRST_PRICE_CHUNK) {
        let url = defillama::first_prices_url(chunk);
        r.step(
            step_req(
                crate::i18n::t("nucleo-score-cripto-passo-primeira-cotacao"),
                &url,
            ),
            defillama::parse_first_prices,
            |c, first, _| {
                let mut reg = load(c)?;
                let n = first.len() as u64;
                for (id, d) in first {
                    reg.coins.entry(id).or_default().first_price = Some(crate::time::fmt_date(d));
                }
                save(c, &reg)?;
                Ok(n)
            },
        )?;
    }
    if !force && !older_than(reg.usage_at.as_deref(), REFRESH_HOURS) {
        return Ok(());
    }
    // The chains list names each network's own coin; read again when this collection did
    // not bring it.
    let mut chains = chains;
    if chains.is_none() {
        r.step(
            step_req(
                crate::i18n::t("nucleo-score-cripto-passo-tvl"),
                defillama::CHAINS_URL,
            ),
            defillama::parse_chains,
            |_, v, _| {
                let n = v.len() as u64;
                chains = Some(v);
                Ok(n)
            },
        )?;
    }
    let mut fees: Option<Vec<defillama::FeeRow>> = None;
    r.step(
        step_req(
            crate::i18n::t("nucleo-score-cripto-passo-taxas"),
            defillama::FEES_URL,
        ),
        defillama::parse_fees,
        |_, v, _| {
            let n = v.len() as u64;
            fees = Some(v);
            Ok(n)
        },
    )?;
    let mut revenue: Option<Vec<defillama::FeeRow>> = None;
    r.step(
        step_req(
            crate::i18n::t("nucleo-score-cripto-passo-receita"),
            defillama::REVENUE_URL,
        ),
        defillama::parse_fees,
        |_, v, _| {
            let n = v.len() as u64;
            revenue = Some(v);
            Ok(n)
        },
    )?;
    // Without one of the lists the day's use data would be half of it: wait for the next
    // collection (the metrics drop use data older than a week).
    let (Some(chains), Some(fees), Some(revenue)) = (chains, fees, revenue) else {
        return Ok(());
    };
    r.step(
        step_req(
            crate::i18n::t("nucleo-score-cripto-passo-protocolos"),
            defillama::PROTOCOLS_URL,
        ),
        defillama::parse_protocols,
        |c, protocols, now| {
            let cfg = &super::config().universe;
            let by = usage::by_coin(
                &chains,
                &fees,
                &revenue,
                &protocols,
                &coins,
                &usage::Rules {
                    protocol_exclude: &cfg.protocol_exclude_categories,
                    tvl_exclude: &cfg.tvl_exclude_categories,
                },
            );
            let mut n = 0;
            for (id, u) in by {
                let facts: Vec<_> = [
                    (keys::CHAIN_FEES, u.chain_fees, "DefiLlama /overview/fees"),
                    (
                        keys::PROTOCOL_REVENUE,
                        u.protocol_revenue,
                        "DefiLlama /overview/fees (dailyRevenue)",
                    ),
                    (keys::PROTOCOL_TVL, u.protocol_tvl, "DefiLlama /protocols"),
                ]
                .into_iter()
                .filter_map(|(item, v, doc)| fact(item, today, v?, "USD", "defillama", doc))
                .collect();
                n += store::upsert_facts(c, &issuer(&id), &facts, now)?;
            }
            let mut reg = load(c)?;
            reg.usage_at = Some(now.to_string());
            save(c, &reg)?;
            Ok(n as u64)
        },
    )?;
    Ok(())
}

pub(crate) fn run(r: &mut Runner<'_>, today: NaiveDate) -> Result<()> {
    let force = r.plan.force;
    let p = r.with(|c| plan(c))?;
    let symbols: BTreeSet<String> = p.assets.values().cloned().collect();
    // Listas da DefiLlama (redes e stablecoins): uma vez por dia.
    let lists_at = r.with(|c| Ok(load(c)?.lists_at))?;
    let mut chains: Option<Vec<defillama::Chain>> = None;
    if p.llama && (force || older_than(lists_at.as_deref(), REFRESH_HOURS)) {
        r.step(
            Req {
                source: SyncSource::Crypto,
                label: crate::i18n::t("nucleo-score-cripto-passo-tvl"),
                url: defillama::CHAINS_URL,
                ua: "",
                remember: false,
            },
            defillama::parse_chains,
            |_, v, _| {
                let n = v.len() as u64;
                chains = Some(v);
                Ok(n)
            },
        )?;
        let syms = symbols.clone();
        r.step(
            Req {
                source: SyncSource::Crypto,
                label: crate::i18n::t("nucleo-score-cripto-passo-stablecoins"),
                url: defillama::STABLES_URL,
                ua: "",
                remember: false,
            },
            defillama::parse_stables,
            |c, stables, now| apply_stables(c, stables, &syms, now),
        )?;
        // The networks of the family's coins now (their symbols resolve the CoinGecko ids
        // below); the ones of the market map once its list is in.
        if let Some(list) = &chains {
            r.with(|c| apply_chains(c, list, &symbols, &crate::time::now_utc(), today))?;
        }
    }
    // Ids da CoinGecko: locais (fixado no ativo, tabela, listas da DefiLlama) e, para os que
    // faltarem, a busca por símbolo.
    let missing = r.with(|c| resolve_local(c))?;
    // Depois de uma falha da CoinGecko (fora do ar, limite de pedidos, rede bloqueada), os
    // outros pedidos a ela ficam para a próxima coleta.
    let mut cg_up = p.cg;
    // The person's Demo key, when there is one, goes in a header of every CoinGecko request.
    let cg_key = r.with(|c| coingecko::key(c))?;
    let cg_headers: Vec<(&str, &str)> = cg_key
        .as_deref()
        .map(|k| (coingecko::KEY_HEADER, k))
        .into_iter()
        .collect();
    // The universe of the market map: one list a day.
    if cg_up {
        cg_up = sync_universe(r, &cg_headers, today, force)?;
        if let Some(list) = &chains {
            r.with(|c| apply_chains(c, list, &symbols, &crate::time::now_utc(), today))?;
        }
    }
    if cg_up && !missing.is_empty() {
        let url = coingecko::markets_url(&missing);
        let st = r.step_with(
            Req {
                source: SyncSource::Crypto,
                label: crate::i18n::t("nucleo-score-cripto-passo-ids"),
                url: &url,
                ua: "",
                remember: false,
            },
            &cg_headers,
            coingecko::parse_markets,
            |c, ids, _| apply_markets(c, ids),
        )?;
        cg_up = st != SyncStatus::Error;
    }
    let reg = r.with(|c| load(c))?;
    let ids: BTreeSet<String> = p
        .assets
        .keys()
        .filter_map(|a| reg.ids.get(a).cloned())
        .collect();
    let in_universe: BTreeSet<String> = r
        .with(|c| universe::load(c))?
        .coins
        .into_iter()
        .map(|c| c.id)
        .collect();
    // Every coin the app scores: the registered assets and the universe.
    let all: BTreeSet<String> = ids.union(&in_universe).cloned().collect();
    if all.is_empty() {
        return Ok(());
    }
    // The coin's own page (categories, genesis date, development, supply history): always
    // for a registered asset; for the universe only with the person's key (two requests per
    // coin, at the keyless pace, would take about 40 minutes a day).
    let detailed: &BTreeSet<String> = if cg_key.is_some() { &all } else { &ids };
    for id in detailed {
        let meta = reg.coins.get(id);
        if cg_up
            && (force || older_than(meta.and_then(|m| m.coingecko_at.as_deref()), REFRESH_HOURS))
        {
            let url = coingecko::coin_url(id);
            let st = r.step_with(
                Req {
                    source: SyncSource::Crypto,
                    label: format!("CoinGecko: {id}"),
                    url: &url,
                    ua: "",
                    remember: false,
                },
                &cg_headers,
                coingecko::parse_coin,
                |c, coin, now| apply_coin(c, coin, now, today),
            )?;
            cg_up = st != SyncStatus::Error;
            if st == SyncStatus::Updated {
                let url = coingecko::chart_url(id);
                let id2 = id.clone();
                r.step_with(
                    Req {
                        source: SyncSource::Crypto,
                        label: crate::i18n::t_args(
                            "nucleo-score-cripto-passo-historico",
                            &crate::i18n::args(&[("id", id.clone().into())]),
                        ),
                        url: &url,
                        ua: "",
                        remember: false,
                    },
                    &cg_headers,
                    coingecko::parse_supply_growth,
                    |c, g, now| match g.and_then(|(d, v)| {
                        fact(
                            keys::SUPPLY_GROWTH,
                            d,
                            v,
                            "ratio",
                            "coingecko",
                            &crate::i18n::t("nucleo-score-cripto-doc-market-chart"),
                        )
                    }) {
                        Some(f) => Ok(store::upsert_facts(c, &issuer(&id2), &[f], now)? as u64),
                        None => Ok(0),
                    },
                )?;
            }
        }
    }
    if p.llama {
        sync_prices(r, &all, today, force)?;
        sync_usage(r, chains, &all, today, force)?;
    }
    // On-chain (uma vez por dia): ataques às redes, endereços ativos e pools do bitcoin.
    let onchain_at = r.with(|c| Ok(load(c)?.onchain_at))?;
    if force || older_than(onchain_at.as_deref(), REFRESH_HOURS) {
        run_onchain(r, &p, &all, today)?;
    }
    // Valor de mercado pela DefiLlama (POST): vale quando a CoinGecko não responde.
    if p.llama && !ids.is_empty() {
        let list: Vec<String> = ids.iter().cloned().collect();
        let body = defillama::mcaps_body(&list);
        let mut item = SyncItem {
            source: SyncSource::Crypto,
            label: crate::i18n::t("nucleo-score-cripto-passo-valor-mercado"),
            url: Some(defillama::MCAPS_URL.into()),
            status: SyncStatus::Error,
            bytes: 0,
            rows: 0,
            error: None,
        };
        match r.fetcher.post(defillama::MCAPS_URL, &body, "") {
            Err(e) => item.error = Some(e),
            Ok(Fetched::Body { bytes, .. }) => {
                item.bytes = bytes.len() as u64;
                match defillama::parse_mcaps(&bytes) {
                    Err(e) => item.error = Some(e),
                    Ok(m) => {
                        let res = r.with(|c| {
                            let now = crate::time::now_utc();
                            let mut n = 0;
                            for (id, v) in m {
                                if let Some(f) = fact(
                                    keys::MCAP_LLAMA,
                                    today,
                                    v,
                                    "USD",
                                    "defillama",
                                    "DefiLlama coins/mcaps",
                                ) {
                                    n += store::upsert_facts(c, &issuer(&id), &[f], &now)?;
                                }
                            }
                            Ok(n as u64)
                        });
                        match res {
                            Ok(n) => {
                                item.rows = n;
                                item.status = SyncStatus::Updated;
                            }
                            Err(e @ (Error::Locked | Error::NoVault)) => return Err(e),
                            Err(e) => item.error = Some(e.to_string()),
                        }
                    }
                }
            }
            Ok(_) => item.status = SyncStatus::NotFound,
        }
        if item.error.is_some() {
            r.rep.ok = false;
        }
        r.rep.items.push(item);
    }
    // The market map: every coin of the universe scored with what the collection brought.
    r.with(|c| {
        universe::prune(c, today)?;
        universe::score_all(c, today).map(|_| ())
    })?;
    Ok(())
}

/// Fato on-chain de cada moeda (fora as stablecoins), gravado de uma vez.
fn put_each(
    conn: &Connection,
    item: &str,
    vals: &[(String, f64, NaiveDate)],
    unit: &str,
    source: &str,
    doc: &str,
    now: &str,
) -> Result<u64> {
    let mut n = 0;
    for (id, v, d) in vals {
        if let Some(f) = fact(item, *d, *v, unit, source, doc) {
            n += store::upsert_facts(conn, &issuer(id), &[f], now)?;
        }
    }
    Ok(n as u64)
}

fn run_onchain(
    r: &mut Runner<'_>,
    p: &Plan,
    ids: &BTreeSet<String>,
    today: NaiveDate,
) -> Result<()> {
    let reg = r.with(|c| load(c))?;
    // Redes (sem stablecoins), com o nome e o símbolo da CoinGecko.
    let coins: Vec<(String, String, String)> = ids
        .iter()
        .filter_map(|id| {
            let m = reg.coins.get(id)?;
            (!m.stablecoin && !reg.stables.contains_key(id))
                .then(|| (id.clone(), m.name.clone(), m.symbol.to_lowercase()))
        })
        .collect();
    if coins.is_empty() {
        return Ok(());
    }
    if p.llama {
        let cs = coins.clone();
        r.step(
            Req {
                source: SyncSource::Crypto,
                label: crate::i18n::t("nucleo-score-cripto-passo-ataques"),
                url: onchain::HACKS_URL,
                ua: "",
                remember: false,
            },
            onchain::parse_chain_hacks,
            |c, hacks, now| {
                let vals: Vec<(String, f64, NaiveDate)> = cs
                    .iter()
                    .filter(|(_, name, _)| !name.trim().is_empty())
                    .map(|(id, name, _)| {
                        (
                            id.clone(),
                            onchain::incidents_for(&hacks, name) as f64,
                            today,
                        )
                    })
                    .collect();
                put_each(
                    c,
                    keys::INCIDENTS,
                    &vals,
                    "count",
                    "defillama",
                    "DefiLlama /hacks",
                    now,
                )
            },
        )?;
    }
    if p.cm {
        let mut covered: Option<(BTreeSet<String>, BTreeSet<String>)> = None;
        r.step(
            Req {
                source: SyncSource::Crypto,
                label: crate::i18n::t("nucleo-score-cripto-passo-redes"),
                url: onchain::CM_CATALOG_URL,
                ua: "",
                remember: false,
            },
            |b| {
                Ok((
                    onchain::parse_cm_catalog(b)?,
                    onchain::parse_cm_catalog_of(b, onchain::CM_MVRV, Some(today))?,
                ))
            },
            |c, set: (BTreeSet<String>, BTreeSet<String>), _| {
                let n = (set.0.len() + set.1.len()) as u64;
                let mut reg = load(c)?;
                reg.cm_assets = set.0.clone();
                reg.cm_mvrv = set.1.clone();
                save(c, &reg)?;
                covered = Some(set);
                Ok(n)
            },
        )?;
        let (covered, with_mvrv) = covered.unwrap_or((reg.cm_assets.clone(), reg.cm_mvrv.clone()));
        // Coin Metrics names an asset by its symbol: of two coins with the same symbol, the
        // one the methodology's table knows (or the first) keeps it.
        let by_symbol = |set: &BTreeSet<String>| -> BTreeMap<String, String> {
            let mut m: BTreeMap<String, String> = BTreeMap::new();
            for (id, _, sym) in coins.iter().filter(|(_, _, sym)| set.contains(sym)) {
                let known = super::config()
                    .known_ids
                    .get(&sym.to_uppercase())
                    .is_some_and(|k| k == id);
                if known || !m.contains_key(sym) {
                    m.insert(sym.clone(), id.clone());
                }
            }
            m
        };
        let by_mvrv = by_symbol(&with_mvrv);
        if !by_mvrv.is_empty() {
            let assets: Vec<String> = by_mvrv.keys().cloned().collect();
            let url = onchain::cm_mvrv_url(&assets, today);
            r.step(
                Req {
                    source: SyncSource::Crypto,
                    label: crate::i18n::t("nucleo-score-cripto-passo-mvrv"),
                    url: &url,
                    ua: "",
                    remember: false,
                },
                onchain::parse_cm_mvrv,
                |c, m, now| {
                    let vals: Vec<(String, f64, NaiveDate)> = m
                        .into_iter()
                        .filter_map(|(a, (v, d))| Some((by_mvrv.get(&a)?.clone(), v, d)))
                        .collect();
                    put_each(
                        c,
                        keys::MVRV,
                        &vals,
                        "ratio",
                        "coinmetrics",
                        "Coin Metrics Community API (CapMVRVCur)",
                        now,
                    )
                },
            )?;
        }
        let by_cm = by_symbol(&covered);
        if !by_cm.is_empty() {
            let assets: Vec<String> = by_cm.keys().cloned().collect();
            let url = onchain::cm_addresses_url(&assets, today);
            r.step(
                Req {
                    source: SyncSource::Crypto,
                    label: crate::i18n::t("nucleo-score-cripto-passo-enderecos"),
                    url: &url,
                    ua: "",
                    remember: false,
                },
                onchain::parse_cm_addresses,
                |c, m, now| {
                    let vals: Vec<(String, f64, NaiveDate)> = m
                        .into_iter()
                        .filter_map(|(a, (v, d))| Some((by_cm.get(&a)?.clone(), v, d)))
                        .collect();
                    put_each(
                        c,
                        keys::ACTIVE_ADDRESSES,
                        &vals,
                        "count",
                        "coinmetrics",
                        "Coin Metrics Community API (AdrActCnt)",
                        now,
                    )
                },
            )?;
        }
    }
    if p.mempool && coins.iter().any(|(id, ..)| id == "bitcoin") {
        r.step(
            Req {
                source: SyncSource::Crypto,
                label: crate::i18n::t("nucleo-score-cripto-passo-pools"),
                url: onchain::MEMPOOL_POOLS_URL,
                ua: "",
                remember: false,
            },
            onchain::parse_mempool_pools,
            |c, (k, _), now| {
                put_each(
                    c,
                    keys::NAKAMOTO,
                    &[("bitcoin".to_string(), k as f64, today)],
                    "count",
                    "mempool",
                    "mempool.space /api/v1/mining/pools/1w",
                    now,
                )
            },
        )?;
    }
    r.with(|c| {
        let mut reg = load(c)?;
        reg.onchain_at = Some(crate::time::now_utc());
        save(c, &reg)
    })?;
    Ok(())
}
