//! DeCripto (Brazil): the monthly statement of crypto operations the person owes the Receita
//! Federal when they operate outside a Brazilian service provider (docs/brazil/crypto.md).
//!
//! The rule: Instrução Normativa RFB 2.291/2025 from July 2026 (art. 5, II and §3: operations
//! through a provider abroad, through a decentralized platform or with no provider, when the
//! month's operations are above R$ 35,000), and before that Instrução Normativa RFB 1.888/2019
//! (the same obligation above R$ 30,000). The statement is typed into the Coleta Nacional
//! system in e-CAC by the last business day of the following month.
//!
//! This module only prepares the list: the operations of the month in the accounts whose crypto
//! is held abroad or in the person's own wallet, each with its type, quantity, value in reais
//! and fees. Nothing is sent anywhere.
//!
//! The trade rows are read with SQL (`trade.kind` and `trade.link_id`), not through the trade
//! structs, so the list does not depend on how the portfolio models each operation.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use rusqlite::{Connection, params};
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::CryptoPlace;
use super::engine;
use crate::error::{Error, Result};
use crate::i18n::t;
use crate::ids::Id;
use crate::time::{fmt_date, month_bounds, parse_date, parse_month};

/// Setting with the months marked as filed: `"<member id or empty>|<YYYY-MM>"` → the day.
pub const FILED_SETTING: &str = "tax.decripto_filed";
/// First month of the obligation (IN RFB 1.888/2019, art. 13).
const FIRST_MONTH: &str = "2019-08";
/// First month under IN RFB 2.291/2025 (art. 19, II).
const IN_2291_FROM: &str = "2026-07";
/// Limit of the month's operations under IN RFB 1.888/2019 (art. 6, §1), in cents.
const LIMIT_IN_1888: i64 = 3_000_000;
/// Limit under IN RFB 2.291/2025 (art. 5, §3), in cents.
const LIMIT_IN_2291: i64 = 3_500_000;
/// Decimal places of the quantity (IN RFB 2.291/2025, art. 9).
const QUANTITY_PLACES: u32 = 10;
/// Months the attention list looks back.
pub const PENDING_MONTHS: i32 = 12;

/// The rule that sets the limit of a month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DecriptoRule {
    /// Instrução Normativa RFB 1.888/2019 (August 2019 to June 2026): R$ 30,000.
    In1888,
    /// Instrução Normativa RFB 2.291/2025 (from July 2026): R$ 35,000.
    In2291,
}

impl DecriptoRule {
    /// The rule of a month (`YYYY-MM`); `None` before the obligation existed.
    pub fn for_month(month: &str) -> Option<Self> {
        if month >= IN_2291_FROM {
            Some(DecriptoRule::In2291)
        } else if month >= FIRST_MONTH {
            Some(DecriptoRule::In1888)
        } else {
            None
        }
    }

    /// Above this total (cents) the month has to be filed.
    pub fn limit(self) -> i64 {
        match self {
            DecriptoRule::In1888 => LIMIT_IN_1888,
            DecriptoRule::In2291 => LIMIT_IN_2291,
        }
    }
}

/// Type of an operation in the statement (IN RFB 2.291/2025, art. 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DecriptoKind {
    /// Art. 6, I.
    Purchase,
    /// Art. 6, I.
    Sale,
    /// Art. 6, II: one crypto exchanged for another.
    Swap,
    /// Art. 6, III, a.
    Airdrop,
    /// Art. 6, III, b.
    Staking,
    /// Art. 6, III, c.
    Mining,
    /// Art. 6, III, h: any other quantity received.
    OtherReceipt,
    /// Art. 6, III, e: received from a service provider.
    TransferFromProvider,
    /// Art. 6, III, h: received from a wallet or from an origin the app does not know.
    TransferReceived,
    /// Art. 6, IV, a: sent to a service provider.
    TransferToProvider,
    /// Art. 6, VI: sent to a wallet with no provider (the person's own).
    TransferToOwnWallet,
    /// Art. 6, IV, e: sent to a destination the app does not know.
    TransferSent,
}

