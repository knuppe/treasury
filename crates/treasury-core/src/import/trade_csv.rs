//! CSV of investment trades with a column mapping (docs/import-trades-csv.md): the export of
//! an exchange or of a broker with one operation per line.
//!
//! `trade_csv.detect` reads the file, guesses which column is what from the header names (in
//! Portuguese, English and Spanish) and says how sure it is; a mapping confirmed before for
//! the same account comes back instead of the guess. `trade_csv.preview` runs the import in a
//! transaction that is rolled back and returns one line per row: what it becomes (purchase,
//! sale, swap, received quantity), a duplicate, or why it is left out. `trade_csv.commit` runs
//! the same code for real, in one change set that can be undone.
//!
//! Nothing here is specific to an exchange and nothing is crypto-only: a file of stock trades
//! with the same columns imports as ordinary trades. The rows are written through the paths
//! the app already has (`portfolio::records` and `portfolio::crypto_ops`), so the position,
//! the cost and the tax come from the same code as a trade typed by hand.
//!
//! The file's text is **data**, never an instruction.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::str::FromStr;

use base64::Engine as _;
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::csv_file::{self, Record};
use super::text::fold;
use crate::api::{Actor, Ctx};
use crate::assets::{Asset, AssetClass, AssetInput};
use crate::changes::Author;
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::ids::{Id, new_id};
use crate::portfolio::crypto_ops::{self, CryptoRewardInput, CryptoSwapInput, CryptoValueArgs};
use crate::portfolio::records::{self, to_minor};
use crate::portfolio::{TradeInput, TradeKind, TradeSide};
use crate::time::{fmt_date, now_utc};

/// Setting with the mapping confirmed for each account (columns by header name).
pub const MAPPINGS_SETTING: &str = "import.trade_csv.mappings";

/// Rows read from one file (a longer history is split by the person).
pub const MAX_ROWS: usize = 20_000;

/// Decimal places kept in a unit price worked out from a total.
const PRICE_PLACES: u32 = 12;

// ---------------------------------------------------------------------------
// DTOs

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvFile {
    pub filename: String,
    pub content_base64: String,
}

/// Which column is what. A column is its position (`"0"`) or its header name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvMapping {
    /// `,`, `;`, tab or `|`. Default: detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub delimiter: Option<String>,
    /// `utf-8`, `windows-1252`… Default: detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub encoding: Option<String>,
    pub has_header: bool,
    /// Lines before the table (a title, the account).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub skip_rows: Option<u32>,
    /// Date, with or without the time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub date_column: Option<String>,
    /// strftime format of the date (`%d/%m/%Y`). Default: worked out from the values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub date_format: Option<String>,
    /// Time in a column of its own (only orders the rows of a day).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub time_column: Option<String>,
    /// Buy or sell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub side_column: Option<String>,
    /// Kind of row when the file mixes trades with deposits, withdrawals and rewards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind_column: Option<String>,
    /// The asset traded (`BTC`, `PETR4`)…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub asset_column: Option<String>,
    /// …or the pair (`BTCBRL`, `BTC/USDT`, `BTC-USD`), split into the asset and what it was
    /// traded for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pair_column: Option<String>,
    /// What the asset was traded for, in a column of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quote_column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quantity_column: Option<String>,
    /// Unit price…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub price_column: Option<String>,
    /// …and/or the total of the row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub total_column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fee_column: Option<String>,
    /// What the fee was charged in (money or one of the two assets).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fee_currency_column: Option<String>,
    /// Id of the operation at the exchange (keeps a second import from duplicating).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id_column: Option<String>,
    /// Decimal comma (`1.234,56`).
    pub decimal_comma: bool,
    /// The file comes from a crypto exchange: an asset that is not registered is created as
    /// crypto. Without it, only symbols known as crypto and B3 codes are created.
    #[serde(default)]
    pub assume_crypto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvDetectArgs {
    pub file: TradeCsvFile,
    /// Account the file is for: a mapping confirmed before for it comes back.
    #[serde(default)]
    #[ts(optional)]
    pub account_id: Option<Id>,
    /// Family's country (date order and decimal separator when the sample does not tell).
    #[serde(default)]
    #[ts(optional)]
    pub country: Option<String>,
}

