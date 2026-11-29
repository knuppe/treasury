//! A transaction noted by hand is not doubled when the bank statement arrives
//! (docs/import-matching.md). Invented merchants and amounts only.

use rusqlite::params;

use super::testutil::TestEnv;
use super::*;
use crate::changes;
use crate::transactions::{NewTxn, TxnKind};

pub(super) fn row(date: &str, amount: i64, description: &str, ext: Option<&str>) -> RowInput {
    RowInput {
        date: date.into(),
        amount,
        description: description.into(),
        payee: None,
        external_id: ext.map(str::to_string),
        notes: None,
        statement_due_date: None,
        card_last4: None,
        orig_amount: None,
        orig_currency: None,
    }
}

pub(super) fn preview_of(env: &mut TestEnv, account: &str, rows: Vec<RowInput>) -> ImportPreview {
    preview_rows(
        &mut env.ctx(),
        &RowsImportArgs {
            account_id: account.into(),
            source: "extrato de teste".into(),
            rows,
            include_possible_duplicates: None,
            statement_due_date: None,
            card_last4: None,
            learn: None,
        },
    )
    .unwrap()
}

#[test]
fn a_hand_noted_expense_is_already_noted_with_the_bank_date_later() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let noted = env.txn(&conta, "2026-10-05", -1_250, "Padaria", None);
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-10-06", -1_250, "PAG*PADARIA SAO JOAO", None),
            row("2026-10-06", -4_000, "LIVRARIA DO CAIS", None),
        ],
    );
    let r = &p.rows[0];
    assert_eq!(r.status, RowStatus::AlreadyNoted);
    assert_eq!(r.manual_id.as_deref(), Some(noted.as_str()));
    assert!(!r.manual_possible);
    let note = r.note.as_deref().unwrap();
    assert!(
        note.contains("“Padaria”") && note.contains("05/10"),
        "{note}"
    );
    assert_eq!(p.rows[1].status, RowStatus::New);
    assert_eq!((p.counts.already_noted, p.counts.new), (1, 1));
}

#[test]
fn amount_and_date_windows() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let close = env.txn(&conta, "2026-10-05", -10_000, "Farmacia", None);
    env.txn(&conta, "2026-10-05", -20_000, "Mercado", None);
    env.txn(&conta, "2026-10-10", -30_000, "Posto", None);
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            // 3% away: only a possible match, off by default.
            row("2026-10-06", -10_300, "FARMACIA NUVEM", None),
            // 10% away: no match.
            row("2026-10-06", -22_000, "MERCADO AURORA", None),
            // Bank 4 days before the noted date: out of the window.
            row("2026-10-06", -30_000, "POSTO ESTRELA", None),
        ],
    );
    let r = &p.rows[0];
    assert_eq!(r.status, RowStatus::New);
    assert_eq!(r.manual_id.as_deref(), Some(close.as_str()));
    assert!(r.manual_possible);
    assert!(
        r.note.as_deref().unwrap().contains("pode ser"),
        "{:?}",
        r.note
    );
    for r in &p.rows[1..] {
        assert_eq!(
            (r.status, r.manual_id.as_deref()),
            (RowStatus::New, None),
            "{r:?}"
        );
    }
}

#[test]
fn several_candidates_and_several_rows() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    // Two noted, same amount: the nearest date wins; same date, the closer description.
    let far = env.txn(&conta, "2026-10-02", -5_000, "Cafe", None);
    let near = env.txn(&conta, "2026-10-04", -5_000, "Cafe", None);
    let sim_a = env.txn(&conta, "2026-10-12", -7_000, "Sapataria Orvalho", None);
    let sim_b = env.txn(&conta, "2026-10-12", -7_000, "Banca do Largo", None);
    // One noted, two identical bank rows: only the first one matches.
    let once = env.txn(&conta, "2026-10-20", -900, "Quiosque", None);
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-10-05", -5_000, "CAFE BRISA", None),
            row("2026-10-13", -7_000, "BANCA DO LARGO CENTRO", None),
            row("2026-10-21", -900, "QUIOSQUE BRISA", Some("q1")),
            row("2026-10-21", -900, "QUIOSQUE BRISA", Some("q2")),
        ],
    );
    let ids: Vec<Option<&str>> = p.rows.iter().map(|r| r.manual_id.as_deref()).collect();
    assert_eq!(
        ids,
        vec![
            Some(near.as_str()),
            Some(sim_b.as_str()),
            Some(once.as_str()),
            None
        ]
    );
    assert_eq!(p.rows[3].status, RowStatus::New);
    let _ = (far, sim_a);
}

