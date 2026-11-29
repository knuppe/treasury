//! Old repeats: the same expense noted by hand and imported in the same account, from before
//! the import learned to adopt noted transactions (docs/import-matching.md). Invented merchants
//! and amounts only.

use rusqlite::params;
use serde_json::{Value, json};

use super::duplicates::{self, RepeatField, RepeatKeep};
use crate::api::Actor;
use crate::import::testutil::TestEnv;

fn batch(env: &TestEnv, account: &str) {
    env.db
        .conn()
        .execute(
            "INSERT OR IGNORE INTO import_batch (id, filename, format, file_sha256, account_id,
                    total_rows, inserted, duplicates, errors, created_at, updated_at)
             VALUES ('b-old', 'antigo.ofx', 'ofx', 'x', ?1, 1, 1, 0, '[]', 'x', 'x')",
            [account],
        )
        .unwrap();
}

/// A transaction imported before stage 1 (import batch and bank id), with its own history.
fn imported(
    env: &mut TestEnv,
    account: &str,
    date: &str,
    amount: i64,
    description: &str,
    ext: Option<&str>,
) -> String {
    let id = env.txn(account, date, amount, description, None);
    batch(env, account);
    env.db
        .conn()
        .execute(
            "UPDATE txn SET import_id = 'b-old', external_id = ?2 WHERE id = ?1",
            params![id, ext],
        )
        .unwrap();
    id
}

fn call(env: &mut TestEnv, action: &str, args: Value) -> Value {
    crate::transactions::api::handle(&mut env.ctx(), action, args)
        .unwrap_or_else(|e| panic!("{action}: {e}"))
}

fn resolve(env: &mut TestEnv, pairs: Value) -> Value {
    call(env, "resolve_repeats", json!({ "pairs": pairs }))
}

fn exists(env: &TestEnv, id: &str) -> bool {
    env.count(&format!("SELECT count(*) FROM txn WHERE id = '{id}'")) == 1
}

#[test]
fn the_noted_one_stays_and_adopts_the_bank_data() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let bakery = env.category("Padaria");
    let noted = env.txn(&conta, "2026-09-05", -1_250, "Padaria", Some(&bakery));
    let imp = imported(
        &mut env,
        &conta,
        "2026-09-06",
        -1_250,
        "PAG*PADARIA VILA AZUL",
        Some("FIT-77"),
    );
    // Another expense of the same amount 10 days later is not a repeat (outside the window).
    env.txn(&conta, "2026-09-20", -1_250, "Banca", None);

    let list = duplicates::noted_repeats(env.db.conn()).unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    let r = &list[0];
    assert_eq!(
        (r.noted.id.as_str(), r.imported.id.as_str()),
        (noted.as_str(), imp.as_str())
    );
    assert_eq!(r.keep, RepeatKeep::Noted);
    assert!(r.checked);
    assert!(r.keep_noted.loses.is_empty());
    assert_eq!(duplicates::repeated_count(env.db.conn()).unwrap(), 1);
    let att = crate::attention::list(
        env.db.conn(),
        crate::time::parse_date("2026-09-30").unwrap(),
    )
    .unwrap();
    let item = att
        .items
        .iter()
        .find(|i| i.id == crate::attention::REPEATED_TXNS_ID)
        .expect("counted in To solve");
    assert_eq!(item.count, 1);

    let out = resolve(
        &mut env,
        json!([{ "noted_id": noted, "imported_id": imp, "keep": "noted" }]),
    );
    assert_eq!(out["resolved"], 1, "{out}");
    let cs = out["change_set_id"].as_str().unwrap().to_string();
    assert!(!exists(&env, &imp));
    let (date, ext, batch, cat, notes): (String, String, String, String, String) = env
        .db
        .conn()
        .query_row(
            "SELECT date, external_id, import_id, category_id, notes FROM txn WHERE id = ?1",
            [&noted],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(
        (date.as_str(), ext.as_str(), batch.as_str()),
        ("2026-09-06", "FIT-77", "b-old")
    );
    assert_eq!(cat, bakery);
    assert!(notes.contains("PAG*PADARIA VILA AZUL"), "{notes}");
    assert_eq!(duplicates::repeated_count(env.db.conn()).unwrap(), 0);

    // One change set: undo puts both back as they were.
    env.undo(&cs);
    assert!(exists(&env, &imp));
    assert_eq!(
        env.count(&format!(
            "SELECT count(*) FROM txn WHERE id = '{noted}' AND import_id IS NULL AND date = '2026-09-05'"
        )),
        1
    );
}

