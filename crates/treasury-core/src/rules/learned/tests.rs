use super::*;
use crate::reports::fixture::{self, cat, expense, new_db, write};
use crate::time::parse_date;

#[test]
fn three_times_the_same_category_offers_the_rule() {
    let today = parse_date("2026-10-15").unwrap();
    let mut t = new_db();
    let (market, bakery) = write(&mut t.db, |tx| {
        let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
        let market = cat(tx, "Alimentação › Mercado");
        let bakery = cat(tx, "Alimentação › Padaria");
        // Same market, three times in the same category, plus two purchases not yet categorized.
        for d in ["2026-07-05", "2026-08-05", "2026-09-05"] {
            expense(
                tx,
                &acc,
                d,
                -20_000,
                Some(&market),
                None,
                "SUPERMERCADO ZAFFARI 0123",
            );
        }
        expense(
            tx,
            &acc,
            "2026-10-02",
            -18_000,
            None,
            None,
            "Supermercado Zaffari 0456",
        );
        expense(
            tx,
            &acc,
            "2026-10-09",
            -9_000,
            None,
            None,
            "SUPERMERCADO ZAFFARI 0123",
        );
        // Only twice: not yet.
        for d in ["2026-08-10", "2026-09-10"] {
            expense(
                tx,
                &acc,
                d,
                -1_500,
                Some(&bakery),
                None,
                "PADARIA DO BAIRRO",
            );
        }
        // Three times, but in different categories: no pattern.
        expense(
            tx,
            &acc,
            "2026-07-20",
            -5_000,
            Some(&market),
            None,
            "LOJA MISTA CENTRO",
        );
        expense(
            tx,
            &acc,
            "2026-08-20",
            -5_000,
            Some(&bakery),
            None,
            "LOJA MISTA CENTRO",
        );
        expense(
            tx,
            &acc,
            "2026-09-20",
            -5_000,
            Some(&market),
            None,
            "LOJA MISTA CENTRO",
        );
        Ok((market, bakery))
    });
    let conn = t.db.conn();
    let found = learned(conn, today).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    let l = &found[0];
    assert_eq!(l.key, "supermercado zaffari");
    assert_eq!(l.category_id, market);
    assert_eq!(l.category_path, "Alimentação › Mercado");
    assert_eq!((l.count, l.uncategorized), (3, 2));
    assert_eq!(l.rule.actions.category_id.as_deref(), Some(market.as_str()));
    assert_eq!(l.rule.conditions.len(), 1);
    let _ = bakery;

    // Once the rule is created, the suggestion goes away: it already covers the merchant.
    let rule = l.rule.clone();
    write(&mut t.db, |tx| super::super::create(tx, &rule));
    assert!(learned(t.db.conn(), today).unwrap().is_empty());
}

#[test]
fn an_ignored_merchant_is_not_offered_again() {
    let today = parse_date("2026-10-15").unwrap();
    let mut t = new_db();
    write(&mut t.db, |tx| {
        let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
        let c = cat(tx, "Transporte");
        for d in ["2026-07-05", "2026-08-05", "2026-09-05"] {
            expense(
                tx,
                &acc,
                d,
                -3_000,
                Some(&c),
                None,
                "POSTO IPIRANGA AV BRASIL",
            );
        }
        // Outside the 12-month window does not count.
        for d in ["2025-01-05", "2025-02-05", "2025-03-05"] {
            expense(tx, &acc, d, -3_000, Some(&c), None, "ACADEMIA ANTIGA");
        }
        Ok(())
    });
    let conn = t.db.conn();
    let found = learned(conn, today).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    ignore(conn, &found[0].key).unwrap();
    assert!(learned(conn, today).unwrap().is_empty());
    assert!(ignore(conn, " ").is_err());
}