impl DecriptoKind {
    /// Name of the type in the installation's language.
    pub fn label(self) -> String {
        t(match self {
            DecriptoKind::Purchase => "nucleo-impostos-decripto-tipo-compra",
            DecriptoKind::Sale => "nucleo-impostos-decripto-tipo-venda",
            DecriptoKind::Swap => "nucleo-impostos-decripto-tipo-permuta",
            DecriptoKind::Airdrop => "nucleo-impostos-decripto-tipo-airdrop",
            DecriptoKind::Staking => "nucleo-impostos-decripto-tipo-staking",
            DecriptoKind::Mining => "nucleo-impostos-decripto-tipo-mineracao",
            DecriptoKind::OtherReceipt => "nucleo-impostos-decripto-tipo-recebimento",
            DecriptoKind::TransferFromProvider => "nucleo-impostos-decripto-tipo-de-prestadora",
            DecriptoKind::TransferReceived => "nucleo-impostos-decripto-tipo-recebida",
            DecriptoKind::TransferToProvider => "nucleo-impostos-decripto-tipo-para-prestadora",
            DecriptoKind::TransferToOwnWallet => "nucleo-impostos-decripto-tipo-para-carteira",
            DecriptoKind::TransferSent => "nucleo-impostos-decripto-tipo-enviada",
        })
    }
}

/// One operation of the statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoOperation {
    /// The trade row behind the line (the leg given, in a swap or a transfer).
    pub trade_id: Id,
    pub date: String,
    pub kind: DecriptoKind,
    /// Name of the type in the installation's language.
    pub kind_label: String,
    pub account_id: Id,
    pub account: String,
    /// Where that account's crypto is held (never Brazil: those are the provider's to report).
    pub place: CryptoPlace,
    pub asset_id: Id,
    pub ticker: Option<String>,
    pub asset_name: String,
    /// Quantity, up to ten decimal places.
    pub quantity: String,
    /// Swap: the crypto received.
    pub received_ticker: Option<String>,
    pub received_asset_name: Option<String>,
    pub received_quantity: Option<String>,
    /// Transfer: the account on the other side, when the app knows it.
    pub counterpart: Option<String>,
    /// Value of the operation in reais, without fees (cents).
    #[ts(type = "number")]
    pub value: i64,
    /// Fees in reais (cents).
    #[ts(type = "number")]
    pub fees: i64,
    /// No exchange rate for the date, for the value or for the fees: `value` or `fees` is short.
    pub missing_value: bool,
}

/// The statement of a month.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoMonth {
    pub month: String,
    pub member_id: Option<Id>,
    /// `None` for a month before the obligation existed.
    pub rule: Option<DecriptoRule>,
    /// Above this total the month has to be filed (cents; 0 without a rule).
    #[ts(type = "number")]
    pub limit: i64,
    /// Sum of the value of every operation listed (cents).
    #[ts(type = "number")]
    pub total: i64,
    pub required: bool,
    /// Last business day of the following month.
    pub due_date: String,
    /// The day the person marked the month as filed.
    pub filed_at: Option<String>,
    pub operations: Vec<DecriptoOperation>,
    /// Accounts in the list whose place is still the app's guess (never confirmed).
    pub unconfirmed_accounts: Vec<String>,
    /// Some operation has no value (`missing_value`): the total may be short.
    pub incomplete: bool,
}

/// The part of the statement that goes in the month's tax data (`TaxMonth.decripto`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoSummary {
    pub rule: Option<DecriptoRule>,
    #[ts(type = "number")]
    pub limit: i64,
    #[ts(type = "number")]
    pub total: i64,
    pub required: bool,
    pub due_date: String,
    pub filed_at: Option<String>,
    /// How many operations the statement lists.
    #[ts(type = "number")]
    pub operations: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoArgs {
    pub month: String,
    #[serde(default)]
    #[ts(optional)]
    pub member_id: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetDecriptoFiledArgs {
    pub month: String,
    #[serde(default)]
    #[ts(optional)]
    pub member_id: Option<Id>,
    /// `true` marks the month as filed; `false` takes the mark off.
    pub filed: bool,
    /// The day it was filed (default: today).
    #[serde(default)]
    #[ts(optional)]
    pub filed_at: Option<String>,
}

/// A month the person still has to file.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMonth {
    pub month: String,
    /// The member the total belongs to, when the accounts say whose they are.
    pub member_id: Option<Id>,
    pub member: Option<String>,
    pub total: i64,
    pub limit: i64,
    pub due_date: NaiveDate,
}

fn cents(v: Decimal) -> i64 {
    (v * Decimal::ONE_HUNDRED)
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()
        .unwrap_or(0)
}

