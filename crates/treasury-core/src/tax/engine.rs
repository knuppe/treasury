//! Cálculo da apuração mensal e anual. Reproduz as operações de renda variável brasileira
//! de cada titular com preço médio (Receita Federal), separa day trade (compra e venda do
//! mesmo ativo no mesmo dia) das operações comuns e aplica isenção, compensação de
//! prejuízos por categoria, IRRF e o mínimo do DARF.

#![allow(clippy::type_complexity)]

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, params};
use rust_decimal::Decimal;
use rust_decimal::prelude::*;

use super::rules::TaxRules;
use super::*;
use crate::assets::{AssetClass, CryptoKind};
use crate::error::{Error, Result};
use crate::finance::average_cost::{Position, PositionEvent};
use crate::finance::calendar::is_business_day;
use crate::i18n::{args, t, t_args};
use crate::portfolio::TradeSide;
use crate::portfolio::engine::{Book, load_book};
use crate::time::{add_months, fmt_date, month_bounds, parse_month};

fn cents(v: Decimal) -> i64 {
    (v * Decimal::ONE_HUNDRED)
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()
        .unwrap_or(0)
}

fn category_of(class: AssetClass) -> Option<TaxCategory> {
    match class {
        AssetClass::StockBr => Some(TaxCategory::Stocks),
        AssetClass::EtfBr => Some(TaxCategory::Etf),
        AssetClass::Bdr => Some(TaxCategory::Bdr),
        AssetClass::Fii => Some(TaxCategory::Fii),
        _ => None,
    }
}

/// Contas do titular (pela tabela de titulares). Sem titular informado: todas as contas.
pub fn member_accounts(conn: &Connection, member_id: Option<&str>) -> Result<Option<Vec<String>>> {
    let Some(m) = member_id else { return Ok(None) };
    let mut stmt = conn.prepare("SELECT account_id FROM account_member WHERE member_id = ?1")?;
    let ids: Vec<String> = stmt
        .query_map([m], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(ids))
}

#[derive(Debug, Default, Clone)]
pub(crate) struct MonthAgg {
    pub(crate) sales: BTreeMap<TaxCategory, Decimal>,
    pub(crate) result: BTreeMap<TaxCategory, Decimal>,
    pub(crate) irrf: Decimal,
    /// A parte do IRRF que é de day trade (1% do ganho), que só compensa até dezembro.
    pub(crate) irrf_day_trade: Decimal,
    pub(crate) irrf_estimated: bool,
    pub(crate) realized: Vec<RealizedItem>,
    /// Vendas maiores que a posição registrada: (ativo, data, quantidade a mais).
    pub(crate) oversold: Vec<(String, NaiveDate, Decimal)>,
}

/// Resultados realizados por mês (`YYYY-MM`) de todos os ativos brasileiros de renda variável.
pub(crate) fn realized_by_month(
    conn: &Connection,
    accounts: Option<&[String]>,
    rules: &dyn Fn(i32) -> TaxRules,
) -> Result<BTreeMap<String, MonthAgg>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT a.id FROM asset a WHERE a.class IN ('stock_br', 'etf_br', 'bdr', 'fii')
           AND (EXISTS (SELECT 1 FROM trade t WHERE t.asset_id = a.id)
                OR EXISTS (SELECT 1 FROM corporate_action c WHERE c.new_asset_id = a.id))",
    )?;
    let ids: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut months: BTreeMap<String, MonthAgg> = BTreeMap::new();
    for id in ids {
        let book = load_book(conn, &id, accounts)?;
        let Some(cat) = category_of(book.asset.class) else {
            continue;
        };
        replay_for_tax(&book, cat, &mut months, rules)?;
    }
    Ok(months)
}

fn replay_for_tax(
    book: &Book,
    cat: TaxCategory,
    months: &mut BTreeMap<String, MonthAgg>,
    rules: &dyn Fn(i32) -> TaxRules,
) -> Result<()> {
    let mut pos = Position::default();
    let mut dates: Vec<NaiveDate> = book
        .trades
        .iter()
        .map(|t| t.date)
        .chain(book.actions.iter().map(|a| a.date))
        .chain(book.inherited.iter().map(|i| i.date))
        .collect();
    dates.sort();
    dates.dedup();
    for day in dates {
        for i in book.inherited.iter().filter(|i| i.date == day) {
            pos.qty += i.qty;
            pos.cost += i.cost;
        }
        for a in book.actions.iter().filter(|a| a.date == day) {
            use crate::portfolio::CorporateActionKind as K;
            if a.moved_out {
                pos = Position::default();
                continue;
            }
            match (a.kind, a.factor) {
                (K::Split | K::ReverseSplit, Some(f)) => {
                    pos.apply(&PositionEvent::Split { factor: f })?;
                }
                (K::Bonus, f) if a.quantity.is_some() || f.is_some() => {
                    let qty = a
                        .quantity
                        .unwrap_or_else(|| pos.qty * f.unwrap_or_default());
                    pos.apply(&PositionEvent::Bonus {
                        qty,
                        unit_cost: a.unit_cost.unwrap_or(Decimal::ZERO),
                    })?;
                }
                (K::CapitalReturn, _) => {
                    if let Some(v) = a.amount {
                        pos.apply(&PositionEvent::CapitalReturn { amount: v })?;
                    }
                }
                _ => {}
            }
        }
        let trades: Vec<_> = book.trades.iter().filter(|t| t.date == day).collect();
        if trades.is_empty() {
            continue;
        }
        let month = crate::time::month_of(day);
        let r = rules(day.year());
        let agg = months.entry(month).or_default();
        // Day trade: compra e venda do mesmo ativo, no mesmo dia, na mesma corretora
        // (IN RFB 1.585/2015, art. 65), com os preços médios do próprio dia.
        let mut accounts: Vec<&str> = trades.iter().map(|t| t.account_id.as_str()).collect();
        accounts.sort();
        accounts.dedup();
        let (mut rem_buy_qty, mut rem_buy_cost) = (Decimal::ZERO, Decimal::ZERO);
        let mut rem_sells: Vec<(Decimal, Decimal, Decimal, Decimal, Vec<String>)> = vec![]; // (qty, preço líquido médio, bruto/qty, irrf, ids)
        for acc in accounts {
            let group: Vec<_> = trades.iter().filter(|t| t.account_id == acc).collect();
            let buys: Vec<_> = group.iter().filter(|t| t.side == TradeSide::Buy).collect();
            let sells: Vec<_> = group.iter().filter(|t| t.side == TradeSide::Sell).collect();
            let bq: Decimal = buys.iter().map(|t| t.qty).sum();
            let sq: Decimal = sells.iter().map(|t| t.qty).sum();
            let buy_cost: Decimal = buys.iter().map(|t| t.qty * t.price + t.fees).sum();
            let sell_gross: Decimal = sells.iter().map(|t| t.qty * t.price).sum();
            let sell_net: Decimal = sells.iter().map(|t| t.qty * t.price - t.fees).sum();
            let irrf_recorded: Decimal = sells.iter().map(|t| t.irrf).sum();
            let sell_ids: Vec<String> = sells.iter().map(|t| t.id.clone()).collect();
            let dt_qty = bq.min(sq);
            if dt_qty > Decimal::ZERO {
                let avg_buy = buy_cost / bq;
                let avg_sell_net = sell_net / sq;
                let result = dt_qty * (avg_sell_net - avg_buy);
                let gross = sell_gross * dt_qty / sq;
                *agg.sales.entry(TaxCategory::DayTrade).or_default() += gross;
                *agg.result.entry(TaxCategory::DayTrade).or_default() += result;
                if irrf_recorded > Decimal::ZERO {
                    agg.irrf += irrf_recorded * dt_qty / sq;
                    agg.irrf_day_trade += irrf_recorded * dt_qty / sq;
                } else if result > Decimal::ZERO {
                    // Retenção até R$ 1,00 é dispensada.
                    let est = result * r.irrf_day_trade;
                    if est > Decimal::ONE {
                        agg.irrf += est;
                        agg.irrf_day_trade += est;
                        agg.irrf_estimated = true;
                    }
                }
                agg.realized.push(RealizedItem {
                    date: fmt_date(day),
                    asset_id: book.asset.id.clone(),
                    ticker: book.asset.ticker.clone(),
                    category: TaxCategory::DayTrade,
                    quantity: dt_qty.normalize().to_string(),
                    sale_value: cents(gross),
                    proceeds: cents(avg_sell_net * dt_qty),
                    cost: cents(avg_buy * dt_qty),
                    result: cents(result),
                    trade_ids: sell_ids.clone(),
                });
            }
            if bq > dt_qty {
                rem_buy_qty += bq - dt_qty;
                rem_buy_cost += (bq - dt_qty) * buy_cost / bq;
            }
            if sq > dt_qty {
                let q = sq - dt_qty;
                let irrf = if irrf_recorded > Decimal::ZERO {
                    irrf_recorded * q / sq
                } else {
                    Decimal::NEGATIVE_ONE
                };
                rem_sells.push((q, sell_net / sq, sell_gross / sq, irrf, sell_ids));
            }
        }
        // Compras que sobram entram na posição; vendas que sobram são operações comuns
        // contra o preço médio (único por titular, somando todas as corretoras).
        if rem_buy_qty > Decimal::ZERO {
            pos.apply(&PositionEvent::Buy {
                qty: rem_buy_qty,
                price: rem_buy_cost / rem_buy_qty,
                fees: Decimal::ZERO,
            })?;
        }
        for (q, net_unit, gross_unit, irrf, ids) in rem_sells {
            if q > pos.qty {
                // Falta histórico de compras (ou é venda a descoberto): o excesso não tem
                // custo e fica fora da apuração; o mês avisa.
                let label = book.asset.ticker.clone().unwrap_or(book.asset.name.clone());
                let extra = q - pos.qty.max(Decimal::ZERO);
                agg.oversold.push((label, day, extra));
                // The sale happened all the same: its value counts in what was sold in the
                // month (the base of the stock exemption). Only the result is unknown.
                *agg.sales.entry(cat).or_default() += extra * gross_unit;
            }
            let qty = q.min(pos.qty);
            if qty <= Decimal::ZERO {
                continue;
            }
            let avg_cost = pos.cost / pos.qty;
            let proceeds = qty * net_unit;
            let cost = qty * avg_cost;
            pos.apply(&PositionEvent::Sell {
                qty,
                price: net_unit,
                fees: Decimal::ZERO,
            })?;
            let gross = qty * gross_unit;
            *agg.sales.entry(cat).or_default() += gross;
            *agg.result.entry(cat).or_default() += proceeds - cost;
            if irrf >= Decimal::ZERO {
                agg.irrf += irrf * qty / q;
            } else {
                // Retenção até R$ 1,00 é dispensada.
                let est = gross * r.irrf_swing;
                if est > Decimal::ONE {
                    agg.irrf += est;
                    agg.irrf_estimated = true;
                }
            }
            agg.realized.push(RealizedItem {
                date: fmt_date(day),
                asset_id: book.asset.id.clone(),
                ticker: book.asset.ticker.clone(),
                category: cat,
                quantity: qty.normalize().to_string(),
                sale_value: cents(gross),
                proceeds: cents(proceeds),
                cost: cents(cost),
                result: cents(proceeds - cost),
                trade_ids: ids,
            });
        }
    }
    Ok(())
}

