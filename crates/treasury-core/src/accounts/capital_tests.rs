use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

#[test]
fn yield_is_the_balance_change_minus_monthly_contributions() {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Cooperativa", "kind": "checking", "opening_date": "2025-01-01",
                   "opening_balance": 1_000_000}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    api.call("accounts.capital_share_set", json!({"account_id": acc}))
        .unwrap();
    // Contribution of R$ 50 every month ("INTEGRALIZACAO COTA CAPITAL").
    for m in 1..=12 {
        api.call(
            "transactions.create",
            json!({"account_id": acc, "date": format!("2025-{m:02}-05"), "amount": -5_000,
                   "description": "INTEGRALIZACAO COTA CAPITAL"}),
        )
        .unwrap();
    }
    api.call(
        "transactions.create",
        json!({"account_id": acc, "date": "2025-03-10", "amount": -9_990, "description": "MERCADO"}),
    )
    .unwrap();
    let bal = |date: &str, b: i64| {
        api.call(
            "accounts.capital_share_add_balance",
            json!({"account_id": acc, "date": date, "balance": b}),
        )
        .unwrap();
    };
    bal("2025-01-31", 105_000); // R$ 1.000 from before + January's contribution
    bal("2025-06-30", 135_000); // + 5 contributions (250) + 50 of yield
    bal("2025-12-31", 172_000); // + 6 contributions (300) + 70
    let v = api
        .call("accounts.capital_share", json!({"account_id": acc}))
        .unwrap();
    let b = v["balances"].as_array().unwrap();
    assert!(b[0]["yield_amount"].is_null());
    assert_eq!(b[1]["contributions"], 25_000);
    assert_eq!(b[1]["yield_amount"], 5_000);
    assert_eq!(b[2]["yield_amount"], 7_000);
    assert_eq!(v["total_yield"], 12_000);
    assert_eq!(v["total_contributions"], 60_000);
    assert_eq!(v["current_balance"], 172_000);
    assert_eq!(
        v["contributions"].as_array().unwrap().len(),
        12,
        "the market does not count"
    );
    // Contributions leave the expenses (they become contributions); the return does not change.
    let m = api
        .call(
            "accounts.capital_share_mark_contributions",
            json!({"account_id": acc}),
        )
        .unwrap();
    assert_eq!(m["updated"], 12);
    let v2 = api
        .call("accounts.capital_share", json!({"account_id": acc}))
        .unwrap();
    assert_eq!(v2["total_yield"], 12_000);
    // Counts toward net worth as an investment.
    let nw = api
        .call("reports.net_worth", json!({"as_of": "2025-12-31"}))
        .unwrap();
    assert!(nw["investments"].as_i64().unwrap() >= 172_000, "{nw}");
    // A card has no capital shares.
    let card = api
        .call(
            "accounts.create",
            json!({"name": "C", "kind": "credit_card",
                   "card": {"closing_day": 1, "due_day": 10}}),
        )
        .unwrap();
    assert!(
        api.call(
            "accounts.capital_share_set",
            json!({"account_id": card["id"]})
        )
        .is_err()
    );
}
