//! Crypto in the demo vault (`DemoProfile::crypto`): an exchange account and an own wallet,
//! bitcoin, ether and a dollar stablecoin, and one of each operation that is not a plain
//! purchase: a swap of stablecoin for ether, a transfer of the ether to the wallet (the network
//! fee comes out of what arrives) and the staking yield of the months after it.
//!
//! Nothing here moves cash, and the draw is its own (taken from the profile's seed), so a
//! profile with crypto has the same everyday history as the same profile without it.

use chrono::NaiveDate;
use serde_json::json;

use super::{Gen, Rng, input, on, seed_from};
use crate::error::Result;
use crate::ids::Id;
use crate::portfolio::TradeKind;
use crate::portfolio::crypto_ops::{self, CryptoRewardInput, CryptoSwapInput, CryptoTransferInput};
use crate::tax::CryptoPlace;
use crate::time::fmt_date;

/// A coin of the sample, with its made-up price in dollars.
struct Coin {
    ticker: &'static str,
    name: &'static str,
    usd: f64,
    /// Monthly drift and volatility of the price in dollars.
    drift: f64,
    vol: f64,
}

const BITCOIN: Coin = Coin {
    ticker: "BTC",
    name: "Bitcoin",
    usd: 60_000.0,
    drift: 0.02,
    vol: 0.12,
};
const ETHER: Coin = Coin {
    ticker: "ETH",
    name: "Ethereum",
    usd: 2_400.0,
    drift: 0.015,
    vol: 0.15,
};
const STABLECOIN: Coin = Coin {
    ticker: "USDC",
    name: "USD Coin",
    usd: 1.0,
    drift: 0.0,
    vol: 0.0,
};

/// Share of the initial amount that starts as stablecoin (the rest is bitcoin).
const STABLE_SHARE: f64 = 0.4;
/// Share of the stablecoin swapped for ether.
const SWAP_SHARE: f64 = 0.5;
/// Fee of the swap, charged in money, as a fraction of its value.
const SWAP_FEE: f64 = 0.002;
/// Ether the network keeps in the transfer to the wallet.
const NETWORK_FEE: f64 = 0.0004;
/// Monthly staking yield, as a fraction of the ether held.
const STAKING_MONTH: f64 = 0.003;

/// Typical units of the family's currency per dollar, only to give the sample a plausible
/// size; the quotes are made up either way.
fn dollar_in(currency: &str) -> f64 {
    match currency {
        "USD" => 1.0,
        "BRL" => 5.4,
        "EUR" => 0.92,
        "GBP" => 0.79,
        "CAD" => 1.38,
        "AUD" => 1.52,
        "CHF" => 0.88,
        "MXN" => 18.0,
        "ARS" => 1_000.0,
        "CLP" => 950.0,
        "JPY" => 150.0,
        _ => 1.0,
    }
}

/// A registered coin with its weekly price in the family's currency.
struct Held {
    id: Id,
    prices: Vec<(NaiveDate, f64)>,
}

impl Held {
    fn price_at(&self, d: NaiveDate) -> f64 {
        self.prices
            .iter()
            .take_while(|(pd, _)| *pd <= d)
            .last()
            .or(self.prices.first())
            .map(|(_, v)| *v)
            .unwrap_or(0.0)
    }
}

/// Quantity with six decimal places, rounded down.
fn qty(v: f64) -> f64 {
    (v * 1e6).floor() / 1e6
}

fn text(v: f64, places: usize) -> String {
    format!("{v:.places$}")
}

/// Registers the coin with a weekly price in `currency`: the dollar price in a random walk,
/// times the dollar in the family's currency (which also moves a little outside the dollar).
fn register(g: &Gen<'_, '_>, rng: &mut Rng, coin: &Coin, currency: &str) -> Result<Held> {
    let id = crate::assets::create(
        g.tx,
        &input(json!({
            "name": coin.name,
            "ticker": coin.ticker,
            "class": "crypto",
            "currency": currency,
            "price_provider": "manual",
            "notes": g.t("demodados-ativo-nota"),
        }))?,
    )?;
    let dollar = dollar_in(currency);
    // The stablecoin in a dollar family stays at parity; elsewhere it follows the dollar.
    let fx_vol = if currency == "USD" { 0.0 } else { 0.02 };
    let places = if coin.usd * dollar < 100.0 { 4 } else { 2 };
    let mut prices = vec![];
    let mut usd = coin.usd * rng.range(1.0 - coin.vol / 2.0, 1.0 + coin.vol / 2.0);
    let mut fx = dollar * rng.range(1.0 - fx_vol, 1.0 + fx_vol);
    let mut d = g.start;
    while d <= g.today {
        prices.push((d, text(usd * fx, places).parse().unwrap_or(usd * fx)));
        let week = 1.0 + coin.drift / 4.33 + coin.vol / 2.08 * rng.range(-1.0, 1.0);
        usd = (usd * week).max(coin.usd * 0.2);
        fx = (fx * (1.0 + fx_vol / 2.08 * rng.range(-1.0, 1.0))).clamp(dollar * 0.8, dollar * 1.2);
        d += chrono::Duration::days(7);
    }
    if prices.last().map(|(pd, _)| *pd) != Some(g.today) {
        prices.push((g.today, text(usd * fx, places).parse().unwrap_or(usd * fx)));
    }
    let rows: Vec<crate::market::PriceRow> = prices
        .iter()
        .map(|(pd, v)| crate::market::PriceRow {
            date: *pd,
            open: None,
            high: None,
            low: None,
            close: text(*v, places).parse().unwrap_or_default(),
            adj_close: None,
            volume: None,
        })
        .collect();
    crate::market::upsert_prices(g.tx, &id, &rows, "manual")?;
    Ok(Held { id, prices })
}