#[test]
fn one_other_consistent_transaction_is_enough_after_an_edit() {
    let today = parse_date("2026-11-20").unwrap();
    let mut t = new_db();
    let (edited, alone, mixed, ruled, other_bakery) = write(&mut t.db, |tx| {
        let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
        let food = cat(tx, "Alimentação › Padaria");
        let fun = cat(tx, "Lazer");
        // The edited one, one more with the same category and two uncategorized.
        let edited = expense(
            tx,
            &acc,
            "2026-11-10",
            -900,
            Some(&food),
            None,
            "PADARIA SOL 01",
        );
        expense(
            tx,
            &acc,
            "2026-10-10",
            -800,
            Some(&food),
            None,
            "Padaria Sol 02",
        );
        expense(tx, &acc, "2026-09-10", -700, None, None, "PADARIA SOL 03");
        expense(tx, &acc, "2026-08-10", -700, None, None, "PADARIA SOL 04");
        // Alone: no other transaction of the merchant.
        let alone = expense(
            tx,
            &acc,
            "2026-11-11",
            -500,
            Some(&food),
            None,
            "QUITANDA LUA",
        );
        // Another category in the merchant's history: no pattern.
        let mixed = expense(
            tx,
            &acc,
            "2026-11-12",
            -500,
            Some(&food),
            None,
            "EMPORIO MAR 1",
        );
        expense(
            tx,
            &acc,
            "2026-10-12",
            -500,
            Some(&fun),
            None,
            "EMPORIO MAR 2",
        );
        // An active rule already covers the merchant.
        let ruled = expense(
            tx,
            &acc,
            "2026-11-13",
            -500,
            Some(&food),
            None,
            "CAFE ESTRELA 1",
        );
        expense(tx, &acc, "2026-10-13", -500, None, None, "CAFE ESTRELA 2");
        super::super::create(
            tx,
            &RuleInput {
                name: "Café".into(),
                priority: None,
                active: None,
                match_all: None,
                conditions: vec![super::super::RuleCondition {
                    field: super::super::RuleField::Description,
                    op: super::super::RuleOp::Contains,
                    value: serde_json::json!("cafe estrela"),
                    value2: None,
                }],
                actions: super::super::RuleActions {
                    category_id: Some(food.clone()),
                    ..Default::default()
                },
            },
        )?;
        // Only forecast, split or old transactions besides it: they do not count.
        let other_bakery = expense(
            tx,
            &acc,
            "2026-11-14",
            -500,
            Some(&food),
            None,
            "DOCERIA NUVEM 1",
        );
        let planned = expense(tx, &acc, "2026-12-14", -500, None, None, "DOCERIA NUVEM 2");
        tx.execute(
            "UPDATE txn SET status = 'planned' WHERE id = ?1",
            [&planned],
        )?;
        expense(tx, &acc, "2025-01-14", -500, None, None, "DOCERIA NUVEM 3");
        Ok((edited, alone, mixed, ruled, other_bakery))
    });
    let conn = t.db.conn();
    let offer = offer_for_txn(conn, std::slice::from_ref(&edited), today)
        .unwrap()
        .expect("offer");
    assert_eq!(offer.key, "padaria sol");
    assert_eq!((offer.count, offer.uncategorized), (2, 2));
    assert_eq!(offer.category_path, "Alimentação › Padaria");
    assert_eq!(
        offer.rule.actions.category_id.as_deref(),
        Some(offer.category_id.as_str())
    );
    for id in [&alone, &mixed, &ruled, &other_bakery] {
        assert!(
            offer_for_txn(conn, std::slice::from_ref(id), today)
                .unwrap()
                .is_none(),
            "{id}"
        );
    }
    // The passive list keeps its threshold of three.
    assert!(learned(conn, today).unwrap().is_empty());

    // Bulk: one offer at most, the one that resolves the most uncategorized.
    let both = offer_for_txn(conn, &[alone.clone(), edited.clone()], today)
        .unwrap()
        .unwrap();
    assert_eq!(both.key, "padaria sol");

    // "Do not suggest" turns it off.
    ignore(conn, "padaria sol").unwrap();
    assert!(offer_for_txn(conn, &[edited], today).unwrap().is_none());
}

