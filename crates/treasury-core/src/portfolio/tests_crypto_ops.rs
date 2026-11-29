//! Crypto operations (`portfolio::crypto_ops`): swap, transfer between accounts and received
//! quantity, through the position, the lists, the returns and the tax.

use rusqlite::params;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use super::crypto_ops::{self, CryptoRewardInput, CryptoSwapInput, CryptoTransferInput};
use super::*;
use crate::assets::{self, AssetClass};
use crate::changes::{Author, record};
use crate::market::{PriceRow, upsert_prices};
use crate::storage::Db;
use crate::tax::{CryptoPlace, engine as tax};
use crate::time::parse_date;
use crate::vault::KDF_TEST;

/// A family in reais with an exchange in Brazil (`xp`), an own wallet (`wallet`) and an
/// exchange abroad in dollars (`fora`), the dollar at R$ 5.
fn db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        crate::household::seed(tx, "Família", "BRL", &["Ana".into()])?;
        crate::categories::seed_defaults(tx)?;
        for (id, name, kind, cur) in [
            ("xp", "Corretora Exemplo", "brokerage", "BRL"),
            ("wallet", "Carteira fria", "other", "BRL"),
            ("fora", "Exchange lá fora", "foreign", "USD"),
        ] {
            tx.execute(
                "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, '2024-01-01', 'x', 'x')",
                params![id, name, kind, cur],
            )?;
        }
        tx.execute(
            "INSERT INTO fx_rate (id, date, base, quote, rate, source, fetched_at, created_at, updated_at)
             VALUES ('fx1', '2026-01-02', 'USD', 'BRL', '5', 'manual', 'x', 'x', 'x')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    tax::set_crypto_custody(db.conn(), "wallet", Some(CryptoPlace::SelfCustody)).unwrap();
    tax::set_crypto_custody(db.conn(), "fora", Some(CryptoPlace::Abroad)).unwrap();
    (dir, db)
}

/// A crypto asset quoted in `currency`.
fn crypto(db: &mut Db, ticker: &str, currency: &str) -> String {
    let input: assets::AssetInput = serde_json::from_value(serde_json::json!({
        "ticker": ticker, "name": ticker, "class": "crypto", "currency": currency,
    }))
    .unwrap();
    record(db.conn_mut(), &Author::user(), "a", |tx| {
        assets::create(tx, &input)
    })
    .unwrap()
    .value
}

fn buy(db: &mut Db, asset: &str, account: &str, date: &str, qty: &str, price: &str) {
    trade(db, asset, account, date, TradeSide::Buy, qty, price).unwrap();
}

fn trade(
    db: &mut Db,
    asset: &str,
    account: &str,
    date: &str,
    side: TradeSide,
    qty: &str,
    price: &str,
) -> crate::error::Result<String> {
    let t: TradeInput = serde_json::from_value(serde_json::json!({
        "asset_id": asset, "account_id": account, "date": date, "side": side,
        "quantity": qty, "price": price, "cash_movement": false,
    }))
    .unwrap();
    record(db.conn_mut(), &Author::user(), "op", |tx| {
        records::create_trade(tx, &t)
    })
    .map(|r| r.value)
}

fn price(db: &Db, asset: &str, date: &str, close: Decimal) {
    upsert_prices(
        db.conn(),
        asset,
        &[PriceRow {
            date: parse_date(date).unwrap(),
            open: None,
            high: None,
            low: None,
            close,
            adj_close: None,
            volume: None,
        }],
        "test",
    )
    .unwrap();
}

fn write<T>(
    db: &mut Db,
    f: impl FnOnce(&rusqlite::Transaction<'_>) -> crate::error::Result<T>,
) -> crate::error::Result<T> {
    record(db.conn_mut(), &Author::user(), "op", f).map(|r| r.value)
}

/// Quantity and cost in reais of an asset in the given accounts on a date.
fn held(db: &Db, asset: &str, accounts: &[&str], on: &str) -> (Decimal, Decimal, Decimal) {
    let ids: Vec<String> = accounts.iter().map(|a| a.to_string()).collect();
    let book = engine::load_book(db.conn(), asset, Some(&ids)).unwrap();
    let st = engine::replay(db.conn(), &book, parse_date(on).unwrap()).unwrap();
    (
        st.quantity(),
        st.cost_base().round_dp(2),
        st.realized_base().round_dp(2),
    )
}

fn trades_of(db: &Db, asset: &str) -> Vec<Trade> {
    records::list_trades(
        db.conn(),
        &TradeFilter {
            asset_id: Some(asset.into()),
            ..Default::default()
        },
    )
    .unwrap()
}

fn swap_input(
    from: &str,
    q_from: &str,
    to: &str,
    q_to: &str,
    value: Option<i64>,
) -> CryptoSwapInput {
    CryptoSwapInput {
        account_id: "xp".into(),
        date: "2026-03-10".into(),
        from_asset_id: from.into(),
        from_quantity: q_from.into(),
        to_asset_id: to.into(),
        to_quantity: q_to.into(),
        value,
        fees: None,
        notes: None,
        replace_id: None,
    }
}

/// Perguntas e Respostas IRPF 2026, question 653: one crypto used to acquire another is a
/// disposal at the market value in reais. The swap writes a sale of the one and a purchase of
/// the other at that value, with no cash, and the sale counts in the month's crypto tax.
#[test]
fn a_swap_sells_one_crypto_and_buys_the_other_at_the_market_value() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    let eth = crypto(&mut db, "ETH", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "1", "300000");
    // 0.1 BTC for 2 ETH, worth R$ 36,000 on the day: cost R$ 30,000, gain R$ 6,000.
    let sell = write(&mut db, |tx| {
        crypto_ops::swap(tx, &swap_input(&btc, "0.1", &eth, "2", Some(3_600_000)))
    })
    .unwrap();
    assert_eq!(
        held(&db, &btc, &["xp"], "2026-12-31"),
        (dec!(0.9), dec!(270000), dec!(6000))
    );
    assert_eq!(
        held(&db, &eth, &["xp"], "2026-12-31"),
        (dec!(2), dec!(36000), dec!(0))
    );

    let b = trades_of(&db, &btc);
    let leg = b.iter().find(|t| t.id == sell).unwrap();
    assert_eq!(
        (leg.side, leg.kind),
        (TradeSide::Sell, Some(TradeKind::Swap))
    );
    assert_eq!(leg.counterpart.as_deref(), Some("ETH"));
    assert_eq!((leg.cash_amount, leg.txn_id.is_none()), (0, true));
    let e = trades_of(&db, &eth);
    assert_eq!(
        (e[0].kind, e[0].link_id.clone()),
        (Some(TradeKind::Swap), leg.link_id.clone())
    );
    assert_eq!(e[0].counterpart.as_deref(), Some("BTC"));

    // The sale leg is in the month's crypto tax: R$ 36,000 sold, above the R$ 35,000 limit.
    let m = tax::month(db.conn(), None, "2026-03").unwrap();
    let c = m.crypto.unwrap();
    assert_eq!((c.sales, c.gain, c.exempt), (3_600_000, 600_000, false));

    // A leg is not edited alone, and deleting one leg takes the other.
    let patch: TradePatch =
        serde_json::from_value(serde_json::json!({"id": sell, "quantity": "0.2"})).unwrap();
    assert!(write(&mut db, |tx| records::update_trade(tx, &patch)).is_err());
    write(&mut db, |tx| records::delete_trade(tx, &e[0].id)).unwrap();
    assert_eq!(
        held(&db, &btc, &["xp"], "2026-12-31"),
        (dec!(1), dec!(300000), dec!(0))
    );
    assert!(trades_of(&db, &eth).is_empty());
}