impl TestEnv {
    fn undo(&mut self, cs: &str) {
        crate::changes::undo(self.db.conn_mut(), cs).unwrap();
    }
}

#[test]
fn what_only_the_imported_copy_has_is_carried_over() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let market = env.category("Mercado");
    let noted = env.txn(&conta, "2026-09-10", -8_840, "Feira da semana", None);
    // Without a bank id (an old CSV): the adoption keeps the bank fingerprint.
    let imp = imported(
        &mut env,
        &conta,
        "2026-09-12",
        -8_840,
        "HORTIFRUTI SOL",
        None,
    );
    let c = env.db.conn();
    c.execute(
        "UPDATE txn SET category_id = ?2, fingerprint = 'fp-sol' WHERE id = ?1",
        params![imp, market],
    )
    .unwrap();
    c.execute(
        "INSERT INTO tag (id, name, created_at, updated_at) VALUES ('tg', 'feira', 'x', 'x')",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO txn_tag (txn_id, tag_id) VALUES (?1, 'tg')",
        [&imp],
    )
    .unwrap();
    c.execute(
        "INSERT INTO attachment (id, txn_id, filename, mime, size_bytes, sha256, data, created_at, updated_at)
         VALUES ('an', ?1, 'nota.pdf', 'application/pdf', 3, 'x', x'010203', 'x', 'x')",
        [&imp],
    )
    .unwrap();
    c.execute(
        "INSERT INTO receipt (id, date, items_total, paid, origin, txn_id, created_at, updated_at)
         VALUES ('rc', '2026-09-12', 8840, 8840, 'manual', ?1, 'x', 'x')",
        [&imp],
    )
    .unwrap();

    let list = duplicates::noted_repeats(env.db.conn()).unwrap();
    let r = &list[0];
    assert!(r.checked && r.keep == RepeatKeep::Noted, "{r:?}");
    for f in [
        RepeatField::Category,
        RepeatField::Tags,
        RepeatField::Attachments,
        RepeatField::Links,
    ] {
        assert!(
            r.keep_noted.carries.contains(&f),
            "{f:?} in {:?}",
            r.keep_noted
        );
    }
    resolve(
        &mut env,
        json!([{ "noted_id": noted, "imported_id": imp, "keep": "noted" }]),
    );
    let c = env.db.conn();
    let q = |sql: &str| -> i64 { c.query_row(sql, [&noted], |r| r.get(0)).unwrap() };
    assert_eq!(
        q("SELECT count(*) FROM txn WHERE id = ?1 AND category_id IS NOT NULL"),
        1
    );
    assert_eq!(q("SELECT count(*) FROM txn_tag WHERE txn_id = ?1"), 1);
    assert_eq!(q("SELECT count(*) FROM attachment WHERE txn_id = ?1"), 1);
    assert_eq!(q("SELECT count(*) FROM receipt WHERE txn_id = ?1"), 1);
    assert_eq!(
        q(&format!(
            "SELECT count(*) FROM txn WHERE id = ?1 AND external_id = 'noted:{conta}:fp-sol'"
        )),
        1
    );
}

#[test]
fn two_different_categories_come_unchecked_with_the_reason() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let (a, b) = (env.category("Padaria"), env.category("Mercado"));
    let noted = env.txn(&conta, "2026-09-05", -3_300, "Lanche", Some(&a));
    let imp = imported(
        &mut env,
        &conta,
        "2026-09-05",
        -3_300,
        "EMPORIO LUA",
        Some("F1"),
    );
    env.db
        .conn()
        .execute(
            "UPDATE txn SET category_id = ?2 WHERE id = ?1",
            params![imp, b],
        )
        .unwrap();
    let r = &duplicates::noted_repeats(env.db.conn()).unwrap()[0];
    assert!(!r.checked);
    assert_eq!(r.keep, RepeatKeep::Noted);
    assert_eq!(r.keep_noted.loses, vec![RepeatField::Category]);
    assert_eq!(r.keep_imported.loses, vec![RepeatField::Category]);
    // Still resolvable if the person checks it: the one kept keeps its own category.
    resolve(
        &mut env,
        json!([{ "noted_id": noted, "imported_id": imp, "keep": "imported" }]),
    );
    assert!(!exists(&env, &noted));
    let notes: String = env
        .db
        .conn()
        .query_row("SELECT notes FROM txn WHERE id = ?1", [&imp], |r| r.get(0))
        .unwrap();
    assert!(
        notes.contains("Lanche"),
        "the noted description is kept: {notes}"
    );
}

