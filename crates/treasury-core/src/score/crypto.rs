//! Criptoativos: rede, tokenomics, liquidez e risco (robustez dentro da classe, não comparável
//! com ações). Stablecoins: lastro, histórico de paridade, liquidez e regulação (§10.5).
//!
//! Dados: CoinGecko (valor de mercado, ranking, FDV, oferta, volume, máxima histórica,
//! desenvolvimento, categorias) e DefiLlama (TVL das redes, lista das stablecoins com o
//! lastro, valor de mercado e preços diários em dólar), gravados em `fundamental` com o
//! emissor `coingecko:<id>`; volatilidade e drawdown pelas cotações do app. Sem universo de
//! pares: só âncoras absolutas.
//!
//! Attractiveness (price against the coin's own history, price against use, momentum) is a
//! sub-score of its own, outside the score: a coin that lost 90% is not more robust for it.
//! The market map (`universe`) scores the largest coins the same way as a registered asset.

pub mod coingecko;
pub mod defillama;
pub mod onchain;
pub mod sync;
pub mod universe;
pub mod usage;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use chrono::NaiveDate;
use rusqlite::Connection;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use serde::{Deserialize, Serialize};

use super::config::{Methodology, Unit};
use super::engine;
use super::funds::series::{self, Point};
use super::metrics::{MetricValue, Metrics, br};
use super::{AssetScore, ScoreFlag, taxonomy};
use crate::assets::Asset;
use crate::error::Result;
use crate::research::indicators::Data;
use crate::research::{Fact, PeriodType, store, to_f64};
use crate::time::{add_months, fmt_date};

/// Frase obrigatória: cripto não se compara com ações (no idioma da instalação).
pub fn not_comparable() -> String {
    crate::i18n::t("nucleo-score-cripto-nao-comparavel")
}
pub const SETTING: &str = "score.crypto";
/// Dados de mercado: no máximo uma coleta por dia.
pub const REFRESH_HOURS: i64 = 20;
const MIN_CLOSES_12M: usize = 120;

/// Itens gravados em `fundamental` (emissor `coingecko:<id>`).
pub mod keys {
    pub const MCAP: &str = "crypto_mcap_usd";
    pub const FDV: &str = "crypto_fdv_usd";
    pub const VOLUME: &str = "crypto_volume_usd";
    pub const PRICE: &str = "crypto_price_usd";
    pub const RANK: &str = "crypto_rank";
    pub const CIRCULATING: &str = "crypto_circulating";
    pub const TOTAL_SUPPLY: &str = "crypto_total_supply";
    pub const MAX_SUPPLY: &str = "crypto_max_supply";
    pub const WATCHLIST: &str = "crypto_watchlist_users";
    pub const COMMITS: &str = "crypto_commits_4w";
    pub const STARS: &str = "crypto_github_stars";
    pub const ATH_DRAWDOWN: &str = "crypto_ath_drawdown";
    pub const SUPPLY_GROWTH: &str = "crypto_supply_growth_1y";
    pub const TVL: &str = "crypto_tvl_usd";
    /// Valor de mercado pela DefiLlama (sem a CoinGecko).
    pub const MCAP_LLAMA: &str = "crypto_mcap_llama_usd";
    /// Preço diário em dólar (DefiLlama), um fato por dia.
    pub const PRICE_DAILY: &str = "crypto_price_usd_daily";
    /// Média de endereços ativos por dia em 30 dias (Coin Metrics).
    pub const ACTIVE_ADDRESSES: &str = "crypto_active_addresses_30d";
    /// Pools com mais da metade dos blocos da semana (mempool.space, só bitcoin).
    pub const NAKAMOTO: &str = "crypto_nakamoto_pools";
    /// Incidentes contra a rede na lista de ataques da DefiLlama.
    pub const INCIDENTS: &str = "crypto_chain_incidents";
    /// Fees paid by the users of the coin's own network in 12 months (DefiLlama).
    pub const CHAIN_FEES: &str = "crypto_chain_fees_1y_usd";
    /// Revenue the coin's protocol kept in 12 months (DefiLlama).
    pub const PROTOCOL_REVENUE: &str = "crypto_protocol_revenue_1y_usd";
    /// Value locked in the coin's protocol, bridges left out (DefiLlama).
    pub const PROTOCOL_TVL: &str = "crypto_protocol_tvl_usd";
    /// Market value ÷ realized value (Coin Metrics).
    pub const MVRV: &str = "crypto_mvrv";
}

pub fn issuer(id: &str) -> String {
    format!("coingecko:{id}")
}

// ---------------------------------------------------------------------------
// Configuração extra

#[derive(Debug, Clone, Deserialize)]
pub struct CryptoConfig {
    pub stablecoins: Vec<String>,
    pub known_ids: BTreeMap<String, String>,
    pub backing_scores: BTreeMap<String, f64>,
    pub depeg_threshold: f64,
    pub universe: UniverseConfig,
}

/// The universe of the market map and the rules of the price-against-use metrics.
#[derive(Debug, Clone, Deserialize)]
pub struct UniverseConfig {
    /// How many coins, by market value.
    pub size: usize,
    /// CoinGecko categories left out (stablecoins, tokenized assets).
    pub exclude_categories: Vec<String>,
    /// DefiLlama categories that are not a protocol of a token.
    pub protocol_exclude_categories: Vec<String>,
    /// DefiLlama categories whose value is in transit, not locked.
    pub tvl_exclude_categories: Vec<String>,
    /// Payment and store-of-value coins (CoinGecko ids): fees and value locked say nothing
    /// about their price.
    pub monetary: Vec<String>,
}

/// What a coin is, for the price-against-use metrics and for the label on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoinKind {
    /// Smart-contract network: judged by the fees and the value locked on it.
    Network,
    /// Token of a protocol: judged by the protocol's revenue and value locked.
    Protocol,
    /// Payment or store-of-value coin.
    Currency,
    /// Anything else (no use data at DefiLlama).
    Token,
}

/// The coin is in the methodology's list of payment and store-of-value coins.
pub fn is_monetary(id: Option<&str>) -> bool {
    id.is_some_and(|i| config().universe.monetary.iter().any(|m| m == i))
}