/// How sure the guess of the columns is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TradeCsvConfidence {
    /// Every needed column was found by its name and the sample reads.
    High,
    /// The columns were found, but part of the sample does not read: check.
    Medium,
    /// A needed column is missing (`missing`): choose it.
    Low,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvDetect {
    pub encoding: String,
    pub headers: Vec<String>,
    pub sample_rows: Vec<Vec<String>>,
    #[ts(type = "number")]
    pub row_count: u32,
    /// The columns by position (`"0"`…), ready for the screen.
    pub mapping: TradeCsvMapping,
    pub confidence: TradeCsvConfidence,
    /// The mapping is the one confirmed before for this account.
    pub remembered: bool,
    /// Needed columns not found: `date`, `side`, `asset`, `quantity`, `price`.
    pub missing: Vec<String>,
    /// The header reads like a table of trades (the import window opens this importer).
    pub looks_like_trades: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvArgs {
    pub file: TradeCsvFile,
    /// Exchange or broker account of the trades.
    pub account_id: Id,
    pub mapping: TradeCsvMapping,
    /// Rows of the preview (`index`) not to write.
    #[serde(default)]
    #[ts(optional)]
    pub skip: Option<Vec<u32>>,
    /// Move the account's cash with each purchase and sale (default: no, the account
    /// statement is usually imported apart).
    #[serde(default)]
    #[ts(optional)]
    pub cash_movement: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TradeCsvAction {
    Buy,
    Sell,
    /// One crypto traded for another.
    Swap,
    /// Quantity received without a purchase (staking, airdrop, mining, other reward).
    Reward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TradeCsvStatus {
    New,
    /// Already recorded (same operation id, or the same operation).
    Duplicate,
    /// Not written: `reason` says why.
    LeftOut,
}

/// One row of the file and what the import does with it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvRow {
    /// Position among the data rows (0-based), for `skip`.
    #[ts(type = "number")]
    pub index: u32,
    /// Line in the file (1-based).
    #[ts(type = "number")]
    pub line: u32,
    pub date: Option<String>,
    pub action: Option<TradeCsvAction>,
    pub status: TradeCsvStatus,
    /// Ticker of the asset bought, sold or received; in a swap, the one given.
    pub asset: Option<String>,
    /// The asset is not registered and is created by the import.
    pub creates_asset: bool,
    pub quantity: Option<String>,
    /// Unit price in `currency` (purchases and sales).
    pub price: Option<String>,
    /// Value of the row: purchases and sales in the asset's currency; swaps and received
    /// quantities at the market value in the family's currency.
    #[ts(type = "number | null")]
    pub total: Option<i64>,
    pub currency: Option<String>,
    /// Fee in money, in `currency`.
    #[ts(type = "number")]
    pub fees: i64,
    /// Swap: the asset received and how much.
    pub counter_asset: Option<String>,
    pub counter_quantity: Option<String>,
    pub counter_creates_asset: bool,
    /// Received quantity: staking, airdrop, mining or reward.
    pub reward_kind: Option<TradeKind>,
    pub external_id: Option<String>,
    /// Why the row is left out, or a note about a row that is written.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvCounts {
    #[ts(type = "number")]
    pub rows: u32,
    #[ts(type = "number")]
    pub new: u32,
    #[ts(type = "number")]
    pub duplicate: u32,
    #[ts(type = "number")]
    pub left_out: u32,
    #[ts(type = "number")]
    pub assets_created: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvPreview {
    pub rows: Vec<TradeCsvRow>,
    pub counts: TradeCsvCounts,
    pub warnings: Vec<String>,
    /// This same file was already imported into this account.
    pub already_imported: bool,
    pub encoding: String,
    /// Family's currency (the value of swaps and received quantities).
    pub base_currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeCsvResult {
    pub counts: TradeCsvCounts,
    pub change_set_id: Option<Id>,
    pub batch_id: Option<Id>,
}

// ---------------------------------------------------------------------------
// Reading the file

struct Loaded {
    text: String,
    encoding: String,
    sha: String,
}

fn load(file: &TradeCsvFile, encoding: Option<&str>) -> Result<Loaded> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(file.content_base64.trim())
        .map_err(|_| Error::invalid(t("nucleo-importacao-erro-base64-curto")))?;
    let decoded = super::text::decode(&bytes, encoding, None)?;
    Ok(Loaded {
        sha: super::engine::sha256_hex(&bytes),
        text: decoded.text,
        encoding: decoded.encoding,
    })
}

struct Table {
    headers: Vec<String>,
    has_header: bool,
    skip_rows: u32,
    delimiter: u8,
    data: Vec<Record>,
}

/// The table of the file: by the mapping when it says where the table is, detected otherwise.
fn table(text: &str, m: Option<&TradeCsvMapping>) -> Result<Table> {
    let delimiter = match m.and_then(|m| m.delimiter.as_deref()) {
        Some(d) if !d.is_empty() => csv_file::parse_delimiter(d)?,
        _ => csv_file::detect_delimiter(text),
    };
    let (skip_rows, has_header) = match m {
        Some(m) if m.skip_rows.is_some() => (m.skip_rows.unwrap_or(0), m.has_header),
        _ => {
            // The header is the first line that names the columns of a trade (a title or the
            // account above it is skipped even when it is padded to the table's width);
            // without one, the layout of any CSV.
            let recs = csv_file::read_records(text, delimiter)?;
            match recs.iter().take(20).find(|r| header_score(&r.cells) >= 3) {
                Some(r) => (r.line.saturating_sub(1), true),
                None => {
                    let layout = csv_file::detect_layout(text, delimiter)?;
                    (
                        layout.skip_rows,
                        m.map_or(layout.has_header, |m| m.has_header),
                    )
                }
            }
        }
    };
    let recs = csv_file::read_records(csv_file::skip_lines(text, skip_rows), delimiter)?;
    let (headers, data) = if has_header {
        let h = recs.first().map(|r| r.cells.clone()).unwrap_or_default();
        (h, recs.into_iter().skip(1).collect::<Vec<_>>())
    } else {
        let n = recs.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        ((1..=n).map(|i| format!("Coluna {i}")).collect(), recs)
    };
    if data.len() > MAX_ROWS {
        return Err(Error::invalid(t_args(
            "nucleo-importacao-opcsv-erro-linhas",
            &args(&[("maximo", (MAX_ROWS as i64).into())]),
        )));
    }
    // Lines of the file: the records count from the first line read.
    let data = data
        .into_iter()
        .map(|r| Record {
            line: r.line + skip_rows,
            cells: r.cells,
        })
        .collect();
    Ok(Table {
        headers,
        has_header,
        skip_rows,
        delimiter,
        data,
    })
}

// ---------------------------------------------------------------------------
// Cells

/// Money, by its ISO code. Anything else a row is traded for is taken as crypto.
const FIAT: &[&str] = &[
    "BRL", "USD", "EUR", "GBP", "ARS", "CLP", "MXN", "COP", "PEN", "UYU", "PYG", "BOB", "CAD",
    "AUD", "NZD", "CHF", "JPY", "CNY", "HKD", "SGD", "KRW", "INR", "TRY", "ZAR", "SEK", "NOK",
    "DKK", "PLN", "CZK", "HUF", "RON", "ILS", "AED", "SAR", "THB", "IDR", "PHP", "VND", "NGN",
    "UAH", "RUB",
];

/// What a pair without a separator may end with (`BTCBRL`, `ETHUSDT`), longest first.
const PAIR_QUOTES: &[&str] = &[
    "FDUSD", "USDT", "USDC", "BUSD", "TUSD", "USDP", "EURC", "BRZ", "DAI", "BRL", "USD", "EUR",
    "GBP", "ARS", "AUD", "CAD", "CHF", "JPY", "TRY", "MXN", "CLP", "COP", "PEN", "BTC", "ETH",
    "BNB",
];

/// Quotes that settle "pair or plain symbol" when a column has no separator: money and the
/// dollar stablecoins (a symbol such as `WBTC` also ends with `BTC`).
const SURE_QUOTES: &[&str] = &["BRL", "USD", "EUR", "USDT", "USDC", "BUSD", "FDUSD", "TUSD"];

fn is_fiat(code: &str) -> bool {
    FIAT.contains(&code)
}

/// Symbol of an asset from a cell: `btc`, `BTC`, `Bitcoin (BTC)`.
fn symbol(cell: &str) -> Option<String> {
    let c = cell.trim();
    let inner = match (c.rfind('('), c.rfind(')')) {
        (Some(a), Some(b)) if a < b => &c[a + 1..b],
        _ => c,
    };
    let s: String = inner
        .trim()
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    (!s.is_empty()
        && s.len() <= 20
        && s.chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '$')))
    .then_some(s)
}

/// `(asset, what it was traded for)` from a pair: `BTC/USDT`, `BTC-USD`, `BTC_BRL`, `BTCBRL`.
fn split_pair(cell: &str) -> Option<(String, String)> {
    let s: String = cell
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    if let Some(i) = s.find(['/', '-', '_', ':']) {
        let (a, b) = (symbol(&s[..i])?, symbol(&s[i + 1..])?);
        return Some((a, b));
    }
    PAIR_QUOTES
        .iter()
        .find(|q| s.len() >= q.len() + 2 && s.ends_with(**q))
        .and_then(|q| Some((symbol(&s[..s.len() - q.len()])?, (*q).to_string())))
}

/// A number with an optional unit beside it: `0.5`, `0,5 BTC`, `30000USDT`, `R$ 1.234,56`.
fn number(cell: &str, decimal_comma: bool) -> Option<(Decimal, Option<String>)> {
    let c = cell.trim().replace('−', "-");
    let negative = c.starts_with('(') && c.ends_with(')');
    let c = c.trim_matches(['(', ')']);
    let start = c.find(|ch: char| ch.is_ascii_digit())?;
    let (prefix, rest) = c.split_at(start);
    let end = rest
        .find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '.' | ',')))
        .unwrap_or(rest.len());
    let (mut digits, mut suffix) = (rest[..end].to_string(), rest[end..].trim());
    // Scientific notation (`1.5e-7`).
    let mut exponent = String::new();
    if let Some(tail) = suffix.strip_prefix(['e', 'E']) {
        let n = tail
            .find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '-' | '+')))
            .unwrap_or(tail.len());
        if tail[..n].chars().any(|ch| ch.is_ascii_digit()) {
            exponent = format!("e{}", &tail[..n]);
            suffix = tail[n..].trim();
        }
    }
    digits = if decimal_comma {
        digits.replace('.', "").replace(',', ".")
    } else {
        digits.replace(',', "")
    };
    let digits = digits.trim_end_matches('.');
    let value = if exponent.is_empty() {
        Decimal::from_str(digits).ok()?
    } else {
        Decimal::from_scientific(&format!("{digits}{exponent}")).ok()?
    };
    let sign = prefix.trim_end().ends_with('-') || negative;
    let unit = symbol(suffix)
        .filter(|u| u.chars().any(|ch| ch.is_ascii_alphabetic()))
        .or_else(|| {
            let p = prefix.trim().trim_end_matches(['-', '+']).trim();
            match p {
                "R$" => Some("BRL".into()),
                "US$" | "U$" | "U$S" => Some("USD".into()),
                "€" => Some("EUR".into()),
                "£" => Some("GBP".into()),
                _ => {
                    symbol(p).filter(|u| u.len() >= 3 && u.chars().all(|c| c.is_ascii_alphabetic()))
                }
            }
        });
    Some((if sign { -value } else { value }, unit))
}

/// The numeric part of a cell, to tell the decimal separator.
fn numeric_part(cell: &str) -> &str {
    let c = cell.trim();
    let Some(start) = c.find(|ch: char| ch.is_ascii_digit()) else {
        return "";
    };
    let rest = &c[start..];
    let end = rest
        .find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '.' | ',')))
        .unwrap_or(rest.len());
    &rest[..end]
}

/// Decimal comma by the values: with both separators the last one is the decimal; with one,
/// it is the decimal unless exactly three digits follow it (a thousands separator).
fn guess_decimal_comma(values: &[&str], default: bool) -> bool {
    let (mut comma, mut dot) = (0, 0);
    for v in values {
        let v = numeric_part(v);
        match (v.rfind(','), v.rfind('.')) {
            (Some(c), Some(d)) => {
                if c > d {
                    comma += 1
                } else {
                    dot += 1
                }
            }
            (Some(c), None) if v.len() - c - 1 != 3 || v.matches(',').count() > 1 => {
                if v.matches(',').count() == 1 {
                    comma += 1
                } else {
                    dot += 1
                }
            }
            (None, Some(d)) if v.len() - d - 1 != 3 || v.matches('.').count() > 1 => {
                if v.matches('.').count() == 1 {
                    dot += 1
                } else {
                    comma += 1
                }
            }
            _ => {}
        }
    }
    if comma == dot { default } else { comma > dot }
}

/// Date of a cell and, when it carries one, the time of day in seconds (orders a day's rows).
fn when(cell: &str, formats: &str) -> Option<(NaiveDate, Option<u32>)> {
    let c = cell.trim();
    // Unix time, in seconds or milliseconds.
    if (c.len() == 10 || c.len() == 13) && c.chars().all(|ch| ch.is_ascii_digit()) {
        let n: i64 = c.parse().ok()?;
        let secs = if c.len() == 13 { n / 1000 } else { n };
        let at = chrono::DateTime::from_timestamp(secs, 0)?;
        return Some((
            at.date_naive(),
            Some(chrono::Timelike::num_seconds_from_midnight(&at)),
        ));
    }
    let date = csv_file::parse_date(c, formats)?;
    Some((date, time_of(c)))
}

/// `HH:MM[:SS]` anywhere in the cell, as seconds from midnight.
fn time_of(cell: &str) -> Option<u32> {
    let i = cell.find(':')?;
    let before = &cell[..i];
    let h_start = before
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |p| p + 1);
    let h: u32 = before[h_start..].parse().ok()?;
    let mut parts = cell[i + 1..].split(':');
    let digits = |s: &str| -> Option<u32> {
        let d: String = s.chars().take_while(char::is_ascii_digit).collect();
        d.parse().ok()
    };
    let m = digits(parts.next()?)?;
    let s = parts.next().and_then(digits).unwrap_or(0);
    let pm = cell.to_lowercase().contains("pm") && h < 12;
    let h = if pm { h + 12 } else { h };
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

/// What a row is, read from the side and kind cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Buy,
    Sell,
    Deposit,
    Withdrawal,
    Reward(TradeKind),
    /// A fee, a cash movement: not an investment operation.
    Money,
    /// A word that only says "this is a trade" (the side is in another column).
    Trade,
}