/// Older setting with the choice per account as a boolean (`true` = abroad). Still read, so a
/// vault from before the three places keeps its choices; new choices go to
/// [`CRYPTO_CUSTODY_SETTING`].
pub const CRYPTO_ABROAD_SETTING: &str = "tax.crypto_abroad_accounts";
/// Setting with the place of the crypto of each account chosen by the person.
pub const CRYPTO_CUSTODY_SETTING: &str = "tax.crypto_custody";

/// Where the crypto of each account is held: the person's choice, otherwise a guess by the
/// account's currency (reais = Brazil, another currency = abroad). The guess is only the
/// starting point: `chosen` tells the interface which accounts still need an answer.
pub fn crypto_custody(conn: &Connection) -> Result<Vec<CryptoCustody>> {
    let places: BTreeMap<String, CryptoPlace> =
        crate::settings::get_or(conn, CRYPTO_CUSTODY_SETTING, BTreeMap::new())?;
    let legacy: BTreeMap<String, bool> =
        crate::settings::get_or(conn, CRYPTO_ABROAD_SETTING, BTreeMap::new())?;
    let mut stmt = conn.prepare(
        "SELECT a.id, a.name, a.currency,
                EXISTS (SELECT 1 FROM trade t JOIN asset s ON s.id = t.asset_id
                         WHERE t.account_id = a.id AND s.class = 'crypto'),
                i.name, i.cnpj
           FROM account a LEFT JOIN institution i ON i.id = a.institution_id ORDER BY a.name",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, name, currency, has_crypto, institution, cnpj)| {
            let user = places.get(&id).copied().or_else(|| {
                legacy.get(&id).map(|abroad| {
                    if *abroad {
                        CryptoPlace::Abroad
                    } else {
                        CryptoPlace::Brazil
                    }
                })
            });
            let place = user.unwrap_or(if currency == "BRL" {
                CryptoPlace::Brazil
            } else {
                CryptoPlace::Abroad
            });
            CryptoCustody {
                place,
                abroad: place.abroad(),
                chosen: user.is_some(),
                account_id: id,
                name,
                currency,
                has_crypto,
                institution,
                institution_cnpj: cnpj.filter(|c| !c.trim().is_empty()),
            }
        })
        .collect())
}

/// Records the place of an account (or, with `None`, clears the choice, in the older setting
/// too).
pub fn set_crypto_custody(
    conn: &Connection,
    account_id: &str,
    place: Option<CryptoPlace>,
) -> Result<()> {
    let mut places: BTreeMap<String, CryptoPlace> =
        crate::settings::get_or(conn, CRYPTO_CUSTODY_SETTING, BTreeMap::new())?;
    match place {
        Some(v) => {
            places.insert(account_id.to_string(), v);
        }
        None => {
            places.remove(account_id);
        }
    }
    crate::settings::set(conn, CRYPTO_CUSTODY_SETTING, &places)?;
    let mut legacy: BTreeMap<String, bool> =
        crate::settings::get_or(conn, CRYPTO_ABROAD_SETTING, BTreeMap::new())?;
    if legacy.remove(account_id).is_some() {
        crate::settings::set(conn, CRYPTO_ABROAD_SETTING, &legacy)?;
    }
    Ok(())
}

/// Accounts whose crypto counts as held in Brazil (a Brazilian institution or self-custody).
pub(crate) fn brl_accounts(conn: &Connection) -> Result<Vec<String>> {
    Ok(crypto_custody(conn)?
        .into_iter()
        .filter(|c| !c.abroad)
        .map(|c| c.account_id)
        .collect())
}

#[derive(Debug, Clone, Default)]
struct CryptoAgg {
    /// Vendido no mês, no Brasil e no exterior (BRL, unidade maior).
    sales: Decimal,
    sales_brazil: Decimal,
    gain: Decimal,
    loss: Decimal,
    oversold: Vec<(String, NaiveDate, Decimal)>,
    /// The month has a crypto sale (a month with only a note has no crypto card).
    sold: bool,
    /// Transfers out of a pool larger than what it held: (asset, date, quantity beyond it).
    oversent: Vec<(String, NaiveDate, Decimal)>,
    /// Sales with no exchange rate to reais on their date, left out of the total: (asset, date).
    no_rate: Vec<(String, NaiveDate)>,
}

/// One of the two pools the tax keeps for a crypto asset: what is held in Brazil (Brazilian
/// institutions and own wallets together) and what is held at institutions abroad, each at its
/// own average cost in reais.
#[derive(Debug, Clone, Copy, Default)]
struct CryptoPool {
    qty: Decimal,
    cost: Decimal,
}

impl CryptoPool {
    fn add(&mut self, qty: Decimal, cost: Decimal) {
        self.qty += qty;
        self.cost += cost;
    }

    /// Takes `qty` out at the average cost, at most what the pool holds: (quantity, cost).
    fn take(&mut self, qty: Decimal) -> (Decimal, Decimal) {
        let out = qty.min(self.qty);
        if out <= Decimal::ZERO {
            return (Decimal::ZERO, Decimal::ZERO);
        }
        let cost = self.cost * out / self.qty;
        self.qty -= out;
        self.cost = if self.qty.is_zero() {
            Decimal::ZERO
        } else {
            self.cost - cost
        };
        (out, cost)
    }
}

const BRAZIL: usize = 0;
const ABROAD: usize = 1;

/// The pools and the quantity of each account at the end of a date.
#[derive(Debug, Clone, Default)]
struct CryptoSnapshot {
    pools: [CryptoPool; 2],
    by_account: BTreeMap<String, Decimal>,
}

#[derive(Debug, Default)]
struct CryptoReplay {
    /// Realized result of the sales at institutions abroad, by year (reais).
    abroad_realized: BTreeMap<i32, Decimal>,
    /// The state at the end of each date asked, in the order asked.
    snapshots: Vec<CryptoSnapshot>,
}