#[test]
fn a_split_noted_transaction_with_another_amount_is_never_adopted() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let food = env.category("Alimentação");
    let noted = env.txn(&conta, "2026-10-05", -10_000, "Mercado", None);
    env.db
        .conn()
        .execute(
            "INSERT INTO txn_split (id, txn_id, amount, category_id, created_at, updated_at)
             VALUES ('s1', ?1, -6000, ?2, 'x', 'x'), ('s2', ?1, -4000, ?2, 'x', 'x')",
            params![noted, food],
        )
        .unwrap();
    let p = preview_of(
        &mut env,
        &conta,
        vec![row("2026-10-06", -10_200, "MERCADO AURORA", None)],
    );
    let r = &p.rows[0];
    assert_eq!((r.status, r.manual_id.as_deref()), (RowStatus::New, None));
    assert!(
        r.note.as_deref().unwrap().contains("dividido"),
        "{:?}",
        r.note
    );
    // The same amount is adopted: the parts still add up.
    let p = preview_of(
        &mut env,
        &conta,
        vec![row("2026-10-06", -10_000, "MERCADO AURORA", None)],
    );
    assert_eq!(p.rows[0].status, RowStatus::AlreadyNoted);
}

#[test]
fn a_single_leg_transfer_is_a_candidate_and_imported_or_planned_ones_are_not() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let pix = changes::record(env.db.conn_mut(), &changes::Author::user(), "pix", |tx| {
        let t = NewTxn::new(
            &conta,
            "2026-10-05",
            -15_000,
            "BRL",
            TxnKind::Transfer,
            "Pix para Rita",
        );
        crate::transactions::insert(tx, &t)
    })
    .unwrap()
    .value;
    // Already in an import batch, and a forecast: not hand-noted.
    let imported = env.txn(&conta, "2026-10-05", -2_000, "Banca", None);
    env.db
        .conn()
        .execute(
            "INSERT INTO import_batch (id, filename, format, file_sha256, account_id, total_rows, inserted,
                                       duplicates, errors, created_at, updated_at)
             VALUES ('b0', 'antigo.csv', 'csv', 'x', ?1, 1, 1, 0, '[]', 'x', 'x')",
            [&conta],
        )
        .unwrap();
    env.db
        .conn()
        .execute("UPDATE txn SET import_id = 'b0' WHERE id = ?1", [&imported])
        .unwrap();
    let planned = env.txn(&conta, "2026-10-05", -3_000, "Luz", None);
    env.db
        .conn()
        .execute(
            "UPDATE txn SET status = 'planned' WHERE id = ?1",
            [&planned],
        )
        .unwrap();
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-10-05", -15_000, "PIX ENVIADO RITA", None),
            row("2026-10-07", -2_000, "BANCA XYZ", None),
            row("2026-10-06", -3_000, "ENERGIA", None),
        ],
    );
    assert_eq!(p.rows[0].status, RowStatus::AlreadyNoted);
    assert_eq!(p.rows[0].manual_id.as_deref(), Some(pix.as_str()));
    assert_eq!(p.rows[1].manual_id, None);
    // The forecast keeps its own match, as before.
    assert_eq!(p.rows[2].manual_id, None);
    assert_eq!(p.rows[2].planned_id.as_deref(), Some(planned.as_str()));
}

fn commit_with(env: &mut TestEnv, p: &ImportPreview, overrides: Vec<RowOverride>) -> ImportResult {
    commit(
        &mut env.ctx(),
        &ImportCommitArgs {
            token: p.token.clone(),
            skip_indexes: None,
            include_possible_duplicates: None,
            overrides: Some(overrides),
            learn: None,
        },
    )
    .unwrap()
}

fn same_as_noted(index: u32, same: bool) -> RowOverride {
    RowOverride {
        index,
        category_id: None,
        member_id: None,
        description: None,
        kind: None,
        tags: None,
        same_as_noted: Some(same),
    }
}

