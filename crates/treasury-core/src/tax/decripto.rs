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
mod tests {
    use rusqlite::params;
    use rust_decimal_macros::dec;

    use super::*;
    use crate::changes::{Author, record};
    use crate::storage::Db;
    use crate::vault::KDF_TEST;

    /// A vault with a Brazilian exchange (`br`), a foreign exchange in dollars (`ex`) and an own
    /// wallet in dollars (`wallet`), bitcoin and ether quoted in dollars, and the dollar at
    /// R$ 5.00 in the months used.
    fn db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
        record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
            crate::household::seed(tx, "Família", "BRL", &["Ana".into(), "Bruno".into()])?;
            for (id, name, currency) in [
                ("br", "Corretora Brasil", "BRL"),
                ("ex", "Corretora Exterior", "USD"),
                ("wallet", "Carteira própria", "USD"),
            ] {
                tx.execute(
                    "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at)
                     VALUES (?1, ?2, 'brokerage', ?3, '2024-01-01', 'x', 'x')",
                    params![id, name, currency],
                )?;
            }
            for (id, ticker) in [("btc", "BTC"), ("eth", "ETH")] {
                tx.execute(
                    "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at)
                     VALUES (?1, ?2, ?2, 'crypto', 'USD', 'x', 'x')",
                    params![id, ticker],
                )?;
            }
            for (i, date) in ["2026-05-01", "2026-08-01", "2026-09-01"].iter().enumerate() {
                tx.execute(
                    "INSERT INTO fx_rate (id, base, quote, date, rate, source, fetched_at, created_at, updated_at)
                     VALUES (?1, 'USD', 'BRL', ?2, '5', 'bcb_ptax_venda', 'x', 'x', 'x')",
                    params![format!("fx{i}"), date],
                )?;
            }
            Ok(())
        })
        .unwrap();
        engine::set_crypto_custody(db.conn(), "wallet", Some(CryptoPlace::SelfCustody)).unwrap();
        engine::set_crypto_custody(db.conn(), "ex", Some(CryptoPlace::Abroad)).unwrap();
        engine::set_crypto_custody(db.conn(), "br", Some(CryptoPlace::Brazil)).unwrap();
        (dir, db)
    }

    #[allow(clippy::too_many_arguments)]
    fn trade(
        db: &Db,
        id: &str,
        asset: &str,
        account: &str,
        date: &str,
        side: &str,
        quantity: &str,
        price: &str,
        kind: &str,
        link: Option<&str>,
    ) {
        let currency = if account == "br" { "BRL" } else { "USD" };
        db.conn()
            .execute(
                "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, fees, currency,
                                    kind, link_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?10, ?1, 'x')",
                params![id, asset, account, date, side, quantity, price, currency, kind, link],
            )
            .unwrap();
    }

    fn kinds(m: &DecriptoMonth) -> Vec<DecriptoKind> {
        m.operations.iter().map(|o| o.kind).collect()
    }

    #[test]
    fn the_rule_and_the_limit_follow_the_month() {
        assert_eq!(DecriptoRule::for_month("2019-07"), None);
        assert_eq!(
            DecriptoRule::for_month("2019-08"),
            Some(DecriptoRule::In1888)
        );
        assert_eq!(
            DecriptoRule::for_month("2026-06"),
            Some(DecriptoRule::In1888)
        );
        assert_eq!(
            DecriptoRule::for_month("2026-07"),
            Some(DecriptoRule::In2291)
        );
        assert_eq!(DecriptoRule::In1888.limit(), 3_000_000);
        assert_eq!(DecriptoRule::In2291.limit(), 3_500_000);
    }

    #[test]
    fn only_the_accounts_outside_a_brazilian_provider_are_listed() {
        let (_d, db) = db();
        // R$ 100,000 at the Brazilian exchange: the provider reports it.
        trade(
            &db,
            "t1",
            "btc",
            "br",
            "2026-08-03",
            "buy",
            "0.2",
            "500000",
            "trade",
            None,
        );
        // US$ 4,000 abroad and US$ 2,000 in the own wallet, with a fee of US$ 10.
        trade(
            &db,
            "t2",
            "btc",
            "ex",
            "2026-08-04",
            "buy",
            "0.04",
            "100000",
            "trade",
            None,
        );
        trade(
            &db,
            "t3",
            "eth",
            "wallet",
            "2026-08-05",
            "sell",
            "0.5",
            "4000",
            "trade",
            None,
        );
        db.conn()
            .execute("UPDATE trade SET fees = 1000 WHERE id = 't3'", [])
            .unwrap();
        let m = month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(kinds(&m), [DecriptoKind::Purchase, DecriptoKind::Sale]);
        assert_eq!(m.operations[0].value, 2_000_000);
        assert_eq!(m.operations[0].place, CryptoPlace::Abroad);
        assert_eq!(m.operations[1].value, 1_000_000);
        assert_eq!(m.operations[1].fees, 5_000);
        assert_eq!(m.operations[1].place, CryptoPlace::SelfCustody);
        assert_eq!(m.operations[1].kind_label, "Venda");
        assert_eq!(m.total, 3_000_000);
        assert_eq!(m.rule, Some(DecriptoRule::In2291));
        assert_eq!(m.limit, 3_500_000);
        assert!(!m.required, "R$ 30,000 is under the R$ 35,000 limit");
        assert_eq!(m.due_date, "2026-09-30");
        assert!(m.unconfirmed_accounts.is_empty());
        assert!(!m.incomplete);
    }

    #[test]
    fn the_same_total_is_required_under_the_older_limit() {
        let (_d, db) = db();
        // US$ 6,200 × 5 = R$ 31,000: above R$ 30,000 (May 2026), under R$ 35,000 (August).
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-05-05",
            "buy",
            "0.062",
            "100000",
            "trade",
            None,
        );
        trade(
            &db,
            "t2",
            "btc",
            "ex",
            "2026-08-05",
            "buy",
            "0.062",
            "100000",
            "trade",
            None,
        );
        let may = month(db.conn(), None, "2026-05").unwrap();
        assert_eq!(
            (may.rule, may.total),
            (Some(DecriptoRule::In1888), 3_100_000)
        );
        assert!(may.required);
        let august = month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(august.total, 3_100_000);
        assert!(!august.required);
    }

    #[test]
    fn a_swap_is_one_operation_with_its_value_counted_once() {
        let (_d, db) = db();
        // 0.1 BTC (US$ 10,000) for 2.5 ETH, in the wallet.
        trade(
            &db,
            "s1",
            "btc",
            "wallet",
            "2026-08-10",
            "sell",
            "0.1",
            "100000",
            "swap",
            Some("l1"),
        );
        trade(
            &db,
            "s2",
            "eth",
            "wallet",
            "2026-08-10",
            "buy",
            "2.5",
            "4000",
            "swap",
            Some("l1"),
        );
        let m = month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(kinds(&m), [DecriptoKind::Swap]);
        let op = &m.operations[0];
        assert_eq!(op.trade_id, "s1");
        assert_eq!(
            (op.ticker.as_deref(), op.quantity.as_str()),
            (Some("BTC"), "0.1")
        );
        assert_eq!(op.received_ticker.as_deref(), Some("ETH"));
        assert_eq!(op.received_quantity.as_deref(), Some("2.5"));
        assert_eq!(op.value, 5_000_000);
        assert_eq!(m.total, 5_000_000);
        assert!(m.required);
    }

    #[test]
    fn a_transfer_is_typed_by_the_other_side_and_listed_once() {
        let (_d, db) = db();
        db.conn()
            .execute(
                "INSERT INTO price (asset_id, date, close, source, fetched_at)
                 VALUES ('btc', '2026-08-11', '100000', 't', 'x')",
                [],
            )
            .unwrap();
        // Brazilian exchange → own wallet: only the leg received is the person's to report. The
        // rows carry the cost (R$ 300,000 and US$ 60,000 a coin); the value is the market's.
        trade(
            &db,
            "a1",
            "btc",
            "br",
            "2026-08-12",
            "sell",
            "0.01",
            "300000",
            "transfer",
            Some("a"),
        );
        trade(
            &db,
            "a2",
            "btc",
            "wallet",
            "2026-08-12",
            "buy",
            "0.01",
            "60000",
            "transfer",
            Some("a"),
        );
        // Own wallet → foreign exchange: both sides are the person's, one line from the leg sent.
        trade(
            &db,
            "b1",
            "btc",
            "wallet",
            "2026-08-13",
            "sell",
            "0.02",
            "60000",
            "transfer",
            Some("b"),
        );
        trade(
            &db,
            "b2",
            "btc",
            "ex",
            "2026-08-13",
            "buy",
            "0.0199",
            "60000",
            "transfer",
            Some("b"),
        );
        // Foreign exchange → own wallet.
        trade(
            &db,
            "c1",
            "btc",
            "ex",
            "2026-08-14",
            "sell",
            "0.005",
            "60000",
            "transfer",
            Some("c"),
        );
        trade(
            &db,
            "c2",
            "btc",
            "wallet",
            "2026-08-14",
            "buy",
            "0.005",
            "60000",
            "transfer",
            Some("c"),
        );
        // A transfer with no other side recorded.
        trade(
            &db,
            "d1",
            "btc",
            "wallet",
            "2026-08-15",
            "sell",
            "0.001",
            "60000",
            "transfer",
            None,
        );
        let m = month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(
            kinds(&m),
            [
                DecriptoKind::TransferFromProvider,
                DecriptoKind::TransferToProvider,
                DecriptoKind::TransferToOwnWallet,
                DecriptoKind::TransferSent,
            ]
        );
        assert_eq!(
            m.operations[0].counterpart.as_deref(),
            Some("Corretora Brasil")
        );
        // 0.01 BTC × US$ 100,000 × 5.
        assert_eq!(m.operations[0].value, 500_000);
        assert_eq!(m.operations[1].trade_id, "b1");
        assert_eq!(m.operations[1].quantity, "0.02");
        assert_eq!(m.operations[1].value, 1_000_000);
        assert_eq!(
            m.operations[2].counterpart.as_deref(),
            Some("Carteira própria")
        );
        assert_eq!(m.operations[3].counterpart, None);
    }

    #[test]
    fn receipts_keep_their_type_and_adjustments_stay_out() {
        let (_d, db) = db();
        for (id, kind) in [
            ("r1", "staking"),
            ("r2", "airdrop"),
            ("r3", "mining"),
            ("r4", "reward"),
        ] {
            trade(
                &db,
                id,
                "eth",
                "wallet",
                "2026-08-20",
                "buy",
                "0.1234567890123",
                "4000",
                kind,
                None,
            );
        }
        trade(
            &db,
            "adj",
            "eth",
            "wallet",
            "2026-08-21",
            "buy",
            "1",
            "4000",
            "trade",
            None,
        );
        db.conn()
            .execute(
                "UPDATE trade SET external_id = 'ajuste:adj' WHERE id = 'adj'",
                [],
            )
            .unwrap();
        let m = month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(
            kinds(&m),
            [
                DecriptoKind::Staking,
                DecriptoKind::Airdrop,
                DecriptoKind::Mining,
                DecriptoKind::OtherReceipt,
            ]
        );
        // Ten decimal places.
        assert_eq!(m.operations[0].quantity, "0.123456789");
        assert_eq!(quantity_text(dec!(1.00000000005)), "1.0000000001");
    }

    #[test]
    fn a_missing_rate_marks_the_month_as_incomplete() {
        let (_d, db) = db();
        // Before the first rate on record.
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-04-10",
            "buy",
            "0.1",
            "100000",
            "trade",
            None,
        );
        let m = month(db.conn(), None, "2026-04").unwrap();
        assert!(m.operations[0].missing_value);
        assert_eq!(m.total, 0);
        assert!(m.incomplete);
        // The rate recorded on the trade is enough.
        db.conn()
            .execute("UPDATE trade SET fx_rate = '5.2' WHERE id = 't1'", [])
            .unwrap();
        let m = month(db.conn(), None, "2026-04").unwrap();
        assert_eq!(m.operations[0].value, 5_200_000);
        assert!(!m.incomplete);
    }

    #[test]
    fn a_guessed_place_is_listed_and_flagged() {
        let (_d, db) = db();
        engine::set_crypto_custody(db.conn(), "ex", None).unwrap();
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-08-04",
            "buy",
            "0.04",
            "100000",
            "trade",
            None,
        );
        let m = month(db.conn(), None, "2026-08").unwrap();
        // A dollar account is guessed as abroad until the person answers.
        assert_eq!(m.operations.len(), 1);
        assert_eq!(m.unconfirmed_accounts, ["Corretora Exterior"]);
    }

    #[test]
    fn the_member_filter_and_the_filed_mark() {
        let (_d, db) = db();
        let members: Vec<String> = db
            .conn()
            .prepare("SELECT id FROM member ORDER BY sort_order, name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let (ana, bruno) = (members[0].as_str(), members[1].as_str());
        for (account, member) in [("ex", ana), ("wallet", bruno)] {
            db.conn()
                .execute(
                    "INSERT INTO account_member (account_id, member_id) VALUES (?1, ?2)",
                    params![account, member],
                )
                .unwrap();
        }
        // Ana: R$ 40,000 abroad. Bruno: R$ 20,000 in his wallet.
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-08-04",
            "buy",
            "0.08",
            "100000",
            "trade",
            None,
        );
        trade(
            &db,
            "t2",
            "btc",
            "wallet",
            "2026-08-05",
            "buy",
            "0.04",
            "100000",
            "trade",
            None,
        );
        let of = |member| month(db.conn(), member, "2026-08").unwrap();
        assert_eq!((of(None).total, of(None).required), (6_000_000, true));
        assert_eq!(
            (of(Some(ana)).total, of(Some(ana)).required),
            (4_000_000, true)
        );
        assert_eq!(
            (of(Some(bruno)).total, of(Some(bruno)).required),
            (2_000_000, false)
        );
        assert_eq!(
            summary(db.conn(), Some(ana), "2026-08")
                .unwrap()
                .unwrap()
                .operations,
            1
        );
        assert_eq!(summary(db.conn(), None, "2026-07").unwrap(), None);

        // Only Ana is over the limit, so only she has a month to file.
        let today = parse_date("2026-09-10").unwrap();
        let open = pending(db.conn(), today).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].month, "2026-08");
        assert_eq!(open[0].member_id.as_deref(), Some(ana));
        assert_eq!(open[0].member.as_deref(), Some("Ana"));
        assert_eq!(open[0].total, 4_000_000);
        assert_eq!(fmt_date(open[0].due_date), "2026-09-30");

        let day = parse_date("2026-09-12").unwrap();
        set_filed(db.conn(), Some(ana), "2026-08", Some(day)).unwrap();
        assert_eq!(of(Some(ana)).filed_at.as_deref(), Some("2026-09-12"));
        assert_eq!(of(None).filed_at, None);
        assert!(pending(db.conn(), today).unwrap().is_empty());
        set_filed(db.conn(), Some(ana), "2026-08", None).unwrap();
        assert_eq!(pending(db.conn(), today).unwrap().len(), 1);
        // Filed for the whole family: no member is asked again.
        set_filed(db.conn(), None, "2026-08", Some(day)).unwrap();
        assert!(pending(db.conn(), today).unwrap().is_empty());
    }

    /// Operations in an account with no owner are in nobody's total: the reminder then looks
    /// at the family's total, so the month is not missed.
    #[test]
    fn an_account_with_no_owner_puts_the_reminder_on_the_family() {
        let (_d, db) = db();
        let ana: String = db
            .conn()
            .query_row(
                "SELECT id FROM member ORDER BY sort_order, name LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        db.conn()
            .execute(
                "INSERT INTO account_member (account_id, member_id) VALUES ('ex', ?1)",
                params![ana],
            )
            .unwrap();
        // Ana: R$ 10,000 abroad. The wallet, with no owner: R$ 40,000.
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-08-04",
            "buy",
            "0.02",
            "100000",
            "trade",
            None,
        );
        trade(
            &db,
            "t2",
            "btc",
            "wallet",
            "2026-08-05",
            "buy",
            "0.08",
            "100000",
            "trade",
            None,
        );
        assert!(!month(db.conn(), Some(&ana), "2026-08").unwrap().required);
        assert!(month(db.conn(), None, "2026-08").unwrap().required);
        let today = parse_date("2026-09-10").unwrap();
        let open = pending(db.conn(), today).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].member_id, None);
        assert_eq!((open[0].total, open[0].limit), (5_000_000, 3_500_000));
        // Ana's own mark does not cover the wallet; the family's does.
        let day = parse_date("2026-09-12").unwrap();
        set_filed(db.conn(), Some(&ana), "2026-08", Some(day)).unwrap();
        assert_eq!(pending(db.conn(), today).unwrap().len(), 1);
        set_filed(db.conn(), None, "2026-08", Some(day)).unwrap();
        assert!(pending(db.conn(), today).unwrap().is_empty());
    }

    /// A transfer is valued by the day's quote. With a quote and no exchange rate for it, the
    /// line has no value: the cost on the row must not pass for the market value.
    #[test]
    fn a_transfer_with_a_quote_and_no_exchange_rate_has_no_value() {
        let (_d, db) = db();
        // A token quoted in euros (no euro rate in the vault), moved between dollar accounts.
        db.conn()
            .execute_batch(
                "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at)
                 VALUES ('eurt', 'EURT', 'EURT', 'crypto', 'EUR', 'x', 'x');
                 INSERT INTO price (asset_id, date, close, source, fetched_at)
                 VALUES ('eurt', '2026-08-10', '2', 'manual', 'x'),
                        ('btc', '2026-04-10', '90000', 'manual', 'x');",
            )
            .unwrap();
        trade(
            &db,
            "x1",
            "eurt",
            "ex",
            "2026-08-10",
            "sell",
            "1000",
            "1.5",
            "transfer",
            Some("L1"),
        );
        trade(
            &db,
            "x2",
            "eurt",
            "wallet",
            "2026-08-10",
            "buy",
            "1000",
            "1.5",
            "transfer",
            Some("L1"),
        );
        let m = month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(kinds(&m), [DecriptoKind::TransferToOwnWallet]);
        assert!(m.operations[0].missing_value);
        assert_eq!((m.operations[0].value, m.total), (0, 0));
        assert!(m.incomplete);
        // With the euro's rate: 1,000 × € 2.00 × R$ 6.00.
        db.conn()
            .execute(
                "INSERT INTO fx_rate (id, base, quote, date, rate, source, fetched_at, created_at, updated_at)
                 VALUES ('eur', 'EUR', 'BRL', '2026-08-01', '6', 'bcb_ptax_venda', 'x', 'x', 'x')",
                [],
            )
            .unwrap();
        let m = month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(m.operations[0].value, 1_200_000);
        assert!(!m.incomplete);

        // Same currency as the row and no rate for the day (April 2026): the rate recorded on
        // the row values the quote; without it, the line has no value.
        trade(
            &db,
            "y1",
            "btc",
            "ex",
            "2026-04-10",
            "sell",
            "0.1",
            "60000",
            "transfer",
            Some("L2"),
        );
        trade(
            &db,
            "y2",
            "btc",
            "wallet",
            "2026-04-10",
            "buy",
            "0.1",
            "60000",
            "transfer",
            Some("L2"),
        );
        let m = month(db.conn(), None, "2026-04").unwrap();
        assert!(m.operations[0].missing_value && m.incomplete);
        db.conn()
            .execute("UPDATE trade SET fx_rate = '5.2' WHERE id = 'y1'", [])
            .unwrap();
        let m = month(db.conn(), None, "2026-04").unwrap();
        // 0.1 × US$ 90,000 (the quote, not the US$ 60,000 of cost) × R$ 5.20.
        assert_eq!(m.operations[0].value, 4_680_000);
        assert!(!m.incomplete);
    }

    /// Fees that cannot be converted are unknown, not zero: the line and the month are marked
    /// as incomplete even when the value itself is known.
    #[test]
    fn fees_with_no_exchange_rate_leave_the_line_incomplete() {
        let (_d, db) = db();
        // A token quoted in reais, moved between dollar accounts in a month with no dollar rate.
        db.conn()
            .execute_batch(
                "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at)
                 VALUES ('brz', 'BRZ', 'BRZ', 'crypto', 'BRL', 'x', 'x');
                 INSERT INTO price (asset_id, date, close, source, fetched_at)
                 VALUES ('brz', '2026-04-10', '1', 'manual', 'x');",
            )
            .unwrap();
        trade(
            &db,
            "x1",
            "brz",
            "ex",
            "2026-04-10",
            "sell",
            "5000",
            "0.2",
            "transfer",
            Some("L1"),
        );
        trade(
            &db,
            "x2",
            "brz",
            "wallet",
            "2026-04-10",
            "buy",
            "5000",
            "0.2",
            "transfer",
            Some("L1"),
        );
        db.conn()
            .execute("UPDATE trade SET fees = 1000 WHERE id = 'x1'", [])
            .unwrap();
        let m = month(db.conn(), None, "2026-04").unwrap();
        let op = &m.operations[0];
        assert_eq!((op.value, op.fees), (500_000, 0));
        assert!(
            op.missing_value,
            "the fee of US$ 10 has no rate to convert it"
        );
        assert!(m.incomplete);
        // With the rate on the row: US$ 10 × R$ 5.20.
        db.conn()
            .execute("UPDATE trade SET fx_rate = '5.2' WHERE id = 'x1'", [])
            .unwrap();
        let m = month(db.conn(), None, "2026-04").unwrap();
        assert_eq!(
            (m.operations[0].value, m.operations[0].fees),
            (500_000, 5_200)
        );
        assert!(!m.operations[0].missing_value && !m.incomplete);
    }

    #[test]
    fn the_year_report_carries_the_summary_and_the_months_with_only_operations() {
        let (_d, db) = db();
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-08-04",
            "buy",
            "0.08",
            "100000",
            "trade",
            None,
        );
        // At the Brazilian exchange: nothing for the person to report.
        trade(
            &db,
            "t2",
            "btc",
            "br",
            "2026-09-04",
            "buy",
            "0.01",
            "500000",
            "trade",
            None,
        );
        let year = engine::year(db.conn(), None, 2026).unwrap();
        let months: Vec<&str> = year.months.iter().map(|m| m.month.as_str()).collect();
        assert_eq!(months, ["2026-08"]);
        let d = year.months[0].decripto.clone().unwrap();
        assert_eq!((d.total, d.required, d.operations), (4_000_000, true, 1));
        assert_eq!(year.months[0].status, super::super::MonthStatus::NoActivity);
        let m = engine::month(db.conn(), None, "2026-08").unwrap();
        assert_eq!(m.decripto, Some(d));
        assert_eq!(
            engine::month(db.conn(), None, "2026-09").unwrap().decripto,
            None
        );
    }

    #[test]
    fn pending_without_owners_uses_the_family_total_and_only_in_brazil() {
        let (_d, db) = db();
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-08-04",
            "buy",
            "0.08",
            "100000",
            "trade",
            None,
        );
        // More than a year back: out of the list.
        trade(
            &db,
            "t0",
            "btc",
            "ex",
            "2025-05-04",
            "buy",
            "0.08",
            "100000",
            "trade",
            None,
        );
        let today = parse_date("2026-09-10").unwrap();
        let open = pending(db.conn(), today).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(
            (open[0].member_id.clone(), open[0].total),
            (None, 4_000_000)
        );
        db.conn()
            .execute("UPDATE household SET country = 'PT'", [])
            .unwrap();
        assert!(pending(db.conn(), today).unwrap().is_empty());
    }

    #[test]
    fn a_month_to_file_is_in_the_attention_list_until_it_is_marked() {
        let (_d, db) = db();
        trade(
            &db,
            "t1",
            "btc",
            "ex",
            "2026-08-04",
            "buy",
            "0.08",
            "100000",
            "trade",
            None,
        );
        let item = |today: &str| {
            crate::attention::list(db.conn(), parse_date(today).unwrap())
                .unwrap()
                .items
                .into_iter()
                .find(|i| i.kind == "decripto")
        };
        // The month still open is not asked for.
        assert!(item("2026-08-20").is_none());
        let i = item("2026-09-10").unwrap();
        assert_eq!(i.id, "todo:decripto:2026-08");
        assert_eq!(i.title, "DeCripto de agosto de 2026 a entregar");
        assert!(i.body.contains("R$ 40.000,00"), "{}", i.body);
        assert!(i.body.contains("R$ 35.000,00"), "{}", i.body);
        assert!(i.body.contains("até 30/09/2026"), "{}", i.body);
        assert_eq!(
            i.route.as_deref(),
            Some("/relatorios?v=ir&ano=2026&mes=2026-08")
        );
        assert_eq!(i.date.as_deref(), Some("2026-09-30"));
        // After the deadline the text says so.
        assert!(item("2026-10-05").unwrap().body.contains("era 30/09/2026"));
        let day = parse_date("2026-10-06").unwrap();
        set_filed(db.conn(), None, "2026-08", Some(day)).unwrap();
        assert!(item("2026-10-07").is_none());
    }

    #[test]
    fn the_commands_list_the_month_and_keep_the_filed_mark() {
        use crate::api::Api;
        use crate::paths::TreasuryPaths;
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let api =
            Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
                .unwrap();
        api.call(
            "vault.create",
            json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
        )
        .unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let acc = id(api
            .call(
                "accounts.create",
                json!({"name": "Carteira própria", "kind": "brokerage"}),
            )
            .unwrap());
        let btc = id(api
            .call(
                "assets.create",
                json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "currency": "BRL"}),
            )
            .unwrap());
        api.call(
            "portfolio.create_trade",
            json!({"asset_id": btc, "account_id": acc, "date": "2026-08-10", "side": "buy",
                   "quantity": "0.1", "price": "400000", "cash_movement": false}),
        )
        .unwrap();
        // An account in reais is guessed as Brazil: nothing for the person to report.
        let m = api
            .call("tax.decripto", json!({"month": "2026-08"}))
            .unwrap();
        assert_eq!(m["operations"].as_array().unwrap().len(), 0);
        api.call(
            "tax.set_crypto_custody",
            json!({"account_id": acc, "place": "self_custody"}),
        )
        .unwrap();
        let m = api
            .call("tax.decripto", json!({"month": "2026-08"}))
            .unwrap();
        assert_eq!(m["operations"][0]["kind"], "purchase");
        assert_eq!(m["operations"][0]["place"], "self_custody");
        assert_eq!(
            (m["total"].as_i64(), m["rule"].as_str()),
            (Some(4_000_000), Some("in2291"))
        );
        assert_eq!(m["required"], true);
        let tax = api.call("tax.month", json!({"month": "2026-08"})).unwrap();
        assert_eq!(tax["decripto"]["operations"], 1);

        let filed = api
            .call(
                "tax.set_decripto_filed",
                json!({"month": "2026-08", "filed": true, "filed_at": "2026-09-15"}),
            )
            .unwrap();
        assert_eq!(filed["filed_at"], "2026-09-15");
        assert!(
            api.call(
                "tax.set_decripto_filed",
                json!({"month": "2026-08", "filed": true, "filed_at": "2026-07-01"}),
            )
            .is_err()
        );
        let back = api
            .call(
                "tax.set_decripto_filed",
                json!({"month": "2026-08", "filed": false}),
            )
            .unwrap();
        assert_eq!(back["filed_at"], serde_json::Value::Null);
    }

    #[test]
    fn the_filed_day_cannot_be_before_the_month() {
        let args = |filed, filed_at: Option<&str>| SetDecriptoFiledArgs {
            month: "2026-08".into(),
            member_id: None,
            filed,
            filed_at: filed_at.map(String::from),
        };
        assert_eq!(filed_day(&args(false, None)).unwrap(), None);
        assert_eq!(
            filed_day(&args(true, Some("2026-09-12"))).unwrap(),
            Some(parse_date("2026-09-12").unwrap())
        );
        assert!(filed_day(&args(true, Some("2026-07-31"))).is_err());
        assert!(
            filed_day(&SetDecriptoFiledArgs {
                month: "2026-13".into(),
                ..args(true, None)
            })
            .is_err()
        );
    }
}