fn quantity_text(q: Decimal) -> String {
    q.round_dp_with_strategy(QUANTITY_PLACES, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
        .to_string()
}

/// A crypto trade row, as stored.
#[derive(Debug, Clone)]
struct Leg {
    id: String,
    date: String,
    sell: bool,
    quantity: Decimal,
    price: Decimal,
    fees: i64,
    currency: String,
    fx_rate: Option<Decimal>,
    kind: String,
    link_id: Option<String>,
    account_id: String,
    account: String,
    asset_id: String,
    ticker: Option<String>,
    asset_name: String,
}

const LEG_COLUMNS: &str =
    "t.id, t.date, t.side, t.quantity, t.price, t.fees, t.currency, t.fx_rate, t.kind, t.link_id,
     t.account_id, acc.name, s.id, s.ticker, s.name, t.external_id";

fn decimal(text: &str) -> Decimal {
    text.parse().unwrap_or(Decimal::ZERO)
}

/// Reads a row of [`LEG_COLUMNS`]; `None` for a position adjustment, which is not an operation.
fn leg_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Leg>> {
    let external: Option<String> = r.get(15)?;
    if crate::portfolio::records::is_position_adjustment(external.as_deref()) {
        return Ok(None);
    }
    Ok(Some(Leg {
        id: r.get(0)?,
        date: r.get(1)?,
        sell: r.get::<_, String>(2)? == "sell",
        quantity: decimal(&r.get::<_, String>(3)?),
        price: decimal(&r.get::<_, String>(4)?),
        fees: r.get(5)?,
        currency: r.get(6)?,
        fx_rate: r
            .get::<_, Option<String>>(7)?
            .and_then(|f| f.parse::<Decimal>().ok())
            .filter(|f| *f > Decimal::ZERO),
        kind: r.get(8)?,
        link_id: r.get(9)?,
        account_id: r.get(10)?,
        account: r.get(11)?,
        asset_id: r.get(12)?,
        ticker: r.get(13)?,
        asset_name: r.get(14)?,
    }))
}

/// The crypto trades dated in the month, oldest first.
fn month_legs(conn: &Connection, month: &str) -> Result<Vec<Leg>> {
    let (y, m) = parse_month(month)?;
    let (first, last) = month_bounds(y, m);
    let mut stmt = conn.prepare(&format!(
        "SELECT {LEG_COLUMNS}
           FROM trade t JOIN asset s ON s.id = t.asset_id JOIN account acc ON acc.id = t.account_id
          WHERE s.class = 'crypto' AND t.date >= ?1 AND t.date <= ?2
          ORDER BY t.date, t.created_at, t.id"
    ))?;
    let rows = stmt
        .query_map(params![fmt_date(first), fmt_date(last)], leg_of)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.into_iter().flatten().collect())
}

/// The other rows of the same operation (the second leg of a swap or of a transfer).
fn linked_legs(conn: &Connection, leg: &Leg) -> Result<Vec<Leg>> {
    let Some(link) = &leg.link_id else {
        return Ok(vec![]);
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT {LEG_COLUMNS}
           FROM trade t JOIN asset s ON s.id = t.asset_id JOIN account acc ON acc.id = t.account_id
          WHERE t.link_id = ?1 AND t.id <> ?2
          ORDER BY t.date, t.created_at, t.id"
    ))?;
    let rows = stmt
        .query_map(params![link, leg.id], leg_of)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.into_iter().flatten().collect())
}

/// Reais per unit of the leg's currency on its date: the rate recorded on the trade, otherwise
/// the day's rate (the PTAX sell rate when there is one), as in the monthly crypto tax.
fn rate_of(conn: &Connection, leg: &Leg) -> Result<Option<Decimal>> {
    if leg.currency == "BRL" {
        return Ok(Some(Decimal::ONE));
    }
    if let Some(f) = leg.fx_rate {
        return Ok(Some(f));
    }
    day_rate(conn, &leg.currency, &leg.date)
}

fn day_rate(conn: &Connection, currency: &str, date: &str) -> Result<Option<Decimal>> {
    Ok(crate::fx::rate(conn, currency, "BRL", date)?
        .map(|(r, ..)| r)
        .filter(|r| *r > Decimal::ZERO))
}

/// Value of the leg in reais by what was traded: quantity × price × rate.
fn traded_value(conn: &Connection, leg: &Leg) -> Result<Option<Decimal>> {
    Ok(rate_of(conn, leg)?.map(|fx| leg.quantity * leg.price * fx))
}

