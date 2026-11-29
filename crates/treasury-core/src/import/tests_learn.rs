//! Learning categories in the import: "remember always" on commit (`learn`) and the merchant
//! key of the preview rows. Invented merchants and amounts only.

use serde_json::json;

use super::testutil::TestEnv;
use super::*;
use crate::changes;
use crate::rules::{RuleActions, RuleCondition, RuleField, RuleInput, RuleOp};

fn row(date: &str, amount: i64, description: &str) -> RowInput {
    RowInput {
        date: date.into(),
        amount,
        description: description.into(),
        payee: None,
        external_id: None,
        notes: None,
        statement_due_date: None,
        card_last4: None,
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

fn commit_learning(
    env: &mut TestEnv,
    p: &ImportPreview,
    overrides: Vec<RowOverride>,
    learn: Vec<LearnInput>,
) -> ImportResult {
    commit(
        &mut env.ctx(),
        &ImportCommitArgs {
            token: p.token.clone(),
            skip_indexes: None,
            include_possible_duplicates: None,
            overrides: Some(overrides),
            learn: Some(learn),
        },
    )
    .unwrap()
}

fn category_override(index: u32, category: &str) -> RowOverride {
    RowOverride {
        index,
        category_id: Some(category.into()),
        member_id: None,
        description: None,
        kind: None,
        tags: None,
        same_as_noted: None,
    }
}

fn category_of(env: &TestEnv, description: &str) -> Option<String> {
    env.db
        .conn()
        .query_row(
            "SELECT category_id FROM txn WHERE description = ?1",
            [description],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn preview_rows_carry_the_merchant_key() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-11-03", -1_250, "COMPRA CARTAO PADARIA ESTRELA 0123"),
            row("2026-11-04", -980, "Padaria Estrela 0456"),
            row("2026-11-05", -100, "PIX 123"),
        ],
    );
    let keys: Vec<Option<&str>> = p.rows.iter().map(|r| r.merchant_key.as_deref()).collect();
    assert_eq!(
        keys,
        vec![
            Some("padaria estrela"),
            Some("padaria estrela"),
            Some("pix 123")
        ]
    );
}

#[test]
fn remember_always_creates_the_rule_in_the_import_change_set() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let food = env.category("Alimentação");
    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-11-03", -1_250, "PADARIA ESTRELA 0123"),
            row("2026-11-04", -980, "PADARIA ESTRELA 0456"),
            row("2026-11-05", -4_000, "LIVRARIA DO CAIS"),
        ],
    );
    let rules_before = env.count("SELECT count(*) FROM rule");
    // The person picked the category on the first row only; the second, untouched, takes it
    // from the new rule.
    let r = commit_learning(
        &mut env,
        &p,
        vec![category_override(0, &food)],
        vec![LearnInput {
            index: 0,
            category_id: food.clone(),
        }],
    );
    assert_eq!(r.inserted, 3);
    assert_eq!(r.rules_created.len(), 1, "{:?}", r.rules_created);
    assert!(r.rule_conflicts.is_empty());
    let created = &r.rules_created[0];
    assert_eq!(created.text, "padaria");
    assert_eq!(created.category_id.as_deref(), Some(food.as_str()));
    assert_eq!(
        category_of(&env, "PADARIA ESTRELA 0456").as_deref(),
        Some(food.as_str())
    );
    assert_eq!(category_of(&env, "LIVRARIA DO CAIS"), None);
    let rule = crate::rules::get(env.db.conn(), &created.rule_id).unwrap();
    assert_eq!(rule.actions.category_id.as_deref(), Some(food.as_str()));

    // One change set: undoing the import removes the rule as well.
    let cs = r.change_set_id.clone().unwrap();
    let in_set: i64 = env.db.conn().query_row(
        "SELECT count(*) FROM change_item WHERE change_set_id = ?1 AND table_name = 'rule' AND row_id = ?2",
        rusqlite::params![cs, created.rule_id],
        |r| r.get(0),
    ).unwrap();
    assert!(in_set >= 1);
    changes::undo(env.db.conn_mut(), &cs).unwrap();
    assert_eq!(env.count("SELECT count(*) FROM txn"), 0);
    assert_eq!(env.count("SELECT count(*) FROM rule"), rules_before);
}