/// Every column of the transaction, to compare before and after.
fn snapshot(env: &TestEnv, id: &str) -> String {
    env.db
        .conn()
        .query_row(
            "SELECT json_object('date', date, 'amount', amount, 'description', description,
                    'notes', notes, 'category', category_id, 'member', member_id,
                    'origin', member_origin, 'statement', statement_id, 'import', import_id,
                    'ext', external_id, 'fp', fingerprint, 'kind', kind, 'status', status)
               FROM txn WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn the_statement_adopts_the_noted_transaction_and_undo_restores_it() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let food = env.category("Alimentação");
    let bruno = env.member("Bruno");
    let noted = env.txn(&conta, "2026-10-05", -1_250, "Padaria", Some(&food));
    changes::record(
        env.db.conn_mut(),
        &changes::Author::user(),
        "membro",
        |tx| {
            crate::transactions::set_member(tx, std::slice::from_ref(&noted), Some(&bruno))?;
            crate::transactions::replace_tags(tx, &noted, &["café".to_string()])
        },
    )
    .unwrap();
    let before = snapshot(&env, &noted);
    let txns = env.count("SELECT count(*) FROM txn");
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-10-06", -1_250, "PAG*PADARIA SAO JOAO", Some("fit-1")),
            row("2026-10-07", -4_000, "LIVRARIA DO CAIS", Some("fit-2")),
        ],
    );
    let r = commit_with(&mut env, &p, vec![]);
    assert_eq!((r.inserted, r.manual_matched, r.skipped), (1, 1, 0));
    assert_eq!(env.count("SELECT count(*) FROM txn"), txns + 1);
    let after: serde_json::Value = serde_json::from_str(&snapshot(&env, &noted)).unwrap();
    assert_eq!(after["date"], "2026-10-06");
    assert_eq!(after["description"], "Padaria");
    assert_eq!(after["category"], food.as_str());
    assert_eq!(after["member"], bruno.as_str());
    assert_eq!(after["ext"], "fit-1");
    assert_eq!(after["import"], r.batch_id.as_str());
    assert!(
        after["notes"]
            .as_str()
            .unwrap()
            .contains("PAG*PADARIA SAO JOAO")
    );
    assert_eq!(env.count("SELECT count(*) FROM txn_tag"), 1);

    // Importing the same file again: the bank id says it is the same.
    let again = preview_of(
        &mut env,
        &conta,
        vec![row(
            "2026-10-06",
            -1_250,
            "PAG*PADARIA SAO JOAO",
            Some("fit-1"),
        )],
    );
    assert_eq!(again.rows[0].status, RowStatus::Duplicate);

    changes::undo(env.db.conn_mut(), r.change_set_id.as_deref().unwrap()).unwrap();
    assert_eq!(snapshot(&env, &noted), before);
    assert_eq!(env.count("SELECT count(*) FROM txn"), txns);
}

#[test]
fn reimporting_a_file_without_bank_ids_after_editing_the_noted_transaction() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let fun = env.category("Lazer");
    let noted = env.txn(&conta, "2026-10-05", -6_000, "Cinema", None);
    let file = || vec![row("2026-10-06", -6_000, "CINEMA LUMIERE SALA 3", None)];
    let p = preview_of(&mut env, &conta, file());
    commit_with(&mut env, &p, vec![]);
    // The person edits it afterwards (description and category): the fingerprint column now
    // follows the new description.
    changes::record(
        env.db.conn_mut(),
        &changes::Author::user(),
        "edição",
        |tx| {
            crate::transactions::update(
                tx,
                &serde_json::from_value(serde_json::json!({
                    "id": noted, "description": "Cinema com a Rita", "category_id": fun
                }))
                .unwrap(),
                crate::time::today_local(),
            )
        },
    )
    .unwrap();
    let p = preview_of(&mut env, &conta, file());
    assert_eq!(
        p.rows[0].status,
        RowStatus::PossibleDuplicate,
        "{:?}",
        p.rows[0]
    );
    assert_eq!(p.rows[0].duplicate_of.as_deref(), Some(noted.as_str()));
    assert_eq!(p.counts.new, 0);
}