/// The tax replay of one crypto asset, the single source of its cost for the tax: the monthly
/// gain in Brazil, the yearly result abroad and the cost of the Bens e Direitos items all come
/// from here.
///
/// Within a day, what enters (purchases, the buy leg of a swap, received quantities) comes
/// before what leaves (sales and transfers), in the order recorded. A sale takes the average
/// cost of its pool. A transfer is never a sale and is handled as one movement, at the place
/// of its exit leg: between two accounts of the same pool only the network fee leaves the
/// quantity and the cost stays whole; between the pools, the quantity leaves at the origin
/// pool's average cost of that moment and enters the other pool with exactly that cost, so no
/// cost is created or lost. The cost recorded on a transfer leg is used only when the other
/// leg is not in the book (the accounts of one member, with the other side elsewhere).
///
/// `months` receives the sales of the asset; `at` (ascending) asks for the state on dates.
fn crypto_replay(
    conn: &Connection,
    book: &Book,
    brl: &[String],
    months: &mut BTreeMap<String, CryptoAgg>,
    at: &[NaiveDate],
) -> Result<CryptoReplay> {
    use crate::portfolio::TradeKind;
    let cur = book.asset.currency.clone();
    let label = book.asset.ticker.clone().unwrap_or(book.asset.name.clone());
    let pool_of = |account: &str| {
        if brl.iter().any(|a| a == account) {
            BRAZIL
        } else {
            ABROAD
        }
    };
    // The two legs of each transfer that is whole in the book: exit row → entry row.
    let mut entry_of: HashMap<&str, &crate::portfolio::engine::TradeRow> = HashMap::new();
    let mut paired: HashSet<&str> = HashSet::new();
    for t in &book.trades {
        if t.kind != TradeKind::Transfer || t.side != TradeSide::Sell {
            continue;
        }
        let Some(link) = t.link_id.as_deref() else {
            continue;
        };
        if let Some(entry) = book.trades.iter().find(|o| {
            o.kind == TradeKind::Transfer
                && o.side == TradeSide::Buy
                && o.link_id.as_deref() == Some(link)
        }) {
            entry_of.insert(t.id.as_str(), entry);
            paired.insert(entry.id.as_str());
        }
    }
    // What enters before what leaves, each in the order recorded (the sort is stable).
    let mut rows: Vec<&crate::portfolio::engine::TradeRow> = book
        .trades
        .iter()
        .filter(|t| !paired.contains(t.id.as_str()))
        .collect();
    rows.sort_by_key(|t| (t.date, t.side == TradeSide::Sell));

    let mut out = CryptoReplay::default();
    let mut st = CryptoSnapshot::default();
    let mut next = 0;
    for t in rows {
        while next < at.len() && t.date > at[next] {
            out.snapshots.push(st.clone());
            next += 1;
        }
        let rate = if cur == "BRL" {
            Some(Decimal::ONE)
        } else if let Some(f) = t.fx {
            Some(f)
        } else {
            crate::fx::rate(conn, &cur, "BRL", &fmt_date(t.date))?.map(|(r, ..)| r)
        };
        let fx = rate.unwrap_or(Decimal::ZERO);
        let pool = pool_of(&t.account_id);
        let month = crate::time::month_of(t.date);
        // Quantity of the row's account, never below zero.
        let leave_account = |st: &mut CryptoSnapshot, account: &str, qty: Decimal| {
            let e = st.by_account.entry(account.to_string()).or_default();
            let out = qty.min(*e);
            *e -= out;
            out
        };
        match (t.kind == TradeKind::Transfer, t.side) {
            (true, TradeSide::Sell) => match entry_of.get(t.id.as_str()) {
                Some(entry) => {
                    let to = pool_of(&entry.account_id);
                    let left = leave_account(&mut st, &t.account_id, t.qty);
                    *st.by_account.entry(entry.account_id.clone()).or_default() +=
                        entry.qty * left / t.qty;
                    if to == pool {
                        // Inside the pool: only the network fee leaves the quantity.
                        let fee = (t.qty - entry.qty)
                            .max(Decimal::ZERO)
                            .min(st.pools[pool].qty);
                        st.pools[pool].qty -= fee;
                        if st.pools[pool].qty.is_zero() {
                            st.pools[pool].cost = Decimal::ZERO;
                        }
                    } else {
                        let (moved, cost) = st.pools[pool].take(t.qty);
                        if moved < t.qty {
                            months.entry(month).or_default().oversent.push((
                                label.clone(),
                                t.date,
                                t.qty - moved,
                            ));
                        }
                        st.pools[to].add(entry.qty * moved / t.qty, cost);
                    }
                }
                None => {
                    // The other side is not in the book: it leaves at the pool's average.
                    leave_account(&mut st, &t.account_id, t.qty);
                    let (moved, _) = st.pools[pool].take(t.qty);
                    if moved < t.qty {
                        months.entry(month).or_default().oversent.push((
                            label.clone(),
                            t.date,
                            t.qty - moved,
                        ));
                    }
                }
            },
            // An entry leg alone in the book comes in at the cost recorded on it; a purchase,
            // the buy leg of a swap and a received quantity, at what they cost.
            (_, TradeSide::Buy) => {
                *st.by_account.entry(t.account_id.clone()).or_default() += t.qty;
                st.pools[pool].add(t.qty, (t.qty * t.price + t.costs) * fx);
            }
            (false, TradeSide::Sell) => {
                leave_account(&mut st, &t.account_id, t.qty);
                let agg = months.entry(month).or_default();
                agg.sold = true;
                if rate.is_none() {
                    agg.no_rate.push((label.clone(), t.date));
                }
                let gross = t.qty * t.price * fx;
                agg.sales += gross;
                let held = st.pools[pool].qty;
                if pool == BRAZIL {
                    agg.sales_brazil += gross;
                    if t.qty > held {
                        agg.oversold.push((label.clone(), t.date, t.qty - held));
                    }
                    let (_, cost) = st.pools[pool].take(t.qty);
                    let result = gross - t.costs * fx - cost;
                    if result >= Decimal::ZERO {
                        agg.gain += result;
                    } else {
                        agg.loss -= result;
                    }
                } else {
                    // Abroad the result goes to the yearly summary; a sale beyond the position
                    // realizes only the part the pool held, like in the portfolio.
                    let (sold, cost) = st.pools[pool].take(t.qty);
                    if sold > Decimal::ZERO {
                        *out.abroad_realized.entry(t.date.year()).or_default() +=
                            sold * t.price * fx - t.costs * fx - cost;
                    }
                }
            }
        }
    }
    while next < at.len() {
        out.snapshots.push(st.clone());
        next += 1;
    }
    Ok(out)
}

/// The crypto assets with trades.
fn crypto_assets(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT a.id FROM asset a WHERE a.class = 'crypto'
           AND EXISTS (SELECT 1 FROM trade t WHERE t.asset_id = a.id)",
    )?;
    let ids = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// Vendas de criptoativos por mês: o total (Brasil e exterior, que decide a isenção) e o
/// ganho ou a perda de cada venda no Brasil, pelo custo médio em reais ([`crypto_replay`]).
fn crypto_by_month(
    conn: &Connection,
    accounts: Option<&[String]>,
) -> Result<BTreeMap<String, CryptoAgg>> {
    let brl = brl_accounts(conn)?;
    let mut out: BTreeMap<String, CryptoAgg> = BTreeMap::new();
    for id in crypto_assets(conn)? {
        let book = load_book(conn, &id, accounts)?;
        crypto_replay(conn, &book, &brl, &mut out, &[])?;
    }
    Ok(out)
}

