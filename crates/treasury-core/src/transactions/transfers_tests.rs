use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

fn api() -> (tempfile::TempDir, Api, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    let acc = |name: &str| {
        api.call(
            "accounts.create",
            json!({"name": name, "kind": "checking", "opening_date": "2026-01-01"}),
        )
        .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (a, b) = (acc("Itaú"), acc("Nubank"));
    (dir, api, a, b)
}

fn txn(api: &Api, acc: &str, date: &str, amount: i64, desc: &str) -> String {
    api.call(
        "transactions.create",
        json!({"account_id": acc, "date": date, "amount": amount, "description": desc}),
    )
    .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn expense_of(api: &Api) -> i64 {
    api.call(
        "reports.month_flow",
        json!({"from_month": "2026-10", "to_month": "2026-10", "basis": "accrual"}),
    )
    .unwrap()[0]["expense"]
        .as_i64()
        .unwrap()
}

#[test]
fn expense_becomes_transfer_counting_by_category_or_linked_to_own_account() {
    let (_d, api, a, b) = api();
    let cat = api
        .call("categories.list", json!({}))
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "expense" && !c["parent_id"].is_null())
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let pix = txn(&api, &a, "2026-10-05", -5000, "COMPRA LOJA");
    assert_eq!(expense_of(&api), 5000);
    // Transfer without a category: outside the flow.
    api.call(
        "transactions.update",
        json!({"id": pix, "kind": "transfer", "payee": "João"}),
    )
    .unwrap();
    assert_eq!(expense_of(&api), 0);
    // With a category (PIX to third parties): counts as an expense of the category.
    api.call(
        "transactions.update",
        json!({"id": pix, "category_id": cat}),
    )
    .unwrap();
    assert_eq!(expense_of(&api), 5000);
    // Category in batch also applies to a transfer, and it leaves "without category".
    api.call(
        "transactions.set_category",
        json!({"ids": [pix], "category_id": null}),
    )
    .unwrap();
    let pending = |api: &Api| {
        api.call("transactions.query", json!({"uncategorized": true}))
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"] == pix.as_str())
    };
    assert!(pending(&api));
    api.call(
        "transactions.set_category",
        json!({"ids": [pix], "category_id": cat}),
    )
    .unwrap();
    assert!(!pending(&api));

    // To another family account, without the leg there: the leg is created and linked.
    let out = txn(&api, &a, "2026-10-06", -20000, "DEBITO PIX - NUBANK");
    api.call(
        "transactions.update",
        json!({"id": out, "kind": "transfer", "transfer_account_id": b}),
    )
    .unwrap();
    let t = api.call("transactions.get", json!({"id": out})).unwrap();
    assert_eq!(t["kind"], "transfer");
    assert!(t["transfer_id"].is_string());
    assert_eq!(t["counterpart_account_id"], b.as_str());
    assert_eq!(expense_of(&api), 5000);

    // The leg already exists in the other account (imported): links to it, creates no other.
    let c_out = txn(&api, &a, "2026-10-08", -7000, "TED ENVIADA");
    let c_in = txn(&api, &b, "2026-10-09", 7000, "TED RECEBIDA");
    api.call(
        "transactions.update",
        json!({"id": c_out, "kind": "transfer", "transfer_account_id": b}),
    )
    .unwrap();
    let leg = api.call("transactions.get", json!({"id": c_in})).unwrap();
    assert_eq!(leg["kind"], "transfer");
    assert_eq!(
        leg["transfer_id"],
        api.call("transactions.get", json!({"id": c_out})).unwrap()["transfer_id"]
    );
    // Linking again is a clear error.
    assert!(
        api.call(
            "transactions.update",
            json!({"id": c_out, "transfer_account_id": b}),
        )
        .is_err()
    );
}

#[test]
fn match_previews_the_pair_and_the_card_bill_before_linking() {
    let (_d, api, a, b) = api();
    let out = txn(&api, &a, "2026-10-10", -50_000, "PIX para Nubank");
    let back = txn(&api, &b, "2026-10-12", 50_000, "PIX recebido");
    txn(&api, &b, "2026-10-30", 50_000, "Longe demais");

    // The entry already exists in the other account: the pair is it.
    let m = api
        .call(
            "transactions.transfer_match",
            json!({"txn_id": out, "account_id": b}),
        )
        .unwrap();
    assert_eq!(m["existing"]["txn_id"], back.as_str());
    assert_eq!(m["kind"], "transfer");
    assert_eq!(m["amount"], 50_000);
    assert!(m["statement_due_date"].is_null());
    // In the same account, no.
    assert!(
        api.call(
            "transactions.transfer_match",
            json!({"txn_id": out, "account_id": a}),
        )
        .is_err()
    );

    // Statement payment: with no leg on the card, one is created; the statement is the due one.
    let card = api
        .call(
            "accounts.create",
            json!({"name": "Cartão", "kind": "credit_card", "opening_date": "2026-01-01",
                   "card": {"closing_day": 1, "due_day": 10}}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    txn(&api, &card, "2026-09-20", -80_000, "Mercado");
    let bill = txn(&api, &a, "2026-10-09", -80_000, "Pagamento fatura");
    let m = api
        .call(
            "transactions.transfer_match",
            json!({"txn_id": bill, "account_id": card}),
        )
        .unwrap();
    assert!(m["existing"].is_null());
    assert_eq!(m["kind"], "card_payment");
    assert_eq!(m["statement_due_date"], "2026-10-10");

    // Linking through editing does what the preview said.
    api.call(
        "transactions.update",
        json!({"id": bill, "transfer_account_id": card}),
    )
    .unwrap();
    let t = api.call("transactions.get", json!({"id": bill})).unwrap();
    assert_eq!(t["kind"], "card_payment");
    assert_eq!(t["counterpart_account_id"], card.as_str());
}

#[test]
fn pix_ted_doc_rule_marks_new_and_existing_as_transfer() {
    let (_d, api, a, _b) = api();
    let t = txn(&api, &a, "2026-10-05", -5000, "PIX ENVIADO MARIA");
    let ted = txn(&api, &a, "2026-10-05", -5000, "Pagamento TED");
    let shop = txn(&api, &a, "2026-10-05", -5000, "TEDESCO LOJA");
    // Transaction created by hand: the type is the one requested (income/expense); the rule
    // applies on import and on the ready-made rule of old vaults (below).
    assert_eq!(
        api.call("transactions.get", json!({"id": t})).unwrap()["kind"],
        "expense"
    );
    let n = api
        .with_session(|s, _| {
            let tx = s.db.conn_mut().transaction()?;
            let n = crate::rules::builtin::mark_existing_transfers(&tx)?;
            tx.commit()?;
            Ok(n)
        })
        .unwrap();
    assert_eq!(n, 2);
    for (id, kind) in [(t, "transfer"), (ted, "transfer"), (shop, "expense")] {
        assert_eq!(
            api.call("transactions.get", json!({"id": id})).unwrap()["kind"],
            kind
        );
    }
    let rules = api.call("rules.list", json!(null)).unwrap();
    assert!(
        rules
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == crate::rules::builtin::TRANSFER_RULE)
    );
}

#[test]
fn salary_moved_between_own_accounts_is_found_linked_and_remembered() {
    let (_d, api, itau, nu) = api();
    let today = crate::time::today_local();
    let d = |n: i64| {
        (today - chrono::Duration::days(n))
            .format("%Y-%m-%d")
            .to_string()
    };
    txn(&api, &itau, &d(10), 1_000_000, "SALARIO EMPRESA X");
    let out = txn(&api, &itau, &d(9), -300_000, "PIX ENVIADO NUBANK");
    let inn = txn(&api, &nu, &d(8), 300_000, "PIX RECEBIDO");
    // Same amount but too far away: does not enter.
    txn(&api, &itau, &d(40), -50_000, "MERCADO");
    txn(&api, &nu, &d(30), 50_000, "REEMBOLSO");
    let c = api
        .call("transactions.transfer_candidates", json!({}))
        .unwrap();
    let list = c.as_array().unwrap();
    assert_eq!(list.len(), 1, "{c}");
    assert_eq!(list[0]["from"]["txn_id"], out.as_str());
    assert_eq!(list[0]["to"]["txn_id"], inn.as_str());
    assert_eq!(list[0]["kind"], "transfer");
    assert!(list[0]["score"].as_i64().unwrap() >= 80, "{c}");
    let r = api
        .call(
            "transactions.link_transfers",
            json!({"pairs": [{"from_id": out, "to_id": inn}], "remember": true}),
        )
        .unwrap();
    assert_eq!(r["linked"], 1);
    let leg = api.call("transactions.get", json!({"id": out})).unwrap();
    assert_eq!(leg["kind"], "transfer");
    assert!(leg["category_id"].is_null());
    // Left income/expense: no longer shows up as a candidate.
    assert!(
        api.call("transactions.transfer_candidates", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    // Undoing through the history returns to what it was.
    api.call("changes.undo", json!({"id": r["change_set_id"]}))
        .unwrap();
    assert_eq!(
        api.call("transactions.get", json!({"id": out})).unwrap()["kind"],
        "expense"
    );
    // Refusing the pair removes it from the list.
    api.call(
        "transactions.dismiss_transfer",
        json!({"from_id": out, "to_id": inn}),
    )
    .unwrap();
    assert!(
        api.call("transactions.transfer_candidates", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn pairs_must_be_opposite_equal_and_in_different_accounts() {
    let (_d, api, itau, nu) = api();
    let a = txn(&api, &itau, "2026-10-01", -1000, "x");
    let b = txn(&api, &nu, "2026-10-01", 900, "y");
    let c = txn(&api, &itau, "2026-10-01", 1000, "z");
    for (f, t) in [(&a, &b), (&a, &c), (&b, &a)] {
        assert!(
            api.call(
                "transactions.link_transfers",
                json!({"pairs": [{"from_id": f, "to_id": t}]}),
            )
            .is_err()
        );
    }
}

#[test]
fn import_links_by_itself_between_remembered_accounts() {
    use base64::Engine as _;
    let (_d, api, itau, nu) = api();
    let out = txn(&api, &itau, "2026-10-01", -150_000, "PIX ENVIADO NUBANK");
    api.with_session(|s, _| super::remember_accounts(s.db.conn(), &[(itau.clone(), nu.clone())]))
        .unwrap();
    let ofx = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/import/fixtures/nubank_xml.ofx"),
    )
    .unwrap();
    let r = api
        .call(
            "import.file",
            json!({"account_id": nu, "filename": "nu.ofx",
                   "content_base64": base64::engine::general_purpose::STANDARD.encode(&ofx)}),
        )
        .unwrap();
    assert_eq!(r["result"]["transfers_linked"], 1, "{r}");
    let leg = api.call("transactions.get", json!({"id": out})).unwrap();
    assert_eq!(leg["kind"], "transfer");
    assert!(leg["transfer_id"].is_string());
}

#[test]
fn unlink_leaves_both_legs_loose_and_stops_suggesting_the_pair() {
    let (_d, api, itau, nu) = api();
    let today = crate::time::today_local();
    let d = |n: i64| {
        (today - chrono::Duration::days(n))
            .format("%Y-%m-%d")
            .to_string()
    };
    let out = txn(&api, &itau, &d(3), -700_000, "DEBITO PIX - ANA");
    let inn = txn(&api, &nu, &d(3), 700_000, "PIX RECEBIDO - ANA");
    api.call(
        "transactions.link_transfers",
        json!({"pairs": [{"from_id": out, "to_id": inn}]}),
    )
    .unwrap();
    let leg = api.call("transactions.get", json!({"id": inn})).unwrap();
    assert_eq!(leg["counterpart_account_id"], itau.as_str());

    // Unlinking through either leg: both are left loose, as a transfer.
    let r = api
        .call("transactions.unlink_transfer", json!({"txn_id": inn}))
        .unwrap();
    assert_eq!(r["txn_ids"], json!([out, inn]));
    assert!(r["change_set_id"].is_string());
    for id in [&out, &inn] {
        let t = api.call("transactions.get", json!({"id": id})).unwrap();
        assert!(t["transfer_id"].is_null(), "{t}");
        assert_eq!(t["kind"], "transfer");
    }
    // The unlinked pair does not come back as a suggestion; unlinking again is a clear error.
    assert!(
        api.call("transactions.transfer_candidates", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        api.call("transactions.unlink_transfer", json!({"txn_id": out}))
            .is_err()
    );
    // Through the history, the link comes back.
    api.call("changes.undo", json!({"id": r["change_set_id"]}))
        .unwrap();
    let t = api.call("transactions.get", json!({"id": out})).unwrap();
    assert_eq!(t["counterpart_account_id"], nu.as_str());
    // Linking again after unlinking (by hand) is still possible.
    api.call("transactions.unlink_transfer", json!({"txn_id": out}))
        .unwrap();
    api.call(
        "transactions.link_transfers",
        json!({"pairs": [{"from_id": out, "to_id": inn}]}),
    )
    .unwrap();
}

#[test]
fn unlinking_a_card_payment_returns_the_card_leg_to_its_bill() {
    let (_d, api, a, _b) = api();
    let card = api
        .call(
            "accounts.create",
            json!({"name": "Cartão", "kind": "credit_card", "opening_date": "2026-01-01",
                   "card": {"closing_day": 1, "due_day": 10}}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    txn(&api, &card, "2026-09-20", -80_000, "Mercado");
    let bill = txn(&api, &a, "2026-10-09", -80_000, "Pagamento fatura");
    api.call(
        "transactions.update",
        json!({"id": bill, "transfer_account_id": card}),
    )
    .unwrap();
    api.call("transactions.unlink_transfer", json!({"txn_id": bill}))
        .unwrap();
    let t = api.call("transactions.get", json!({"id": bill})).unwrap();
    assert_eq!(t["kind"], "transfer");
    assert!(t["counterpart_account_id"].is_null());
}