#[derive(Debug, Clone, Deserialize)]
struct Extras {
    crypto: CryptoConfig,
}

pub fn config() -> &'static CryptoConfig {
    static C: OnceLock<CryptoConfig> = OnceLock::new();
    C.get_or_init(|| {
        let e: Extras = serde_json::from_str(include_str!(
            "../../../../methodology/v0.1.0/classes/crypto.json"
        ))
        .expect("classes/crypto.json válido");
        e.crypto
    })
}

/// Prazo que os termos da API da CoinGecko dão para renovar um dado guardado.
pub const COINGECKO_MAX_AGE_HOURS: i64 = 24;

/// O dado da CoinGecko coletado em `at` (RFC 3339) passou do prazo de renovação.
pub fn coingecko_stale(at: &str, now: chrono::DateTime<chrono::Utc>) -> bool {
    chrono::DateTime::parse_from_rfc3339(at)
        .is_ok_and(|t| (now - t.with_timezone(&chrono::Utc)).num_hours() >= COINGECKO_MAX_AGE_HOURS)
}

/// A data da coleta (`2026-11-18T10:00:00Z`) no formato das notas do score.
fn br_date(at: &str) -> String {
    at.get(..10)
        .and_then(|d| crate::time::parse_date(d).ok())
        .map(br)
        .unwrap_or_else(|| at.to_string())
}

// ---------------------------------------------------------------------------
// Cadastro técnico (ids, categorias, stablecoins)

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CoinMeta {
    pub name: String,
    pub symbol: String,
    #[serde(default)]
    pub categories: Vec<String>,
    pub genesis_date: Option<String>,
    #[serde(default)]
    pub stablecoin: bool,
    pub coingecko_at: Option<String>,
    pub llama_at: Option<String>,
    /// Date of the first price DefiLlama has for the coin (the age, without a genesis date).
    #[serde(default)]
    pub first_price: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CryptoRegistry {
    /// Id do ativo → id da CoinGecko.
    #[serde(default)]
    pub ids: BTreeMap<String, String>,
    #[serde(default)]
    pub coins: BTreeMap<String, CoinMeta>,
    /// Stablecoins da DefiLlama de interesse (id da CoinGecko → dados).
    #[serde(default)]
    pub stables: BTreeMap<String, defillama::Stable>,
    /// Redes da DefiLlama de interesse (id → símbolo, TVL em dólar).
    #[serde(default)]
    pub chains: BTreeMap<String, (String, f64)>,
    pub lists_at: Option<String>,
    /// Ativos da Coin Metrics com endereços ativos na API Community, e quando foi lido.
    #[serde(default)]
    pub cm_assets: BTreeSet<String>,
    /// Coin Metrics assets whose MVRV is open and still published.
    #[serde(default)]
    pub cm_mvrv: BTreeSet<String>,
    #[serde(default)]
    pub onchain_at: Option<String>,
    /// When the fees, revenue and protocol lists of DefiLlama were last read.
    #[serde(default)]
    pub usage_at: Option<String>,
}

pub fn load(conn: &Connection) -> Result<CryptoRegistry> {
    Ok(crate::settings::get(conn, SETTING)?.unwrap_or_default())
}

pub fn save(conn: &Connection, r: &CryptoRegistry) -> Result<()> {
    crate::settings::set(conn, SETTING, r)
}

/// Símbolo de um criptoativo cadastrado (ticker sem o par: "BTC-USD" → "BTC").
pub fn symbol_of(a: &Asset) -> Option<String> {
    let t = a.ticker.as_deref()?.trim().to_uppercase();
    let s = t.split(['-', '/']).next().unwrap_or(&t).to_string();
    (!s.is_empty()).then_some(s)
}

/// Id da CoinGecko fixado no ativo (fonte de cotação `coingecko` + símbolo do provedor).
pub fn pinned_id(a: &Asset) -> Option<String> {
    (a.price_provider.as_deref() == Some("coingecko"))
        .then(|| a.provider_symbol.clone())
        .flatten()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
}

/// Id sem rede: fixado no ativo, tabela da metodologia, stablecoins e redes da DefiLlama.
pub fn local_id(a: &Asset, reg: &CryptoRegistry) -> Option<String> {
    if let Some(p) = pinned_id(a) {
        return Some(p);
    }
    let sym = symbol_of(a)?;
    if let Some(id) = config().known_ids.get(&sym) {
        return Some(id.clone());
    }
    let stable = reg
        .stables
        .values()
        .filter(|s| s.symbol == sym)
        .max_by(|x, y| {
            x.circulating
                .unwrap_or(0.0)
                .total_cmp(&y.circulating.unwrap_or(0.0))
        })
        .map(|s| s.gecko_id.clone());
    stable.or_else(|| {
        reg.chains
            .iter()
            .filter(|(_, (s, _))| *s == sym)
            .max_by(|x, y| x.1.1.total_cmp(&y.1.1))
            .map(|(id, _)| id.clone())
    })
}

pub fn is_stablecoin(reg: &CryptoRegistry, id: Option<&str>, symbol: Option<&str>) -> bool {
    id.is_some_and(|i| {
        reg.coins.get(i).is_some_and(|c| c.stablecoin) || reg.stables.contains_key(i)
    }) || symbol.is_some_and(|s| config().stablecoins.iter().any(|x| x == s))
}

/// Currency code of a DefiLlama peg (`USD`, `EUR`, `REAL`…); `None` for a variable peg or
/// anything that is not a currency code.
fn peg_code(peg: &str) -> Option<String> {
    match peg {
        "REAL" => Some("BRL".into()),
        "VAR" => None,
        c if c.len() == 3 && c.chars().all(|x| x.is_ascii_uppercase()) => Some(c.into()),
        _ => None,
    }
}

/// Peg of the well-known stablecoins that are not pegged to the dollar, for when the
/// DefiLlama list was not collected yet.
fn peg_by_symbol(symbol: &str) -> &'static str {
    match symbol {
        "BRZ" | "BRLA" => "BRL",
        "EURC" => "EUR",
        _ => "USD",
    }
}