#[test]
fn not_the_same_imports_as_new_and_a_possible_match_can_be_turned_on() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let a = env.txn(&conta, "2026-10-05", -1_250, "Padaria", None);
    let b = env.txn(&conta, "2026-10-05", -10_000, "Farmacia", None);
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-10-06", -1_250, "PADARIA SOL", None),
            row("2026-10-06", -10_300, "FARMACIA NUVEM", None),
        ],
    );
    assert!(p.rows[1].manual_possible);
    let r = commit_with(
        &mut env,
        &p,
        vec![same_as_noted(0, false), same_as_noted(1, true)],
    );
    assert_eq!((r.inserted, r.manual_matched), (1, 1));
    // "Not the same": the noted one stays as it was and the bank row is a new transaction.
    assert_eq!(
        env.count(
            "SELECT count(*) FROM txn WHERE description = 'PADARIA SOL' AND import_id IS NOT NULL"
        ),
        1
    );
    let a_import: Option<String> = env
        .db
        .conn()
        .query_row("SELECT import_id FROM txn WHERE id = ?1", [&a], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(a_import, None);
    // The possible match, turned on, takes the bank's amount.
    let amount: i64 = env
        .db
        .conn()
        .query_row("SELECT amount FROM txn WHERE id = ?1", [&b], |r| r.get(0))
        .unwrap();
    assert_eq!(amount, -10_300);
}

#[test]
fn a_possible_match_left_off_is_imported_as_new() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let b = env.txn(&conta, "2026-10-05", -10_000, "Farmacia", None);
    let p = preview_of(
        &mut env,
        &conta,
        vec![row("2026-10-06", -10_300, "FARMACIA NUVEM", None)],
    );
    let r = commit_with(&mut env, &p, vec![]);
    assert_eq!((r.inserted, r.manual_matched), (1, 0));
    let import: Option<String> = env
        .db
        .conn()
        .query_row("SELECT import_id FROM txn WHERE id = ?1", [&b], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(import, None);
}

#[test]
fn on_a_card_the_adopted_purchase_moves_to_the_statement_of_the_bank_date() {
    let mut env = TestEnv::new();
    let card = env.add_card("Cartão Exemplo", 5, 12);
    // Noted on the closing day (statement of October), the bank posts it the day after.
    let noted = env.txn(&card, "2026-10-05", -8_000, "Mercado", None);
    let statement = |env: &TestEnv| -> Option<String> {
        env.db
            .conn()
            .query_row(
                "SELECT statement_id FROM txn WHERE id = ?1",
                [&noted],
                |r| r.get(0),
            )
            .unwrap()
    };
    let before = statement(&env);
    let p = preview_of(
        &mut env,
        &card,
        vec![row("2026-10-07", -8_000, "MERCADO AURORA", None)],
    );
    assert_eq!(p.rows[0].status, RowStatus::AlreadyNoted);
    let r = commit_with(&mut env, &p, vec![]);
    let after = statement(&env);
    assert_ne!(after, before);
    let expected = crate::cards::statement_for(env.db.conn(), &card, "2026-10-07").unwrap();
    assert_eq!(after, expected);
    changes::undo(env.db.conn_mut(), r.change_set_id.as_deref().unwrap()).unwrap();
    assert_eq!(statement(&env), before);
}

#[test]
fn the_agent_rows_import_adopts_equal_amounts_and_reports_possible_ones() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let a = env.txn(&conta, "2026-10-05", -1_250, "Padaria", None);
    env.txn(&conta, "2026-10-05", -10_000, "Farmacia", None);
    let v = crate::import::api::handle(
        &mut env.ctx(),
        "rows",
        serde_json::json!({
            "account_id": conta,
            "source": "extrato de teste",
            "rows": [
                {"date": "2026-10-06", "amount": -1250, "description": "PADARIA SOL"},
                {"date": "2026-10-06", "amount": -10300, "description": "FARMACIA NUVEM"},
            ],
        }),
    )
    .unwrap();
    assert_eq!(v["status"], "applied", "{v}");
    assert_eq!(v["result"]["manual_matched"], 1);
    assert_eq!(v["result"]["inserted"], 1);
    assert_eq!(v["report"]["already_noted"][0]["noted_id"], a.as_str());
    assert_eq!(v["report"]["possible_noted"].as_array().unwrap().len(), 1);
}