/// Without a value, the swap takes the app's quote of the crypto given, at the day's exchange
/// rate; each leg keeps its own currency and the same value in reais. Editing records the
/// operation again in place of the old one.
#[test]
fn a_swap_defaults_to_the_quote_and_converts_each_leg_currency() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "USD");
    let eth = crypto(&mut db, "ETH", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "1", "60000");
    price(&db, &btc, "2026-03-10", dec!(72000));
    // No quote of either: the value has to be given.
    let sol = crypto(&mut db, "SOL", "BRL");
    let ada = crypto(&mut db, "ADA", "BRL");
    buy(&mut db, &sol, "xp", "2026-01-05", "10", "500");
    assert!(
        write(&mut db, |tx| crypto_ops::swap(
            tx,
            &swap_input(&sol, "1", &ada, "100", None)
        ))
        .is_err()
    );

    // 0.1 BTC at US$ 72,000 × R$ 5 = R$ 36,000.
    let first = write(&mut db, |tx| {
        crypto_ops::swap(tx, &swap_input(&btc, "0.1", &eth, "2", None))
    })
    .unwrap();
    let leg = trades_of(&db, &btc)
        .into_iter()
        .find(|t| t.id == first)
        .unwrap();
    assert_eq!(
        (leg.price.as_str(), leg.fx_rate.as_deref()),
        ("72000", Some("5"))
    );
    assert_eq!(
        held(&db, &eth, &["xp"], "2026-12-31"),
        (dec!(2), dec!(36000), dec!(0))
    );
    // The cost of the BTC sold was US$ 6,000 × 5 = R$ 30,000: gain of R$ 6,000.
    assert_eq!(held(&db, &btc, &["xp"], "2026-12-31").2, dec!(6000));

    // Edit: 0.2 BTC for 4 ETH replaces the first operation.
    let mut again = swap_input(&btc, "0.2", &eth, "4", None);
    again.replace_id = Some(first);
    write(&mut db, |tx| crypto_ops::swap(tx, &again)).unwrap();
    assert_eq!(held(&db, &btc, &["xp"], "2026-12-31").0, dec!(0.8));
    assert_eq!(
        held(&db, &eth, &["xp"], "2026-12-31"),
        (dec!(4), dec!(72000), dec!(0))
    );
    assert_eq!(trades_of(&db, &eth).len(), 1);

    // A swap needs the quantity in the account, two different cryptos and crypto assets.
    assert!(
        write(&mut db, |tx| crypto_ops::swap(
            tx,
            &swap_input(&btc, "5", &eth, "1", None)
        ))
        .is_err()
    );
    assert!(
        write(&mut db, |tx| crypto_ops::swap(
            tx,
            &swap_input(&btc, "0.1", &btc, "1", None)
        ))
        .is_err()
    );
}

fn transfer_input(
    asset: &str,
    from: &str,
    to: &str,
    sent: &str,
    received: Option<&str>,
) -> CryptoTransferInput {
    CryptoTransferInput {
        asset_id: asset.into(),
        from_account_id: from.into(),
        to_account_id: to.into(),
        date: "2026-03-10".into(),
        quantity: sent.into(),
        received_quantity: received.map(String::from),
        notes: None,
        replace_id: None,
    }
}