/// Currency a stablecoin is pegged to (`USD`, `EUR`, `BRL`…); `None` when the asset is not a
/// stablecoin (or its peg is not a single currency). The DefiLlama list answers first; the
/// methodology's symbols and the CoinGecko category are the fallback.
pub fn stable_peg(a: &Asset, reg: &CryptoRegistry) -> Option<String> {
    if a.class != crate::assets::AssetClass::Crypto {
        return None;
    }
    let id = reg.ids.get(&a.id).cloned().or_else(|| local_id(a, reg));
    if let Some(s) = id.as_deref().and_then(|i| reg.stables.get(i)) {
        return peg_code(&s.peg_currency());
    }
    let symbol = symbol_of(a);
    is_stablecoin(reg, id.as_deref(), symbol.as_deref())
        .then(|| peg_by_symbol(symbol.as_deref().unwrap_or_default()).to_string())
}

/// [`stable_peg`] reading the registry from the vault (only for crypto assets).
pub fn stable_peg_of(conn: &Connection, a: &Asset) -> Result<Option<String>> {
    if a.class != crate::assets::AssetClass::Crypto {
        return Ok(None);
    }
    Ok(stable_peg(a, &load(conn)?))
}

/// A parity reading older than this says nothing about now.
pub const PARITY_MAX_AGE_DAYS: i64 = 3;

/// Where a stablecoin trades against its peg, from data the app already has.
#[derive(Debug, Clone, PartialEq)]
pub struct Parity {
    /// Peg currency (`USD`, `EUR`, `BRL`…).
    pub peg: String,
    /// Price of one coin in the peg currency.
    pub price: f64,
    /// `price − 1`: negative below the peg.
    pub deviation: f64,
    pub date: NaiveDate,
    /// Source id of the price (`defillama`, `yahoo`, `manual`…).
    pub source: String,
}

/// Latest price of a stablecoin against its peg, no older than [`PARITY_MAX_AGE_DAYS`]: the
/// app's own quote when the asset is quoted in the peg currency; for a dollar peg quoted in
/// another currency, the daily dollar price DefiLlama gives the score (or the price in its
/// stablecoin list). `None` for an asset that is not a stablecoin or without a recent price.
pub fn parity_now(
    conn: &Connection,
    a: &Asset,
    reg: &CryptoRegistry,
    today: NaiveDate,
) -> Result<Option<Parity>> {
    let Some(peg) = stable_peg(a, reg) else {
        return Ok(None);
    };
    let fresh = |d: NaiveDate| (today - d).num_days() <= PARITY_MAX_AGE_DAYS;
    let reading = |price: f64, date: NaiveDate, source: String| Parity {
        peg: peg.clone(),
        price,
        deviation: price - 1.0,
        date,
        source,
    };
    if a.currency == peg {
        if let Some((close, p)) = crate::market::price_on(conn, &a.id, today)?
            && let Ok(date) = crate::time::parse_date(&p.date)
            && fresh(date)
        {
            return Ok(Some(reading(to_f64(close), date, p.source)));
        }
        return Ok(None);
    }
    if peg != "USD" {
        return Ok(None);
    }
    let Some(id) = reg.ids.get(&a.id).cloned().or_else(|| local_id(a, reg)) else {
        return Ok(None);
    };
    let facts = store::load_facts(conn, &issuer(&id))?;
    if let Some(f) = latest(&facts, keys::PRICE_DAILY).filter(|f| fresh(f.end)) {
        return Ok(Some(reading(to_f64(f.value), f.end, f.source.clone())));
    }
    let listed = reg.lists_at.as_deref().and_then(|at| {
        at.get(..10)
            .and_then(|d| crate::time::parse_date(d).ok())
            .filter(|d| fresh(*d))
    });
    Ok(
        match (listed, reg.stables.get(&id).and_then(|s| s.price_usd)) {
            (Some(date), Some(price)) => Some(reading(price, date, "defillama".into())),
            _ => None,
        },
    )
}

fn dec(x: f64) -> Option<Decimal> {
    Decimal::from_f64(x).map(|d| d.round_dp(12).normalize())
}

/// Fato instantâneo de um criptoativo.
pub fn fact(
    item: &str,
    end: NaiveDate,
    value: f64,
    currency: &str,
    source: &str,
    doc: &str,
) -> Option<Fact> {
    Some(Fact {
        item: item.into(),
        period_type: PeriodType::Instant,
        start: None,
        end,
        value: dec(value)?,
        currency: currency.into(),
        source: source.into(),
        document: doc.into(),
        priority: 2,
    })
}

// ---------------------------------------------------------------------------
// Métricas

fn latest<'a>(facts: &'a [Fact], item: &str) -> Option<&'a Fact> {
    facts
        .iter()
        .filter(|f| f.item == item && f.period_type == PeriodType::Instant)
        .max_by_key(|f| f.end)
}

fn ok(v: f64, period: impl Into<String>, source: impl Into<String>) -> MetricValue {
    MetricValue {
        period: Some(period.into()),
        source: Some(source.into()),
        ..MetricValue::ok(v)
    }
}

fn noted(mut v: MetricValue, note: impl Into<String>) -> MetricValue {
    v.note = Some(note.into());
    v
}

fn pct(x: f64) -> String {
    crate::ai::alerts::pct(crate::i18n::current(), x, 1)
}

/// Use data older than this is not the coin's use now (it left the DefiLlama lists).
const USE_MAX_AGE_DAYS: i64 = 7;
/// Closes of the moving average the price is compared with, and the longest stretch of
/// calendar days they may cover (a series with holes is not a 200-day average).
const MA_CLOSES: usize = 200;
const MA_MAX_SPAN_DAYS: i64 = 260;
/// How far from the date 12 months back the first close of the momentum may be.
const MOMENTUM_SLACK_DAYS: i64 = 10;