#[test]
fn transfers_and_split_transactions_get_no_offer() {
    let today = parse_date("2026-11-20").unwrap();
    let mut t = new_db();
    let split = write(&mut t.db, |tx| {
        let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
        let food = cat(tx, "Alimentação");
        let split = expense(
            tx,
            &acc,
            "2026-11-10",
            -900,
            Some(&food),
            None,
            "ARMAZEM RIO 1",
        );
        expense(tx, &acc, "2026-10-10", -900, None, None, "ARMAZEM RIO 2");
        tx.execute(
            "INSERT INTO txn_split (id, txn_id, amount, category_id, created_at, updated_at)
                 VALUES ('s1', ?1, -900, ?2, 'x', 'x')",
            [&split, &food],
        )?;
        Ok(split)
    });
    assert!(
        offer_for_txn(t.db.conn(), &[split], today)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_nameless_pix_with_the_same_amount_offers_a_rule_by_amount() {
    let today = parse_date("2026-11-20").unwrap();
    let mut t = new_db();
    let (edited, alone, mixed, other_account, uncategorized) = write(&mut t.db, |tx| {
        let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
        let poup = fixture::account(tx, "Outra", "checking", "BRL", 0, "2026-01-01");
        let maid = cat(tx, "Moradia › Diarista e serviços domésticos");
        let fun = cat(tx, "Lazer");
        // Every week the same nameless Pix: two before, one still uncategorized.
        for d in ["2026-10-30", "2026-11-06"] {
            expense(tx, &acc, d, -18_000, Some(&maid), None, "PIX ENVIADO");
        }
        let uncategorized = expense(tx, &acc, "2026-11-13", -18_000, None, None, "PIX ENVIADO");
        let edited = expense(
            tx,
            &acc,
            "2026-11-20",
            -18_000,
            Some(&maid),
            None,
            "PIX ENVIADO",
        );
        // Another amount: only one other transaction, not enough.
        expense(
            tx,
            &acc,
            "2026-11-01",
            -5_000,
            Some(&fun),
            None,
            "PIX ENVIADO",
        );
        let alone = expense(
            tx,
            &acc,
            "2026-11-08",
            -5_000,
            Some(&fun),
            None,
            "PIX ENVIADO",
        );
        // Another category with the same amount and text: no pattern.
        for d in ["2026-10-02", "2026-10-09"] {
            expense(tx, &acc, d, -7_700, Some(&maid), None, "PIX ENVIADO");
        }
        expense(
            tx,
            &acc,
            "2026-10-16",
            -7_700,
            Some(&fun),
            None,
            "PIX ENVIADO",
        );
        let mixed = expense(
            tx,
            &acc,
            "2026-10-23",
            -7_700,
            Some(&maid),
            None,
            "PIX ENVIADO",
        );
        // The same in another account does not count.
        let other_account = expense(
            tx,
            &poup,
            "2026-11-20",
            -18_000,
            Some(&maid),
            None,
            "PIX ENVIADO",
        );
        Ok((edited, alone, mixed, other_account, uncategorized))
    });
    let conn = t.db.conn();
    let offer = offer_for_txn(conn, std::slice::from_ref(&edited), today)
        .unwrap()
        .expect("offer by amount");
    let basis = offer.by_amount.clone().unwrap();
    assert_eq!(
        (basis.amount, basis.text.as_str()),
        (-18_000, "pix enviado")
    );
    assert_eq!(basis.method, "Pix");
    assert_eq!((offer.count, offer.uncategorized), (3, 1));
    assert_eq!(offer.rule.conditions.len(), 3);
    assert!(offer.key.starts_with("amount:"));
    for id in [&alone, &mixed, &other_account] {
        assert!(
            offer_for_txn(conn, std::slice::from_ref(id), today)
                .unwrap()
                .is_none(),
            "{id}"
        );
    }
    // The rule is valid and sorts the uncategorized one.
    let mut t2 = t;
    let rule = offer.rule.clone();
    write(&mut t2.db, |tx| super::super::create(tx, &rule).map(|_| ()));
    let conn = t2.db.conn();
    let set = RuleSet::load_active(conn).unwrap();
    let facts = facts_for(conn, Some(std::slice::from_ref(&uncategorized)))
        .unwrap()
        .remove(0);
    assert_eq!(
        set.evaluate(&facts.subject()).category_id.as_deref(),
        Some(offer.category_id.as_str())
    );
    // With the rule active, nothing more to offer.
    assert!(
        offer_for_txn(conn, std::slice::from_ref(&edited), today)
            .unwrap()
            .is_none()
    );
}

#[test]
fn do_not_suggest_works_for_the_rule_by_amount() {
    let today = parse_date("2026-11-20").unwrap();
    let mut t = new_db();
    let edited = write(&mut t.db, |tx| {
        let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
        let maid = cat(tx, "Moradia › Diarista e serviços domésticos");
        for d in ["2026-10-30", "2026-11-06"] {
            expense(tx, &acc, d, -18_000, Some(&maid), None, "Pix enviado 0611");
        }
        Ok(expense(
            tx,
            &acc,
            "2026-11-13",
            -18_000,
            Some(&maid),
            None,
            "PIX ENVIADO",
        ))
    });
    let conn = t.db.conn();
    let offer = offer_for_txn(conn, std::slice::from_ref(&edited), today)
        .unwrap()
        .unwrap();
    ignore(conn, &offer.key).unwrap();
    assert!(
        offer_for_txn(conn, std::slice::from_ref(&edited), today)
            .unwrap()
            .is_none()
    );
    // The merchant list never groups nameless descriptions by amount.
    assert!(
        learned(conn, today)
            .unwrap()
            .iter()
            .all(|r| r.by_amount.is_none())
    );
}
