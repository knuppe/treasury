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