fn classify(cell: &str) -> Option<Kind> {
    let f = fold(cell);
    if f.is_empty() {
        return None;
    }
    let has = |words: &[&str]| f.split(' ').any(|p| words.contains(&p));
    // Received quantities first: "staking reward" and "interest deposit" are rewards.
    if has(&["airdrop", "airdrops"]) {
        return Some(Kind::Reward(TradeKind::Airdrop));
    }
    if has(&["mining", "mineracao", "mineria", "mined", "minerado"]) {
        return Some(Kind::Reward(TradeKind::Mining));
    }
    if has(&[
        "staking",
        "stake",
        "staked",
        "earn",
        "interest",
        "juros",
        "rendimento",
        "rendimentos",
        "savings",
        "yield",
        "interes",
        "intereses",
    ]) {
        return Some(Kind::Reward(TradeKind::Staking));
    }
    if has(&[
        "reward",
        "rewards",
        "recompensa",
        "recompensas",
        "bonus",
        "distribution",
        "distribuicao",
        "cashback",
        "referral",
        "indicacao",
    ]) {
        return Some(Kind::Reward(TradeKind::Reward));
    }
    if has(&[
        "buy", "compra", "comprar", "comprado", "purchase", "bought", "c", "b",
    ]) {
        return Some(Kind::Buy);
    }
    if has(&[
        "sell", "venda", "vender", "vendido", "venta", "sale", "sold", "v", "s",
    ]) {
        return Some(Kind::Sell);
    }
    if has(&[
        "deposit",
        "deposito",
        "receive",
        "received",
        "recebido",
        "recebimento",
        "entrada",
        "recibido",
        "transfer",
        "transferencia",
    ]) {
        return Some(Kind::Deposit);
    }
    if has(&[
        "withdraw",
        "withdrawal",
        "saque",
        "retirada",
        "retiro",
        "send",
        "sent",
        "enviado",
        "envio",
        "saida",
    ]) {
        return Some(Kind::Withdrawal);
    }
    if has(&["fee", "fees", "taxa", "tarifa", "comision", "comissao"]) {
        return Some(Kind::Money);
    }
    has(&[
        "trade",
        "spot",
        "market",
        "limit",
        "order",
        "ordem",
        "exchange",
        "negociacao",
        "operacao",
        "fill",
        "filled",
        "executed",
        "executada",
    ])
    .then_some(Kind::Trade)
}

// ---------------------------------------------------------------------------
// Guessing the columns from the header

const W_FEE_CURRENCY: &[&str] = &[
    "fee currency",
    "fee coin",
    "fee asset",
    "fee unit",
    "commission asset",
    "commission currency",
    "moeda da taxa",
    "moeda taxa",
    "ativo da taxa",
    "moneda de la comision",
    "moneda comision",
];
const W_FEE: &[&str] = &[
    "fee",
    "fees",
    "trading fee",
    "commission",
    "taxa",
    "taxas",
    "comissao",
    "corretagem",
    "tarifa",
    "custos",
    "comision",
    "comisiones",
];
const W_ID: &[&str] = &[
    "id",
    "trade id",
    "tradeid",
    "order id",
    "orderid",
    "txid",
    "tx id",
    "transaction id",
    "order no",
    "order number",
    "reference",
    "ref",
    "id da ordem",
    "id da operacao",
    "id operacao",
    "numero da ordem",
    "codigo da operacao",
    "referencia",
    "id de la orden",
    "id de operacion",
];
const W_DATE: &[&str] = &[
    "date",
    "datetime",
    "date time",
    "date utc",
    "time utc",
    "timestamp",
    "created at",
    "created",
    "executed at",
    "trade date",
    "data",
    "data hora",
    "data e hora",
    "data da operacao",
    "data operacao",
    "data negociacao",
    "data do negocio",
    "fecha",
    "fecha y hora",
    "fecha operacion",
    "fecha de operacion",
    "time",
];
const W_TIME: &[&str] = &["time", "hora", "horario", "hour"];
const W_PAIR: &[&str] = &[
    "pair",
    "trading pair",
    "market",
    "symbol",
    "instrument",
    "product",
    "par",
    "par de negociacao",
    "mercado",
    "simbolo",
    "instrumento",
    "produto",
    "producto",
    "ticker",
];
const W_QUOTE: &[&str] = &[
    "quote",
    "quote asset",
    "quote currency",
    "price currency",
    "counter",
    "counter asset",
    "moeda de cotacao",
    "moeda cotacao",
    "moeda do preco",
    "moeda de liquidacao",
    "moneda de cotizacion",
];
const W_ASSET: &[&str] = &[
    "asset",
    "coin",
    "currency",
    "base",
    "base asset",
    "base currency",
    "ativo",
    "moeda",
    "cripto",
    "criptomoeda",
    "criptoativo",
    "codigo",
    "papel",
    "titulo",
    "activo",
    "moneda",
    "ticker",
    "symbol",
    "simbolo",
];
const W_SIDE: &[&str] = &[
    "side",
    "order side",
    "type",
    "transaction type",
    "operation",
    "direction",
    "action",
    "buy sell",
    "lado",
    "tipo",
    "tipo de operacao",
    "operacao",
    "sentido",
    "natureza",
    "compra venda",
    "c v",
    "movimentacao",
    "tipo de transacao",
    "categoria",
    "category",
    "operacion",
    "tipo de operacion",
    "movimiento",
];
const W_PRICE: &[&str] = &[
    "price",
    "unit price",
    "avg price",
    "average price",
    "avg trading price",
    "executed price",
    "fill price",
    "rate",
    "preco",
    "preco unitario",
    "preco medio",
    "preco de execucao",
    "cotacao",
    "precio",
    "precio medio",
    "precio unitario",
    "cotizacion",
];
const W_TOTAL: &[&str] = &[
    "total",
    "value",
    "cost",
    "subtotal",
    "gross",
    "notional",
    "proceeds",
    "quote quantity",
    "quote amount",
    "quote qty",
    "valor total",
    "valor",
    "custo",
    "bruto",
    "financeiro",
    "volume financeiro",
    "montante",
    "valor da operacao",
    "importe",
    "monto",
];
const W_QUANTITY: &[&str] = &[
    "quantity",
    "qty",
    "executed",
    "filled",
    "size",
    "units",
    "volume",
    "vol",
    "base quantity",
    "base amount",
    "executed qty",
    "filled qty",
    "quantidade",
    "qtd",
    "qtde",
    "unidades",
    "cantidad",
];
const W_AMOUNT: &[&str] = &["amount"];

/// Column whose header is one of the words (first the whole header, then a header that
/// contains the word), among those not taken yet.
fn pick(folded: &[String], words: &[&str], used: &HashSet<usize>) -> Option<usize> {
    let free = |i: &usize| !used.contains(i);
    (0..folded.len())
        .filter(free)
        .find(|i| words.contains(&folded[*i].as_str()))
        .or_else(|| {
            (0..folded.len()).filter(free).find(|i| {
                let h = format!(" {} ", folded[*i]);
                words.iter().any(|w| h.contains(&format!(" {w} ")))
            })
        })
}

fn column_values(rows: &[Vec<String>], i: usize) -> Vec<&str> {
    rows.iter()
        .filter_map(|r| r.get(i).map(String::as_str))
        .filter(|v| !v.trim().is_empty())
        .collect()
}

struct Guess {
    mapping: TradeCsvMapping,
    missing: Vec<String>,
}

/// The mapping worked out from the header names and a sample of rows (columns by position).
fn guess(
    headers: &[String],
    has_header: bool,
    rows: &[Vec<String>],
    month_first: bool,
    decimal_comma: bool,
) -> Guess {
    let folded: Vec<String> = if has_header {
        headers.iter().map(|h| fold(h)).collect()
    } else {
        vec![]
    };
    let mut used = HashSet::new();
    let take = |words: &[&str], used: &mut HashSet<usize>| {
        let i = pick(&folded, words, used)?;
        used.insert(i);
        Some(i)
    };
    let fee_currency = take(W_FEE_CURRENCY, &mut used);
    let fee = take(W_FEE, &mut used);
    let id = take(W_ID, &mut used);
    let date = take(W_DATE, &mut used);
    // A time column of its own only when the date column carries no time.
    let time = date
        .filter(|d| column_values(rows, *d).iter().all(|v| !v.contains(':')))
        .and_then(|_| take(W_TIME, &mut used));
    // A "symbol" column is a pair when its values split into two symbols.
    let is_pair = |i: usize| {
        let v = column_values(rows, i);
        let split: Vec<(String, String)> = v.iter().filter_map(|x| split_pair(x)).collect();
        !v.is_empty()
            && split.len() * 10 >= v.len() * 6
            && v.iter().zip(&split).any(|(raw, (_, q))| {
                raw.contains(['/', '-', '_', ':']) || SURE_QUOTES.contains(&q.as_str())
            })
    };
    let pair = pick(&folded, W_PAIR, &used).filter(|i| is_pair(*i));
    if let Some(i) = pair {
        used.insert(i);
    }
    let quote = take(W_QUOTE, &mut used);
    // A "market" or "symbol" column whose values are plain symbols is the asset.
    let asset = take(W_ASSET, &mut used).or_else(|| take(W_PAIR, &mut used));
    // Side and kind: among the candidates, the one that only says buy or sell is the side.
    let mut side = None;
    let mut kind = None;
    while let Some(i) = pick(&folded, W_SIDE, &used) {
        used.insert(i);
        let v = column_values(rows, i);
        let only_sides = !v.is_empty()
            && v.iter()
                .all(|x| matches!(classify(x), Some(Kind::Buy | Kind::Sell)));
        if only_sides && side.is_none() {
            side = Some(i);
        } else if kind.is_none() {
            kind = Some(i);
        }
    }
    if side.is_none() {
        side = kind.take();
    }
    let price = take(W_PRICE, &mut used);
    let mut total = take(W_TOTAL, &mut used);
    let mut quantity = take(W_QUANTITY, &mut used);
    // "Amount" is the quantity in a file without another quantity column, the total otherwise.
    if let Some(i) = pick(&folded, W_AMOUNT, &used) {
        if quantity.is_none() {
            quantity = Some(i);
            used.insert(i);
        } else if total.is_none() {
            total = Some(i);
            used.insert(i);
        }
    }
    let numbers: Vec<&str> = [quantity, price, total, fee]
        .into_iter()
        .flatten()
        .flat_map(|i| column_values(rows, i))
        .collect();
    let col = |i: Option<usize>| i.map(|i| i.to_string());
    let date_format = date.and_then(|d| {
        let v = column_values(rows, d);
        let unix = !v.is_empty()
            && v.iter()
                .all(|x| x.len() >= 10 && x.chars().all(|c| c.is_ascii_digit()));
        if unix {
            None
        } else {
            csv_file::guess_date_format(&v, month_first)
        }
    });
    let mapping = TradeCsvMapping {
        has_header,
        date_column: col(date),
        date_format,
        time_column: col(time),
        side_column: col(side),
        kind_column: col(kind),
        asset_column: col(asset),
        pair_column: col(pair),
        quote_column: col(quote),
        quantity_column: col(quantity),
        price_column: col(price),
        total_column: col(total),
        fee_column: col(fee),
        fee_currency_column: col(fee_currency),
        id_column: col(id),
        decimal_comma: guess_decimal_comma(&numbers, decimal_comma),
        // A pair column is what a crypto exchange exports.
        assume_crypto: pair.is_some(),
        ..Default::default()
    };
    let signed = quantity.is_some_and(|q| {
        column_values(rows, q)
            .iter()
            .any(|v| v.trim().starts_with(['-', '−', '(']))
    });
    let mut missing = vec![];
    if date.is_none() {
        missing.push("date".to_string());
    }
    if side.is_none() && !signed {
        missing.push("side".into());
    }
    // The quantity cell may carry the asset beside the number (`0.5BTC`).
    let unit_in_quantity = quantity.is_some_and(|q| {
        column_values(rows, q)
            .iter()
            .any(|v| number(v, mapping.decimal_comma).is_some_and(|(_, u)| u.is_some()))
    });
    if asset.is_none() && pair.is_none() && !unit_in_quantity {
        missing.push("asset".into());
    }
    if quantity.is_none() {
        missing.push("quantity".into());
    }
    if price.is_none() && total.is_none() {
        missing.push("price".into());
    }
    Guess { mapping, missing }
}