/// What the coin is, from the methodology's list and the use data in the vault.
pub fn kind_of(id: Option<&str>, facts: &[Fact], today: NaiveDate) -> CoinKind {
    let has =
        |k: &str| latest(facts, k).is_some_and(|f| (today - f.end).num_days() <= USE_MAX_AGE_DAYS);
    if is_monetary(id) {
        CoinKind::Currency
    } else if has(keys::TVL) || has(keys::CHAIN_FEES) {
        CoinKind::Network
    } else if has(keys::PROTOCOL_TVL) || has(keys::PROTOCOL_REVENUE) {
        CoinKind::Protocol
    } else {
        CoinKind::Token
    }
}

/// Entradas puras das métricas de um criptoativo.
pub struct CryptoInput<'a> {
    /// CoinGecko id (the methodology's lists are by id).
    pub id: Option<&'a str>,
    pub facts: &'a [Fact],
    pub meta: Option<&'a CoinMeta>,
    pub stable: Option<&'a defillama::Stable>,
    /// Cotações do app (moeda do ativo) e a moeda delas.
    pub prices: &'a [Point],
    pub price_currency: &'a str,
    /// Dólar em reais (PTAX) e a data da taxa.
    pub usd_brl: Option<(f64, String)>,
    pub today: NaiveDate,
}

pub struct CryptoOutput {
    pub metrics: Metrics,
    pub data_date: Option<NaiveDate>,
    pub notes: Vec<String>,
}

