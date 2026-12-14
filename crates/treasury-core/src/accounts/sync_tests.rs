use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

#[test]
fn sync_posts_the_difference_as_adjustment_and_suggests_causes() {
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
            json!({"name": "Itaú", "kind": "checking", "opening_balance": 100_000,
                   "opening_date": "2026-09-01"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mk = |date: &str, amount: i64, desc: &str| {
        api.call(
            "transactions.create",
            json!({"account_id": acc, "date": date, "amount": amount, "description": desc}),
        )
        .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    mk("2026-09-05", -20_000, "MERCADO");
    let dup = mk("2026-09-10", -4_590, "NETFLIX");
    mk("2026-09-10", -4_590, "NETFLIX");
    // The bank shows 75,590: Treasury computes 70,820 (Netflix was counted twice).
    let s = api
        .call(
            "accounts.sync_balance",
            json!({"account_id": acc, "date": "2026-09-30", "balance": 75_410}),
        )
        .unwrap();
    assert_eq!(s["computed_balance"], 70_820);
    assert_eq!(s["difference"], 4_590);
    assert_eq!(s["status"], "open");
    let adj = api
        .call("transactions.get", json!({"id": s["adjustment_txn_id"]}))
        .unwrap();
    assert_eq!(adj["kind"], "adjustment");
    assert_eq!(adj["amount"], 4_590);
    // With the adjustment, the balance matches the bank.
    let bal = api.call("accounts.get", json!({"id": acc})).unwrap();
    assert_eq!(bal["balance"], 75_410);
    let h = api
        .call("accounts.sync_hints", json!({"id": s["id"]}))
        .unwrap();
    let kinds: Vec<&str> = h["hints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"duplicate"), "{h}");
    assert!(kinds.contains(&"same_amount"), "{h}");
    assert!(h["hints"].to_string().contains(&dup));
    // Explaining requires the reason.
    assert!(
        api.call(
            "accounts.resolve_sync",
            json!({"id": s["id"], "status": "explained"})
        )
        .is_err()
    );
    api.call(
        "accounts.resolve_sync",
        json!({"id": s["id"], "status": "explained", "explanation": "Netflix duplicada"}),
    )
    .unwrap();
    let l = api
        .call("accounts.list_syncs", json!({"open_only": true}))
        .unwrap();
    assert!(l.as_array().unwrap().is_empty());
    // No difference: only the milestone, already explained, and no adjustment.
    let same = api
        .call(
            "accounts.sync_balance",
            json!({"account_id": acc, "date": "2026-10-01", "balance": 75_410}),
        )
        .unwrap();
    assert_eq!(same["difference"], 0);
    assert!(same["adjustment_txn_id"].is_null());
    assert!(
        api.call(
            "accounts.sync_balance",
            json!({"account_id": acc, "date": "2099-01-01", "balance": 1}),
        )
        .is_err()
    );
}