/// A transfer between accounts moves the position with its cost and is never a sale: nothing
/// is realized, nothing shows in the sales ledger or in the month's tax, and the network fee
/// taken from what arrives leaves the cost whole.
#[test]
fn a_transfer_carries_the_cost_and_is_never_a_sale() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "1", "300000");
    let out = write(&mut db, |tx| {
        crypto_ops::transfer(
            tx,
            &transfer_input(&btc, "xp", "wallet", "0.5", Some("0.499")),
        )
    })
    .unwrap();
    // Each account on its own, and the two together.
    assert_eq!(
        held(&db, &btc, &["xp"], "2026-12-31"),
        (dec!(0.5), dec!(150000), dec!(0))
    );
    assert_eq!(
        held(&db, &btc, &["wallet"], "2026-12-31"),
        (dec!(0.499), dec!(150000), dec!(0))
    );
    assert_eq!(
        held(&db, &btc, &["xp", "wallet"], "2026-12-31"),
        (dec!(0.999), dec!(300000), dec!(0))
    );
    let rows = trades_of(&db, &btc);
    let leg = rows.iter().find(|t| t.id == out).unwrap();
    assert_eq!(
        (leg.kind, leg.counterpart.as_deref()),
        (Some(TradeKind::Transfer), Some("Carteira fria"))
    );
    assert_eq!(leg.cash_amount, 0);

    // With both legs in the book, the transfer is one step that leaves the cost as it was (the
    // cost layers of the sales ledger keep their purchase dates).
    let book = engine::load_book(db.conn(), &btc, None).unwrap();
    let mut steps = vec![];
    engine::replay_observed(
        db.conn(),
        &book,
        parse_date("2026-12-31").unwrap(),
        &mut |s| {
            steps.push((
                s.qty_before,
                s.qty_after,
                s.cost_before,
                s.cost_after,
                s.sell.is_some(),
            ));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(
        steps,
        vec![
            (dec!(0), dec!(1), dec!(0), dec!(300000), false),
            (dec!(1), dec!(0.999), dec!(300000), dec!(300000), false),
        ]
    );

    // Not a sale anywhere: no month in the crypto tax, nothing in the sales ledger, and the
    // bought and sold totals of the asset ignore it.
    assert!(
        tax::compute_months(db.conn(), None, "2026-12")
            .unwrap()
            .is_empty()
    );
    let report = sales::sales(
        db.conn(),
        &serde_json::from_value(serde_json::json!({"to": "2026-12-31", "deflator": "none"}))
            .unwrap(),
    )
    .unwrap();
    assert!(report.rows.is_empty());
    let summary = trade_summary::summary(
        db.conn(),
        &serde_json::from_value(serde_json::json!({"asset_id": btc})).unwrap(),
    )
    .unwrap();
    assert_eq!((summary.buys.count, summary.sells.count), (1, 0));

    // A later sale from the wallet uses the pool's average cost (R$ 300,000 ÷ 0.999).
    trade(
        &mut db,
        &btc,
        "wallet",
        "2026-04-10",
        TradeSide::Sell,
        "0.499",
        "400000",
    )
    .unwrap();
    let m = tax::month(db.conn(), None, "2026-04").unwrap();
    let c = m.crypto.unwrap();
    assert_eq!(c.sales, 19_960_000);
    let cost = (dec!(300000) / dec!(0.999) * dec!(0.499)).round_dp(2);
    assert_eq!(Decimal::from(c.gain) / dec!(100), dec!(199600) - cost);

    // More than the account holds, the same account twice, more received than sent: refused.
    for bad in [
        transfer_input(&btc, "xp", "wallet", "9", None),
        transfer_input(&btc, "xp", "xp", "0.1", None),
        transfer_input(&btc, "xp", "wallet", "0.1", Some("0.2")),
    ] {
        assert!(write(&mut db, |tx| crypto_ops::transfer(tx, &bad)).is_err());
    }
}

/// Leaving the Brazil pool for an exchange abroad: the quantity goes out at the average cost
/// with no gain and does not count in the R$ 35,000 total; abroad it enters at the cost it
/// left with, so a later sale there has the right gain in the yearly summary.
#[test]
fn a_transfer_abroad_leaves_the_brazil_pool_at_cost() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "1", "300000");
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "fora", "0.4", None))
    })
    .unwrap();
    assert!(
        tax::compute_months(db.conn(), None, "2026-12")
            .unwrap()
            .is_empty()
    );
    // Sale in Brazil of what stayed: 0.1 at R$ 350,000, cost R$ 30,000.
    trade(
        &mut db,
        &btc,
        "xp",
        "2026-04-10",
        TradeSide::Sell,
        "0.1",
        "350000",
    )
    .unwrap();
    let c = tax::month(db.conn(), None, "2026-04")
        .unwrap()
        .crypto
        .unwrap();
    assert_eq!((c.sales, c.gain), (3_500_000, 500_000));
    // Sale abroad: 0.4 at R$ 400,000, cost carried R$ 120,000: R$ 40,000 in the year.
    trade(
        &mut db,
        &btc,
        "fora",
        "2026-05-10",
        TradeSide::Sell,
        "0.4",
        "400000",
    )
    .unwrap();
    let y = tax::year(db.conn(), None, 2026).unwrap();
    assert_eq!(y.foreign.realized, 4_000_000);
    // May has a sale abroad only: it counts in the total sold, with no gain in Brazil.
    let c = tax::month(db.conn(), None, "2026-05")
        .unwrap()
        .crypto
        .unwrap();
    assert_eq!((c.sales, c.sales_brazil, c.gain), (16_000_000, 0, 0));
}

fn reward_input(
    asset: &str,
    account: &str,
    kind: TradeKind,
    qty: &str,
    value: Option<i64>,
) -> CryptoRewardInput {
    CryptoRewardInput {
        asset_id: asset.into(),
        account_id: account.into(),
        date: "2026-03-10".into(),
        quantity: qty.into(),
        kind,
        value,
        notes: None,
        replace_id: None,
    }
}