pub fn crypto_metrics(i: &CryptoInput<'_>) -> CryptoOutput {
    let mut ms = Metrics::new();
    let mut notes = vec![];
    let f = i.facts;
    let cg = |k: &str| latest(f, k).map(|x| (to_f64(x.value), x.end));
    let period = |d: NaiveDate| {
        crate::i18n::t_args(
            "nucleo-score-cripto-periodo-coleta",
            &crate::i18n::args(&[("data", br(d).into())]),
        )
    };
    let src_cg = "CoinGecko";
    let src_ll = "DefiLlama";
    // `what`: chave do dado que falta (`nucleo-score-cripto-dado-*`).
    let no_cg = |what: &str| {
        MetricValue::missing(crate::i18n::t_args(
            "nucleo-score-cripto-sem-coingecko",
            &crate::i18n::args(&[("dado", crate::i18n::t(what).into())]),
        ))
    };
    let brl = |usd: f64| i.usd_brl.as_ref().map(|(r, _)| usd * r);
    // Valores em dólar convertidos pela PTAX (a taxa vai na fonte: em valores monetários a
    // explicação mostra o valor, não a nota).
    let fx_src = |src: &str| match &i.usd_brl {
        Some((r, d)) => crate::i18n::t_args(
            "nucleo-score-cripto-fonte-dolar",
            &crate::i18n::args(&[
                ("fonte", src.to_string().into()),
                (
                    "taxa",
                    crate::ai::alerts::decimal(crate::i18n::current(), &format!("{r:.4}")).into(),
                ),
                ("data", d.clone().into()),
            ]),
        ),
        None => src.to_string(),
    };
    let money = |usd: Option<(f64, NaiveDate)>, src: &str, what: &str| -> MetricValue {
        match usd {
            Some((v, d)) => match brl(v) {
                Some(b) => ok(b, period(d), fx_src(src)),
                None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-ptax")),
            },
            None => no_cg(what),
        }
    };
    // Mercado.
    let stable_mcap = i.stable.and_then(|s| {
        (s.peg_currency() == "USD")
            .then_some(s.circulating)
            .flatten()
            .map(|c| c * s.price_usd.unwrap_or(1.0))
    });
    let mcap_usd = cg(keys::MCAP)
        .map(|x| (x, src_cg))
        .or_else(|| cg(keys::MCAP_LLAMA).map(|x| (x, src_ll)))
        .or_else(|| stable_mcap.map(|m| ((m, i.today), src_ll)));
    ms.insert(
        "crypto_market_cap".into(),
        match mcap_usd {
            Some((v, src)) => money(Some(v), src, "nucleo-score-cripto-dado-valor-mercado"),
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-valor-mercado")),
        },
    );
    ms.insert(
        "crypto_rank".into(),
        match cg(keys::RANK) {
            Some((v, d)) => ok(v, period(d), src_cg),
            None => no_cg("nucleo-score-cripto-dado-ranking"),
        },
    );
    let vol = cg(keys::VOLUME);
    ms.insert(
        "crypto_volume".into(),
        money(vol, src_cg, "nucleo-score-cripto-dado-volume"),
    );
    ms.insert(
        "crypto_turnover".into(),
        match (vol, mcap_usd) {
            (Some((v, d)), Some(((m, _), _))) if m > 0.0 => ok(v / m, period(d), src_cg),
            _ => no_cg("nucleo-score-cripto-dado-volume-valor"),
        },
    );
    // Tokenomics.
    ms.insert(
        "crypto_fdv_to_mcap".into(),
        match (cg(keys::FDV), cg(keys::MCAP)) {
            (Some((fdv, d)), Some((m, _))) if m > 0.0 => ok(fdv / m, period(d), src_cg),
            _ => no_cg("nucleo-score-cripto-dado-fdv"),
        },
    );
    ms.insert(
        "crypto_supply_emitted".into(),
        match (cg(keys::CIRCULATING), cg(keys::MAX_SUPPLY)) {
            (Some((c, d)), Some((mx, _))) if mx > 0.0 => ok((c / mx).min(1.0), period(d), src_cg),
            (Some(_), None) => {
                MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-oferta-maxima"))
            }
            _ => no_cg("nucleo-score-cripto-dado-oferta"),
        },
    );
    ms.insert(
        "crypto_supply_inflation".into(),
        match cg(keys::SUPPLY_GROWTH) {
            Some((g, d)) => ok(g, crate::research::indicators::ltm_until(d), src_cg),
            None => no_cg("nucleo-score-cripto-dado-historico"),
        },
    );
    // Rede e adoção.
    // The network's value locked; for the token of a protocol, the protocol's.
    let fresh_use = |k: &str| cg(k).filter(|(_, d)| (i.today - *d).num_days() <= USE_MAX_AGE_DAYS);
    let tvl = cg(keys::TVL)
        .map(|x| (x, false))
        .or_else(|| fresh_use(keys::PROTOCOL_TVL).map(|x| (x, true)));
    ms.insert(
        "crypto_tvl".into(),
        match tvl {
            Some(((v, d), of_protocol)) => match brl(v) {
                Some(b) => {
                    let m = ok(b, period(d), fx_src(src_ll));
                    if of_protocol {
                        noted(m, crate::i18n::t("nucleo-score-cripto-nota-tvl-protocolo"))
                    } else {
                        m
                    }
                }
                None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-ptax")),
            },
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-tvl")),
        },
    );
    ms.insert(
        "crypto_watchlist_users".into(),
        match cg(keys::WATCHLIST) {
            Some((v, d)) => ok(v, period(d), src_cg),
            None => no_cg("nucleo-score-cripto-dado-usuarios"),
        },
    );
    // Segurança: tempo de rede.
    let meta_date = |pick: fn(&CoinMeta) -> Option<&str>| {
        i.meta
            .and_then(pick)
            .and_then(|s| crate::time::parse_date(s).ok())
    };
    ms.insert(
        "crypto_age_years".into(),
        match (
            meta_date(|m| m.genesis_date.as_deref()),
            meta_date(|m| m.first_price.as_deref()),
        ) {
            (Some(g), _) => ok(
                (i.today - g).num_days() as f64 / 365.25,
                crate::i18n::t_args(
                    "nucleo-score-cripto-periodo-genese",
                    &crate::i18n::args(&[("data", br(g).into())]),
                ),
                src_cg,
            ),
            // No genesis date collected: the first price on record is the age on the market.
            (None, Some(first)) => noted(
                ok(
                    (i.today - first).num_days() as f64 / 365.25,
                    crate::i18n::t_args(
                        "nucleo-score-cripto-periodo-primeira-cotacao",
                        &crate::i18n::args(&[("data", br(first).into())]),
                    ),
                    src_ll,
                ),
                crate::i18n::t("nucleo-score-cripto-nota-primeira-cotacao"),
            ),
            (None, None) => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-genese")),
        },
    );
    // On-chain (Coin Metrics, mempool.space, DefiLlama).
    ms.insert(
        "crypto_active_addresses".into(),
        match cg(keys::ACTIVE_ADDRESSES) {
            Some((v, d)) => noted(
                ok(
                    v,
                    crate::i18n::t_args(
                        "nucleo-score-cripto-periodo-media-30d",
                        &crate::i18n::args(&[("data", br(d).into())]),
                    ),
                    "Coin Metrics (Community)",
                ),
                crate::i18n::t("nucleo-score-cripto-nota-coin-metrics"),
            ),
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-coin-metrics")),
        },
    );
    ms.insert(
        "crypto_nakamoto".into(),
        match cg(keys::NAKAMOTO) {
            Some((v, d)) => noted(
                ok(
                    v,
                    crate::i18n::t_args(
                        "nucleo-score-cripto-periodo-semana",
                        &crate::i18n::args(&[("data", br(d).into())]),
                    ),
                    "mempool.space",
                ),
                crate::i18n::t("nucleo-score-cripto-nota-nakamoto"),
            ),
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-nakamoto")),
        },
    );
    ms.insert(
        "crypto_hacks".into(),
        match cg(keys::INCIDENTS) {
            Some((n, d)) => noted(
                ok(
                    (100.0 - 50.0 * n).max(0.0),
                    period(d),
                    crate::i18n::t("nucleo-score-cripto-fonte-ataques"),
                ),
                crate::i18n::t_args(
                    "nucleo-score-cripto-nota-ataques",
                    &crate::i18n::args(&[("n", i64::from(n as u32).into())]),
                ),
            ),
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-ataques")),
        },
    );
    ms.insert(
        "crypto_unlocks".into(),
        match i.meta {
            Some(m) if onchain::is_proof_of_work(&m.categories) => noted(
                ok(
                    0.0,
                    crate::i18n::t("nucleo-score-cripto-periodo-regra"),
                    crate::i18n::t("nucleo-score-cripto-fonte-categorias"),
                ),
                crate::i18n::t("nucleo-score-cripto-nota-pow"),
            ),
            _ => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-desbloqueios")),
        },
    );
    // Desenvolvimento.
    for (key, item, what) in [
        (
            "crypto_commits_4w",
            keys::COMMITS,
            "nucleo-score-cripto-dado-commits",
        ),
        (
            "crypto_github_stars",
            keys::STARS,
            "nucleo-score-cripto-dado-estrelas",
        ),
    ] {
        ms.insert(
            key.into(),
            match cg(item) {
                Some((v, d)) => ok(
                    v,
                    period(d),
                    crate::i18n::t("nucleo-score-cripto-fonte-github"),
                ),
                None => no_cg(what),
            },
        );
    }
    // Risco: cotações do app; sem elas, preços em dólar da DefiLlama.
    let usd_hist: Vec<Point> = {
        let mut v: Vec<Point> = f
            .iter()
            .filter(|x| x.item == keys::PRICE_DAILY)
            .map(|x| (x.end, to_f64(x.value)))
            .filter(|p| p.1 > 0.0)
            .collect();
        v.sort_by_key(|p| p.0);
        v
    };
    let last_year = |pts: &[Point]| -> Vec<Point> {
        match pts.last() {
            Some(l) => series::window(pts, add_months(l.0, -12), l.0),
            None => vec![],
        }
    };
    let app = last_year(i.prices);
    // The whole series the risk comes from (the moving average and the momentum read more
    // than the 12-month window).
    let (risk_pts, risk_src, closes): (Vec<Point>, String, &[Point]) =
        if app.len() >= MIN_CLOSES_12M {
            (app, app_quotes(i.price_currency), i.prices)
        } else {
            (
                last_year(&usd_hist),
                crate::i18n::t("nucleo-score-cripto-fonte-precos-dolar"),
                &usd_hist,
            )
        };
    let risk_period = match (risk_pts.first(), risk_pts.last()) {
        (Some(a), Some(b)) => crate::i18n::t_args(
            "nucleo-score-periodo-de-a",
            &crate::i18n::args(&[("de", br(a.0).into()), ("ate", br(b.0).into())]),
        ),
        _ => String::new(),
    };
    let enough = risk_pts.len() >= MIN_CLOSES_12M;
    ms.insert(
        "crypto_volatility".into(),
        match series::volatility(&risk_pts).filter(|_| enough) {
            Some(v) => ok(v, &risk_period, &risk_src),
            None => MetricValue::missing(crate::i18n::t_args(
                "nucleo-score-cripto-poucas-cotacoes",
                &crate::i18n::args(&[("n", (MIN_CLOSES_12M as i64).into())]),
            )),
        },
    );
    ms.insert(
        "crypto_max_drawdown".into(),
        match series::max_drawdown(&risk_pts).filter(|_| enough) {
            Some(dd) => noted(
                ok(dd.depth, &risk_period, &risk_src),
                crate::i18n::t_args(
                    "nucleo-score-nota-pico-fundo",
                    &crate::i18n::args(&[
                        ("pico", br(dd.peak).into()),
                        ("fundo", br(dd.trough).into()),
                    ]),
                ),
            ),
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-menos-12-meses")),
        },
    );
    // Attractiveness, outside the score. Price against the coin's own history.
    ms.insert(
        "crypto_ath_discount".into(),
        match cg(keys::ATH_DRAWDOWN) {
            Some((v, d)) => ok(v, period(d), src_cg),
            None => no_cg("nucleo-score-cripto-dado-maxima"),
        },
    );
    let few_closes = |n: usize| {
        MetricValue::missing(crate::i18n::t_args(
            "nucleo-score-cripto-poucas-cotacoes",
            &crate::i18n::args(&[("n", (n as i64).into())]),
        ))
    };
    ms.insert(
        "crypto_price_to_ma200".into(),
        match closes.len().checked_sub(MA_CLOSES).map(|k| &closes[k..]) {
            Some(w) if (w[w.len() - 1].0 - w[0].0).num_days() <= MA_MAX_SPAN_DAYS => {
                let mean = w.iter().map(|p| p.1).sum::<f64>() / w.len() as f64;
                let last = w[w.len() - 1];
                noted(
                    ok(
                        last.1 / mean,
                        crate::i18n::t_args(
                            "nucleo-score-periodo-de-a",
                            &crate::i18n::args(&[
                                ("de", br(w[0].0).into()),
                                ("ate", br(last.0).into()),
                            ]),
                        ),
                        &risk_src,
                    ),
                    crate::i18n::t("nucleo-score-cripto-nota-media-200"),
                )
            }
            _ => few_closes(MA_CLOSES),
        },
    );
    ms.insert(
        "crypto_range_position".into(),
        match (risk_pts.last(), enough) {
            (Some(last), true) => {
                let (lo, hi) = risk_pts
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                        (lo.min(p.1), hi.max(p.1))
                    });
                if hi > lo {
                    ok((last.1 - lo) / (hi - lo), &risk_period, &risk_src)
                } else {
                    MetricValue::missing(crate::i18n::t("nucleo-score-cripto-faixa-sem-variacao"))
                }
            }
            _ => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-menos-12-meses")),
        },
    );
    // Momentum: from 12 months back to 1 month back (the last month is left out).
    ms.insert(
        "crypto_momentum_12_1".into(),
        match closes.last().and_then(|last| {
            let (from, to) = (add_months(last.0, -12), add_months(last.0, -1));
            let first = closes.first()?;
            // The close 12 months back; a series that starts a few days later still counts.
            let a = series::level_at(closes, from).or_else(|| {
                (first.0 <= from + chrono::Duration::days(MOMENTUM_SLACK_DAYS)).then_some(first.1)
            })?;
            let b = series::level_at(closes, to)?;
            (a > 0.0).then(|| (b / a - 1.0, first.0.max(from), to))
        }) {
            Some((r, from, to)) => ok(
                r,
                crate::i18n::t_args(
                    "nucleo-score-periodo-de-a",
                    &crate::i18n::args(&[("de", br(from).into()), ("ate", br(to).into())]),
                ),
                &risk_src,
            ),
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-menos-12-meses")),
        },
    );
    // Price against use. A payment or store-of-value coin is not valued by fees or value
    // locked; and a ratio past the end of the scale means the coin's value does not come
    // from that use, so the metric says nothing about it (left out, not a zero).
    let monetary = is_monetary(i.id);
    let scale_end = |key: &str| {
        super::methodology()
            .metric(key)
            .anchor
            .last()
            .map(|p| p.0)
            .unwrap_or(f64::INFINITY)
    };
    let mut use_ratio = |key: &str, base: Option<(f64, NaiveDate)>, absent: &str| {
        let v = if monetary {
            MetricValue::missing(crate::i18n::t("nucleo-score-cripto-uso-moeda"))
        } else {
            match (mcap_usd, base) {
                (Some(((m, _), _)), Some((b, d))) if b > 0.0 => {
                    let ratio = m / b;
                    if ratio > scale_end(key) {
                        MetricValue::missing(crate::i18n::t_args(
                            "nucleo-score-cripto-uso-fora-da-escala",
                            &crate::i18n::args(&[(
                                "vezes",
                                engine::fmt_value(Unit::Multiple, ratio).into(),
                            )]),
                        ))
                    } else {
                        ok(ratio, period(d), src_ll)
                    }
                }
                (None, Some(_)) => {
                    MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-valor-mercado"))
                }
                _ => MetricValue::missing(crate::i18n::t(absent)),
            }
        };
        ms.insert(key.into(), v);
    };
    use_ratio(
        "crypto_mcap_to_fees",
        fresh_use(keys::CHAIN_FEES),
        "nucleo-score-cripto-sem-taxas-rede",
    );
    use_ratio(
        "crypto_mcap_to_tvl",
        fresh_use(keys::TVL),
        "nucleo-score-cripto-sem-tvl",
    );
    use_ratio(
        "crypto_protocol_mcap_to_revenue",
        fresh_use(keys::PROTOCOL_REVENUE),
        "nucleo-score-cripto-sem-receita-protocolo",
    );
    use_ratio(
        "crypto_protocol_mcap_to_tvl",
        fresh_use(keys::PROTOCOL_TVL),
        "nucleo-score-cripto-sem-tvl-protocolo",
    );
    ms.insert(
        "crypto_mvrv".into(),
        match fresh_use(keys::MVRV) {
            Some((v, d)) => noted(
                ok(v, period(d), "Coin Metrics (Community)"),
                crate::i18n::t("nucleo-score-cripto-nota-coin-metrics"),
            ),
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-sem-mvrv")),
        },
    );
    // Stablecoin: lastro e paridade.
    let cfg = config();
    ms.insert(
        "stable_backing".into(),
        match i.stable {
            Some(s) => match cfg.backing_scores.get(&s.mechanism) {
                Some(v) => noted(
                    ok(
                        *v,
                        crate::i18n::t("nucleo-score-cripto-periodo-stablecoins"),
                        src_ll,
                    ),
                    backing_label(&s.mechanism),
                ),
                None => MetricValue::missing(crate::i18n::t_args(
                    "nucleo-score-cripto-lastro-sem-nota",
                    &crate::i18n::args(&[("lastro", s.mechanism.clone().into())]),
                )),
            },
            None => MetricValue::missing(crate::i18n::t("nucleo-score-cripto-fora-stablecoins")),
        },
    );
    let peg = i
        .stable
        .map(|s| match s.peg_currency().as_str() {
            "REAL" => "BRL".to_string(),
            c => c.to_string(),
        })
        .unwrap_or_else(|| "USD".into());
    let parity_pts: Option<(Vec<Point>, String)> = if peg == "USD" && usd_hist.len() >= 30 {
        Some((
            last_year(&usd_hist),
            crate::i18n::t("nucleo-score-cripto-fonte-precos-dolar"),
        ))
    } else if i.price_currency == peg && i.prices.len() >= 30 {
        Some((last_year(i.prices), app_quotes(&peg)))
    } else {
        None
    };
    match parity_pts.and_then(|(p, s)| Some((series::parity(&p, 1.0, cfg.depeg_threshold)?, p, s)))
    {
        Some(((max, off, avg), p, s)) => {
            let per = crate::i18n::t_args(
                "nucleo-score-cripto-periodo-dias",
                &crate::i18n::args(&[
                    ("de", br(p[0].0).into()),
                    ("ate", br(p[p.len() - 1].0).into()),
                    ("dias", (p.len() as i64).into()),
                ]),
            );
            ms.insert(
                "stable_max_deviation".into(),
                noted(
                    ok(max, &per, &s),
                    crate::i18n::t_args(
                        "nucleo-score-cripto-nota-paridade",
                        &crate::i18n::args(&[("moeda", peg.clone().into())]),
                    ),
                ),
            );
            ms.insert("stable_depeg_days".into(), ok(off, &per, &s));
            ms.insert("stable_mean_deviation".into(), ok(avg, &per, &s));
        }
        None => {
            let why = MetricValue::missing(crate::i18n::t_args(
                "nucleo-score-cripto-sem-precos-paridade",
                &crate::i18n::args(&[("moeda", peg.clone().into())]),
            ));
            for k in [
                "stable_max_deviation",
                "stable_depeg_days",
                "stable_mean_deviation",
            ] {
                ms.insert(k.into(), why.clone());
            }
        }
    }
    let data_date = [
        latest(f, keys::MCAP).map(|x| x.end),
        latest(f, keys::MCAP_LLAMA).map(|x| x.end),
        i.prices.last().map(|p| p.0),
        usd_hist.last().map(|p| p.0),
    ]
    .into_iter()
    .flatten()
    .max();
    if i.prices.len() >= MIN_CLOSES_12M && i.price_currency != "USD" {
        notes.push(crate::i18n::t_args(
            "nucleo-score-cripto-nota-cambio",
            &crate::i18n::args(&[("moeda", i.price_currency.to_string().into())]),
        ));
    }
    CryptoOutput {
        metrics: ms,
        data_date,
        notes,
    }
}

