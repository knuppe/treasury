use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

#[test]
fn statement_interleaves_events_with_the_running_position() {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new(TreasuryPaths::with_root(dir.path().join(".t")).unwrap()).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "C"}),
    )
    .unwrap();
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Nu", "kind": "brokerage"}),
        )
        .unwrap()["id"]
        .clone();
    let a = api
        .call(
            "assets.create",
            json!({"ticker": "TSLA34", "name": "Tesla BDR", "class": "bdr"}),
        )
        .unwrap()["id"]
        .clone();
    let trade = |date: &str, side: &str, q: &str, p: &str| {
        api.call(
            "portfolio.create_trade",
            json!({"asset_id": a, "account_id": acc, "date": date, "side": side,
                   "quantity": q, "price": p, "cash_movement": false}),
        )
        .unwrap();
    };
    trade("2022-06-02", "buy", "100", "120");
    // Split entered as a zero-cost buy AND as an event: counted twice.
    trade("2022-08-24", "buy", "200", "0");
    api.call(
        "portfolio.create_action",
        json!({"asset_id": a, "date": "2022-08-25", "kind": "split", "factor": "3"}),
    )
    .unwrap();
    trade("2023-01-10", "sell", "50", "100");
    let lines = api
        .call("portfolio.statement", json!({"asset_id": a}))
        .unwrap();
    let l = lines.as_array().unwrap();
    let cols: Vec<(String, String, String)> = l
        .iter()
        .map(|x| {
            (
                x["kind"].as_str().unwrap().into(),
                x["quantity_change"].as_str().unwrap().into(),
                x["quantity_after"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        cols,
        vec![
            ("buy".into(), "100".into(), "100".into()),
            ("buy".into(), "200".into(), "300".into()),
            ("split".into(), "600".into(), "900".into()),
            ("sell".into(), "-50".into(), "850".into()),
        ]
    );
    assert_eq!(l[2]["label"], "Desdobramento 1:3");
    assert!(l[1]["warning"].as_str().unwrap().contains("duas vezes"));
    assert!(l[2]["warning"].is_string());
    assert_eq!(l[0]["average_price_after"], "120");
    assert_eq!(l[2]["origin"], "manual");
    assert!(l[3]["warning"].is_null());
}

#[test]
fn sale_larger_than_the_position_keeps_the_warning_and_the_recorded_quantity() {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new(TreasuryPaths::with_root(dir.path().join(".t")).unwrap()).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "C"}),
    )
    .unwrap();
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Corretora", "kind": "brokerage"}),
        )
        .unwrap()["id"]
        .clone();
    let a = api
        .call(
            "assets.create",
            json!({"ticker": "ABCD3", "name": "Empresa de teste", "class": "stock_br"}),
        )
        .unwrap()["id"]
        .clone();
    let trade = |date: &str, side: &str, q: &str| {
        api.call(
            "portfolio.create_trade",
            json!({"asset_id": a, "account_id": acc, "date": date, "side": side,
                   "quantity": q, "price": "10", "cash_movement": false}),
        )
        .unwrap()["id"]
            .clone()
    };
    trade("2024-01-02", "buy", "300");
    let later_removed = trade("2024-01-03", "buy", "700");
    trade("2024-02-01", "sell", "100");
    trade("2024-03-01", "sell", "800");
    // The purchase that covered the second sale goes away (as when a brokerage note is
    // imported before the older history): the sale is now larger than the position.
    api.call("portfolio.delete_trade", json!({"id": later_removed}))
        .unwrap();
    let lines = api
        .call("portfolio.statement", json!({"asset_id": a}))
        .unwrap();
    let l = lines.as_array().unwrap();
    // A sale the position covers: no warning, no extra field.
    assert!(l[1]["warning"].is_null(), "{lines}");
    assert!(l[1].get("recorded_quantity").is_none(), "{lines}");
    // The oversold one: capped in the position, flagged, recorded quantity kept.
    assert_eq!(l[2]["quantity_change"], "-200");
    assert_eq!(l[2]["quantity_after"], "0");
    assert_eq!(l[2]["recorded_quantity"], "-800");
    let warning = l[2]["warning"].as_str().unwrap();
    assert!(warning.contains("venda maior que a posição"), "{warning}");
    // Same text the portfolio shows for the closed position.
    let pf = api
        .call("portfolio.summary", json!({"include_closed": true}))
        .unwrap();
    assert!(pf.to_string().contains(warning), "{pf}");
}

#[test]
fn bonus_event_and_a_priced_buy_of_the_new_shares_are_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new(TreasuryPaths::with_root(dir.path().join(".t")).unwrap()).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "C"}),
    )
    .unwrap();
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "XP", "kind": "brokerage"}),
        )
        .unwrap()["id"]
        .clone();
    let a = api
        .call(
            "assets.create",
            json!({"ticker": "ITSA4", "name": "Itaúsa", "class": "stock_br"}),
        )
        .unwrap()["id"]
        .clone();
    let trade = |date: &str, q: &str, p: &str| {
        api.call(
            "portfolio.create_trade",
            json!({"asset_id": a, "account_id": acc, "date": date, "side": "buy",
                   "quantity": q, "price": p, "cash_movement": false}),
        )
        .unwrap();
    };
    trade("2024-01-02", "1000", "10");
    api.call(
        "portfolio.create_action",
        json!({"asset_id": a, "date": "2024-12-23", "kind": "split", "factor": "1.1"}),
    )
    .unwrap();
    // The same 100 new shares, imported as a buy with the attributed cost.
    trade("2024-12-27", "100", "18.45");
    trade("2025-03-10", "100", "9");
    let lines = api
        .call("portfolio.statement", json!({"asset_id": a}))
        .unwrap();
    let w: Vec<bool> = lines
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            x["warning"]
                .as_str()
                .is_some_and(|w| w.contains("bonificação contada duas vezes"))
        })
        .collect();
    assert_eq!(w, vec![false, true, true, false], "{lines}");
}