/// A quantity received (staking, airdrop, mining) enters at the market value of the day, which
/// becomes its cost, paired with an income of the same value: the result counts it as income
/// and the flows cancel, so it is return and not a contribution. In Brazil it is only listed
/// in the yearly summary; abroad it is income of an investment abroad.
#[test]
fn a_received_quantity_enters_at_market_value_with_its_income() {
    let (_d, mut db) = db();
    let eth = crypto(&mut db, "ETH", "BRL");
    buy(&mut db, &eth, "xp", "2026-01-05", "10", "10000");
    price(&db, &eth, "2026-03-10", dec!(12000));
    // 0.05 ETH of staking at R$ 12,000: R$ 600.
    let id = write(&mut db, |tx| {
        crypto_ops::reward(
            tx,
            &reward_input(&eth, "xp", TradeKind::Staking, "0.05", None),
        )
    })
    .unwrap();
    assert_eq!(
        held(&db, &eth, &["xp"], "2026-12-31"),
        (dec!(10.05), dec!(100600), dec!(0))
    );
    let row = trades_of(&db, &eth)
        .into_iter()
        .find(|t| t.id == id)
        .unwrap();
    assert_eq!((row.kind, row.cash_amount), (Some(TradeKind::Staking), 0));
    let incomes = records::list_income(db.conn(), Some(&eth), None, None).unwrap();
    assert_eq!(incomes.len(), 1);
    assert_eq!(
        (
            incomes[0].gross,
            incomes[0].source.as_str(),
            incomes[0].txn_id.is_none()
        ),
        (60_000, crypto_ops::REWARD_SOURCE, true)
    );
    assert_eq!(Some(incomes[0].id.clone()), row.link_id);

    // The position's result counts the R$ 600 as income, and the flows of the day cancel.
    let book = engine::load_book(db.conn(), &eth, None).unwrap();
    let (p, flows) = engine::position_view(
        db.conn(),
        &book,
        parse_date("2026-03-11").unwrap(),
        crate::indices::Deflator::None,
        None,
    )
    .unwrap();
    assert_eq!(p.income_base, 60_000);
    let on_the_day: f64 = flows
        .iter()
        .filter(|f| f.date == parse_date("2026-03-10").unwrap())
        .map(|f| f.amount)
        .sum();
    assert!(on_the_day.abs() < 0.005, "{on_the_day}");

    // Yearly summary: in Brazil, listed and not taxed.
    let y = tax::year(db.conn(), None, 2026).unwrap();
    assert_eq!(y.crypto_rewards.len(), 1);
    assert_eq!((y.crypto_rewards[0].amount, y.foreign.income), (60_000, 0));
    assert!(y.dividends.is_empty());

    // Abroad: an airdrop of 2 units worth R$ 1,000 given by hand is income abroad.
    buy(&mut db, &eth, "fora", "2026-01-05", "1", "10000");
    write(&mut db, |tx| {
        crypto_ops::reward(
            tx,
            &reward_input(&eth, "fora", TradeKind::Airdrop, "2", Some(100_000)),
        )
    })
    .unwrap();
    let y = tax::year(db.conn(), None, 2026).unwrap();
    assert_eq!(
        (y.crypto_rewards[0].amount, y.foreign.income),
        (60_000, 100_000)
    );

    // Deleting the quantity takes its income; deleting an income takes its quantity.
    write(&mut db, |tx| records::delete_trade(tx, &id)).unwrap();
    let incomes = records::list_income(db.conn(), Some(&eth), None, None).unwrap();
    assert_eq!(incomes.len(), 1);
    write(&mut db, |tx| records::delete_income(tx, &incomes[0].id)).unwrap();
    assert_eq!(held(&db, &eth, &["xp", "fora"], "2026-12-31").0, dec!(11));

    // Only the kinds of a received quantity are accepted.
    assert!(
        write(&mut db, |tx| {
            crypto_ops::reward(
                tx,
                &reward_input(&eth, "xp", TradeKind::Swap, "1", Some(100)),
            )
        })
        .is_err()
    );
}

/// Deleting both legs of an operation in one batch deletes it once, and the operations only
/// apply to crypto.
#[test]
fn batch_delete_and_class_checks() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "1", "300000");
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "wallet", "0.5", None))
    })
    .unwrap();
    let legs: Vec<String> = trades_of(&db, &btc)
        .into_iter()
        .filter(|t| t.kind == Some(TradeKind::Transfer))
        .map(|t| t.id)
        .collect();
    assert_eq!(legs.len(), 2);
    let once = records::without_linked_repeats(db.conn(), legs.clone()).unwrap();
    assert_eq!(once, vec![legs[0].clone()]);
    write(&mut db, |tx| {
        for id in &once {
            records::delete_trade(tx, id)?;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(held(&db, &btc, &["xp"], "2026-12-31").0, dec!(1));

    let stock: assets::AssetInput = serde_json::from_value(serde_json::json!({
        "ticker": "PETR4", "name": "Petrobras", "class": "stock_br",
    }))
    .unwrap();
    let petr = write(&mut db, |tx| assets::create(tx, &stock)).unwrap();
    buy(&mut db, &petr, "xp", "2026-01-05", "100", "30");
    assert!(
        write(&mut db, |tx| {
            crypto_ops::transfer(tx, &transfer_input(&petr, "xp", "wallet", "10", None))
        })
        .is_err()
    );
    let _ = AssetClass::Crypto;
}

// ---------------------------------------------------------------------------
// Scenarios of the independent review

fn sell(db: &mut Db, asset: &str, account: &str, date: &str, qty: &str, price: &str) {
    trade(db, asset, account, date, TradeSide::Sell, qty, price).unwrap();
}

/// A sale and a transfer inside the Brazil pool on the same day: the transfer must not inflate
/// the pool between its legs. 2 BTC at R$ 100,000 each; 1 sold at R$ 150,000 and 1 moved to
/// the own wallet on the same day: the gain is R$ 50,000 and the BTC that moved keeps its
/// R$ 100,000.
#[test]
fn a_transfer_inside_the_pool_on_the_day_of_a_sale_leaves_the_average_alone() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "2", "100000");
    sell(&mut db, &btc, "xp", "2026-03-10", "1", "150000");
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "wallet", "1", None))
    })
    .unwrap();
    let c = tax::month(db.conn(), None, "2026-03")
        .unwrap()
        .crypto
        .unwrap();
    assert_eq!((c.sales, c.gain, c.loss), (15_000_000, 5_000_000, 0));
    // What moved is sold later at its cost: no gain.
    sell(&mut db, &btc, "wallet", "2026-04-10", "1", "100000");
    let c = tax::month(db.conn(), None, "2026-04")
        .unwrap()
        .crypto
        .unwrap();
    assert_eq!((c.gain, c.loss), (0, 0));
}

