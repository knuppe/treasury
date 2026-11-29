//! "Whose was it?" in the import preview: the member the row inherits, and the person's answer
//! (a member or the family) stored as chosen by hand. Invented merchants and amounts only.

use rusqlite::params;

use super::testutil::TestEnv;
use super::*;
use crate::changes;

fn row(date: &str, amount: i64, description: &str, last4: Option<&str>) -> RowInput {
    RowInput {
        date: date.into(),
        amount,
        description: description.into(),
        payee: None,
        external_id: None,
        notes: None,
        statement_due_date: None,
        card_last4: last4.map(str::to_string),
        orig_amount: None,
        orig_currency: None,
    }
}

fn preview_of(env: &mut TestEnv, account: &str, rows: Vec<RowInput>) -> ImportPreview {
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

fn member_override(index: u32, member: Option<&str>) -> RowOverride {
    RowOverride {
        index,
        category_id: None,
        member_id: Some(member.map(str::to_string)),
        description: None,
        kind: None,
        tags: None,
        same_as_noted: None,
    }
}

fn commit_with(env: &mut TestEnv, p: &ImportPreview, overrides: Vec<RowOverride>) {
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
    .unwrap();
}

fn holders(env: &mut TestEnv, account: &str, members: &[&str]) {
    for m in members {
        env.db
            .conn()
            .execute(
                "INSERT INTO account_member (account_id, member_id) VALUES (?1, ?2)",
                params![account, m],
            )
            .unwrap();
    }
}

/// (member_id, member_origin) of the transaction with this description.
fn member_of(env: &TestEnv, description: &str) -> (Option<String>, Option<String>) {
    env.db
        .conn()
        .query_row(
            "SELECT member_id, member_origin FROM txn WHERE description = ?1",
            [description],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

#[test]
fn joint_account_rows_stay_with_the_family_unless_the_person_answers() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Conta Conjunta", "checking");
    let (ana, bruno) = (env.member("Ana"), env.member("Bruno"));
    holders(&mut env, &conta, &[&ana, &bruno]);
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-11-03", -1_000, "PADARIA ESTRELA", None),
            row("2026-11-04", -2_000, "LIVRARIA DO CAIS", None),
            row("2026-11-05", -3_000, "SAPATARIA ORVALHO", None),
        ],
    );
    assert!(p.rows.iter().all(|r| r.inherited_member_id.is_none()));
    commit_with(
        &mut env,
        &p,
        vec![member_override(1, Some(&bruno)), member_override(2, None)],
    );
    assert_eq!(member_of(&env, "PADARIA ESTRELA"), (None, None));
    assert_eq!(
        member_of(&env, "LIVRARIA DO CAIS"),
        (Some(bruno.clone()), Some("manual".into()))
    );
    assert_eq!(
        member_of(&env, "SAPATARIA ORVALHO"),
        (None, Some("manual".into()))
    );

    // Leaving a single holder recomputes only the untouched row.
    changes::record(
        env.db.conn_mut(),
        &changes::Author::user(),
        "titular",
        |tx| {
            tx.execute(
                "DELETE FROM account_member WHERE account_id = ?1 AND member_id = ?2",
                params![conta, bruno],
            )?;
            crate::transactions::reinherit_members(tx, &conta)
        },
    )
    .unwrap();
    assert_eq!(
        member_of(&env, "PADARIA ESTRELA"),
        (Some(ana.clone()), Some("auto".into()))
    );
    assert_eq!(
        member_of(&env, "SAPATARIA ORVALHO"),
        (None, Some("manual".into()))
    );
    assert_eq!(member_of(&env, "LIVRARIA DO CAIS").0, Some(bruno));
}

#[test]
fn single_holder_is_inherited_and_family_is_an_explicit_answer() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Conta da Ana", "checking");
    let ana = env.member("Ana");
    holders(&mut env, &conta, &[&ana]);
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-11-03", -1_000, "PADARIA ESTRELA", None),
            row("2026-11-04", -2_000, "LIVRARIA DO CAIS", None),
        ],
    );
    assert_eq!(p.rows[0].inherited_member_id.as_deref(), Some(ana.as_str()));
    commit_with(&mut env, &p, vec![member_override(1, None)]);
    assert_eq!(
        member_of(&env, "PADARIA ESTRELA"),
        (Some(ana.clone()), Some("auto".into()))
    );
    assert_eq!(
        member_of(&env, "LIVRARIA DO CAIS"),
        (None, Some("manual".into()))
    );
    // Recomputing the account never brings the member back to the family answer.
    changes::record(
        env.db.conn_mut(),
        &changes::Author::user(),
        "titular",
        |tx| crate::transactions::reinherit_members(tx, &conta),
    )
    .unwrap();
    assert_eq!(
        member_of(&env, "LIVRARIA DO CAIS"),
        (None, Some("manual".into()))
    );
}

#[test]
fn the_card_plastic_member_stays_unless_the_person_changes_it() {
    let mut env = TestEnv::new();
    let card = env.add_card("Cartão Exemplo", 25, 5);
    let (ana, bruno) = (env.member("Ana"), env.member("Bruno"));
    holders(&mut env, &card, &[&ana]);
    env.db
        .conn()
        .execute(
            "INSERT INTO card_plastic (id, account_id, kind, last4, member_id, created_at, updated_at)
             VALUES ('pl1', ?1, 'additional', '4321', ?2, 'x', 'x')",
            params![card, bruno],
        )
        .unwrap();
    let p = preview_of(
        &mut env,
        &card,
        vec![
            row("2026-11-03", -1_000, "PADARIA ESTRELA", Some("4321")),
            row("2026-11-04", -2_000, "LIVRARIA DO CAIS", Some("4321")),
            row("2026-11-05", -3_000, "SAPATARIA ORVALHO", None),
        ],
    );
    assert_eq!(
        p.rows[0].inherited_member_id.as_deref(),
        Some(bruno.as_str())
    );
    assert_eq!(p.rows[2].inherited_member_id.as_deref(), Some(ana.as_str()));
    commit_with(&mut env, &p, vec![member_override(1, Some(&ana))]);
    assert_eq!(
        member_of(&env, "PADARIA ESTRELA"),
        (Some(bruno.clone()), Some("auto".into()))
    );
    assert_eq!(
        member_of(&env, "LIVRARIA DO CAIS"),
        (Some(ana.clone()), Some("manual".into()))
    );
    assert_eq!(member_of(&env, "SAPATARIA ORVALHO").0, Some(ana));
}

#[test]
fn an_explicit_family_comes_from_json_null() {
    let o: RowOverride =
        serde_json::from_value(serde_json::json!({"index": 0, "member_id": null})).unwrap();
    assert_eq!(o.member_id, Some(None));
    let o: RowOverride = serde_json::from_value(serde_json::json!({"index": 0})).unwrap();
    assert_eq!(o.member_id, None);
}