/// Buys `amount` (smallest unit of the family's currency) of the coin at the start of the
/// history, without moving cash (the position was already there); returns the quantity.
fn buy(g: &Gen<'_, '_>, h: &Held, account: &str, amount: i64) -> Result<f64> {
    let price = h.price_at(g.start);
    if price <= 0.0 {
        return Ok(0.0);
    }
    let q = qty(amount as f64 / g.unit / price);
    if q <= 0.0 {
        return Ok(0.0);
    }
    crate::portfolio::records::create_trade(
        g.tx,
        &input(json!({
            "asset_id": h.id,
            "account_id": account,
            "date": fmt_date(g.start),
            "side": "buy",
            "quantity": text(q, 6),
            "price": text(price, 4),
            "cash_movement": false,
        }))?,
    )?;
    Ok(q)
}

/// Generates the crypto of the profile; returns how many assets were registered.
pub(super) fn generate(g: &mut Gen<'_, '_>) -> Result<u32> {
    let p = g.p;
    if p.crypto <= 0 {
        return Ok(0);
    }
    let mut rng = Rng(seed_from(p) ^ 0x6372_7970_746f_2d31);
    let currency = crate::household::base_currency(g.tx)?;
    let opening = fmt_date(g.start.pred_opt().unwrap_or(g.start));
    let adults: Vec<Id> = p.adults.iter().filter_map(|a| g.member(&a.name)).collect();
    let exchange = g.account(json!({
        "name": g.t("demodados-cripto-corretora"),
        "kind": "brokerage",
        "institution_name": g.t("demodados-cripto-corretora-instituicao"),
        "member_ids": adults,
        "opening_date": opening,
    }))?;
    let wallet = g.account(json!({
        "name": g.t("demodados-cripto-carteira"),
        "kind": "other",
        "member_ids": adults,
        "opening_date": opening,
    }))?;
    // Where the crypto is held, for the Brazilian tax: the exchange in Brazil, the wallet in
    // the person's own custody.
    if g.s.brazil() {
        crate::tax::engine::set_crypto_custody(g.tx, &exchange, Some(CryptoPlace::Brazil))?;
        crate::tax::engine::set_crypto_custody(g.tx, &wallet, Some(CryptoPlace::SelfCustody))?;
    }
    let bitcoin = register(g, &mut rng, &BITCOIN, &currency)?;
    let ether = register(g, &mut rng, &ETHER, &currency)?;
    let stable = register(g, &mut rng, &STABLECOIN, &currency)?;
    let in_stable = (p.crypto as f64 * STABLE_SHARE).round() as i64;
    buy(g, &bitcoin, &exchange, p.crypto - in_stable)?;
    let stable_qty = buy(g, &stable, &exchange, in_stable)?;

    // The swap, the transfer and the yields, each in its month of the history.
    let months = g.months();
    let n = months.len();
    let swap_day = on(months[n / 3], 8);
    let give = qty(stable_qty * SWAP_SHARE);
    let get = qty(give * stable.price_at(swap_day) / ether.price_at(swap_day).max(f64::EPSILON));
    if swap_day > g.today || give <= 0.0 || get <= 0.0 {
        return Ok(3);
    }
    let value = give * stable.price_at(swap_day) * g.unit;
    crypto_ops::swap(
        g.tx,
        &CryptoSwapInput {
            account_id: exchange.clone(),
            date: fmt_date(swap_day),
            from_asset_id: stable.id.clone(),
            from_quantity: text(give, 6),
            to_asset_id: ether.id.clone(),
            to_quantity: text(get, 6),
            value: Some((value.round() as i64).max(1)),
            fees: Some((value * SWAP_FEE).round() as i64),
            notes: None,
            replace_id: None,
        },
    )?;
    let transfer_day = on(months[n / 2], 18);
    let arrives = qty(get - NETWORK_FEE);
    if transfer_day > g.today || arrives <= 0.0 {
        return Ok(3);
    }
    crypto_ops::transfer(
        g.tx,
        &CryptoTransferInput {
            asset_id: ether.id.clone(),
            from_account_id: exchange,
            to_account_id: wallet.clone(),
            date: fmt_date(transfer_day),
            quantity: text(get, 6),
            received_quantity: Some(text(arrives, 6)),
            notes: None,
            replace_id: None,
        },
    )?;
    let mut staked = arrives;
    for month in months.iter().skip(n / 2 + 1) {
        let day = on(*month, 1);
        let earned = qty(staked * STAKING_MONTH);
        if day > g.today || earned <= 0.0 {
            continue;
        }
        // The demo quotes are weekly, so the value is given like in the swap: the command
        // refuses a default taken from a quote older than a few days.
        let value = earned * ether.price_at(day) * g.unit;
        crypto_ops::reward(
            g.tx,
            &CryptoRewardInput {
                asset_id: ether.id.clone(),
                account_id: wallet.clone(),
                date: fmt_date(day),
                quantity: text(earned, 6),
                kind: TradeKind::Staking,
                value: Some((value.round() as i64).max(1)),
                notes: None,
                replace_id: None,
            },
        )?;
        staked += earned;
    }
    Ok(3)
}