/// A transfer between the pools moves the quantity at the origin pool's average cost, and the
/// other pool receives exactly that cost: none is created or lost. Brazil holds 1 BTC bought
/// at R$ 100,000 at the exchange and 1 bought at R$ 300,000 in the own wallet (average
/// R$ 200,000); the one at the exchange goes abroad.
#[test]
fn a_transfer_between_pools_carries_the_pool_average() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "1", "100000");
    buy(&mut db, &btc, "wallet", "2026-01-06", "1", "300000");
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "fora", "1", None))
    })
    .unwrap();
    // Bens e Direitos on 31/12: R$ 200,000 in the wallet and R$ 200,000 abroad.
    let y = tax::year(db.conn(), None, 2026).unwrap();
    let mut items: Vec<(String, String, i64)> = y
        .holdings
        .iter()
        .map(|h| {
            (
                h.account_id.clone().unwrap_or_default(),
                h.quantity.clone(),
                h.cost,
            )
        })
        .collect();
    items.sort();
    assert_eq!(
        items,
        vec![
            ("fora".to_string(), "1".to_string(), 20_000_000),
            ("wallet".to_string(), "1".to_string(), 20_000_000),
        ]
    );
    // Sold abroad the next year for R$ 250,000: R$ 50,000 of gain, not R$ 150,000.
    sell(&mut db, &btc, "fora", "2027-02-10", "1", "250000");
    let y = tax::year(db.conn(), None, 2027).unwrap();
    assert_eq!(y.foreign.realized, 5_000_000);
    // What stayed in Brazil is sold for R$ 250,000: the same R$ 50,000.
    sell(&mut db, &btc, "wallet", "2027-03-10", "1", "250000");
    let c = tax::month(db.conn(), None, "2027-03")
        .unwrap()
        .crypto
        .unwrap();
    assert_eq!(c.gain, 5_000_000);
}

/// The other direction: the pool abroad (two institutions, average R$ 200,000) sends 1 BTC to
/// the exchange in Brazil, which receives it at that average.
#[test]
fn a_transfer_into_brazil_enters_at_the_average_abroad() {
    let (_d, mut db) = db();
    tax::set_crypto_custody(db.conn(), "wallet", Some(CryptoPlace::Abroad)).unwrap();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "fora", "2026-01-05", "1", "100000");
    buy(&mut db, &btc, "wallet", "2026-01-06", "1", "300000");
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "fora", "xp", "1", None))
    })
    .unwrap();
    sell(&mut db, &btc, "xp", "2026-04-10", "1", "250000");
    let c = tax::month(db.conn(), None, "2026-04")
        .unwrap()
        .crypto
        .unwrap();
    assert_eq!((c.sales_brazil, c.gain), (25_000_000, 5_000_000));
    // Abroad stays 1 BTC at R$ 200,000.
    let y = tax::year(db.conn(), None, 2026).unwrap();
    assert_eq!(
        y.holdings
            .iter()
            .map(|h| (h.account_id.clone().unwrap_or_default(), h.cost))
            .collect::<Vec<_>>(),
        vec![("wallet".to_string(), 20_000_000)]
    );
}

/// Editing a purchase keeps its place in the day: bought and sent to the wallet on the same
/// day, then the purchase price is corrected. The family still holds 1 BTC, not 2.
#[test]
fn an_edited_purchase_stays_before_the_transfer_of_the_same_day() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    let bought = trade(
        &mut db,
        &btc,
        "xp",
        "2026-03-10",
        TradeSide::Buy,
        "1",
        "100000",
    )
    .unwrap();
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "wallet", "1", None))
    })
    .unwrap();
    let patch: TradePatch =
        serde_json::from_value(serde_json::json!({"id": bought, "price": "110000"})).unwrap();
    write(&mut db, |tx| records::update_trade(tx, &patch)).unwrap();
    assert_eq!(
        held(&db, &btc, &["xp", "wallet"], "2026-12-31"),
        (dec!(1), dec!(110000), dec!(0))
    );
    assert_eq!(held(&db, &btc, &["xp"], "2026-12-31").0, dec!(0));

    // The same with a swap that feeds a transfer: re-recording the swap keeps it first.
    let eth = crypto(&mut db, "ETH", "BRL");
    buy(&mut db, &eth, "xp", "2026-01-05", "10", "10000");
    let sol = crypto(&mut db, "SOL", "BRL");
    let first = write(&mut db, |tx| {
        crypto_ops::swap(tx, &swap_input(&eth, "1", &sol, "50", Some(1_000_000)))
    })
    .unwrap();
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&sol, "xp", "wallet", "50", None))
    })
    .unwrap();
    let mut again = swap_input(&eth, "1", &sol, "50", Some(1_200_000));
    again.replace_id = Some(first);
    write(&mut db, |tx| crypto_ops::swap(tx, &again)).unwrap();
    assert_eq!(
        held(&db, &sol, &["xp", "wallet"], "2026-12-31"),
        (dec!(50), dec!(12000), dec!(0))
    );
}

