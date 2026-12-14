use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

#[test]
fn one_alert_per_episode() {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = Api::new_unlocked_process(paths).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    let run = |api: &Api| api.with_session(|s, _| super::check(s.db.conn())).unwrap();
    // Nothing to fill in: no alert.
    assert!(run(&api).is_none());
    api.with_session(|s, _| {
        Ok(s.db.conn().execute_batch(
            "INSERT INTO research_issuer (id, kind, name, cvm_code, sector, layout, currency, source, fetched_at)
                 VALUES ('07859971000130', 'company_br', 'TAESA', '20257', 'Energia Elétrica', 'industrial', 'BRL',
                         'cvm_fca', '2026-10-01T00:00:00Z');
                 INSERT INTO research_security (ticker, issuer_id, class, isin, active, source, fetched_at)
                 VALUES ('TAEE11', '07859971000130', 'stock_br', 'BRTAEECDAM10', 1, 'cvm_fca', '2026-10-01T00:00:00Z');",
        )?)
    })
    .unwrap();
    let id = api
        .call(
            "assets.create",
            json!({"ticker": "TAEE11", "name": "Taesa", "class": "stock_br"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let alert = run(&api).expect("opens the episode");
    // The same episode does not alert again.
    assert!(run(&api).is_none());
    let get = |api: &Api| {
        let l = api.call("ai.alerts.list", json!({})).unwrap();
        l.as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == alert.as_str())
            .cloned()
            .unwrap()
    };
    let a = get(&api);
    assert_eq!(a["kind"], "asset_data_gaps");
    assert!(a["title"].as_str().unwrap().contains("completar"), "{a}");
    assert!(a["body"].as_str().unwrap().contains("TAEE11"), "{a}");
    assert_eq!(a["target"]["screen"], "asset_data");
    // Everything filled in: the alert is resolved and the episode closes.
    let g = api
        .call("assets.data_gaps", json!({"asset_ids": [id]}))
        .unwrap();
    let items: Vec<_> = g["assets"][0]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["state"] == "fill")
        .map(|f| json!({"asset_id": id, "field": f["field"], "value": f["candidate"]["value"]}))
        .collect();
    api.call("assets.enrich_apply", json!({ "items": items }))
        .unwrap();
    assert!(run(&api).is_none());
    let resolved = api
        .call("ai.alerts.list", json!({"status": "resolved"}))
        .unwrap();
    assert!(
        resolved
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == alert.as_str())
    );
}