/// "cotações do app em <moeda>".
fn app_quotes(currency: &str) -> String {
    crate::i18n::t_args(
        "nucleo-score-cripto-fonte-cotacoes-app",
        &crate::i18n::args(&[("moeda", currency.to_string().into())]),
    )
}

/// Lastro declarado, no idioma da instalação.
pub fn backing_label(m: &str) -> String {
    match m {
        "fiat-backed" => crate::i18n::t("nucleo-score-cripto-lastro-fiat"),
        "crypto-backed" => crate::i18n::t("nucleo-score-cripto-lastro-cripto"),
        "algorithmic" => crate::i18n::t("nucleo-score-cripto-lastro-algoritmico"),
        x => x.to_string(),
    }
}

fn flag(m: &Methodology, key: &str, detail: String) -> Option<ScoreFlag> {
    let d = m.flags.get(key)?;
    Some(ScoreFlag {
        key: key.into(),
        label: m.flag_label(key),
        severity: d.severity,
        cap: d.cap,
        penalty: d.penalty,
        detail,
    })
}

pub fn crypto_flags(
    m: &Methodology,
    stable: bool,
    mechanism: Option<&str>,
    ms: &Metrics,
) -> Vec<ScoreFlag> {
    let val = |k: &str| ms.get(k).and_then(|x| x.value);
    let thr = |k: &str| m.flags.get(k).and_then(|f| f.threshold);
    let mut v = vec![];
    if stable {
        if let (Some(x), Some(t)) = (val("stable_max_deviation"), thr("stable_depeg"))
            && x > t
        {
            v.extend(flag(
                m,
                "stable_depeg",
                crate::i18n::t_args(
                    "nucleo-score-cripto-flag-desvio",
                    &crate::i18n::args(&[("desvio", pct(x).into())]),
                ),
            ));
        }
        if mechanism == Some("algorithmic") {
            v.extend(flag(
                m,
                "stable_algorithmic",
                crate::i18n::t("nucleo-score-cripto-flag-algoritmico"),
            ));
        }
    } else {
        if let (Some(x), Some(t)) = (val("crypto_fdv_to_mcap"), thr("crypto_high_fdv"))
            && x > t
        {
            v.extend(flag(
                m,
                "crypto_high_fdv",
                crate::i18n::t_args(
                    "nucleo-score-cripto-flag-fdv",
                    &crate::i18n::args(&[("vezes", engine::fmt_value(Unit::Multiple, x).into())]),
                ),
            ));
        }
        if let (Some(x), Some(t)) = (val("crypto_market_cap"), thr("crypto_small_cap"))
            && x < t
        {
            v.extend(flag(
                m,
                "crypto_small_cap",
                crate::i18n::t_args(
                    "nucleo-score-cripto-flag-valor-mercado",
                    &crate::i18n::args(&[("valor", engine::fmt_value(Unit::Money, x).into())]),
                ),
            ));
        }
    }
    v
}

