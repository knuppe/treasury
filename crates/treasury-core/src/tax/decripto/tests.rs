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
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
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