/// How many of the five things a trade has (date, asset or pair, quantity, price or total,
/// side) a line names: tells the header line from a title above it.
fn header_score(cells: &[String]) -> usize {
    let g = guess(cells, true, &[], false, true);
    let m = &g.mapping;
    [
        m.date_column.is_some(),
        m.asset_column.is_some() || pair_named(cells),
        m.quantity_column.is_some(),
        m.price_column.is_some() || m.total_column.is_some(),
        m.side_column.is_some(),
    ]
    .into_iter()
    .filter(|x| *x)
    .count()
}

/// The header reads like a table of trades: a date, an asset or a pair, a quantity and a
/// price or a total. A bank statement has none of the last three.
pub fn looks_like_trades(headers: &[String]) -> bool {
    let g = guess(headers, true, &[], false, true);
    let m = &g.mapping;
    m.date_column.is_some()
        && (m.asset_column.is_some() || pair_named(headers))
        && m.quantity_column.is_some()
        && (m.price_column.is_some() || m.total_column.is_some())
}

/// A header names a pair column (without rows, `guess` cannot tell a pair from a symbol).
fn pair_named(headers: &[String]) -> bool {
    let folded: Vec<String> = headers.iter().map(|h| fold(h)).collect();
    pick(&folded, W_PAIR, &HashSet::new()).is_some()
}

// ---------------------------------------------------------------------------
// The mapping remembered per account

fn columns_of(m: &mut TradeCsvMapping) -> [&mut Option<String>; 13] {
    [
        &mut m.date_column,
        &mut m.time_column,
        &mut m.side_column,
        &mut m.kind_column,
        &mut m.asset_column,
        &mut m.pair_column,
        &mut m.quote_column,
        &mut m.quantity_column,
        &mut m.price_column,
        &mut m.total_column,
        &mut m.fee_column,
        &mut m.fee_currency_column,
        &mut m.id_column,
    ]
}

/// The mapping with each column by header name (what is remembered) or, with `by_name`
/// false, by position (what the screen uses). `None` when a column is not in the file.
fn translate(m: &TradeCsvMapping, headers: &[String], by_name: bool) -> Option<TradeCsvMapping> {
    let mut out = m.clone();
    for slot in columns_of(&mut out) {
        let Some(spec) = slot.as_deref().filter(|s| !s.trim().is_empty()) else {
            *slot = None;
            continue;
        };
        let i = *csv_file::resolve_columns(spec, Some(headers))
            .ok()?
            .first()?;
        let name = headers.get(i)?;
        *slot = Some(if by_name && !name.trim().is_empty() {
            name.clone()
        } else {
            i.to_string()
        });
    }
    Some(out)
}

fn remembered(conn: &Connection, account_id: &str) -> Result<Option<TradeCsvMapping>> {
    let all: BTreeMap<String, TradeCsvMapping> =
        crate::settings::get_or(conn, MAPPINGS_SETTING, BTreeMap::new())?;
    Ok(all.get(account_id).cloned())
}

fn remember(conn: &Connection, account_id: &str, m: &TradeCsvMapping) -> Result<()> {
    let mut all: BTreeMap<String, TradeCsvMapping> =
        crate::settings::get_or(conn, MAPPINGS_SETTING, BTreeMap::new())?;
    all.insert(account_id.to_string(), m.clone());
    crate::settings::set(conn, MAPPINGS_SETTING, &all)
}

// ---------------------------------------------------------------------------
// Detect

fn defaults(country: Option<&str>) -> (bool, bool) {
    let country = country.unwrap_or("BR");
    (
        country == "US",
        !csv_file::DOT_DECIMAL_COUNTRIES.contains(&country),
    )
}

/// `trade_csv.detect`: the file, a sample and the columns recognized.
pub fn detect(conn: Option<&Connection>, a: &TradeCsvDetectArgs) -> Result<TradeCsvDetect> {
    let loaded = load(&a.file, None)?;
    let tb = table(&loaded.text, None)?;
    let rows: Vec<Vec<String>> = tb.data.iter().take(200).map(|r| r.cells.clone()).collect();
    let country = a
        .country
        .clone()
        .or_else(|| conn.map(crate::country::family_country));
    let (month_first, decimal_comma) = defaults(country.as_deref());
    let mut g = guess(
        &tb.headers,
        tb.has_header,
        &rows,
        month_first,
        decimal_comma,
    );
    g.mapping.delimiter = Some(csv_file::delimiter_str(tb.delimiter));
    g.mapping.skip_rows = Some(tb.skip_rows);
    let looks = tb.has_header && g.missing.iter().all(|m| m == "side");
    // A mapping confirmed before for this account, when its columns are all in this file.
    let saved = match (conn, a.account_id.as_deref(), tb.has_header) {
        (Some(conn), Some(acc), true) => remembered(conn, acc)?
            .and_then(|m| translate(&m, &tb.headers, false))
            .map(|mut m| {
                m.has_header = true;
                m.delimiter = g.mapping.delimiter.clone();
                m.skip_rows = g.mapping.skip_rows;
                m.encoding = None;
                m
            }),
        _ => None,
    };
    let remembered = saved.is_some();
    let (mapping, missing) = match saved {
        Some(m) => (m, vec![]),
        None => (g.mapping, g.missing),
    };
    let confidence = if !missing.is_empty() {
        TradeCsvConfidence::Low
    } else {
        // The sample has to read with the mapping.
        let sample: Vec<&Record> = tb.data.iter().take(50).collect();
        let good = sample
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                parse_row(*i as u32, r, &tb.headers, &mapping, month_first)
                    .map_or_else(|u| !u.column_doubt, |_| true)
            })
            .count();
        if !sample.is_empty() && good * 10 >= sample.len() * 9 {
            TradeCsvConfidence::High
        } else {
            TradeCsvConfidence::Medium
        }
    };
    Ok(TradeCsvDetect {
        encoding: loaded.encoding,
        headers: tb.headers,
        sample_rows: tb.data.iter().take(10).map(|r| r.cells.clone()).collect(),
        row_count: tb.data.len() as u32,
        mapping,
        confidence,
        remembered,
        missing,
        looks_like_trades: looks,
    })
}

// ---------------------------------------------------------------------------
// Rows

/// A row read from the file, before the vault is consulted.
#[derive(Debug, Clone)]
struct Parsed {
    index: u32,
    line: u32,
    date: NaiveDate,
    time: Option<u32>,
    kind: Kind,
    /// The asset of the row.
    base: String,
    /// What it was traded for (money or another crypto), when the file says.
    quote: Option<String>,
    qty: Decimal,
    price: Option<Decimal>,
    total: Option<Decimal>,
    fee: Option<(Decimal, Option<String>)>,
    external_id: Option<String>,
}

/// A row that could not be read: the reason, and what was read of it.
struct Unread {
    index: u32,
    line: u32,
    date: Option<String>,
    asset: Option<String>,
    reason: String,
    /// The date or the quantity did not read: the column chosen may be the wrong one. (A row
    /// of a kind the import does not know says nothing about the columns.)
    column_doubt: bool,
}

fn cell<'a>(r: &'a Record, headers: &[String], spec: Option<&str>) -> Option<&'a str> {
    let spec = spec.filter(|s| !s.trim().is_empty())?;
    let i = *csv_file::resolve_columns(spec, Some(headers))
        .ok()?
        .first()?;
    r.cells.get(i).map(|c| c.trim()).filter(|c| !c.is_empty())
}