/// Value of a transferred quantity in reais: the market price of the day (the transfer rows
/// carry the cost, not the price); with no quote at all, what the row says. A quote with no
/// exchange rate for the day has no value: the row's cost would pass for the market value.
fn market_value(conn: &Connection, leg: &Leg) -> Result<Option<Decimal>> {
    let date = parse_date(&leg.date)?;
    let quoted = crate::market::close_on(conn, &leg.asset_id, date)?.map(|(close, _)| close);
    let asset_currency: String = conn.query_row(
        "SELECT currency FROM asset WHERE id = ?1",
        [&leg.asset_id],
        |r| r.get(0),
    )?;
    let Some(close) = quoted else {
        return traded_value(conn, leg);
    };
    let fx = if asset_currency == "BRL" {
        Some(Decimal::ONE)
    } else {
        match day_rate(conn, &asset_currency, &leg.date)? {
            Some(fx) => Some(fx),
            // The rate recorded on the row is of the same currency and the same day.
            None if asset_currency == leg.currency => leg.fx_rate,
            None => None,
        }
    };
    Ok(fx.map(|fx| leg.quantity * close * fx))
}

/// Fees of the leg in reais (cents); `None` when the leg has fees and no exchange rate to
/// convert them (they are unknown, not zero).
fn fees_of(conn: &Connection, leg: &Leg) -> Result<Option<i64>> {
    if leg.fees == 0 {
        return Ok(Some(0));
    }
    Ok(rate_of(conn, leg)?.map(|fx| cents(Decimal::from(leg.fees) / Decimal::ONE_HUNDRED * fx)))
}

/// Type of a quantity received without a purchase, by the row's kind.
fn receipt_kind(kind: &str) -> Option<DecriptoKind> {
    match kind {
        "airdrop" => Some(DecriptoKind::Airdrop),
        "staking" => Some(DecriptoKind::Staking),
        "mining" => Some(DecriptoKind::Mining),
        "reward" => Some(DecriptoKind::OtherReceipt),
        _ => None,
    }
}

/// The operations of the month in the accounts held abroad or in the person's own wallet,
/// oldest first, and the names of the accounts among them whose place was never confirmed.
fn operations(
    conn: &Connection,
    accounts: Option<&[String]>,
    month: &str,
) -> Result<(Vec<DecriptoOperation>, Vec<String>)> {
    let custody = engine::crypto_custody(conn)?;
    let places: BTreeMap<&str, CryptoPlace> = custody
        .iter()
        .map(|c| (c.account_id.as_str(), c.place))
        .collect();
    let place_of = |account: &str| places.get(account).copied().unwrap_or(CryptoPlace::Brazil);
    let mine = |account: &str| accounts.is_none_or(|a| a.iter().any(|id| id == account));
    // The person's to report: their account, with the crypto outside a Brazilian provider.
    let listed = |account: &str| mine(account) && place_of(account) != CryptoPlace::Brazil;

    let mut out = vec![];
    let mut guessed = BTreeSet::new();
    for leg in month_legs(conn, month)? {
        if !listed(&leg.account_id) {
            continue;
        }
        let others = linked_legs(conn, &leg)?;
        let own_fees = fees_of(conn, &leg)?;
        // Fees that could not be converted leave the line incomplete, like a missing value.
        let mut fees_missing = own_fees.is_none();
        let mut op = DecriptoOperation {
            trade_id: leg.id.clone(),
            date: leg.date.clone(),
            kind: if leg.sell {
                DecriptoKind::Sale
            } else {
                DecriptoKind::Purchase
            },
            kind_label: String::new(),
            account_id: leg.account_id.clone(),
            account: leg.account.clone(),
            place: place_of(&leg.account_id),
            asset_id: leg.asset_id.clone(),
            ticker: leg.ticker.clone(),
            asset_name: leg.asset_name.clone(),
            quantity: quantity_text(leg.quantity),
            received_ticker: None,
            received_asset_name: None,
            received_quantity: None,
            counterpart: None,
            value: 0,
            fees: own_fees.unwrap_or(0),
            missing_value: false,
        };
        let value = match leg.kind.as_str() {
            "swap" => {
                op.kind = DecriptoKind::Swap;
                let other = others.iter().find(|o| o.sell != leg.sell);
                if let (false, Some(given)) = (leg.sell, other) {
                    // The line comes from the leg given; this is the leg received.
                    if listed(&given.account_id) {
                        continue;
                    }
                }
                if let (true, Some(received)) = (leg.sell, other) {
                    op.received_ticker = received.ticker.clone();
                    op.received_asset_name = Some(received.asset_name.clone());
                    op.received_quantity = Some(quantity_text(received.quantity));
                    let received_fees = fees_of(conn, received)?;
                    fees_missing |= received_fees.is_none();
                    op.fees += received_fees.unwrap_or(0);
                }
                match traded_value(conn, &leg)? {
                    Some(v) => Some(v),
                    None => match other {
                        Some(o) => traded_value(conn, o)?,
                        None => None,
                    },
                }
            }
            "transfer" => {
                let other = others.iter().find(|o| o.sell != leg.sell);
                op.counterpart = other.map(|o| o.account.clone());
                let other_place = other.map(|o| place_of(&o.account_id));
                if leg.sell {
                    op.kind = match other_place {
                        Some(CryptoPlace::SelfCustody) => DecriptoKind::TransferToOwnWallet,
                        Some(_) => DecriptoKind::TransferToProvider,
                        None => DecriptoKind::TransferSent,
                    };
                } else {
                    if let Some(sent) = other {
                        // One movement, one line: it is already listed from the leg sent.
                        if listed(&sent.account_id) {
                            continue;
                        }
                    }
                    op.kind = match other_place {
                        Some(CryptoPlace::SelfCustody) | None => DecriptoKind::TransferReceived,
                        Some(_) => DecriptoKind::TransferFromProvider,
                    };
                }
                market_value(conn, &leg)?
            }
            kind => {
                if let (false, Some(k)) = (leg.sell, receipt_kind(kind)) {
                    op.kind = k;
                }
                traded_value(conn, &leg)?
            }
        };
        op.missing_value = value.is_none() || fees_missing;
        op.value = value.map(cents).unwrap_or(0);
        op.kind_label = op.kind.label();
        if let Some(c) = custody.iter().find(|c| c.account_id == leg.account_id)
            && !c.chosen
        {
            guessed.insert(c.name.clone());
        }
        out.push(op);
    }
    Ok((out, guessed.into_iter().collect()))
}

