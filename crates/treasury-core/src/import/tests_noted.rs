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