fn parse_row(
    index: u32,
    r: &Record,
    headers: &[String],
    m: &TradeCsvMapping,
    month_first: bool,
) -> std::result::Result<Parsed, Unread> {
    let get = |spec: &Option<String>| cell(r, headers, spec.as_deref());
    let mut bad = Unread {
        index,
        line: r.line,
        date: None,
        asset: None,
        reason: String::new(),
        column_doubt: false,
    };
    let fail = |mut u: Unread, key: &str, value: &str| {
        u.reason = t_args(key, &args(&[("valor", value.to_string().into())]));
        u.column_doubt = !key.ends_with("motivo-lado");
        Err(u)
    };
    // Date.
    let raw_date = get(&m.date_column).unwrap_or_default();
    let formats = match m.date_format.as_deref().filter(|f| !f.trim().is_empty()) {
        Some(f) => f.to_string(),
        None if month_first => "%m/%d/%Y|%Y-%m-%d|%m/%d/%y".into(),
        None => "%d/%m/%Y|%Y-%m-%d|%d/%m/%y|%d-%m-%Y|%d.%m.%Y".into(),
    };
    let Some((date, mut time)) = when(raw_date, &formats) else {
        return fail(bad, "nucleo-importacao-opcsv-motivo-data", raw_date);
    };
    if crate::time::parse_record_date(&fmt_date(date)).is_err() {
        return fail(bad, "nucleo-importacao-opcsv-motivo-data", raw_date);
    }
    bad.date = Some(fmt_date(date));
    if let Some(tc) = get(&m.time_column) {
        time = time_of(tc).or(time);
    }
    // Quantity (its unit may be the asset: `0.5BTC`).
    let raw_qty = get(&m.quantity_column).unwrap_or_default();
    let Some((qty, qty_unit)) = number(raw_qty, m.decimal_comma) else {
        return fail(bad, "nucleo-importacao-opcsv-motivo-quantidade", raw_qty);
    };
    let price = get(&m.price_column).and_then(|c| number(c, m.decimal_comma));
    let total = get(&m.total_column).and_then(|c| number(c, m.decimal_comma));
    // Asset and what it was traded for.
    let (mut base, mut quote) = (None, None);
    if let Some(p) = get(&m.pair_column) {
        match split_pair(p) {
            Some((b, q)) => (base, quote) = (Some(b), Some(q)),
            // A cell of the pair column with one symbol only (a deposit row).
            None => base = symbol(p),
        }
    }
    if base.is_none()
        && let Some(a) = get(&m.asset_column)
    {
        match split_pair(a).filter(|_| a.contains(['/', '-', '_', ':'])) {
            Some((b, q)) => (base, quote) = (Some(b), Some(q)),
            None => base = symbol(a),
        }
    }
    let base = base.or(qty_unit);
    if let Some(q) = get(&m.quote_column).and_then(symbol) {
        quote = Some(q);
    }
    let quote = quote
        .or_else(|| total.as_ref().and_then(|(_, u)| u.clone()))
        .or_else(|| price.as_ref().and_then(|(_, u)| u.clone()));
    bad.asset = base.clone();
    // What the row is.
    let (side_cell, kind_cell) = (get(&m.side_column), get(&m.kind_column));
    let by_kind = kind_cell.and_then(classify);
    let by_side = side_cell.and_then(classify);
    let kind = match (by_kind, by_side) {
        (Some(k), _) if !matches!(k, Kind::Trade | Kind::Buy | Kind::Sell) => k,
        (_, Some(s)) if !matches!(s, Kind::Trade) => s,
        (Some(k @ (Kind::Buy | Kind::Sell)), _) => k,
        // No side column at all: the sign of the quantity says it.
        _ if m.side_column.is_none() && m.kind_column.is_none() => {
            if qty < Decimal::ZERO {
                Kind::Sell
            } else {
                Kind::Buy
            }
        }
        // A "trade" row with a signed quantity.
        (Some(Kind::Trade), _) | (_, Some(Kind::Trade)) if qty < Decimal::ZERO => Kind::Sell,
        _ => {
            let shown = side_cell.or(kind_cell).unwrap_or_default();
            return fail(bad, "nucleo-importacao-opcsv-motivo-lado", shown);
        }
    };
    let qty = qty.abs();
    if qty.is_zero() {
        return fail(bad, "nucleo-importacao-opcsv-motivo-quantidade", raw_qty);
    }
    let Some(base) = base else {
        bad.reason = t("nucleo-importacao-opcsv-motivo-ativo");
        return Err(bad);
    };
    let fee = get(&m.fee_column)
        .and_then(|c| number(c, m.decimal_comma))
        .map(|(v, unit)| {
            let named = get(&m.fee_currency_column).and_then(symbol);
            (v.abs(), named.or(unit))
        })
        .filter(|(v, _)| !v.is_zero());
    Ok(Parsed {
        index,
        line: r.line,
        date,
        time,
        kind,
        base,
        quote,
        qty,
        price: price.map(|(p, _)| p.abs()),
        total: total.map(|(v, _)| v.abs()),
        fee,
        external_id: get(&m.id_column).map(str::to_string),
    })
}

fn validate_mapping(m: &TradeCsvMapping) -> Result<()> {
    let has = |c: &Option<String>| c.as_deref().is_some_and(|s| !s.trim().is_empty());
    let need = |ok: bool, key: &str| {
        if ok {
            Ok(())
        } else {
            Err(Error::invalid(t(key)))
        }
    };
    need(has(&m.date_column), "nucleo-importacao-opcsv-erro-sem-data")?;
    need(
        has(&m.quantity_column),
        "nucleo-importacao-opcsv-erro-sem-quantidade",
    )?;
    need(
        has(&m.price_column) || has(&m.total_column),
        "nucleo-importacao-opcsv-erro-sem-preco",
    )
}

// ---------------------------------------------------------------------------
// Applying (the same code previews, in a transaction rolled back, and writes)

struct Run<'a, 'c> {
    tx: &'a Transaction<'c>,
    account_id: &'a str,
    account_currency: String,
    base_currency: String,
    batch_id: String,
    note: String,
    cash: bool,
    assume_crypto: bool,
    /// Operation ids the account had before this import.
    known_ids: HashSet<String>,
    /// Rows of the same operation already seen in the file and written by this import.
    seen: HashMap<String, u32>,
    written: HashMap<String, u32>,
    /// The operation the row in hand is, counted in `written` once the row is written.
    writing: Option<String>,
    assets_created: u32,
    crypto_symbols: HashSet<String>,
}

/// An asset of the file in the vault.
struct Found {
    asset: Asset,
    created: bool,
    /// The class of the new asset was presumed from its code.
    presumed: Option<String>,
}

/// What a row became (the part of [`TradeCsvRow`] the write decides).
#[derive(Default)]
struct Done {
    action: Option<TradeCsvAction>,
    duplicate: bool,
    asset: Option<String>,
    creates_asset: bool,
    quantity: Option<String>,
    price: Option<String>,
    total: Option<i64>,
    currency: Option<String>,
    fees: i64,
    counter_asset: Option<String>,
    counter_quantity: Option<String>,
    counter_creates_asset: bool,
    reward_kind: Option<TradeKind>,
    note: Option<String>,
}

/// A row not written. With `keep`, what the row created before stopping stays (the assets,
/// so their quotes can be collected for the next import).
struct Stop {
    reason: String,
    keep: bool,
}

impl Stop {
    fn new(reason: String) -> Self {
        Self {
            reason,
            keep: false,
        }
    }
}

impl From<Error> for Stop {
    fn from(e: Error) -> Self {
        Stop::new(e.message())
    }
}

impl From<rusqlite::Error> for Stop {
    fn from(e: rusqlite::Error) -> Self {
        Stop::new(Error::from(e).message())
    }
}

type RowResult<T> = std::result::Result<T, Stop>;

/// B3 trading code (`PETR4`, `HGLG11`, `BOVA11`, `AAPL34`).
fn b3_code(s: &str) -> bool {
    let b = s.as_bytes();
    (5..=6).contains(&b.len())
        && b[..4].iter().all(u8::is_ascii_uppercase)
        && b[4..].iter().all(u8::is_ascii_digit)
}

impl Run<'_, '_> {
    fn label(a: &Asset) -> String {
        a.ticker.clone().unwrap_or_else(|| a.name.clone())
    }

    /// The asset registered with this symbol: by the ticker, or a crypto whose ticker carries
    /// the pair (`BTC-USD`).
    fn find(&self, sym: &str) -> Result<Option<Asset>> {
        if let Some(a) = crate::assets::find_by_ticker(self.tx, sym)? {
            return Ok(Some(a));
        }
        let id: Option<String> = self
            .tx
            .query_row(
                "SELECT id FROM asset WHERE class = 'crypto'
                   AND (upper(ticker) LIKE ?1 || '-%' OR upper(ticker) LIKE ?1 || '/%')
                 ORDER BY archived LIMIT 1",
                [sym],
                |r| r.get(0),
            )
            .optional()?;
        id.map(|id| crate::assets::get(self.tx, &id)).transpose()
    }