/// A transfer larger than the position (its purchase was deleted) warns like an uncovered
/// sale and brings nothing in: no quantity out of nothing. Leaving the Brazil pool, the month
/// is flagged incomplete with a note.
#[test]
fn a_transfer_larger_than_the_position_warns_and_moves_only_what_left() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    let first = trade(
        &mut db,
        &btc,
        "xp",
        "2026-01-05",
        TradeSide::Buy,
        "0.4",
        "100000",
    )
    .unwrap();
    buy(&mut db, &btc, "xp", "2026-01-06", "0.6", "100000");
    let out = write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "fora", "1", None))
    })
    .unwrap();
    write(&mut db, |tx| records::delete_trade(tx, &first)).unwrap();

    let book = engine::load_book(db.conn(), &btc, None).unwrap();
    let st = engine::replay(db.conn(), &book, parse_date("2026-12-31").unwrap()).unwrap();
    // Only the 0.6 the position had moved, with its R$ 60,000.
    assert_eq!(
        (st.quantity(), st.cost_base().round_dp(2)),
        (dec!(0.6), dec!(60000))
    );
    assert_eq!(st.uncovered, vec![(out, dec!(0.4))]);
    assert_eq!(st.warnings.len(), 1);

    let m = tax::month(db.conn(), None, "2026-03").unwrap();
    assert!(m.incomplete && m.crypto.is_none());
    assert_eq!(m.notes.len(), 1);
    // Abroad arrived 0.6 BTC at R$ 60,000.
    let y = tax::year(db.conn(), None, 2026).unwrap();
    assert_eq!(
        y.holdings
            .iter()
            .map(|h| (h.quantity.clone(), h.cost))
            .collect::<Vec<_>>(),
        vec![("0.6".to_string(), 6_000_000)]
    );
}

/// A transfer between two accounts of the family is not a flow: the daily return of the day
/// is the price change, not diluted by the cost that changed accounts; in the book of one
/// account alone the position arrives at the market value of the day. A received quantity is
/// return, not a contribution.
#[test]
fn transfers_and_received_quantities_do_not_distort_the_returns() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-03-02", "1", "480000");
    price(&db, &btc, "2026-03-02", dec!(480000));
    price(&db, &btc, "2026-03-09", dec!(500000));
    price(&db, &btc, "2026-03-10", dec!(510000));
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "wallet", "1", None))
    })
    .unwrap();
    let args = |method: &str| -> PerformanceArgs {
        serde_json::from_value(serde_json::json!({
            "from_month": "2026-03", "to_month": "2026-03", "deflator": "none",
            "method": method,
        }))
        .unwrap()
    };
    let daily = engine::performance(db.conn(), &args("daily")).unwrap();
    let r = daily.monthly[0].unwrap();
    assert!((r - 0.0625).abs() < 1e-9, "{r}");
    assert_eq!(daily.net_contributions, vec![48_000_000]);

    // A staking yield worth R$ 5,000 the same day: income in the bridge, and neither a
    // contribution nor a withdrawal.
    write(&mut db, |tx| {
        crypto_ops::reward(
            tx,
            &reward_input(&btc, "wallet", TradeKind::Staking, "0.01", Some(500_000)),
        )
    })
    .unwrap();
    let monthly = engine::performance(db.conn(), &args("monthly")).unwrap();
    assert_eq!(monthly.net_contributions, vec![48_000_000]);
    let b = bridge::bridge(db.conn(), &args("monthly")).unwrap();
    assert_eq!(
        (b.lines.contributions, b.lines.withdrawals, b.lines.income),
        (48_000_000, 0, 500_000)
    );
    // 1.01 BTC at R$ 510,000 on the last day with a quote.
    assert_eq!(b.lines.end_value, 51_510_000);
    assert_eq!(b.lines.delta, 51_510_000 - 48_000_000);
}

/// In the book of one account alone, a transfer leg is a flow at the market value of the day
/// (the XIRR of that account), whatever cost it carries; with both legs in the book it is no
/// flow at all.
#[test]
fn a_transfer_leg_alone_in_a_book_flows_at_market_value() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-03-02", "1", "480000");
    price(&db, &btc, "2026-03-10", dec!(510000));
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "wallet", "1", None))
    })
    .unwrap();
    let on = parse_date("2026-12-31").unwrap();
    let flows_of = |accounts: Option<&[String]>| -> Vec<f64> {
        let book = engine::load_book(db.conn(), &btc, accounts).unwrap();
        engine::position_view(db.conn(), &book, on, crate::indices::Deflator::None, None)
            .unwrap()
            .1
            .iter()
            .filter(|f| f.date == parse_date("2026-03-10").unwrap())
            .map(|f| f.amount)
            .collect()
    };
    // The wallet alone: the BTC arrived worth R$ 510,000; the exchange alone: it left worth
    // the same; the family: nothing moved.
    assert_eq!(flows_of(Some(&["wallet".to_string()])), vec![-510000.0]);
    assert_eq!(flows_of(Some(&["xp".to_string()])), vec![510000.0]);
    assert!(flows_of(None).is_empty());
}