#[test]
fn an_imported_transfer_leg_defaults_to_keeping_the_imported_one() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let poupanca = env.add_account("Poupança Exemplo", "savings");
    // Noted by hand as a single-leg transfer; the bank copy was linked to the savings deposit.
    let noted = env.txn(&conta, "2026-09-08", -50_000, "Guardar", None);
    let imp = imported(
        &mut env,
        &conta,
        "2026-09-08",
        -50_000,
        "TED POUPANCA",
        Some("F2"),
    );
    let other = env.txn(&poupanca, "2026-09-08", 50_000, "TED RECEBIDA", None);
    let c = env.db.conn();
    c.execute("UPDATE txn SET kind = 'transfer' WHERE id = ?1", [&noted])
        .unwrap();
    c.execute(
        "UPDATE txn SET kind = 'transfer', transfer_id = 'tr1' WHERE id IN (?1, ?2)",
        params![imp, other],
    )
    .unwrap();
    let r = &duplicates::noted_repeats(env.db.conn()).unwrap()[0];
    assert_eq!(r.keep_noted.loses, vec![RepeatField::Transfer]);
    assert!(r.keep_imported.loses.is_empty(), "{r:?}");
    assert_eq!(r.keep, RepeatKeep::Imported);
    assert!(r.checked);
    resolve(
        &mut env,
        json!([{ "noted_id": noted, "imported_id": imp, "keep": "imported" }]),
    );
    assert!(!exists(&env, &noted));
    assert_eq!(
        env.count(&format!(
            "SELECT count(*) FROM txn WHERE id = '{imp}' AND transfer_id = 'tr1'"
        )),
        1
    );
}

#[test]
fn linked_on_both_sides_is_left_alone() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let noted = env.txn(&conta, "2026-09-05", -2_000, "Compra", None);
    let imp = imported(
        &mut env,
        &conta,
        "2026-09-05",
        -2_000,
        "LOJA PRISMA",
        Some("F3"),
    );
    for (rc, id) in [("r1", &noted), ("r2", &imp)] {
        env.db
            .conn()
            .execute(
                "INSERT INTO receipt (id, date, items_total, paid, origin, txn_id, created_at, updated_at)
                 VALUES (?1, '2026-09-05', 2000, 2000, 'manual', ?2, 'x', 'x')",
                params![rc, id],
            )
            .unwrap();
    }
    let r = &duplicates::noted_repeats(env.db.conn()).unwrap()[0];
    assert!(!r.checked);
    assert!(r.keep_noted.loses.contains(&RepeatField::Links));
    let out = resolve(
        &mut env,
        json!([{ "noted_id": noted, "imported_id": imp, "keep": "noted" }]),
    );
    assert_eq!(out["resolved"], 0);
    assert_eq!(out["skipped"], json!([imp]));
    assert!(exists(&env, &noted) && exists(&env, &imp));
}

#[test]
fn one_to_one_ignore_and_interface_only() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let noted = env.txn(&conta, "2026-09-05", -900, "Café", None);
    let a = imported(
        &mut env,
        &conta,
        "2026-09-05",
        -900,
        "CAFE ORVALHO",
        Some("F4"),
    );
    imported(
        &mut env,
        &conta,
        "2026-09-06",
        -900,
        "CAFE ORVALHO",
        Some("F5"),
    );
    // Two bank rows, one noted: only one pair.
    let list = duplicates::noted_repeats(env.db.conn()).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].imported.id, a);

    env.actor = Actor::Mcp {
        client: "agente".into(),
        read_only: false,
    };
    let e = crate::transactions::api::handle(
        &mut env.ctx(),
        "resolve_repeats",
        json!({"pairs": [{ "noted_id": noted, "imported_id": a, "keep": "noted" }]}),
    );
    assert!(matches!(e, Err(crate::Error::Forbidden(_))));
    env.actor = Actor::User;

    // "Not the same": the pair goes away and the other bank row is offered instead.
    call(
        &mut env,
        "ignore_repeat",
        json!({ "noted_id": noted, "imported_id": a }),
    );
    let list = duplicates::noted_repeats(env.db.conn()).unwrap();
    assert_eq!(list.len(), 1);
    assert_ne!(list[0].imported.id, a);
    // A pair that is no longer a repeat is skipped.
    let out = resolve(
        &mut env,
        json!([{ "noted_id": noted, "imported_id": a, "keep": "noted" }]),
    );
    assert_eq!(out["resolved"], 0);
    assert!(exists(&env, &a));
}