/// The engine's answer for one coin, from what is in the vault.
pub(crate) struct Evaluated {
    pub out: engine::Output,
    pub data_date: Option<NaiveDate>,
    pub notes: Vec<String>,
    pub kind: CoinKind,
}

/// Scores one coin by its CoinGecko id: a registered asset (with the app's own quotes in
/// `prices`) or a coin of the market map (no quotes: the daily dollar prices in the vault).
#[allow(clippy::too_many_arguments)]
pub(crate) fn evaluate_coin(
    conn: &Connection,
    m: &Methodology,
    reg: &CryptoRegistry,
    id: Option<&str>,
    segment: &str,
    segment_label: &str,
    prices: &[Point],
    price_currency: &str,
    today: NaiveDate,
) -> Result<Evaluated> {
    let cs = &m.class_segments["crypto"];
    let profile = &m.profiles[&cs.segments[segment].profile];
    let facts = match id {
        Some(i) => store::load_facts(conn, &issuer(i))?,
        None => vec![],
    };
    let usd_brl =
        crate::fx::rate(conn, "USD", "BRL", &fmt_date(today))?.map(|(r, rd, _, _)| (to_f64(r), rd));
    let stable_info = id.and_then(|i| reg.stables.get(i));
    let o = crypto_metrics(&CryptoInput {
        id,
        facts: &facts,
        meta: id.and_then(|i| reg.coins.get(i)),
        stable: stable_info,
        prices,
        price_currency,
        usd_brl,
        today,
    });
    let flags = crypto_flags(
        m,
        segment == "stablecoin",
        stable_info.map(|x| x.mechanism.as_str()),
        &o.metrics,
    );
    let out = engine::run(engine::Input {
        m,
        profile,
        id: None,
        sector: None,
        sector_label: None,
        segment,
        segment_label,
        metrics: &o.metrics,
        peers: &[],
        flags,
        data_date: o.data_date,
        today,
        extra_confidence: vec![],
    });
    Ok(Evaluated {
        out,
        data_date: o.data_date,
        notes: o.notes,
        kind: kind_of(id, &facts, today),
    })
}