/// Imposto sobre o ganho de capital pelas faixas (cada alíquota sobre a parcela do ganho).
fn capital_gain_tax(gain: Decimal, r: &TaxRules) -> Decimal {
    let mut prev = Decimal::ZERO;
    let mut tax = Decimal::ZERO;
    for (up_to, rate) in r.capital_gain_bands {
        let top = up_to.map(|u| Decimal::from(u) / Decimal::ONE_HUNDRED);
        let slice = match top {
            Some(top) => gain.min(top) - prev,
            None => gain - prev,
        };
        if slice <= Decimal::ZERO {
            break;
        }
        tax += slice * rate;
        prev = top.unwrap_or(gain);
    }
    tax.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Último dia útil do mês seguinte ao de apuração.
pub fn darf_due_date(month: &str) -> Result<NaiveDate> {
    let (y, m) = parse_month(month)?;
    let next = add_months(NaiveDate::from_ymd_opt(y, m, 1).expect("data"), 1);
    let (_, mut last) = month_bounds(next.year(), next.month());
    while !is_business_day(last) {
        last = last.pred_opt().expect("data");
    }
    Ok(last)
}

struct Pools {
    common: Decimal,
    day_trade: Decimal,
    fii: Decimal,
    /// IRRF "dedo-duro" (Lei 11.033/2004) ainda não compensado no ano.
    irrf_carry: Decimal,
    /// IRRF de day trade ainda não compensado no ano.
    irrf_dt_carry: Decimal,
    darf_carry: Decimal,
    irrf_year: i32,
}

fn pool_month(pool: LossPool, result: Decimal, loss: &mut Decimal, rate: Decimal) -> PoolMonth {
    let before = *loss;
    let (base, used) = if result <= Decimal::ZERO {
        *loss += -result;
        (Decimal::ZERO, Decimal::ZERO)
    } else {
        let used = result.min(*loss);
        *loss -= used;
        (result - used, used)
    };
    let tax = (base * rate).round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    PoolMonth {
        pool,
        result: cents(result),
        loss_before: cents(before),
        loss_used: cents(used),
        base: cents(base),
        rate: rate.normalize().to_string(),
        tax: cents(tax),
        loss_after: cents(*loss),
    }
}

/// Apuração de todos os meses desde o primeiro com vendas até `last_month` (inclusive).
pub fn compute_months(
    conn: &Connection,
    member_id: Option<&str>,
    last_month: &str,
) -> Result<Vec<TaxMonth>> {
    let accounts = member_accounts(conn, member_id)?;
    let agg = realized_by_month(conn, accounts.as_deref(), &TaxRules::for_year)?;
    let crypto = crypto_by_month(conn, accounts.as_deref())?;
    let Some(first) = agg.keys().chain(crypto.keys()).min().cloned() else {
        return Ok(vec![]);
    };
    let mut crypto_carry = 0i64;
    let end = last_month.to_string();
    let mut out = vec![];
    let (fy, fm) = parse_month(&first)?;
    let mut cur = NaiveDate::from_ymd_opt(fy, fm, 1).expect("data");
    let (ey, em) = parse_month(&end)?;
    let end_date = NaiveDate::from_ymd_opt(ey, em, 1).expect("data");
    let mut pools = Pools {
        common: Decimal::ZERO,
        day_trade: Decimal::ZERO,
        fii: Decimal::ZERO,
        irrf_carry: Decimal::ZERO,
        irrf_dt_carry: Decimal::ZERO,
        darf_carry: Decimal::ZERO,
        irrf_year: fy,
    };
    while cur <= end_date {
        let month = crate::time::month_of(cur);
        let r = TaxRules::for_year(cur.year());
        if cur.year() != pools.irrf_year {
            // IRRF só compensa dentro do mesmo ano-calendário.
            // O saldo do "dedo-duro" vai para a declaração de ajuste (Lei 11.033/2004 art. 2º
            // §7º, III); o de day trade só pode ser pedido em restituição (Perguntas e
            // Respostas IRPF 2026, perguntas 714 e 715). Os dois aparecem no relatório anual.
            pools.irrf_carry = Decimal::ZERO;
            pools.irrf_dt_carry = Decimal::ZERO;
            pools.irrf_year = cur.year();
        }
        let a = agg.get(&month).cloned().unwrap_or_default();
        let get =
            |m: &BTreeMap<TaxCategory, Decimal>, c| m.get(&c).copied().unwrap_or(Decimal::ZERO);
        let stock_sales = get(&a.sales, TaxCategory::Stocks);
        let stock_result = get(&a.result, TaxCategory::Stocks);
        let exempt = cents(stock_sales) <= r.stock_exemption_limit;
        let exempt_gain = if exempt && stock_result > Decimal::ZERO {
            stock_result
        } else {
            Decimal::ZERO
        };
        let common_result = (stock_result - exempt_gain)
            + get(&a.result, TaxCategory::Etf)
            + get(&a.result, TaxCategory::Bdr);
        let pc = pool_month(
            LossPool::Common,
            common_result,
            &mut pools.common,
            r.swing_rate,
        );
        let pd = pool_month(
            LossPool::DayTrade,
            get(&a.result, TaxCategory::DayTrade),
            &mut pools.day_trade,
            r.day_trade_rate,
        );
        let pf = pool_month(
            LossPool::Fii,
            get(&a.result, TaxCategory::Fii),
            &mut pools.fii,
            r.fii_rate,
        );
        let tax = pc.tax + pd.tax + pf.tax;
        let irrf = cents(a.irrf);
        let irrf_dt = cents(a.irrf_day_trade).min(irrf);
        // O de day trade (que vence em dezembro) é usado primeiro.
        let dt_available = irrf_dt + cents(pools.irrf_dt_carry);
        let swing_available = (irrf - irrf_dt) + cents(pools.irrf_carry);
        let dt_used = dt_available.min(tax);
        let swing_used = swing_available.min(tax - dt_used);
        let irrf_used = dt_used + swing_used;
        let irrf_carried_in = (cents(pools.irrf_carry) + cents(pools.irrf_dt_carry)).min(tax);
        pools.irrf_dt_carry = Decimal::from(dt_available - dt_used) / Decimal::ONE_HUNDRED;
        pools.irrf_carry = Decimal::from(swing_available - swing_used) / Decimal::ONE_HUNDRED;
        let due = tax - irrf_used;
        let carried_in = cents(pools.darf_carry);
        let total = due + carried_in;
        let (darf_amount, carried_out) = if total >= r.darf_minimum {
            (total, 0)
        } else {
            (0, total)
        };
        pools.darf_carry = Decimal::from(carried_out) / Decimal::ONE_HUNDRED;
        let has_sales = !a.sales.is_empty();
        let mut categories = vec![];
        for c in [
            TaxCategory::Stocks,
            TaxCategory::Etf,
            TaxCategory::Bdr,
            TaxCategory::Fii,
            TaxCategory::DayTrade,
        ] {
            if a.sales.contains_key(&c) || a.result.contains_key(&c) {
                categories.push(CategoryMonth {
                    category: c,
                    label: c.label(),
                    sales: cents(get(&a.sales, c)),
                    result: cents(get(&a.result, c)),
                    exempt_gain: if c == TaxCategory::Stocks {
                        cents(exempt_gain)
                    } else {
                        0
                    },
                });
            }
        }
        let darf: Option<(String, String)> = conn
            .query_row(
                "SELECT id, status FROM darf WHERE coalesce(member_id, '') = coalesce(?1, '') AND period = ?2
                   AND revenue_code = ?3 AND status <> 'cancelled'",
                params![member_id, month, r.darf_code],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let status = match (&darf, darf_amount, has_sales, carried_out) {
            (Some((_, s)), _, _, _) if s == "paid" => MonthStatus::Paid,
            (_, d, _, _) if d > 0 => MonthStatus::ToPay,
            (_, _, _, c) if c > 0 => MonthStatus::BelowMinimum,
            (_, _, true, _) => MonthStatus::NoTax,
            _ => MonthStatus::NoActivity,
        };
        let crypto_month = match crypto.get(&month).filter(|c| c.sold) {
            None => None,
            Some(c) => {
                let exempt = cents(c.sales) <= r.crypto_exemption_limit;
                let tax = if exempt {
                    0
                } else {
                    cents(capital_gain_tax(c.gain, &r))
                };
                let total = tax + crypto_carry;
                let (darf_amount, carried_out) = if total >= r.darf_minimum {
                    (total, 0)
                } else {
                    (0, total)
                };
                let carried_in = crypto_carry;
                crypto_carry = carried_out;
                let darf: Option<(String, String)> = conn
                    .query_row(
                        "SELECT id, status FROM darf WHERE coalesce(member_id, '') = coalesce(?1, '') AND period = ?2
                           AND revenue_code = ?3 AND status <> 'cancelled'",
                        params![member_id, month, r.capital_gain_darf_code],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()?;
                Some(CryptoMonth {
                    paid: darf.as_ref().is_some_and(|(_, s)| s == "paid"),
                    darf_id: darf.map(|(id, _)| id),
                    sales: cents(c.sales),
                    sales_brazil: cents(c.sales_brazil),
                    gain: cents(c.gain),
                    loss: cents(c.loss),
                    exempt,
                    tax,
                    carried_in,
                    darf_amount,
                    carried_out,
                    revenue_code: r.capital_gain_darf_code.into(),
                    due_date: fmt_date(darf_due_date(&month)?),
                })
            }
        };
        let mut notes = vec![];
        if has_sales && exempt && stock_sales > Decimal::ZERO {
            notes.push(t_args(
                "nucleo-impostos-ir-nota-isencao",
                &args(&[(
                    "valor",
                    crate::i18n::money(crate::i18n::current(), cents(stock_sales), "BRL").into(),
                )]),
            ));
        }
        if a.irrf_estimated {
            notes.push(t("nucleo-impostos-ir-nota-irrf-estimado"));
        }
        let crypto_notes = crypto.get(&month);
        let crypto_oversold = crypto_notes.map(|c| c.oversold.as_slice()).unwrap_or(&[]);
        let crypto_oversent = crypto_notes.map(|c| c.oversent.as_slice()).unwrap_or(&[]);
        let crypto_no_rate = crypto_notes.map(|c| c.no_rate.as_slice()).unwrap_or(&[]);
        let incomplete = !a.oversold.is_empty()
            || !crypto_oversold.is_empty()
            || !crypto_oversent.is_empty()
            || !crypto_no_rate.is_empty();
        let larger = |key: &str, asset: &str, day: NaiveDate, extra: Decimal| {
            t_args(
                key,
                &args(&[
                    ("ativo", asset.to_string().into()),
                    (
                        "data",
                        crate::i18n::date(crate::i18n::current(), day).into(),
                    ),
                    ("quantidade", extra.normalize().to_string().into()),
                ]),
            )
        };
        for (asset, day, extra) in a.oversold.iter().chain(crypto_oversold) {
            notes.push(larger(
                "nucleo-impostos-ir-nota-venda-maior",
                asset,
                *day,
                *extra,
            ));
        }
        // A transfer out of a pool that did not hold the quantity: the purchases are missing.
        for (asset, day, extra) in crypto_oversent {
            notes.push(larger(
                "nucleo-impostos-ir-nota-transferencia-maior",
                asset,
                *day,
                *extra,
            ));
        }
        // A crypto sale with no exchange rate to reais: its value is not in the month's total.
        for (asset, day) in crypto_no_rate {
            notes.push(t_args(
                "nucleo-impostos-ir-nota-cripto-sem-cambio",
                &args(&[
                    ("ativo", asset.clone().into()),
                    (
                        "data",
                        crate::i18n::date(crate::i18n::current(), *day).into(),
                    ),
                ]),
            ));
        }
        out.push(TaxMonth {
            month: month.clone(),
            member_id: member_id.map(String::from),
            categories,
            pools: vec![pc, pd, pf],
            stock_sales: cents(stock_sales),
            stock_exempt: exempt,
            tax,
            irrf,
            irrf_estimated: a.irrf_estimated,
            irrf_carried_in,
            irrf_carried_out: cents(pools.irrf_carry) + cents(pools.irrf_dt_carry),
            irrf_day_trade_carried_out: cents(pools.irrf_dt_carry),
            due,
            carried_in,
            darf_amount,
            carried_out,
            due_date: fmt_date(darf_due_date(&month)?),
            revenue_code: r.darf_code.into(),
            status,
            darf_id: darf.map(|(id, _)| id),
            realized: a.realized,
            notes,
            crypto: crypto_month,
            decripto: None,
            incomplete,
        });
        cur = add_months(cur, 1);
    }
    Ok(out)
}

pub fn month(conn: &Connection, member_id: Option<&str>, month: &str) -> Result<TaxMonth> {
    let mut m = month_tax(conn, member_id, month)?;
    m.decripto = super::decripto::summary(conn, member_id, month)?;
    Ok(m)
}

/// The month's tax, without the DeCripto summary.
pub(crate) fn month_tax(
    conn: &Connection,
    member_id: Option<&str>,
    month: &str,
) -> Result<TaxMonth> {
    parse_month(month)?;
    let months = compute_months(conn, member_id, month)?;
    Ok(months
        .into_iter()
        .find(|m| m.month == month)
        .unwrap_or_else(|| TaxMonth {
            month: month.into(),
            member_id: member_id.map(String::from),
            categories: vec![],
            pools: vec![],
            stock_sales: 0,
            stock_exempt: true,
            tax: 0,
            irrf: 0,
            irrf_estimated: false,
            irrf_carried_in: 0,
            irrf_carried_out: 0,
            irrf_day_trade_carried_out: 0,
            due: 0,
            carried_in: 0,
            darf_amount: 0,
            carried_out: 0,
            due_date: darf_due_date(month).map(fmt_date).unwrap_or_default(),
            revenue_code: TaxRules::for_year(2026).darf_code.into(),
            status: MonthStatus::NoActivity,
            darf_id: None,
            realized: vec![],
            notes: vec![],
            crypto: None,
            decripto: None,
            incomplete: false,
        }))
}

/// Nome do país (Bens e Direitos) pelo código ISO das bolsas do catálogo.
fn country_name(iso: &str) -> &'static str {
    match iso.to_uppercase().as_str() {
        "BR" => "Brasil",
        "US" => "Estados Unidos",
        "CA" => "Canadá",
        "MX" => "México",
        "AR" => "Argentina",
        "CL" => "Chile",
        "GB" => "Reino Unido",
        "DE" => "Alemanha",
        "FR" => "França",
        "NL" => "Países Baixos",
        "BE" => "Bélgica",
        "PT" => "Portugal",
        "IE" => "Irlanda",
        "IT" => "Itália",
        "ES" => "Espanha",
        "CH" => "Suíça",
        "AT" => "Áustria",
        "SE" => "Suécia",
        "DK" => "Dinamarca",
        "FI" => "Finlândia",
        "NO" => "Noruega",
        "PL" => "Polônia",
        "TR" => "Turquia",
        "ZA" => "África do Sul",
        "IL" => "Israel",
        "SA" => "Arábia Saudita",
        "IN" => "Índia",
        "CN" => "China",
        "HK" => "Hong Kong",
        "JP" => "Japão",
        "KR" => "Coreia do Sul",
        "TW" => "Taiwan",
        "SG" => "Singapura",
        "ID" => "Indonésia",
        "TH" => "Tailândia",
        "AU" => "Austrália",
        "NZ" => "Nova Zelândia",
        _ => "Exterior (confira o país)",
    }
}

/// Stablecoins the Receita names as examples of code 08.03 (IRPF 2026 program table and
/// Perguntas e Respostas IRPF 2026, question 473), which includes the gold-pegged PAXG. The
/// score has its own list (methodology `classes/crypto.json`) and registry; the tax side takes
/// the three together ([`is_stablecoin_for_tax`]).
const RECEITA_STABLECOINS: [&str; 10] = [
    "USDT", "USDC", "BRZ", "BUSD", "DAI", "TUSD", "GUSD", "USDP", "PAX", "PAXG",
];

/// The asset is a stablecoin for the tax report: by the Receita's examples, by the score's
/// list, or by the score registry (the stablecoin list collected from the data source).
pub fn is_stablecoin_for_tax(conn: &Connection, a: &crate::assets::Asset) -> Result<bool> {
    let symbol = crate::score::crypto::symbol_of(a);
    if symbol
        .as_deref()
        .is_some_and(|s| RECEITA_STABLECOINS.contains(&s))
    {
        return Ok(true);
    }
    let reg = crate::score::crypto::load(conn)?;
    let id = crate::score::crypto::local_id(a, &reg);
    Ok(crate::score::crypto::is_stablecoin(
        &reg,
        id.as_deref(),
        symbol.as_deref(),
    ))
}

/// Crypto type for Bens e Direitos: the one chosen on the asset, otherwise Bitcoin, stablecoin
/// or altcoin by the ticker. NFTs and other tokens only come from the choice.
pub fn crypto_kind_of(conn: &Connection, a: &crate::assets::Asset) -> Result<CryptoKind> {
    if let Some(k) = a.crypto_kind {
        return Ok(k);
    }
    let symbol = crate::score::crypto::symbol_of(a);
    Ok(if symbol.as_deref() == Some("BTC") {
        CryptoKind::Bitcoin
    } else if is_stablecoin_for_tax(conn, a)? {
        CryptoKind::Stablecoin
    } else {
        CryptoKind::Altcoin
    })
}

/// Grupo/código sugerido em Bens e Direitos (confira no programa da Receita).
///
/// Códigos da tabela de Bens e Direitos do programa IRPF 2026 (grupos 03, 04, 07, 08 e 99) e
/// do guia da Receita citado em docs/brazil/income-tax-validation.md (E6): poupança 04.01; títulos tributados
/// (Tesouro, CDB, RDB) 04.02; isentos (LCI, LCA, CRI, CRA, debênture incentivada) 04.03; BDR
/// 04.04; fundos com come-cotas 07.01; fundos de ações 07.04; FII 07.03; ETF (entidade de
/// investimento) 07.06, de renda fixa 07.08; Bitcoin 08.01, altcoins 08.02, stablecoins 08.03,
/// NFTs 08.10, outros criptoativos 08.99.
fn bens_code(conn: &Connection, a: &crate::assets::Asset) -> Result<(&'static str, &'static str)> {
    use crate::assets::FixedIncomeKind as K;
    Ok(match a.class {
        AssetClass::StockBr => ("03.01", "Ações"),
        AssetClass::Fii => ("07.03", "Fundos de Investimento Imobiliário (FII)"),
        AssetClass::EtfBr => (
            "07.06",
            "ETF (entidade de investimento; ETF de renda fixa vai em 07.08)",
        ),
        AssetClass::Bdr => ("04.04", "BDR"),
        AssetClass::FixedIncome => match a.fixed_income.as_ref().map(|f| f.kind) {
            Some(K::Poupanca) => ("04.01", "Depósito em conta poupança"),
            Some(K::Lci | K::Lca | K::Cri | K::Cra | K::DebentureIncentivada) => (
                "04.03",
                "Títulos isentos de tributação (LCI, LCA, CRI, CRA, debêntures incentivadas)",
            ),
            _ => ("04.02", "Títulos públicos e privados sujeitos à tributação"),
        },
        AssetClass::TreasuryBr => ("04.02", "Títulos públicos (Tesouro Direto)"),
        AssetClass::Fund => {
            let rule = crate::portfolio::come_cotas::rule(conn, a)?;
            if rule.regime == crate::portfolio::come_cotas::Regime::Exempt {
                ("07.04", "Fundos de Investimento em Ações")
            } else {
                (
                    "07.01",
                    "Fundos de investimento sujeitos ao come-cotas (Lei 14.754/2023)",
                )
            }
        }
        AssetClass::StockUs
        | AssetClass::EtfUs
        | AssetClass::Reit
        | AssetClass::StockIntl
        | AssetClass::EtfIntl => ("03.01", "Ações/ETFs no exterior"),
        AssetClass::Crypto => match crypto_kind_of(conn, a)? {
            CryptoKind::Bitcoin => ("08.01", "Criptoativo Bitcoin (BTC)"),
            CryptoKind::Altcoin => ("08.02", "Outras criptomoedas (altcoins)"),
            CryptoKind::Stablecoin => ("08.03", "Criptoativos stablecoins"),
            CryptoKind::Nft => ("08.10", "Criptoativos NFTs (Non-Fungible Tokens)"),
            CryptoKind::Other => ("08.99", "Outros criptoativos"),
        },
        // VGBL: grupo 99, código 06, pelo valor aplicado (o PGBL não vai em Bens e Direitos).
        AssetClass::Pension => ("99.06", "VGBL – Vida Gerador de Benefício Livre"),
        AssetClass::Other => ("99.99", "Outros bens e direitos"),
    })
}

/// Acquisition cost of a crypto type, all custodians together, from which listing it in Bens e
/// Direitos is mandatory (Perguntas e Respostas IRPF 2026, question 473), in cents.
pub const CRYPTO_HOLDING_MINIMUM: i64 = 500_000;

/// Where the crypto of an account is held, in the words the Bens e Direitos description asks
/// for: the institution with its CNPJ, or self-custody.
fn custodian_text(c: &CryptoCustody) -> String {
    if c.place == CryptoPlace::SelfCustody {
        return "custódia própria".into();
    }
    match (&c.institution, &c.institution_cnpj) {
        (Some(name), Some(cnpj)) => {
            format!("{name} (CNPJ {})", crate::research::format_cnpj(cnpj))
        }
        (Some(name), None) if c.abroad => name.clone(),
        (Some(name), None) => format!("{name} (informe o CNPJ)"),
        (None, _) if c.abroad => format!("{} (informe o nome da instituição)", c.name),
        (None, _) => format!("{} (informe o nome e o CNPJ da instituição)", c.name),
    }
}

/// Bens e Direitos items of one crypto asset: one per custodian account. The cost is the
/// average cost of the pool the tax uses (the accounts in Brazil together, the accounts abroad
/// together), shared by the quantity each account holds, so the items add up to the cost the
/// gains were computed with.
fn crypto_holdings(
    conn: &Connection,
    a: &crate::assets::Asset,
    accounts: Option<&[String]>,
    (end, prev): (NaiveDate, NaiveDate),
    (code, label): (&str, &str),
    custody: &[CryptoCustody],
) -> Result<Vec<AssetHolding>> {
    let mut stmt = conn
        .prepare_cached("SELECT DISTINCT account_id FROM trade WHERE asset_id = ?1 ORDER BY 1")?;
    let traded: Vec<String> = stmt
        .query_map([&a.id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let held: Vec<&CryptoCustody> = custody
        .iter()
        .filter(|c| traded.contains(&c.account_id))
        .filter(|c| accounts.is_none_or(|m| m.contains(&c.account_id)))
        .collect();
    // One replay of the asset for the tax: the two pools and the quantity of each account at
    // the two dates.
    let brl: Vec<String> = custody
        .iter()
        .filter(|c| !c.abroad)
        .map(|c| c.account_id.clone())
        .collect();
    let book = load_book(conn, &a.id, accounts)?;
    let replay = crypto_replay(conn, &book, &brl, &mut BTreeMap::new(), &[prev, end])?;
    let (sp, st) = (&replay.snapshots[0], &replay.snapshots[1]);
    let mut out = vec![];
    for abroad in [false, true] {
        let pool: Vec<&CryptoCustody> = held
            .iter()
            .copied()
            .filter(|c| c.abroad == abroad)
            .collect();
        if pool.is_empty() {
            continue;
        }
        let side = if abroad { ABROAD } else { BRAZIL };
        let (st, sp) = (st.pools[side], sp.pools[side]);
        let qty_of = |s: &CryptoSnapshot, c: &CryptoCustody| {
            s.by_account
                .get(&c.account_id)
                .copied()
                .unwrap_or_default()
                .max(Decimal::ZERO)
        };
        let parts: Vec<(&CryptoCustody, Decimal, Decimal)> = pool
            .iter()
            .map(|c| {
                (
                    *c,
                    qty_of(&replay.snapshots[1], c),
                    qty_of(&replay.snapshots[0], c),
                )
            })
            .collect();
        let sum_end: Decimal = parts.iter().map(|p| p.1).sum();
        let sum_prev: Decimal = parts.iter().map(|p| p.2).sum();
        // A sale recorded in an account other than the one of the purchase leaves the accounts'
        // own quantities above the pool's: each one takes its share of what the pool holds.
        let share = |q: Decimal, sum: Decimal, st: &CryptoPool| {
            if sum.is_zero() || q.is_zero() {
                (Decimal::ZERO, 0)
            } else if sum == st.qty {
                (q, cents(st.cost * q / sum))
            } else {
                ((st.qty * q / sum).round_dp(10), cents(st.cost * q / sum))
            }
        };
        for (c, q_end, q_prev) in parts {
            let (qty, cost) = share(q_end, sum_end, &st);
            let (qty_prev, cost_prev) = share(q_prev, sum_prev, &sp);
            if qty.is_zero() && qty_prev.is_zero() {
                continue;
            }
            let custodian = custodian_text(c);
            out.push(AssetHolding {
                asset_id: a.id.clone(),
                ticker: a.ticker.clone(),
                name: a.name.clone(),
                class_label: a.class_label.clone(),
                group_code: code.into(),
                description: format!(
                    "{label}: {} {} — {}. Custódia: {custodian}. Custo médio de aquisição.",
                    qty.normalize(),
                    a.ticker.clone().unwrap_or_default(),
                    a.name
                ),
                quantity_prev: qty_prev.normalize().to_string(),
                cost_prev,
                quantity: qty.normalize().to_string(),
                cost,
                country: if abroad {
                    country_name("").into()
                } else {
                    "Brasil".into()
                },
                account_id: Some(c.account_id.clone()),
                custodian: Some(custodian),
                optional: false,
            });
        }
    }
    // Under R$ 5,000 of acquisition cost for this crypto type: listing it is optional.
    let total: i64 = out.iter().map(|h| h.cost).sum();
    if total < CRYPTO_HOLDING_MINIMUM {
        for h in &mut out {
            h.optional = true;
        }
    }
    Ok(out)
}

/// Países com acordo para evitar a dupla tributação em vigor (Receita, página "Acordos para
/// evitar a dupla tributação", atualizada em 28/08/2026; o da Alemanha está sem efeito desde
/// 2006) e os de reciprocidade reconhecida (Alemanha, Estados Unidos e Reino Unido: Perguntas e
/// Respostas IRPF 2026, perguntas 136 e 142). Só o imposto pago nesses países vira crédito
/// (Lei 14.754/2023 art. 4º). O da Polônia (Decreto 12.865/2026) fica de fora até valer.
const CREDIT_COUNTRIES: [&str; 40] = [
    "ZA", "AR", "AT", "BE", "CA", "CL", "CN", "KR", "DK", "AE", "EC", "SK", "ES", "PH", "FI", "FR",
    "HU", "IN", "IL", "IT", "JP", "LU", "MX", "NO", "NL", "PE", "PT", "CZ", "RU", "SG", "SE", "CH",
    "TT", "TR", "UA", "UY", "VE", "DE", "US", "GB",
];

/// O imposto retido lá fora sobre os proventos deste ativo pode virar crédito: país da bolsa
/// (ou do ativo) com acordo ou reciprocidade.
fn credit_allowed(a: &crate::assets::Asset) -> bool {
    let country = if a.class.is_us() {
        Some("US".to_string())
    } else {
        a.exchange
            .as_ref()
            .map(|e| e.country.clone())
            .or_else(|| a.country.clone())
    };
    country.is_some_and(|c| CREDIT_COUNTRIES.contains(&c.to_uppercase().as_str()))
}

/// Retenção de 10% sobre dividendos de uma mesma empresa acima de R$ 50 mil no mês, a partir
/// de 2026 (Lei 9.250/1995 art. 6º-A, incluído pela Lei 15.270/2025: "10% ... sobre o total do
/// valor pago"; Receita, Perguntas e Respostas "Tributação de Altas Rendas", 19/12/2025). Não
/// vale para lucros apurados até 2025 com distribuição aprovada até 31/12/2025 (§3º): o
/// Treasury não sabe a origem do lucro, então lista o mês para conferir.
pub const DIVIDEND_WITHHOLDING_FROM: i32 = 2026;
const DIVIDEND_MONTHLY_LIMIT: i64 = 5_000_000;

fn dividends_over_limit(
    conn: &Connection,
    accounts: Option<&[String]>,
    year: i32,
) -> Result<Vec<DividendWithholding>> {
    if year < DIVIDEND_WITHHOLDING_FROM {
        return Ok(vec![]);
    }
    let mut stmt = conn.prepare(
        "SELECT i.account_id, a.ticker, a.cnpj, substr(i.pay_date, 1, 7), i.gross, i.tax_withheld
           FROM income_event i JOIN asset a ON a.id = i.asset_id
          WHERE i.kind = 'dividend' AND i.status = 'received' AND i.currency = 'BRL'
            AND a.class IN ('stock_br', 'bdr') AND substr(i.pay_date, 1, 4) = ?1",
    )?;
    let rows = stmt
        .query_map([year.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut by: BTreeMap<(String, String), (Vec<String>, i64, i64)> = BTreeMap::new();
    for (acc, ticker, cnpj, month, gross, withheld) in rows {
        if accounts.is_some_and(|a| !a.iter().any(|x| x == &acc)) {
            continue;
        }
        let ticker = ticker.unwrap_or_default();
        let company = cnpj
            .map(|c| crate::research::cnpj_digits(&c))
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| ticker.chars().take(4).collect());
        let e = by.entry((month, company)).or_default();
        if !e.0.contains(&ticker) {
            e.0.push(ticker);
        }
        e.1 += gross;
        e.2 += withheld;
    }
    Ok(by
        .into_iter()
        .filter(|(_, (_, amount, _))| *amount > DIVIDEND_MONTHLY_LIMIT)
        .map(
            |((month, _), (tickers, amount, withheld))| DividendWithholding {
                month,
                tickers,
                amount,
                expected_withholding: amount / 10,
                withheld,
            },
        )
        .collect())
}

/// Primeiro ano da Lei 14.754/2023 (aplicações financeiras no exterior).
const FOREIGN_LAW_FROM: i32 = 2024;

/// Ganho (ou perda, negativo) realizado no ano em aplicações no exterior: ativos listados fora
/// do Brasil e criptoativos em contas que não são em reais.
fn foreign_realized_in(conn: &Connection, accounts: Option<&[String]>, year: i32) -> Result<i64> {
    let end = NaiveDate::from_ymd_opt(year, 12, 31).expect("data");
    let prev = NaiveDate::from_ymd_opt(year - 1, 12, 31).expect("data");
    let brl = brl_accounts(conn)?;
    let mut total = 0;
    for id in traded_assets(conn)? {
        let book = load_book(conn, &id, accounts)?;
        if !is_foreign_investment(&book.asset) {
            continue;
        }
        if book.asset.class == AssetClass::Crypto {
            // Crypto abroad: the pool of the institutions abroad of the tax replay, so what
            // came from Brazil enters at the cost it left the Brazil pool with.
            let replay = crypto_replay(conn, &book, &brl, &mut BTreeMap::new(), &[])?;
            total += cents(
                replay
                    .abroad_realized
                    .get(&year)
                    .copied()
                    .unwrap_or_default(),
            );
            continue;
        }
        let st = crate::portfolio::engine::replay(conn, &book, end)?;
        let sp = crate::portfolio::engine::replay(conn, &book, prev)?;
        total += cents(st.realized_base() - sp.realized_base());
    }
    Ok(total)
}

/// Prejuízo no exterior ainda não compensado ao começar `year` (Lei 14.754/2023 art. 9º §2º),
/// somando os anos desde 2024.
fn foreign_loss_before(conn: &Connection, accounts: Option<&[String]>, year: i32) -> Result<i64> {
    let mut loss = 0;
    for y in FOREIGN_LAW_FROM..year {
        let realized = foreign_realized_in(conn, accounts, y)?;
        loss = (loss - realized).max(0);
    }
    Ok(loss)
}

/// Ativos que podem entrar no resumo do exterior (Lei 14.754/2023): os listados fora do Brasil
/// e os criptoativos (só os de contas fora do real; ver [`foreign_realized_in`]).
fn is_foreign_investment(a: &crate::assets::Asset) -> bool {
    a.class.is_foreign_listed() || a.class == AssetClass::Crypto
}

/// Ativos com operações (e os que nasceram de eventos societários).
fn traded_assets(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT DISTINCT asset_id FROM trade")?;
    let mut ids: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT DISTINCT new_asset_id FROM corporate_action WHERE new_asset_id IS NOT NULL",
    )?;
    for id in stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?
    {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

pub fn year(conn: &Connection, member_id: Option<&str>, year: i32) -> Result<TaxYear> {
    if !(2000..=2100).contains(&year) {
        return Err(Error::invalid(t("nucleo-impostos-ir-erro-ano")));
    }
    let all = compute_months(conn, member_id, &crate::time::fmt_month(year, 12))?;
    let mut months: Vec<TaxMonth> = all
        .iter()
        .filter(|m| m.month.starts_with(&format!("{year}-")))
        .cloned()
        .collect();
    super::decripto::fill_year(conn, member_id, year, &mut months)?;
    let last = all.last();
    let pool = |p: LossPool| {
        last.and_then(|m| m.pools.iter().find(|x| x.pool == p))
            .map(|x| x.loss_after)
            .unwrap_or(0)
    };
    let accounts = member_accounts(conn, member_id)?;
    let (from, to) = (format!("{year}-01-01"), format!("{year}-12-31"));
    // Proventos recebidos no ano por tipo.
    let mut stmt = conn.prepare(
        "SELECT i.asset_id, a.ticker, a.name, a.class, i.kind, i.net, i.currency, i.fx_rate, i.pay_date, i.account_id,
                i.gross, i.tax_withheld
         FROM income_event i JOIN asset a ON a.id = i.asset_id
         WHERE i.status = 'received' AND i.pay_date BETWEEN ?1 AND ?2",
    )?;
    let rows: Vec<(
        String,
        Option<String>,
        String,
        String,
        String,
        i64,
        String,
        Option<String>,
        String,
        String,
        i64,
        i64,
    )> = stmt
        .query_map(params![from, to], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let r = TaxRules::for_year(year);
    let mut div: BTreeMap<String, IncomeLine> = BTreeMap::new();
    let mut fii: BTreeMap<String, IncomeLine> = BTreeMap::new();
    let mut jcp: BTreeMap<String, IncomeLine> = BTreeMap::new();
    let (mut foreign_income, mut foreign_tax_paid, mut foreign_credit) = (0i64, 0i64, 0i64);
    let mut foreign_no_credit = 0i64;
    let crypto_brazil = brl_accounts(conn)?;
    let mut crypto_rewards: BTreeMap<String, IncomeLine> = BTreeMap::new();
    for (aid, ticker, name, class, kind, net, cur, fx, pay, acc, gross, withheld) in rows {
        if accounts.as_ref().is_some_and(|a| !a.contains(&acc)) {
            continue;
        }
        // Cotação da moeda em reais na data do pagamento (a da operação, se informada).
        let rate = if cur == "BRL" {
            Some(Decimal::ONE)
        } else {
            match fx.and_then(|f| f.parse::<Decimal>().ok()) {
                Some(r) => Some(r),
                None => crate::fx::rate(conn, &cur, "BRL", &pay)?.map(|(r, ..)| r),
            }
        };
        let to_brl = |v: i64| {
            rate.map(|r| cents(Decimal::from(v) / Decimal::ONE_HUNDRED * r))
                .unwrap_or(0)
        };
        let net_brl = to_brl(net);
        let class = AssetClass::parse(&class)?;
        if class == AssetClass::Crypto {
            // Quantities received in crypto (staking, "earn", airdrop, mining), at the market
            // value of the day. Held abroad, they are income of a financial investment abroad
            // (Lei 14.754/2023 art. 3º §1º; Perguntas e Respostas IRPF 2026, question 473):
            // 15% in the yearly summary. Held in Brazil, the Q&A does not cover the case: they
            // are only listed, with no tax computed.
            let gross_brl = to_brl(gross);
            if crypto_brazil.contains(&acc) {
                let e = crypto_rewards.entry(aid.clone()).or_insert(IncomeLine {
                    asset_id: aid,
                    ticker,
                    name,
                    amount: 0,
                });
                e.amount += gross_brl;
            } else {
                foreign_income += gross_brl;
            }
            continue;
        }
        if class.is_foreign_listed() {
            // Lei 14.754/2023 art. 2º §1º: 15% sobre o rendimento, sem dedução (o bruto); o
            // imposto pago lá fora vira crédito (art. 4º), limitado ao IR brasileiro daquele
            // rendimento (§1º), convertido na data do pagamento (§2º).
            let (gross_brl, tax_brl) = (to_brl(gross), to_brl(withheld));
            foreign_income += gross_brl;
            foreign_tax_paid += tax_brl;
            let asset = crate::assets::get(conn, &aid)?;
            if credit_allowed(&asset) {
                foreign_credit += tax_brl.min(cents(
                    Decimal::from(gross_brl) / Decimal::ONE_HUNDRED * r.foreign_rate,
                ));
            } else {
                foreign_no_credit += tax_brl;
            }
            continue;
        }
        let target = match (kind.as_str(), class) {
            ("jcp", _) => &mut jcp,
            ("fii_income", _) | (_, AssetClass::Fii) => &mut fii,
            _ => &mut div,
        };
        let e = target.entry(aid.clone()).or_insert(IncomeLine {
            asset_id: aid,
            ticker,
            name,
            amount: 0,
        });
        e.amount += net_brl;
    }
    // Bens e direitos: posições em 31/12 do ano e do ano anterior, pelo custo.
    let mut holdings = vec![];
    let custody = crypto_custody(conn)?;
    let ids_all = traded_assets(conn)?;
    let end = NaiveDate::from_ymd_opt(year, 12, 31).expect("data");
    let prev = NaiveDate::from_ymd_opt(year - 1, 12, 31).expect("data");
    for id in ids_all {
        let book = load_book(conn, &id, accounts.as_deref())?;
        let st = crate::portfolio::engine::replay(conn, &book, end)?;
        let sp = crate::portfolio::engine::replay(conn, &book, prev)?;
        let a = &book.asset;
        if st.quantity().is_zero() && sp.quantity().is_zero() {
            continue;
        }
        let (mut code, mut label) = bens_code(conn, a)?;
        if a.class == AssetClass::Crypto {
            holdings.extend(crypto_holdings(
                conn,
                a,
                accounts.as_deref(),
                (end, prev),
                (code, label),
                &custody,
            )?);
            continue;
        }
        let plan = if a.class == AssetClass::Pension {
            crate::pension::get_plan(conn, &a.id)?.map(|p| p.plan_type)
        } else {
            None
        };
        if plan == Some(crate::pension::PlanType::Pgbl) {
            code = "—";
            label = "PGBL (não vai em Bens e Direitos: os aportes do ano entram em Pagamentos Efetuados, código 36, até 12% da renda tributável)";
        }
        if plan == Some(crate::pension::PlanType::Efpc) {
            code = "—";
            label = "Fundo de pensão (EFPC: não vai em Bens e Direitos; as contribuições do ano entram em Pagamentos Efetuados, como previdência complementar, até 12% da renda tributável)";
        }
        let country = if a.class.is_us() {
            "Estados Unidos"
        } else if a.class.is_foreign_listed() {
            // Outras bolsas: o país da bolsa (ou o informado no ativo).
            country_name(
                a.exchange
                    .as_ref()
                    .map(|e| e.country.as_str())
                    .or(a.country.as_deref())
                    .unwrap_or(""),
            )
        } else {
            "Brasil"
        };
        holdings.push(AssetHolding {
            asset_id: a.id.clone(),
            ticker: a.ticker.clone(),
            name: a.name.clone(),
            class_label: a.class_label.clone(),
            group_code: code.into(),
            description: format!(
                "{label}: {} {} — {}. Custo médio de aquisição.",
                st.quantity().normalize(),
                a.ticker.clone().unwrap_or_default(),
                a.name
            ),
            quantity_prev: sp.quantity().normalize().to_string(),
            cost_prev: cents(sp.cost_base()),
            quantity: st.quantity().normalize().to_string(),
            cost: cents(st.cost_base()),
            country: country.into(),
            account_id: None,
            custodian: None,
            optional: false,
        });
    }
    holdings.sort_by(|a, b| {
        a.group_code
            .cmp(&b.group_code)
            .then(a.ticker.cmp(&b.ticker))
    });
    // Lei 14.754/2023 art. 9º: o prejuízo compensa ganhos do mesmo ano e o saldo passa para
    // os anos seguintes (não abate dividendos e juros comuns).
    let foreign_realized = foreign_realized_in(conn, accounts.as_deref(), year)?;
    let loss_in = foreign_loss_before(conn, accounts.as_deref(), year)?;
    let gain_after_loss = (foreign_realized - loss_in).max(0);
    let loss_out = (loss_in - foreign_realized).max(0);
    let tax_before_credit = cents(
        Decimal::from(gain_after_loss + foreign_income) / Decimal::ONE_HUNDRED * r.foreign_rate,
    );
    let credit = foreign_credit.min(tax_before_credit);
    Ok(TaxYear {
        year,
        member_id: member_id.map(String::from),
        loss_common: pool(LossPool::Common),
        loss_day_trade: pool(LossPool::DayTrade),
        loss_fii: pool(LossPool::Fii),
        irrf_lei_11033_left: months
            .last()
            .map_or(0, |m| m.irrf_carried_out - m.irrf_day_trade_carried_out),
        irrf_day_trade_left: months.last().map_or(0, |m| m.irrf_day_trade_carried_out),
        total_tax: months.iter().map(|m| m.tax).sum(),
        total_darf: months.iter().map(|m| m.darf_amount).sum(),
        exempt_stock_gains: months
            .iter()
            .flat_map(|m| &m.categories)
            .filter(|c| c.category == TaxCategory::Stocks)
            .map(|c| c.exempt_gain)
            .sum(),
        exempt_crypto_gains: months
            .iter()
            .filter_map(|m| m.crypto.as_ref())
            .filter(|c| c.exempt)
            .map(|c| c.gain)
            .sum(),
        crypto_rewards: crypto_rewards.into_values().collect(),
        dividends: div.into_values().collect(),
        dividends_over_limit: dividends_over_limit(conn, accounts.as_deref(), year)?,
        fii_income: fii.into_values().collect(),
        jcp: jcp.into_values().collect(),
        holdings,
        foreign: ForeignSummary {
            realized: foreign_realized,
            income: foreign_income,
            tax_paid_abroad: foreign_tax_paid,
            tax_credit: credit,
            tax_without_credit: foreign_no_credit,
            loss_carried_in: loss_in,
            loss_carried_out: loss_out,
            estimated_tax: tax_before_credit - credit,
        },
        months,
        disclaimer: t("nucleo-impostos-ir-aviso"),
    })
}