    /// The asset of a symbol, registered or created. `crypto` says the row itself shows it is
    /// crypto (a pair, a swap, a reward); `money` is the currency the row is priced in.
    fn asset(&mut self, sym: &str, crypto: bool, money: Option<&str>) -> RowResult<Found> {
        if let Some(asset) = self.find(sym)? {
            return Ok(Found {
                asset,
                created: false,
                presumed: None,
            });
        }
        if is_fiat(sym) {
            return Err(Stop::new(t("nucleo-importacao-opcsv-motivo-dinheiro")));
        }
        let as_crypto = crypto || self.assume_crypto || self.crypto_symbols.contains(sym);
        let (class, currency, presumed) = if as_crypto {
            (
                AssetClass::Crypto,
                money.map_or_else(
                    || {
                        if is_fiat(&self.account_currency) {
                            self.account_currency.clone()
                        } else {
                            "USD".into()
                        }
                    },
                    str::to_string,
                ),
                None,
            )
        } else if b3_code(sym) && money.unwrap_or(&self.account_currency) == "BRL" {
            let g = super::b3::rules::infer_class(Some(sym), "", None, false);
            (g.class, "BRL".to_string(), Some(g.class.label()))
        } else {
            return Err(Stop::new(t_args(
                "nucleo-importacao-opcsv-motivo-ativo-desconhecido",
                &args(&[("ativo", sym.to_string().into())]),
            )));
        };
        let id = crate::assets::create(
            self.tx,
            &AssetInput {
                ticker: Some(sym.to_string()),
                name: sym.to_string(),
                official_name: None,
                class,
                market: None,
                currency: Some(currency),
                country: None,
                isin: None,
                cnpj: None,
                treasury_code: None,
                sector: None,
                segment: None,
                price_provider: None,
                provider_symbol: None,
                notes: Some(self.note.clone()),
                fixed_income: None,
                pension: None,
                account_id: None,
                crypto_kind: None,
            },
        )?;
        self.assets_created += 1;
        Ok(Found {
            asset: crate::assets::get(self.tx, &id)?,
            created: true,
            presumed,
        })
    }

    /// Rate of `from` in `to` on the day, or the row stops.
    fn fx(&self, from: &str, to: &str, date: NaiveDate) -> RowResult<Decimal> {
        crate::fx::rate(self.tx, from, to, &fmt_date(date))?
            .map(|(r, ..)| r)
            .filter(|r| *r > Decimal::ZERO)
            .ok_or_else(|| {
                Stop::new(t_args(
                    "nucleo-importacao-opcsv-motivo-sem-cambio",
                    &args(&[
                        ("de", from.to_string().into()),
                        ("para", to.to_string().into()),
                        ("data", fmt_date(date).into()),
                    ]),
                ))
            })
    }

    /// The same operation is already recorded: by its id, or as many rows of it as the file
    /// has seen so far (two equal fills of a day are two operations, not a duplicate).
    fn duplicate(
        &mut self,
        ext: Option<&str>,
        asset_id: &str,
        date: NaiveDate,
        side: TradeSide,
        qty: Decimal,
        kinds: &str,
    ) -> Result<bool> {
        if let Some(e) = ext {
            return Ok(self.known_ids.contains(e));
        }
        let side = if side == TradeSide::Buy {
            "buy"
        } else {
            "sell"
        };
        let q = qty.normalize().to_string();
        let key = format!("{asset_id}|{}|{side}|{q}|{kinds}", fmt_date(date));
        let in_vault: u32 = self.tx.query_row(
            &format!(
                "SELECT count(*) FROM trade WHERE account_id = ?1 AND asset_id = ?2 AND date = ?3
                   AND side = ?4 AND quantity = ?5 AND kind IN ({kinds})"
            ),
            params![self.account_id, asset_id, fmt_date(date), side, q],
            |r| r.get(0),
        )?;
        let before = in_vault.saturating_sub(self.written.get(&key).copied().unwrap_or(0));
        let seen = self.seen.entry(key.clone()).or_insert(0);
        let dup = *seen < before;
        *seen += 1;
        self.writing = (!dup).then_some(key);
        Ok(dup)
    }

    fn link_import(&self, trade_id: &str, ext: Option<&str>) -> Result<()> {
        // The legs of an operation share `link_id`; a plain trade has none.
        self.tx.execute(
            "UPDATE trade SET import_id = ?2, external_id = coalesce(?3, external_id)
              WHERE id = ?1 OR (link_id IS NOT NULL AND kind = 'swap'
                    AND link_id = (SELECT link_id FROM trade WHERE id = ?1))",
            params![trade_id, self.batch_id, ext],
        )?;
        Ok(())
    }