fn filed_key(member_id: Option<&str>, month: &str) -> String {
    format!("{}|{month}", member_id.unwrap_or_default())
}

fn filed_map(conn: &Connection) -> Result<BTreeMap<String, String>> {
    crate::settings::get_or(conn, FILED_SETTING, BTreeMap::new())
}

/// Marks the month as filed on `day`, or takes the mark off.
pub fn set_filed(
    conn: &Connection,
    member_id: Option<&str>,
    month: &str,
    day: Option<NaiveDate>,
) -> Result<()> {
    parse_month(month)?;
    let mut map = filed_map(conn)?;
    match day {
        Some(d) => {
            map.insert(filed_key(member_id, month), fmt_date(d));
        }
        None => {
            map.remove(&filed_key(member_id, month));
        }
    }
    crate::settings::set(conn, FILED_SETTING, &map)
}

/// The statement of the month for the member's accounts (all accounts without a member).
pub fn month(conn: &Connection, member_id: Option<&str>, month: &str) -> Result<DecriptoMonth> {
    parse_month(month)?;
    let accounts = engine::member_accounts(conn, member_id)?;
    let (operations, unconfirmed_accounts) = operations(conn, accounts.as_deref(), month)?;
    let rule = DecriptoRule::for_month(month);
    let limit = rule.map_or(0, DecriptoRule::limit);
    let total: i64 = operations.iter().map(|o| o.value).sum();
    Ok(DecriptoMonth {
        month: month.to_string(),
        member_id: member_id.map(String::from),
        rule,
        limit,
        total,
        required: rule.is_some() && total > limit,
        due_date: fmt_date(engine::darf_due_date(month)?),
        filed_at: filed_map(conn)?.remove(&filed_key(member_id, month)),
        incomplete: operations.iter().any(|o| o.missing_value),
        operations,
        unconfirmed_accounts,
    })
}

/// The summary for the month's tax data; `None` when the month has nothing to list.
pub fn summary(
    conn: &Connection,
    member_id: Option<&str>,
    month_key: &str,
) -> Result<Option<DecriptoSummary>> {
    let m = month(conn, member_id, month_key)?;
    if m.operations.is_empty() {
        return Ok(None);
    }
    Ok(Some(DecriptoSummary {
        rule: m.rule,
        limit: m.limit,
        total: m.total,
        required: m.required,
        due_date: m.due_date,
        filed_at: m.filed_at,
        operations: m.operations.len() as i64,
    }))
}