#[test]
fn an_existing_rule_for_the_merchant_is_returned_instead_of_a_second_one() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let food = env.category("Alimentação");
    let other = env.category("Lazer");
    let input = RuleInput {
        name: "Padaria".into(),
        priority: None,
        active: None,
        match_all: None,
        conditions: vec![RuleCondition {
            field: RuleField::Description,
            op: RuleOp::Contains,
            value: json!("padaria estrela"),
            value2: None,
        }],
        actions: RuleActions {
            category_id: Some(food.clone()),
            ..Default::default()
        },
    };
    let existing = changes::record(env.db.conn_mut(), &changes::Author::user(), "regra", |tx| {
        crate::rules::create(tx, &input)
    })
    .unwrap()
    .value;
    let p = preview_of(
        &mut env,
        &conta,
        vec![row("2026-11-03", -1_250, "PADARIA ESTRELA 0123")],
    );
    assert_eq!(p.rows[0].rule_id.as_deref(), Some(existing.as_str()));
    let r = commit_learning(
        &mut env,
        &p,
        vec![category_override(0, &other)],
        vec![LearnInput {
            index: 0,
            category_id: other.clone(),
        }],
    );
    assert!(r.rules_created.is_empty());
    assert_eq!(r.rule_conflicts.len(), 1);
    assert_eq!(r.rule_conflicts[0].rule_id, existing);
    assert_eq!(r.rule_conflicts[0].text, "padaria estrela");
    assert_eq!(env.count("SELECT count(*) FROM rule"), 1);
    // The row keeps the category the person chose.
    assert_eq!(
        category_of(&env, "PADARIA ESTRELA 0123").as_deref(),
        Some(other.as_str())
    );
}

#[test]
fn rows_of_kinds_without_a_category_and_skipped_rows_learn_nothing() {
    let mut env = TestEnv::new();
    let card = env.add_card("Cartão Exemplo", 25, 5);
    let food = env.category("Alimentação");
    let p = preview_of(
        &mut env,
        &card,
        vec![
            row("2026-11-03", 50_000, "PAGAMENTO RECEBIDO"),
            row("2026-11-04", -980, "MERCEARIA AURORA"),
        ],
    );
    assert_eq!(p.rows[0].kind, Some(TxnKind::CardPayment));
    let r = commit(
        &mut env.ctx(),
        &ImportCommitArgs {
            token: p.token.clone(),
            skip_indexes: Some(vec![1]),
            include_possible_duplicates: None,
            overrides: None,
            learn: Some(vec![
                LearnInput {
                    index: 0,
                    category_id: food.clone(),
                },
                LearnInput {
                    index: 1,
                    category_id: food.clone(),
                },
            ]),
        },
    )
    .unwrap();
    assert!(r.rules_created.is_empty());
    assert!(r.rule_conflicts.is_empty());
    assert_eq!(env.count("SELECT count(*) FROM rule"), 0);

    // An index outside the preview is an error.
    let p = preview_of(
        &mut env,
        &card,
        vec![row("2026-11-06", -500, "QUITANDA SOL")],
    );
    let bad = commit(
        &mut env.ctx(),
        &ImportCommitArgs {
            token: p.token.clone(),
            skip_indexes: None,
            include_possible_duplicates: None,
            overrides: None,
            learn: Some(vec![LearnInput {
                index: 9,
                category_id: food,
            }]),
        },
    );
    assert!(bad.is_err());
}

#[test]
fn the_agent_rows_import_learns_by_row_position() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let food = env.category("Alimentação");
    let v = crate::import::api::handle(
        &mut env.ctx(),
        "rows",
        json!({
            "account_id": conta,
            "source": "extrato de teste",
            "rows": [
                {"date": "2026-11-03", "amount": -1250, "description": "EMPORIO VERDE 01"},
                {"date": "2026-11-04", "amount": -980, "description": "EMPORIO VERDE 02"},
            ],
            "learn": [{"index": 1, "category_id": food}],
        }),
    )
    .unwrap();
    assert_eq!(v["status"], "applied", "{v}");
    assert_eq!(v["result"]["rules_created"].as_array().unwrap().len(), 1);
    assert_eq!(
        category_of(&env, "EMPORIO VERDE 01").as_deref(),
        Some(food.as_str())
    );
    assert_eq!(
        category_of(&env, "EMPORIO VERDE 02").as_deref(),
        Some(food.as_str())
    );
}

