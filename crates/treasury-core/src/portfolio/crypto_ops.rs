//! Crypto operations that are not a plain purchase or sale (docs/brazil/crypto.md): a swap of
//! one crypto for another, a transfer between accounts and a quantity received without a
//! purchase (staking, airdrop, mining). Each one is written as ordinary trade rows marked with
//! the operation (`trade.kind`) and tied by `trade.link_id`, so the position, the cost and the
//! returns come from the same replay as every other trade:
//!
//! - **Swap**: a sell leg and a buy leg at the same market value, with no cash. The sell leg is
//!   a disposal like any sale (Perguntas e Respostas IRPF 2026, question 653).
//! - **Transfer**: a sell leg in the account the position leaves and a buy leg in the account it
//!   enters, both at the cost carried over. The replay realizes nothing on them
//!   (`engine::replay_observed`), and they never show as a sale.
//! - **Received quantity**: a buy leg at the market value of the day, which becomes its cost,
//!   paired with an income event of the same value. For the returns the two cancel as flows, so
//!   the quantity counts as return, not as a contribution.

use rusqlite::{Connection, Transaction, params};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::records::{self, dec, from_minor, to_minor};
use super::{IncomeInput, IncomeKind, IncomeStatus, TradeInput, TradeKind, TradeSide};
use crate::assets::{Asset, AssetClass};
use crate::error::{Error, Result};
use crate::i18n::{self, t, t_args};
use crate::ids::Id;
use crate::time::{fmt_date, parse_record_date};

/// `income_event.source` of the income that pairs with a received quantity.
pub const REWARD_SOURCE: &str = "reward";

