use serde_json::json;

use super::*;
use crate::api::{Api, SharedApi};
use crate::paths::TreasuryPaths;

fn vault() -> (tempfile::TempDir, SharedApi) {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".t")).unwrap();
    let api = Api::new_unlocked_process(paths).unwrap().into_shared();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "Casa"}),
    )
    .unwrap();
    (dir, api)
}

fn kinds(api: &Api, screen: &str, today: &str) -> Vec<SuggestionKind> {
    let today = crate::time::parse_date(today).unwrap();
    api.with_session(|s, _| {
        compute(
            s.db.conn(),
            &SuggestionArgs {
                screen: Some(screen.into()),
                limit: Some(20),
            },
            today,
        )
    })
    .unwrap()
    .into_iter()
    .map(|s| s.kind)
    .collect()
}

#[test]
fn suggestions_follow_the_data_and_the_screen() {
    let (_d, api) = vault();
    assert_eq!(
        kinds(&api, "painel", "2026-10-14"),
        vec![SuggestionKind::Onboarding]
    );
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Itaú", "kind": "checking", "opening_date": "2026-01-01"}),
        )
        .unwrap()["id"]
        .clone();
    let card = api
        .call(
            "accounts.create",
            json!({"name": "Nubank", "kind": "credit_card", "opening_date": "2026-01-01",
                   "card": {"credit_limit": 100000, "closing_day": 3, "due_day": 10,
                            "payment_account_id": acc, "network": null, "last4": null}}),
        )
        .unwrap()["id"]
        .clone();
    api.call(
        "transactions.create",
        json!({"account_id": acc, "date": "2026-10-01", "amount": -5000, "description": "Mercado"}),
    )
    .unwrap();
    api.call(
        "transactions.create",
        json!({"account_id": card, "date": "2026-10-02", "amount": -12000, "description": "Loja"}),
    )
    .unwrap();
    api.call(
        "accounts.create",
        json!({"name": "XP", "kind": "brokerage", "opening_date": "2026-01-01"}),
    )
    .unwrap();
    let k = kinds(&api, "lancamentos", "2026-10-14");
    assert_eq!(k[0], SuggestionKind::Uncategorized, "{k:?}");
    assert!(!k.contains(&SuggestionKind::Onboarding));
    assert!(!k.contains(&SuggestionKind::StaleImport), "{k:?}");
    assert!(k.contains(&SuggestionKind::B3Import));
    // The October statement (closing day 3) has the purchase from the 2nd, due on the 10th.
    let k = kinds(&api, "contas", "2026-10-05");
    assert!(k.contains(&SuggestionKind::CardDue), "{k:?}");
    assert_eq!(
        k[0],
        SuggestionKind::CardDue,
        "the screen notice comes first: {k:?}"
    );
    // Two months later, the accounts have no statement.
    let k = kinds(&api, "contas", "2026-12-20");
    assert!(k.contains(&SuggestionKind::StaleImport), "{k:?}");
    let s = api
        .call("ai.suggestions", json!({"screen": "carteira"}))
        .unwrap();
    assert_eq!(s[0]["kind"], "b3_import");
    assert!(
        s[0]["prompt"]
            .as_str()
            .unwrap()
            .contains("Área do Investidor")
    );
}

/// The card and the request come out in the installation's language (the request goes to
/// the agent as a user message).
#[test]
fn suggestions_follow_the_locale() {
    use crate::i18n::{Locale, set_current};
    let (_d, api) = vault();
    let today = crate::time::parse_date("2026-10-14").unwrap();
    let first = |api: &Api| {
        api.with_session(|s, _| compute(s.db.conn(), &SuggestionArgs::default(), today))
            .unwrap()
            .remove(0)
    };
    set_current(Locale::En);
    let s = first(&api);
    assert_eq!(s.kind, SuggestionKind::Onboarding);
    assert_eq!(s.title, "Add the family's accounts");
    assert!(
        s.prompt.starts_with("I want to record where the family"),
        "{}",
        s.prompt
    );
    set_current(Locale::PtBr);
    let s = first(&api);
    assert_eq!(s.title, "Cadastrar as contas da família");
    assert!(s.prompt.ends_with("Não invente saldos: pergunte."));
}

/// Daily-liquidity investment outside the goals: suggests linking it to the reserve; once
/// linked, the suggestion goes away and the reserve (and financial health) counts it.
#[test]
fn daily_liquidity_outside_goals_suggests_the_emergency_reserve() {
    let (_d, api) = vault();
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Banco Exemplo", "kind": "checking", "opening_date": "2026-01-01"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rdb = api
        .call(
            "assets.create",
            json!({"name": "RDB Banco Exemplo 100% CDI", "class": "fixed_income",
                   "account_id": acc,
                   "fixed_income": {"kind": "rdb", "indexer": "cdi", "rate": "100",
                                    "issue_date": "2026-09-01", "liquidity": "daily",
                                    "ir_exempt": false}}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    api.call(
        "portfolio.create_trade",
        json!({"asset_id": rdb, "account_id": acc, "date": "2026-09-01", "side": "buy",
               "quantity": "2000", "price": "1", "cash_movement": false}),
    )
    .unwrap();
    assert!(kinds(&api, "orcamento", "2026-10-14").contains(&SuggestionKind::ReserveLiquidity));
    let goal = api
        .call(
            "goals.create",
            json!({"name": "Reserva", "kind": "emergency", "target_amount": 3000000}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    api.call(
        "goals.holdings_set",
        json!({"goal_id": goal, "holdings": [{"account_id": acc, "asset_id": rdb, "share": 1.0}]}),
    )
    .unwrap();
    assert!(!kinds(&api, "orcamento", "2026-10-14").contains(&SuggestionKind::ReserveLiquidity));
    let er = api.call("goals.emergency_reserve", json!({})).unwrap();
    assert!(er["current_amount"].as_i64().unwrap() >= 200_000, "{er}");
    assert_eq!(er["goal_id"], goal.as_str());
}