    /// The app has a recent quote to value a quantity of one of the assets on the day.
    fn quoted(&self, candidates: &[(&Asset, Decimal)], date: NaiveDate) -> Result<bool> {
        for (asset, qty) in candidates {
            let v = crypto_ops::market_value(
                self.tx,
                &CryptoValueArgs {
                    asset_id: asset.id.clone(),
                    quantity: qty.normalize().to_string(),
                    date: fmt_date(date),
                },
            )?;
            let fresh = v
                .price_date
                .as_deref()
                .and_then(|d| crate::time::parse_date(d).ok())
                .is_some_and(|q| (date - q).num_days() <= crypto_ops::MAX_QUOTE_AGE_DAYS);
            if v.value.is_some_and(|x| x > 0) && fresh {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn no_quote(&self, asset: &Asset, date: NaiveDate) -> Stop {
        Stop {
            reason: t_args(
                "nucleo-importacao-opcsv-motivo-sem-cotacao",
                &args(&[
                    ("ativo", Self::label(asset).into()),
                    ("data", fmt_date(date).into()),
                ]),
            ),
            keep: true,
        }
    }

    fn fee_ignored(unit: &str) -> String {
        t_args(
            "nucleo-importacao-opcsv-nota-taxa-ignorada",
            &args(&[("moeda", unit.to_string().into())]),
        )
    }

    /// A purchase or a sale for money.
    fn trade(&mut self, p: &Parsed, side: TradeSide, money: Option<&str>) -> RowResult<Done> {
        let found = self.asset(&p.base, false, money)?;
        let a = &found.asset;
        // The currency of the row's price: what the file says, or the asset's own.
        let q_cur = money.map_or_else(|| a.currency.clone(), str::to_string);
        let (mut qty, mut note) = (p.qty, None);
        let gross = match (p.total, p.price) {
            (Some(t), _) if t > Decimal::ZERO => t,
            (_, Some(pr)) => pr * p.qty,
            _ => return Err(Stop::new(t("nucleo-importacao-opcsv-motivo-preco"))),
        };
        // The fee: in the asset itself it changes the quantity; in money it is the trade's fee.
        let mut fee_money = Decimal::ZERO;
        if let Some((f, unit)) = &p.fee {
            match unit.as_deref() {
                Some(u) if u == p.base => {
                    qty = if side == TradeSide::Buy {
                        qty - *f
                    } else {
                        qty + *f
                    };
                }
                Some(u) if u != q_cur && !is_fiat(u) => note = Some(Self::fee_ignored(u)),
                Some(u) if u != q_cur => {
                    fee_money = *f * self.fx(u, &q_cur, p.date)?;
                }
                _ => fee_money = *f,
            }
        }
        if qty <= Decimal::ZERO {
            return Err(Stop::new(t_args(
                "nucleo-importacao-opcsv-motivo-quantidade",
                &args(&[("valor", qty.normalize().to_string().into())]),
            )));
        }
        // Into the asset's currency when the row is priced in another one.
        let (rate, fx_rate) = if q_cur == a.currency {
            (Decimal::ONE, None)
        } else {
            let r = self.fx(&q_cur, &a.currency, p.date)?;
            // Priced in the family's currency: the exchange rate of the trade is the row's own,
            // so its value in that currency stays what the file says.
            let stored = (q_cur == self.base_currency).then(|| (Decimal::ONE / r).round_dp(10));
            (r, stored)
        };
        let price = (gross * rate / qty).round_dp(PRICE_PLACES);
        let fees = to_minor(fee_money * rate, &a.currency);
        let mut done = Done {
            action: Some(if side == TradeSide::Buy {
                TradeCsvAction::Buy
            } else {
                TradeCsvAction::Sell
            }),
            asset: Some(Self::label(a)),
            creates_asset: found.created,
            quantity: Some(qty.normalize().to_string()),
            price: Some(price.normalize().to_string()),
            total: Some(to_minor(qty * price, &a.currency)),
            currency: Some(a.currency.clone()),
            fees,
            note: note.or_else(|| {
                found.presumed.as_ref().map(|class| {
                    t_args(
                        "nucleo-importacao-opcsv-nota-classe",
                        &args(&[
                            ("ativo", p.base.clone().into()),
                            ("classe", class.clone().into()),
                        ]),
                    )
                })
            }),
            ..Default::default()
        };
        if self.duplicate(
            p.external_id.as_deref(),
            &a.id,
            p.date,
            side,
            qty,
            "'trade'",
        )? {
            done.duplicate = true;
            return Ok(done);
        }
        let id = records::create_trade_with(
            self.tx,
            &TradeInput {
                asset_id: a.id.clone(),
                account_id: self.account_id.to_string(),
                date: fmt_date(p.date),
                side,
                quantity: qty.normalize().to_string(),
                price: price.normalize().to_string(),
                fees: Some(fees),
                taxes: None,
                fx_rate: fx_rate.map(|f| f.normalize().to_string()),
                day_trade: None,
                note_number: None,
                notes: Some(self.note.clone()),
                cash_movement: Some(self.cash),
                external_id: p.external_id.clone(),
            },
            // A sale larger than the position is written, as in the brokerage notes: the
            // purchase may be in another file. The portfolio warns and limits it.
            true,
        )?;
        self.link_import(&id, None)?;
        Ok(done)
    }

    /// One crypto traded for another: the pair's quote is not money.
    fn swap(&mut self, p: &Parsed, side: TradeSide, other: &str) -> RowResult<Done> {
        let amount = match (p.total, p.price) {
            (Some(t), _) if t > Decimal::ZERO => t,
            (_, Some(pr)) if pr > Decimal::ZERO => pr * p.qty,
            _ => return Err(Stop::new(t("nucleo-importacao-opcsv-motivo-preco"))),
        };
        let base = self.asset(&p.base, true, None)?;
        let quote = self.asset(other, true, None)?;
        // Buying the pair's asset gives the quote; selling it receives the quote.
        let (from, mut q_from, to, mut q_to) = if side == TradeSide::Buy {
            (&quote, amount, &base, p.qty)
        } else {
            (&base, p.qty, &quote, amount)
        };
        let (from_sym, to_sym) = if side == TradeSide::Buy {
            (other, p.base.as_str())
        } else {
            (p.base.as_str(), other)
        };
        // A fee in one of the two assets is in the quantities: more given, or less received.
        let mut note = None;
        if let Some((f, unit)) = &p.fee {
            match unit.as_deref().unwrap_or(other) {
                u if u == from_sym => q_from += *f,
                u if u == to_sym => q_to -= *f,
                u => note = Some(Self::fee_ignored(u)),
            }
        }
        if q_to <= Decimal::ZERO {
            return Err(Stop::new(t_args(
                "nucleo-importacao-opcsv-motivo-quantidade",
                &args(&[("valor", q_to.normalize().to_string().into())]),
            )));
        }
        let mut done = Done {
            action: Some(TradeCsvAction::Swap),
            asset: Some(Self::label(&from.asset)),
            creates_asset: from.created,
            quantity: Some(q_from.normalize().to_string()),
            counter_asset: Some(Self::label(&to.asset)),
            counter_quantity: Some(q_to.normalize().to_string()),
            counter_creates_asset: to.created,
            currency: Some(self.base_currency.clone()),
            note,
            ..Default::default()
        };
        if self.duplicate(
            p.external_id.as_deref(),
            &from.asset.id,
            p.date,
            TradeSide::Sell,
            q_from,
            "'swap'",
        )? {
            done.duplicate = true;
            return Ok(done);
        }
        if !self.quoted(&[(&from.asset, q_from), (&to.asset, q_to)], p.date)? {
            return Err(self.no_quote(&from.asset, p.date));
        }
        let sell = crypto_ops::swap(
            self.tx,
            &CryptoSwapInput {
                account_id: self.account_id.to_string(),
                date: fmt_date(p.date),
                from_asset_id: from.asset.id.clone(),
                from_quantity: q_from.normalize().to_string(),
                to_asset_id: to.asset.id.clone(),
                to_quantity: q_to.normalize().to_string(),
                value: None,
                fees: None,
                notes: Some(self.note.clone()),
                replace_id: None,
            },
        )?;
        self.link_import(&sell, p.external_id.as_deref())?;
        done.total = Some(self.value_of(&sell)?);
        Ok(done)
    }

    /// A quantity received without a purchase.
    fn reward(&mut self, p: &Parsed, kind: TradeKind, money: Option<&str>) -> RowResult<Done> {
        let found = self.asset(&p.base, true, None)?;
        let a = &found.asset;
        let mut done = Done {
            action: Some(TradeCsvAction::Reward),
            asset: Some(Self::label(a)),
            creates_asset: found.created,
            quantity: Some(p.qty.normalize().to_string()),
            currency: Some(self.base_currency.clone()),
            reward_kind: Some(kind),
            ..Default::default()
        };
        if self.duplicate(
            p.external_id.as_deref(),
            &a.id,
            p.date,
            TradeSide::Buy,
            p.qty,
            "'staking', 'airdrop', 'mining', 'reward'",
        )? {
            done.duplicate = true;
            return Ok(done);
        }
        // The value the file gives in money, or the app's quote of the day.
        let given = match (p.total, money) {
            (Some(total), Some(cur)) if total > Decimal::ZERO => {
                let r = self.fx(cur, &self.base_currency, p.date)?;
                Some(to_minor(total * r, &self.base_currency)).filter(|v| *v > 0)
            }
            _ => None,
        };
        if given.is_none() && !self.quoted(&[(a, p.qty)], p.date)? {
            return Err(self.no_quote(a, p.date));
        }
        let id = crypto_ops::reward(
            self.tx,
            &CryptoRewardInput {
                asset_id: a.id.clone(),
                account_id: self.account_id.to_string(),
                date: fmt_date(p.date),
                quantity: p.qty.normalize().to_string(),
                kind,
                value: given,
                notes: Some(self.note.clone()),
                replace_id: None,
            },
        )?;
        self.link_import(&id, p.external_id.as_deref())?;
        done.total = Some(self.value_of(&id)?);
        Ok(done)
    }

    /// Value of a trade row in the family's currency.
    fn value_of(&self, trade_id: &str) -> Result<i64> {
        let (q, pr, fx): (String, String, Option<String>) = self.tx.query_row(
            "SELECT quantity, price, fx_rate FROM trade WHERE id = ?1",
            [trade_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let d = |s: &str| Decimal::from_str(s).unwrap_or_default();
        let fx = fx.as_deref().map_or(Decimal::ONE, d);
        Ok(to_minor(d(&q) * d(&pr) * fx, &self.base_currency))
    }

    fn row(&mut self, p: &Parsed) -> RowResult<Done> {
        let money = p.quote.as_deref().filter(|q| is_fiat(q));
        let crypto_quote = p.quote.as_deref().filter(|q| !is_fiat(q) && *q != p.base);
        match p.kind {
            Kind::Buy | Kind::Sell => {
                let side = if p.kind == Kind::Buy {
                    TradeSide::Buy
                } else {
                    TradeSide::Sell
                };
                match crypto_quote {
                    Some(other) => self.swap(p, side, other),
                    None => self.trade(p, side, money),
                }
            }
            Kind::Reward(kind) => self.reward(p, kind, money),
            Kind::Deposit | Kind::Withdrawal if is_fiat(&p.base) => {
                Err(Stop::new(t("nucleo-importacao-opcsv-motivo-dinheiro")))
            }
            Kind::Deposit | Kind::Withdrawal => {
                Err(Stop::new(t("nucleo-importacao-opcsv-motivo-deposito")))
            }
            Kind::Money => Err(Stop::new(t("nucleo-importacao-opcsv-motivo-dinheiro"))),
            Kind::Trade => Err(Stop::new(t_args(
                "nucleo-importacao-opcsv-motivo-lado",
                &args(&[("valor", String::new().into())]),
            ))),
        }
    }
}

fn blank(index: u32, line: u32) -> TradeCsvRow {
    TradeCsvRow {
        index,
        line,
        date: None,
        action: None,
        status: TradeCsvStatus::LeftOut,
        asset: None,
        creates_asset: false,
        quantity: None,
        price: None,
        total: None,
        currency: None,
        fees: 0,
        counter_asset: None,
        counter_quantity: None,
        counter_creates_asset: false,
        reward_kind: None,
        external_id: None,
        reason: None,
    }
}

/// What a row would be, for a row that is not written (so the preview still shows it).
fn intent(p: &Parsed) -> Option<TradeCsvAction> {
    let crypto_quote = p
        .quote
        .as_deref()
        .is_some_and(|q| !is_fiat(q) && q != p.base);
    match p.kind {
        Kind::Buy | Kind::Sell if crypto_quote => Some(TradeCsvAction::Swap),
        Kind::Buy => Some(TradeCsvAction::Buy),
        Kind::Sell => Some(TradeCsvAction::Sell),
        Kind::Reward(_) => Some(TradeCsvAction::Reward),
        _ => None,
    }
}

struct Applied {
    rows: Vec<TradeCsvRow>,
    counts: TradeCsvCounts,
    batch_id: String,
    no_quote: u32,
}

/// Symbols the app knows as crypto: the methodology's table and the stablecoins collected.
fn crypto_symbols(conn: &Connection) -> Result<HashSet<String>> {
    let cfg = crate::score::crypto::config();
    let mut out: HashSet<String> = cfg
        .known_ids
        .keys()
        .chain(cfg.stablecoins.iter())
        .cloned()
        .collect();
    out.extend(
        crate::score::crypto::load(conn)?
            .stables
            .values()
            .map(|s| s.symbol.to_uppercase()),
    );
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn apply(
    tx: &Transaction<'_>,
    file: &TradeCsvFile,
    sha: &str,
    account_id: &str,
    m: &TradeCsvMapping,
    tb: &Table,
    skip: &HashSet<u32>,
    cash: bool,
    month_first: bool,
) -> Result<Applied> {
    let (account_currency, _) = crate::accounts::currency_and_kind(tx, account_id)?;
    let batch_id = new_id();
    let now = now_utc();
    tx.execute(
        "INSERT INTO import_batch (id, filename, format, file_sha256, account_id, total_rows, inserted, duplicates,
                                   errors, created_at, updated_at)
         VALUES (?1, ?2, 'csv', ?3, ?4, ?5, 0, 0, '[]', ?6, ?6)",
        params![batch_id, file.filename, sha, account_id, tb.data.len() as i64, now],
    )?;
    let known_ids: HashSet<String> = {
        let mut stmt = tx.prepare(
            "SELECT DISTINCT external_id FROM trade WHERE account_id = ?1 AND external_id IS NOT NULL",
        )?;
        stmt.query_map([account_id], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut run = Run {
        tx,
        account_id,
        account_currency,
        base_currency: crate::household::base_currency(tx)?,
        batch_id: batch_id.clone(),
        note: t_args(
            "nucleo-importacao-opcsv-nota",
            &args(&[("arquivo", file.filename.clone().into())]),
        ),
        cash,
        assume_crypto: m.assume_crypto,
        known_ids,
        seen: HashMap::new(),
        written: HashMap::new(),
        writing: None,
        assets_created: 0,
        crypto_symbols: crypto_symbols(tx)?,
    };
    let mut rows: Vec<TradeCsvRow> = vec![];
    let mut parsed: Vec<Parsed> = vec![];
    for (i, r) in tb.data.iter().enumerate() {
        match parse_row(i as u32, r, &tb.headers, m, month_first) {
            Ok(p) => parsed.push(p),
            Err(u) => rows.push(TradeCsvRow {
                date: u.date,
                asset: u.asset,
                reason: Some(u.reason),
                ..blank(u.index, u.line)
            }),
        }
    }
    // In the order things happened: by the time when every row has one; otherwise by the file
    // (turned around when it lists the newest first), with what enters before what leaves.
    let timed = parsed.iter().all(|p| p.time.is_some());
    let newest_first = parsed
        .first()
        .zip(parsed.last())
        .is_some_and(|(a, b)| a.date > b.date);
    let rank = |p: &Parsed| match p.kind {
        _ if intent(p) == Some(TradeCsvAction::Swap) => 1,
        Kind::Buy | Kind::Reward(_) | Kind::Deposit => 0,
        _ => 2,
    };
    let n = parsed.len() as i64;
    parsed.sort_by_key(|p| {
        let seq = if newest_first {
            n - i64::from(p.index)
        } else {
            i64::from(p.index)
        };
        let within = if timed {
            i64::from(p.time.unwrap_or(0))
        } else {
            rank(p)
        };
        (p.date, within, seq)
    });
    let mut no_quote = 0;
    for p in &parsed {
        let mut out = TradeCsvRow {
            date: Some(fmt_date(p.date)),
            action: intent(p),
            asset: Some(p.base.clone()),
            quantity: Some(p.qty.normalize().to_string()),
            external_id: p.external_id.clone(),
            ..blank(p.index, p.line)
        };
        if skip.contains(&p.index) {
            out.reason = Some(t("nucleo-importacao-opcsv-motivo-desmarcada"));
            rows.push(out);
            continue;
        }
        tx.execute_batch("SAVEPOINT trade_csv_row")?;
        let created_before = run.assets_created;
        run.writing = None;
        match run.row(p) {
            Ok(d) => {
                tx.execute_batch("RELEASE trade_csv_row")?;
                if let Some(key) = run.writing.take().filter(|_| !d.duplicate) {
                    *run.written.entry(key).or_insert(0) += 1;
                }
                out.action = d.action;
                out.status = if d.duplicate {
                    TradeCsvStatus::Duplicate
                } else {
                    TradeCsvStatus::New
                };
                out.asset = d.asset;
                out.creates_asset = d.creates_asset;
                out.quantity = d.quantity;
                out.price = d.price;
                out.total = d.total;
                out.currency = d.currency;
                out.fees = d.fees;
                out.counter_asset = d.counter_asset;
                out.counter_quantity = d.counter_quantity;
                out.counter_creates_asset = d.counter_creates_asset;
                out.reward_kind = d.reward_kind;
                out.reason = d.note;
            }
            Err(stop) => {
                if stop.keep {
                    // The assets stay, so their quotes can be collected before the next import.
                    tx.execute_batch("RELEASE trade_csv_row")?;
                    no_quote += 1;
                } else {
                    tx.execute_batch("ROLLBACK TO trade_csv_row; RELEASE trade_csv_row")?;
                    run.assets_created = created_before;
                }
                out.creates_asset = stop.keep && run.assets_created > created_before;
                out.reason = Some(stop.reason);
            }
        }
        rows.push(out);
    }
    rows.sort_by_key(|r| r.index);
    let count = |s: TradeCsvStatus| rows.iter().filter(|r| r.status == s).count() as u32;
    let counts = TradeCsvCounts {
        rows: rows.len() as u32,
        new: count(TradeCsvStatus::New),
        duplicate: count(TradeCsvStatus::Duplicate),
        left_out: count(TradeCsvStatus::LeftOut),
        assets_created: run.assets_created,
    };
    let errors: Vec<String> = rows
        .iter()
        .filter(|r| r.status == TradeCsvStatus::LeftOut)
        .take(50)
        .map(|r| format!("{}: {}", r.line, r.reason.clone().unwrap_or_default()))
        .collect();
    if counts.new == 0 && counts.assets_created == 0 {
        // Nothing was written: no batch either (and so no empty change set in the history).
        tx.execute("DELETE FROM import_batch WHERE id = ?1", [&batch_id])?;
    } else {
        tx.execute(
            "UPDATE import_batch SET inserted = ?2, duplicates = ?3, errors = ?4 WHERE id = ?1",
            params![
                batch_id,
                counts.new,
                counts.duplicate,
                serde_json::to_string(&errors).unwrap_or_else(|_| "[]".into())
            ],
        )?;
    }
    Ok(Applied {
        rows,
        counts,
        batch_id,
        no_quote,
    })
}

struct Prepared {
    loaded: Loaded,
    table: Table,
    month_first: bool,
}

fn prepare(conn: &Connection, a: &TradeCsvArgs) -> Result<Prepared> {
    validate_mapping(&a.mapping)?;
    let loaded = load(&a.file, a.mapping.encoding.as_deref())?;
    let table = table(&loaded.text, Some(&a.mapping))?;
    if table.data.is_empty() {
        return Err(Error::invalid(t("nucleo-importacao-opcsv-erro-vazio")));
    }
    let (month_first, _) = defaults(Some(&crate::country::family_country(conn)));
    Ok(Prepared {
        loaded,
        table,
        month_first,
    })
}

/// `trade_csv.preview`: what each row becomes. Nothing is written.
pub fn preview(ctx: &mut Ctx<'_>, a: &TradeCsvArgs) -> Result<TradeCsvPreview> {
    let p = prepare(ctx.conn(), a)?;
    let already: bool = ctx.conn().query_row(
        "SELECT EXISTS (SELECT 1 FROM import_batch WHERE account_id = ?1 AND file_sha256 = ?2)",
        params![a.account_id, p.loaded.sha],
        |r| r.get(0),
    )?;
    let base_currency = crate::household::base_currency(ctx.conn())?;
    let skip: HashSet<u32> = a.skip.iter().flatten().copied().collect();
    let cash = a.cash_movement.unwrap_or(false);
    let applied = ctx.dry_run(|tx| {
        apply(
            tx,
            &a.file,
            &p.loaded.sha,
            &a.account_id,
            &a.mapping,
            &p.table,
            &skip,
            cash,
            p.month_first,
        )
    })?;
    let mut warnings = vec![];
    if already {
        warnings.push(t("nucleo-importacao-opcsv-aviso-repetido"));
    }
    if applied.no_quote > 0 {
        warnings.push(t_args(
            "nucleo-importacao-opcsv-aviso-sem-cotacao",
            &args(&[("n", applied.no_quote.into())]),
        ));
    }
    Ok(TradeCsvPreview {
        rows: applied.rows,
        counts: applied.counts,
        warnings,
        already_imported: already,
        encoding: p.loaded.encoding,
        base_currency,
    })
}

/// `trade_csv.commit`: reads the file again and writes the rows in one change set (author
/// "import"); `changes.undo` takes it all back.
pub fn commit(ctx: &mut Ctx<'_>, a: &TradeCsvArgs) -> Result<TradeCsvResult> {
    let p = prepare(ctx.conn(), a)?;
    let skip: HashSet<u32> = a.skip.iter().flatten().copied().collect();
    let cash = a.cash_movement.unwrap_or(false);
    let detail = t_args(
        "nucleo-importacao-opcsv-autor",
        &args(&[("arquivo", a.file.filename.clone().into())]),
    );
    let author = match ctx.actor {
        Actor::Mcp { client, .. } => Author::import(format!("{detail} — {client}")),
        _ => Author::import(detail),
    };
    let reason = t_args(
        "nucleo-importacao-opcsv-historico",
        &args(&[("arquivo", a.file.filename.clone().into())]),
    );
    let rec = ctx.write_as(&author, &reason, |tx| {
        apply(
            tx,
            &a.file,
            &p.loaded.sha,
            &a.account_id,
            &a.mapping,
            &p.table,
            &skip,
            cash,
            p.month_first,
        )
    })?;
    // The confirmed mapping, by header name, for the next file of this account.
    if p.table.has_header
        && let Some(named) = translate(&a.mapping, &p.table.headers, true)
    {
        let stored = TradeCsvMapping {
            delimiter: None,
            encoding: None,
            skip_rows: None,
            ..named
        };
        remember(ctx.conn(), &a.account_id, &stored)?;
    }
    Ok(TradeCsvResult {
        counts: rec.value.counts,
        batch_id: rec.change_set_id.as_ref().map(|_| rec.value.batch_id),
        change_set_id: rec.change_set_id,
    })
}

// ---------------------------------------------------------------------------
// API

pub mod api {
    use serde_json::Value;

    use super::{TradeCsvArgs, TradeCsvDetectArgs};
    use crate::api::{Ctx, parse_args, to_value};
    use crate::error::{Error, Result};

    /// `detect` only reads the file sent. `preview` runs the import in a transaction that is
    /// rolled back, so it is not here (the same policy as the other importers).
    pub const READ_ONLY: &[&str] = &["detect"];

    pub fn handle(ctx: &mut Ctx<'_>, action: &str, args: Value) -> Result<Value> {
        match action {
            "detect" => to_value(super::detect(
                Some(ctx.conn()),
                &parse_args::<TradeCsvDetectArgs>(args)?,
            )?),
            "preview" => to_value(super::preview(ctx, &parse_args::<TradeCsvArgs>(args)?)?),
            "commit" => to_value(super::commit(ctx, &parse_args::<TradeCsvArgs>(args)?)?),
            _ => Err(Error::UnknownCommand(format!("trade_csv.{action}"))),
        }
    }
}