/// Oldest quote, in days before the operation, the default value of a swap or of a received
/// quantity may come from. Past it the value has to be given: the operation is taxed by it.
pub const MAX_QUOTE_AGE_DAYS: i64 = 3;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CryptoSwapInput {
    /// Account (exchange or wallet) where the swap happened.
    pub account_id: Id,
    pub date: String,
    /// The crypto given.
    pub from_asset_id: Id,
    pub from_quantity: String,
    /// The crypto received.
    pub to_asset_id: Id,
    pub to_quantity: String,
    /// Market value of what was exchanged on that day, in the family's base currency (smallest
    /// unit). Default: the app's quote of the crypto given (or of the one received) at the
    /// day's exchange rate.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub value: Option<i64>,
    /// Fee charged in money, in the base currency (smallest unit); it reduces what the sale
    /// leg yields. A fee taken in crypto is already in the quantities.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub fees: Option<i64>,
    #[serde(default)]
    #[ts(optional)]
    pub notes: Option<String>,
    /// Editing: a trade of the operation this one replaces (deleted first, in the same change).
    #[serde(default)]
    #[ts(optional)]
    pub replace_id: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CryptoTransferInput {
    pub asset_id: Id,
    pub from_account_id: Id,
    pub to_account_id: Id,
    pub date: String,
    /// Quantity that left the origin account.
    pub quantity: String,
    /// Quantity that arrived, when the network fee was taken from it (default: the same).
    #[serde(default)]
    #[ts(optional)]
    pub received_quantity: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub notes: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub replace_id: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CryptoRewardInput {
    pub asset_id: Id,
    pub account_id: Id,
    pub date: String,
    pub quantity: String,
    /// `staking`, `airdrop`, `mining` or `reward`.
    pub kind: TradeKind,
    /// Market value of the quantity on that day, in the family's base currency (smallest unit).
    /// Default: the app's quote at the day's exchange rate.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub value: Option<i64>,
    #[serde(default)]
    #[ts(optional)]
    pub notes: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub replace_id: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CryptoValueArgs {
    pub asset_id: Id,
    pub quantity: String,
    pub date: String,
}

/// Market value of a quantity of an asset on a date, by the app's quote.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CryptoValue {
    /// In the family's base currency (smallest unit); `None` without a quote or exchange rate.
    #[ts(type = "number | null")]
    pub value: Option<i64>,
    pub currency: String,
    /// Date of the quote used (the latest up to the date asked).
    pub price_date: Option<String>,
    /// The quote is from an earlier day.
    pub stale: bool,
}

fn crypto(conn: &Connection, id: &str) -> Result<Asset> {
    let a = crate::assets::get(conn, id)?;
    if a.class != AssetClass::Crypto {
        return Err(Error::invalid(t("nucleo-carteira-erro-cripto-so")));
    }
    Ok(a)
}

fn positive(s: &str) -> Result<Decimal> {
    let q = dec(s, "nucleo-carteira-campo-quantidade")?;
    if q <= Decimal::ZERO {
        return Err(Error::invalid(t("nucleo-carteira-erro-quantidade")));
    }
    Ok(q)
}

fn label(a: &Asset) -> String {
    a.ticker.clone().unwrap_or_else(|| a.name.clone())
}

/// Exchange rate of the asset's currency to the base currency on the date (1 when they are
/// the same).
fn fx_on(conn: &Connection, a: &Asset, date: chrono::NaiveDate) -> Result<Decimal> {
    super::engine::fx_to_base(conn, &a.currency, date)?
        .map(|(r, _)| r)
        .filter(|r| *r > Decimal::ZERO)
        .ok_or_else(|| {
            Error::invalid(t_args(
                "nucleo-carteira-aviso-sem-cambio",
                &i18n::args(&[
                    ("moeda", a.currency.clone().into()),
                    (
                        "base",
                        crate::household::base_currency(conn)
                            .unwrap_or_default()
                            .into(),
                    ),
                    ("data", fmt_date(date).into()),
                ]),
            ))
        })
}

/// Market value of `quantity` of the asset on the date, by the app's quote and exchange rate.
pub fn market_value(conn: &Connection, a: &CryptoValueArgs) -> Result<CryptoValue> {
    let asset = crate::assets::get(conn, &a.asset_id)?;
    let qty = positive(&a.quantity)?;
    let date = parse_record_date(&a.date)?;
    let base = crate::household::base_currency(conn)?;
    let quote = crate::market::close_on(conn, &asset.id, date)?;
    let fx = super::engine::fx_to_base(conn, &asset.currency, date)?.map(|(r, _)| r);
    let value = match (&quote, fx) {
        (Some((price, _)), Some(fx)) => Some(to_minor(qty * price * fx, &base)),
        _ => None,
    };
    Ok(CryptoValue {
        value,
        currency: base,
        stale: quote.as_ref().is_some_and(|(_, p)| p.stale),
        price_date: quote.map(|(_, p)| p.date),
    })
}

/// The value given, or the market value by the quote of the first asset that has one.
fn value_or_quote(
    conn: &Connection,
    given: Option<i64>,
    date: &str,
    candidates: &[(&Asset, Decimal)],
) -> Result<Decimal> {
    let base = crate::household::base_currency(conn)?;
    if let Some(v) = given {
        if v <= 0 {
            return Err(Error::invalid(t("nucleo-carteira-erro-valor-positivo")));
        }
        return Ok(from_minor(v, &base));
    }
    let day = parse_record_date(date)?;
    // The quote found is older than the limit: (asset, date of the quote).
    let mut stale: Option<(String, String)> = None;
    for (asset, qty) in candidates {
        let v = market_value(
            conn,
            &CryptoValueArgs {
                asset_id: asset.id.clone(),
                quantity: qty.normalize().to_string(),
                date: date.to_string(),
            },
        )?;
        let Some(value) = v.value.filter(|v| *v > 0) else {
            continue;
        };
        // A taxable value must not come from an old price: the latest close stands in for a
        // day or two without a collection, not for weeks.
        let quoted = v
            .price_date
            .as_deref()
            .and_then(|d| crate::time::parse_date(d).ok());
        if quoted.is_some_and(|q| (day - q).num_days() > MAX_QUOTE_AGE_DAYS) {
            stale.get_or_insert((label(asset), v.price_date.unwrap_or_default()));
            continue;
        }
        return Ok(from_minor(value, &base));
    }
    if let Some((asset, quoted)) = stale {
        return Err(Error::invalid(t_args(
            "nucleo-carteira-erro-valor-cotacao-antiga",
            &i18n::args(&[
                ("ativo", asset.into()),
                ("cotacao", quoted.into()),
                ("data", date.to_string().into()),
            ]),
        )));
    }
    Err(Error::invalid(t_args(
        "nucleo-carteira-erro-valor-mercado",
        &i18n::args(&[
            (
                "ativo",
                candidates
                    .first()
                    .map(|(a, _)| label(a))
                    .unwrap_or_default()
                    .into(),
            ),
            ("data", date.to_string().into()),
        ]),
    )))
}

/// Editing: deletes the operation being replaced and returns where its rows sat in their day,
/// so the rows recorded in its place keep the order the replay reads them in (a purchase, a
/// swap or a transfer of the same day must not change places because one of them was edited).
fn replace(tx: &Transaction<'_>, old: Option<&str>) -> Result<Vec<(TradeSide, records::Place)>> {
    let Some(old) = old else {
        return Ok(vec![]);
    };
    let places = records::places_of_operation(tx, old)?;
    records::delete_trade(tx, old)?;
    Ok(places)
}

fn mark(tx: &Transaction<'_>, id: &str, kind: TradeKind, link: &str) -> Result<()> {
    tx.execute(
        "UPDATE trade SET kind = ?2, link_id = ?3 WHERE id = ?1",
        params![id, kind.as_str(), link],
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn leg(
    tx: &Transaction<'_>,
    asset: &Asset,
    account_id: &str,
    date: &str,
    side: TradeSide,
    qty: Decimal,
    price: Decimal,
    fees: i64,
    fx: Option<Decimal>,
    notes: &Option<String>,
) -> Result<Id> {
    records::create_trade(
        tx,
        &TradeInput {
            asset_id: asset.id.clone(),
            account_id: account_id.to_string(),
            date: date.to_string(),
            side,
            quantity: qty.normalize().to_string(),
            price: price.normalize().to_string(),
            fees: Some(fees),
            taxes: Some(0),
            fx_rate: fx.map(|f| f.normalize().to_string()),
            day_trade: None,
            note_number: None,
            notes: notes.clone(),
            cash_movement: Some(false),
            external_id: None,
        },
    )
}

/// The stored exchange rate of a leg: none when the asset is quoted in the base currency.
fn stored_fx(conn: &Connection, a: &Asset, fx: Decimal) -> Result<Option<Decimal>> {
    Ok((a.currency != crate::household::base_currency(conn)?).then_some(fx))
}

/// Swap of one crypto for another. Returns the id of the sell leg.
pub fn swap(tx: &Transaction<'_>, s: &CryptoSwapInput) -> Result<Id> {
    let date = parse_record_date(&s.date)?;
    let from = crypto(tx, &s.from_asset_id)?;
    let to = crypto(tx, &s.to_asset_id)?;
    if from.id == to.id {
        return Err(Error::invalid(t("nucleo-carteira-erro-troca-mesmo-ativo")));
    }
    let (q_from, q_to) = (positive(&s.from_quantity)?, positive(&s.to_quantity)?);
    let places = replace(tx, s.replace_id.as_deref())?;
    let value = value_or_quote(tx, s.value, &s.date, &[(&from, q_from), (&to, q_to)])?;
    let (fx_from, fx_to) = (fx_on(tx, &from, date)?, fx_on(tx, &to, date)?);
    let fees = s.fees.unwrap_or(0);
    if fees < 0 {
        return Err(Error::invalid(t("nucleo-carteira-erro-custos")));
    }
    let base = crate::household::base_currency(tx)?;
    let fees_from = to_minor(from_minor(fees, &base) / fx_from, &from.currency);
    let sell = leg(
        tx,
        &from,
        &s.account_id,
        &s.date,
        TradeSide::Sell,
        q_from,
        value / fx_from / q_from,
        fees_from,
        stored_fx(tx, &from, fx_from)?,
        &s.notes,
    )?;
    let buy = leg(
        tx,
        &to,
        &s.account_id,
        &s.date,
        TradeSide::Buy,
        q_to,
        value / fx_to / q_to,
        0,
        stored_fx(tx, &to, fx_to)?,
        &s.notes,
    )?;
    let link = crate::ids::new_id();
    mark(tx, &sell, TradeKind::Swap, &link)?;
    mark(tx, &buy, TradeKind::Swap, &link)?;
    records::keep_place_of_side(tx, &sell, TradeSide::Sell, &places)?;
    records::keep_place_of_side(tx, &buy, TradeSide::Buy, &places)?;
    Ok(sell)
}

/// Transfer of a crypto between two accounts. Returns the id of the exit leg.
pub fn transfer(tx: &Transaction<'_>, s: &CryptoTransferInput) -> Result<Id> {
    let date = parse_record_date(&s.date)?;
    let asset = crypto(tx, &s.asset_id)?;
    if s.from_account_id == s.to_account_id {
        return Err(Error::invalid(t(
            "nucleo-carteira-erro-transferencia-mesma-conta",
        )));
    }
    crate::accounts::currency_and_kind(tx, &s.to_account_id)?;
    let sent = positive(&s.quantity)?;
    let received = match &s.received_quantity {
        Some(q) => positive(q)?,
        None => sent,
    };
    if received > sent {
        return Err(Error::invalid(t(
            "nucleo-carteira-erro-transferencia-recebida",
        )));
    }
    let places = replace(tx, s.replace_id.as_deref())?;
    // The cost that goes along: the origin account's average cost on the date. The replay
    // recomputes it whenever it sees both legs; the prices recorded here serve the books that
    // see only one of them, and keep the two legs at the same value as flows.
    let book = super::engine::load_book(
        tx,
        &asset.id,
        Some(std::slice::from_ref(&s.from_account_id)),
    )?;
    let st = super::engine::replay(tx, &book, date)?;
    let held = st.quantity();
    if sent > held {
        return Err(Error::invalid(t_args(
            "nucleo-carteira-erro-venda-maior",
            &i18n::args(&[
                ("quantidade", records::fmt_qty(sent).into()),
                ("posicao", records::fmt_qty(held).into()),
            ]),
        )));
    }
    let cost = st.cost() * sent / held;
    let cost_base = st.cost_base() * sent / held;
    let fx = if asset.currency == crate::household::base_currency(tx)? {
        None
    } else if cost > Decimal::ZERO && cost_base > Decimal::ZERO {
        Some(cost_base / cost)
    } else {
        Some(fx_on(tx, &asset, date)?)
    };
    let out = leg(
        tx,
        &asset,
        &s.from_account_id,
        &s.date,
        TradeSide::Sell,
        sent,
        cost / sent,
        0,
        fx,
        &s.notes,
    )?;
    let link = crate::ids::new_id();
    mark(tx, &out, TradeKind::Transfer, &link)?;
    let into = leg(
        tx,
        &asset,
        &s.to_account_id,
        &s.date,
        TradeSide::Buy,
        received,
        cost / received,
        0,
        fx,
        &s.notes,
    )?;
    mark(tx, &into, TradeKind::Transfer, &link)?;
    records::keep_place_of_side(tx, &out, TradeSide::Sell, &places)?;
    records::keep_place_of_side(tx, &into, TradeSide::Buy, &places)?;
    Ok(out)
}

/// Quantity received without a purchase (staking, airdrop, mining or another reward). Returns
/// the id of the trade row.
pub fn reward(tx: &Transaction<'_>, s: &CryptoRewardInput) -> Result<Id> {
    let date = parse_record_date(&s.date)?;
    if !s.kind.is_reward() {
        return Err(Error::invalid(t("nucleo-carteira-erro-tipo-recebimento")));
    }
    let asset = crypto(tx, &s.asset_id)?;
    crate::accounts::currency_and_kind(tx, &s.account_id)?;
    let qty = positive(&s.quantity)?;
    let places = replace(tx, s.replace_id.as_deref())?;
    let value = value_or_quote(tx, s.value, &s.date, &[(&asset, qty)])?;
    let fx = fx_on(tx, &asset, date)?;
    let native = value / fx;
    let stored = stored_fx(tx, &asset, fx)?;
    let id = leg(
        tx,
        &asset,
        &s.account_id,
        &s.date,
        TradeSide::Buy,
        qty,
        native / qty,
        0,
        stored,
        &s.notes,
    )?;
    // The income that pairs with the quantity: what was received, at its value of the day. A
    // value under one cent has no income row.
    let gross = to_minor(native, &asset.currency);
    let link = if gross > 0 {
        records::create_income_with(
            tx,
            &IncomeInput {
                asset_id: asset.id.clone(),
                account_id: s.account_id.clone(),
                kind: IncomeKind::Other,
                ex_date: None,
                pay_date: s.date.clone(),
                quantity: Some(qty.normalize().to_string()),
                gross,
                tax_withheld: Some(0),
                fx_rate: stored.map(|f| f.normalize().to_string()),
                status: Some(IncomeStatus::Received),
                cash_movement: Some(false),
            },
            REWARD_SOURCE,
            None,
        )?
    } else {
        crate::ids::new_id()
    };
    mark(tx, &id, s.kind, &link)?;
    records::keep_place_of_side(tx, &id, TradeSide::Buy, &places)?;
    Ok(id)
}