/// The default value of a swap or of a received quantity does not come from an old quote: a
/// close more than a few days before the operation asks for the value.
#[test]
fn a_stale_quote_is_not_the_default_value() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    let eth = crypto(&mut db, "ETH", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "1", "300000");
    price(&db, &btc, "2026-01-05", dec!(300000));
    // The operations are on 2026-03-10: the quote is two months old.
    let err = write(&mut db, |tx| {
        crypto_ops::swap(tx, &swap_input(&btc, "0.1", &eth, "2", None))
    })
    .unwrap_err();
    assert!(err.to_string().contains("2026-01-05"), "{err}");
    assert!(
        write(&mut db, |tx| {
            crypto_ops::reward(
                tx,
                &reward_input(&btc, "xp", TradeKind::Staking, "0.01", None),
            )
        })
        .is_err()
    );
    // With the value given it goes through.
    write(&mut db, |tx| {
        crypto_ops::swap(tx, &swap_input(&btc, "0.1", &eth, "2", Some(4_000_000)))
    })
    .unwrap();
    // A close of two days before still stands in.
    price(&db, &btc, "2026-03-08", dec!(400000));
    write(&mut db, |tx| {
        crypto_ops::reward(
            tx,
            &reward_input(&btc, "xp", TradeKind::Staking, "0.01", None),
        )
    })
    .unwrap();
    assert_eq!(
        held(&db, &btc, &["xp"], "2026-12-31").0,
        dec!(1) - dec!(0.1) + dec!(0.01)
    );
}

/// A crypto sale with no exchange rate to reais on its date is not silently left out of the
/// R$ 35,000 total: the month is flagged incomplete with a note.
#[test]
fn a_crypto_sale_without_an_exchange_rate_flags_the_month() {
    let (_d, mut db) = db();
    let eth = crypto(&mut db, "ETH", "USD");
    // Before the first exchange rate in the vault (2026-01-02).
    db.conn()
        .execute_batch(
            "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, currency, created_at, updated_at)
             SELECT 'b1', id, 'fora', '2025-11-03', 'buy', '2', '3000', 'USD', 'x1', 'x1' FROM asset WHERE ticker = 'ETH';
             INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, currency, created_at, updated_at)
             SELECT 's1', id, 'fora', '2025-12-10', 'sell', '1', '3500', 'USD', 'x2', 'x2' FROM asset WHERE ticker = 'ETH';",
        )
        .unwrap();
    let _ = eth;
    let m = tax::month(db.conn(), None, "2025-12").unwrap();
    assert!(m.incomplete);
    assert_eq!(m.notes.len(), 1);
    assert_eq!(m.crypto.unwrap().sales, 0);
}

/// With the accounts of one member only, the other leg of a transfer is not in the book: the
/// exit leaves at the pool's average and the entry comes in at the cost recorded on the leg.
#[test]
fn a_transfer_to_another_member_uses_the_cost_on_the_leg() {
    let (_d, mut db) = db();
    db.conn()
        .execute_batch(
            "INSERT INTO member (id, name, created_at, updated_at) VALUES ('m2', 'Bia', 'x', 'x');
             INSERT INTO account_member (account_id, member_id)
             SELECT 'xp', id FROM member WHERE id <> 'm2' LIMIT 1;
             INSERT INTO account_member (account_id, member_id) VALUES ('wallet', 'm2');",
        )
        .unwrap();
    let m1: String = db
        .conn()
        .query_row("SELECT id FROM member WHERE id <> 'm2'", [], |r| r.get(0))
        .unwrap();
    let btc = crypto(&mut db, "BTC", "BRL");
    buy(&mut db, &btc, "xp", "2026-01-05", "2", "100000");
    write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "wallet", "1", None))
    })
    .unwrap();
    sell(&mut db, &btc, "wallet", "2026-04-10", "1", "150000");
    sell(&mut db, &btc, "xp", "2026-05-10", "1", "150000");
    let gain = |member: Option<&str>, month: &str| {
        tax::month(db.conn(), member, month)
            .unwrap()
            .crypto
            .map(|c| c.gain)
    };
    assert_eq!(gain(Some("m2"), "2026-04"), Some(5_000_000));
    assert_eq!(gain(Some(&m1), "2026-05"), Some(5_000_000));
    assert_eq!(gain(Some(&m1), "2026-04"), None);
    assert_eq!(
        (gain(None, "2026-04"), gain(None, "2026-05")),
        (Some(5_000_000), Some(5_000_000))
    );
}