#[test]
fn history_suggests_a_category_when_no_rule_does() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Banco Exemplo", "checking");
    let food = env.category("Alimentação");
    let fun = env.category("Lazer");
    // Two with the same category: the row takes it.
    env.txn(
        &conta,
        "2026-09-03",
        -1_000,
        "PADARIA ESTRELA 11",
        Some(&food),
    );
    env.txn(
        &conta,
        "2026-10-03",
        -1_100,
        "Padaria Estrela 12",
        Some(&food),
    );
    // Exactly one: a hint only.
    env.txn(&conta, "2026-10-04", -2_000, "LIVRARIA DO CAIS", Some(&fun));
    // Different categories: nothing.
    env.txn(
        &conta,
        "2026-09-05",
        -3_000,
        "LOJA MISTA CENTRO",
        Some(&food),
    );
    env.txn(
        &conta,
        "2026-10-05",
        -3_000,
        "LOJA MISTA CENTRO",
        Some(&fun),
    );
    // Older than 12 months: does not count.
    env.txn(&conta, "2025-06-06", -500, "QUITANDA SOL 1", Some(&food));
    env.txn(&conta, "2025-07-06", -500, "QUITANDA SOL 2", Some(&food));
    // An uncategorized one does not count either.
    env.txn(&conta, "2026-10-07", -500, "ARMAZEM RIO", None);
    // A rule wins over history.
    let input = RuleInput {
        name: "Cinema".into(),
        priority: None,
        active: None,
        match_all: None,
        conditions: vec![RuleCondition {
            field: RuleField::Description,
            op: RuleOp::Contains,
            value: json!("cinema lumiere"),
            value2: None,
        }],
        actions: RuleActions {
            category_id: Some(fun.clone()),
            ..Default::default()
        },
    };
    let rule = changes::record(env.db.conn_mut(), &changes::Author::user(), "regra", |tx| {
        crate::rules::create(tx, &input)
    })
    .unwrap()
    .value;
    env.txn(&conta, "2026-09-08", -2_500, "CINEMA LUMIERE", Some(&food));
    env.txn(&conta, "2026-10-08", -2_500, "CINEMA LUMIERE", Some(&food));

    let p = preview_of(
        &mut env,
        &conta,
        vec![
            row("2026-11-03", -1_250, "PADARIA ESTRELA 0123"),
            row("2026-11-04", -4_000, "LIVRARIA DO CAIS"),
            row("2026-11-05", -3_000, "LOJA MISTA CENTRO"),
            row("2026-11-06", -500, "QUITANDA SOL 3"),
            row("2026-11-07", -500, "ARMAZEM RIO"),
            row("2026-11-08", -2_500, "CINEMA LUMIERE"),
            // Same merchant, other direction: an income has no expense history.
            row("2026-11-09", 1_250, "PADARIA ESTRELA 0999"),
        ],
    );
    let r = &p.rows;
    assert_eq!(r[0].suggested_category_id.as_deref(), Some(food.as_str()));
    assert_eq!(r[0].category_source, Some(CategorySource::History));
    assert_eq!(
        (r[0].history_count, r[0].history_hint_category_id.as_deref()),
        (2, None)
    );

    assert_eq!(r[1].suggested_category_id, None);
    assert_eq!(r[1].category_source, None);
    assert_eq!(r[1].history_hint_category_id.as_deref(), Some(fun.as_str()));
    assert_eq!(r[1].history_count, 1);

    for i in [2, 3, 4, 6] {
        assert_eq!(r[i].suggested_category_id, None, "row {i}");
        assert_eq!(r[i].history_hint_category_id, None, "row {i}");
        assert_eq!(r[i].history_count, 0, "row {i}");
    }

    assert_eq!(r[5].suggested_category_id.as_deref(), Some(fun.as_str()));
    assert_eq!(r[5].category_source, Some(CategorySource::Rule));
    assert_eq!(r[5].rule_id.as_deref(), Some(rule.as_str()));
    assert_eq!(r[5].history_count, 0);

    // On commit, the history category is written like a rule's; the hint is not.
    commit_learning(&mut env, &p, vec![], vec![]);
    assert_eq!(
        category_of(&env, "PADARIA ESTRELA 0123").as_deref(),
        Some(food.as_str())
    );
    let hinted: Option<String> = env
        .db
        .conn()
        .query_row(
            "SELECT category_id FROM txn WHERE description = 'LIVRARIA DO CAIS' AND amount = -4000",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(hinted, None);
}