pub fn assess(
    conn: &Connection,
    m: &Methodology,
    d: &Data,
    today: NaiveDate,
) -> Result<AssetScore> {
    let asset: Option<Asset> = match &d.subject.asset_id {
        Some(id) => Some(crate::assets::get(conn, id)?),
        None => None,
    };
    let reg = load(conn)?;
    let id = asset
        .as_ref()
        .and_then(|a| reg.ids.get(&a.id).cloned().or_else(|| local_id(a, &reg)));
    let symbol = asset.as_ref().and_then(symbol_of);
    let stable = is_stablecoin(&reg, id.as_deref(), symbol.as_deref());
    let overrides = taxonomy::overrides(conn)?;
    let segment = d
        .subject
        .ticker
        .as_ref()
        .and_then(|t| overrides.get(t).cloned())
        .unwrap_or_else(|| if stable { "stablecoin" } else { "default" }.to_string());
    let cs = &m.class_segments["crypto"];
    let segment = if cs.segments.contains_key(&segment) {
        segment
    } else {
        cs.default_segment.clone()
    };
    let seg = &cs.segments[&segment];
    let profile = &m.profiles[&seg.profile];
    let mut s = super::assess::shell_for(
        m,
        d,
        "crypto",
        &segment,
        &seg.label,
        &seg.profile,
        Some(profile),
        today,
    );
    s.notes.push(not_comparable());
    let Some(a) = asset else {
        return Ok(super::assess::without_data_for(
            s,
            &crate::i18n::t("nucleo-score-cripto-dado-criptoativo"),
            &crate::i18n::t("nucleo-score-cripto-so-cadastrados"),
        ));
    };
    let prices: Vec<Point> = crate::research::data::price_series(
        conn,
        &a.id,
        today - chrono::Duration::days(400),
        today,
    )?
    .into_iter()
    .map(|(dt, p)| (dt, to_f64(p)))
    .filter(|p| p.1 > 0.0)
    .collect();
    let e = evaluate_coin(
        conn,
        m,
        &reg,
        id.as_deref(),
        &segment,
        &s.segment_label.clone(),
        &prices,
        &a.currency,
        today,
    )?;
    super::assess::apply(&mut s, e.out, vec![], vec![], e.data_date);
    match &id {
        Some(i) => s.notes.push(crate::i18n::t_args(
            "nucleo-score-cripto-nota-id",
            &crate::i18n::args(&[("id", i.clone().into())]),
        )),
        None => s
            .notes
            .push(crate::i18n::t("nucleo-score-cripto-nota-sem-id")),
    }
    // A CoinGecko pede que dado guardado seja renovado em até 24 horas: passado disso, o score
    // diz de quando é o dado em vez de mostrá-lo como atual.
    if let Some(at) = id
        .as_ref()
        .and_then(|i| reg.coins.get(i))
        .and_then(|c| c.coingecko_at.as_deref())
        && coingecko_stale(at, chrono::Utc::now())
    {
        s.notes.push(crate::i18n::t_args(
            "nucleo-score-cripto-nota-coingecko-antiga",
            &crate::i18n::args(&[("data", br_date(at).into())]),
        ));
    }
    s.notes.extend(e.notes);
    if segment != "stablecoin" {
        s.notes
            .push(crate::i18n::t("nucleo-score-cripto-nota-atratividade"));
    }
    s.notes
        .push(crate::i18n::t("nucleo-score-cripto-nota-sem-pares"));
    Ok(s)
}