/// Months (`YYYY-MM`) between two days with a crypto trade: the only ones worth computing.
fn months_with_crypto(conn: &Connection, from: NaiveDate, to: NaiveDate) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT substr(t.date, 1, 7) FROM trade t JOIN asset s ON s.id = t.asset_id
          WHERE s.class = 'crypto' AND t.date >= ?1 AND t.date <= ?2 ORDER BY 1",
    )?;
    let months = stmt
        .query_map(params![fmt_date(from), fmt_date(to)], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(months)
}

/// Puts the summary in the months of the year's tax data, adding the months that only have
/// operations to report (purchases abroad, with no sale to compute), in month order.
pub fn fill_year(
    conn: &Connection,
    member_id: Option<&str>,
    year: i32,
    months: &mut Vec<super::TaxMonth>,
) -> Result<()> {
    let (first, _) = month_bounds(year, 1);
    let (_, last) = month_bounds(year, 12);
    for key in months_with_crypto(conn, first, last)? {
        let Some(s) = summary(conn, member_id, &key)? else {
            continue;
        };
        match months.iter_mut().find(|m| m.month == key) {
            Some(m) => m.decripto = Some(s),
            None => {
                let mut m = engine::month_tax(conn, member_id, &key)?;
                m.decripto = Some(s);
                months.push(m);
            }
        }
    }
    months.sort_by(|a, b| a.month.cmp(&b.month));
    Ok(())
}

/// Closed months of the last year that have to be filed and are not marked as filed. The limit is per
/// person: when every account with operations says whose it is, each member is checked alone.
/// When some account has no owner, its operations belong to nobody's total, so the family's
/// total is checked instead: the reminder may be raised for a family whose members are each
/// under the limit, but never misses a month. A month marked as filed for the whole family
/// counts for every member.
pub fn pending(conn: &Connection, today: NaiveDate) -> Result<Vec<PendingMonth>> {
    if !crate::country::is_brazil(conn) {
        return Ok(vec![]);
    }
    let this_month = crate::time::month_of(today);
    let from = crate::time::month_of(crate::time::add_months(today, -PENDING_MONTHS));
    let (fy, fm) = parse_month(&from)?;
    let months = months_with_crypto(conn, month_bounds(fy, fm).0, today)?;
    let filed = filed_map(conn)?;
    let mut out = vec![];
    for m in months {
        // The month still open cannot be filed yet.
        if m >= this_month || filed.contains_key(&filed_key(None, &m)) {
            continue;
        }
        let family = month(conn, None, &m)?;
        if family.operations.is_empty() {
            continue;
        }
        let due_date = engine::darf_due_date(&m)?;
        let accounts: BTreeSet<&str> = family
            .operations
            .iter()
            .map(|o| o.account_id.as_str())
            .collect();
        let mut owners: BTreeMap<String, String> = BTreeMap::new();
        let mut unowned = false;
        for account in &accounts {
            let mut q = conn.prepare(
                "SELECT m.id, m.name FROM account_member am JOIN member m ON m.id = am.member_id
                  WHERE am.account_id = ?1",
            )?;
            let mut any = false;
            for row in q.query_map([account], |r| Ok((r.get(0)?, r.get(1)?)))? {
                let (id, name): (String, String) = row?;
                owners.insert(id, name);
                any = true;
            }
            unowned |= !any;
        }
        if owners.is_empty() || unowned {
            if family.required {
                out.push(PendingMonth {
                    month: m.clone(),
                    member_id: None,
                    member: None,
                    total: family.total,
                    limit: family.limit,
                    due_date,
                });
            }
            continue;
        }
        for (id, name) in owners {
            let own = month(conn, Some(&id), &m)?;
            if own.required && own.filed_at.is_none() {
                out.push(PendingMonth {
                    month: m.clone(),
                    member_id: Some(id),
                    member: Some(name),
                    total: own.total,
                    limit: own.limit,
                    due_date,
                });
            }
        }
    }
    Ok(out)
}

/// Checks the arguments of `tax.set_decripto_filed` and returns the day to record.
pub fn filed_day(a: &SetDecriptoFiledArgs) -> Result<Option<NaiveDate>> {
    parse_month(&a.month)?;
    if !a.filed {
        return Ok(None);
    }
    let day = match &a.filed_at {
        Some(d) => parse_date(d)?,
        None => crate::time::today_local(),
    };
    let (y, m) = parse_month(&a.month)?;
    if day < month_bounds(y, m).0 {
        return Err(Error::invalid(t("nucleo-impostos-decripto-erro-data")));
    }
    Ok(Some(day))
}

#[cfg(test)]
mod tests;