/// The income of a received quantity is stored as "other", and the record says what the
/// quantity was (the kind of the trade row tied to it), in the income list and in the ledger.
/// Any other income has no such kind.
#[test]
fn the_income_of_a_received_quantity_says_what_it_was() {
    let (_d, mut db) = db();
    let eth = crypto(&mut db, "ETH", "BRL");
    buy(&mut db, &eth, "xp", "2026-01-05", "10", "10000");
    write(&mut db, |tx| {
        crypto_ops::reward(
            tx,
            &reward_input(&eth, "xp", TradeKind::Staking, "0.05", Some(60_000)),
        )
    })
    .unwrap();
    write(&mut db, |tx| {
        crypto_ops::reward(
            tx,
            &CryptoRewardInput {
                date: "2026-03-12".into(),
                ..reward_input(&eth, "xp", TradeKind::Airdrop, "1", Some(1_200_000))
            },
        )
    })
    .unwrap();
    // An income typed by hand on the same asset: not a received quantity.
    let manual: IncomeInput = serde_json::from_value(serde_json::json!({
        "asset_id": eth, "account_id": "xp", "kind": "other", "pay_date": "2026-03-15",
        "gross": 5_000, "cash_movement": false,
    }))
    .unwrap();
    write(&mut db, |tx| records::create_income(tx, &manual)).unwrap();

    // Newest first.
    let incomes = records::list_income(db.conn(), Some(&eth), None, None).unwrap();
    assert_eq!(
        incomes
            .iter()
            .map(|i| (i.pay_date.as_str(), i.kind, i.reward))
            .collect::<Vec<_>>(),
        vec![
            ("2026-03-15", IncomeKind::Other, None),
            ("2026-03-12", IncomeKind::Other, Some(TradeKind::Airdrop)),
            ("2026-03-10", IncomeKind::Other, Some(TradeKind::Staking)),
        ]
    );
    // The field leaves the JSON when there is nothing to say.
    let json = serde_json::to_value(&incomes).unwrap();
    assert_eq!(json[0].get("reward"), None);
    assert_eq!(json[2]["reward"], "staking");

    let ledger = income_ledger::build_on(
        db.conn(),
        &income_ledger::LedgerArgs {
            asset_id: Some(eth.clone()),
            ..Default::default()
        },
        parse_date("2026-04-01").unwrap(),
    )
    .unwrap();
    let mut seen: Vec<(String, Option<TradeKind>)> = ledger
        .entries
        .iter()
        .filter_map(|e| e.recorded.as_ref())
        .map(|r| (r.pay_date.clone(), r.reward))
        .collect();
    seen.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        seen,
        vec![
            ("2026-03-10".to_string(), Some(TradeKind::Staking)),
            ("2026-03-12".to_string(), Some(TradeKind::Airdrop)),
            ("2026-03-15".to_string(), None),
        ]
    );
    // A received quantity is its own source and is paid in crypto: nothing to check and no
    // cash to wait for. The income typed by hand still asks where it came from.
    for e in &ledger.entries {
        let reward = e.recorded.as_ref().is_some_and(|r| r.reward.is_some());
        assert_eq!(
            (
                e.state == income_ledger::EntryState::Matches,
                e.cash_pending
            ),
            (reward, !reward),
            "{:?}",
            e.pay_date
        );
        assert_eq!(e.note.is_none(), reward);
    }
    assert_eq!(
        (ledger.counts.unexpected, ledger.counts.cash_pending),
        (1, 1)
    );
    // The three count in what was received: R$ 600 + R$ 12,000 + R$ 50.
    assert_eq!(ledger.received_base, 1_265_000);
}

/// A transfer larger than the position enters the list of sales without a recorded purchase
/// marked as a transfer, and "To resolve" words it as a transfer: alone, with its own title;
/// next to a sale, as a sentence after the sale's text.
#[test]
fn a_transfer_larger_than_the_position_is_listed_as_a_transfer() {
    let (_d, mut db) = db();
    let btc = crypto(&mut db, "BTC", "BRL");
    let first = trade(
        &mut db,
        &btc,
        "xp",
        "2026-01-05",
        TradeSide::Buy,
        "0.4",
        "100000",
    )
    .unwrap();
    buy(&mut db, &btc, "xp", "2026-01-06", "0.6", "100000");
    let out = write(&mut db, |tx| {
        crypto_ops::transfer(tx, &transfer_input(&btc, "xp", "fora", "1", None))
    })
    .unwrap();
    write(&mut db, |tx| records::delete_trade(tx, &first)).unwrap();

    let list = uncovered::list(db.conn(), &Default::default()).unwrap();
    assert_eq!((list.open, list.open_transfers, list.rows.len()), (1, 1, 1));
    assert_eq!(
        (
            list.rows[0].trade_id.as_str(),
            list.rows[0].transfer,
            list.rows[0].missing_quantity.as_str()
        ),
        (out.as_str(), true, "0.4")
    );
    let today = parse_date("2026-04-01").unwrap();
    let item = |db: &Db| {
        crate::attention::list(db.conn(), today)
            .unwrap()
            .items
            .into_iter()
            .find(|i| i.id == crate::attention::UNCOVERED_SALES_ID)
            .unwrap()
    };
    let only = item(&db);
    assert_eq!(only.title, "1 transferência maior que a posição");
    assert!(only.body.starts_with("A transferência tirou da conta"));
    assert_eq!(only.count, 1);

    // A sale of another crypto with no purchase at all: the sale's wording, and the transfer
    // in a sentence of its own.
    let eth = crypto(&mut db, "ETH", "BRL");
    let bought = trade(
        &mut db,
        &eth,
        "xp",
        "2026-02-01",
        TradeSide::Buy,
        "2",
        "10000",
    )
    .unwrap();
    sell(&mut db, &eth, "xp", "2026-02-10", "2", "12000");
    write(&mut db, |tx| records::delete_trade(tx, &bought)).unwrap();
    let list = uncovered::list(db.conn(), &Default::default()).unwrap();
    assert_eq!((list.open, list.open_transfers), (2, 1));
    assert_eq!(
        list.rows
            .iter()
            .map(|r| (r.ticker.as_deref(), r.transfer))
            .collect::<Vec<_>>(),
        vec![(Some("BTC"), true), (Some("ETH"), false)]
    );
    let both = item(&db);
    assert_eq!(both.title, "1 venda sem compra registrada");
    assert!(both.body.starts_with("A venda foi importada"));
    assert!(
        both.body
            .ends_with("Há também 1 transferência entre contas maior que a posição: só o que a conta tinha foi movido.")
    );
    assert_eq!(both.count, 2);

    // Accepted without a cost, the transfer stops asking and the item is the sale's alone.
    uncovered::accept(
        db.conn(),
        &uncovered::UncoveredSaleAcceptArgs {
            trade_id: out,
            accepted: true,
        },
    )
    .unwrap();
    let list = uncovered::list(db.conn(), &Default::default()).unwrap();
    assert_eq!((list.open, list.open_transfers, list.accepted), (1, 0, 1));
    assert!(!item(&db).body.contains("transferência"));
}
