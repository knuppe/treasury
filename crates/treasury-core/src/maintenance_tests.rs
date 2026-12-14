use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

fn api() -> (tempfile::TempDir, Api) {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    (dir, api)
}

#[test]
fn table_rows_shows_the_first_rows_and_hides_secrets() {
    let (_d, api) = api();
    for i in 0..3 {
        api.call(
            "accounts.create",
            json!({"name": format!("Conta {i}"), "kind": "checking", "opening_date": "2026-01-01"}),
        )
        .unwrap();
    }
    let r = api
        .call(
            "database.table_rows",
            json!({"table": "account", "limit": 2}),
        )
        .unwrap();
    assert_eq!(r["rows"].as_array().unwrap().len(), 2);
    assert_eq!(r["total_rows"], 3);
    let cols: Vec<&str> = r["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    let name = cols.iter().position(|c| *c == "name").unwrap();
    assert_eq!(r["rows"][0][name], "Conta 0");
    assert!(r["notes"][0].as_str().unwrap().contains("2 primeiras de 3"));
    // Source token stored in the settings: hidden; the other settings, not.
    api.with_session(|s, _| {
        crate::settings::set(s.db.conn(), "research.brapi_token", "segredo-123")?;
        crate::settings::set(s.db.conn(), "health.settings", "visivel")
    })
    .unwrap();
    let s = api
        .call("database.table_rows", json!({"table": "setting"}))
        .unwrap()
        .to_string();
    assert!(!s.contains("segredo-123"));
    assert!(s.contains("visivel"));
    assert!(s.contains("oculto"));
    // A table that does not exist and SQLite's internal tables: no.
    assert!(
        api.call("database.table_rows", json!({"table": "nada"}))
            .is_err()
    );
    assert!(
        api.call("database.table_rows", json!({"table": "sqlite_master"}))
            .is_err()
    );
    assert!(
        api.call(
            "database.table_rows",
            json!({"table": "x\"; DROP TABLE account; --"})
        )
        .is_err()
    );
}

#[test]
fn info_lists_tables_by_size() {
    let (_d, api) = api();
    let i = api.call("database.info", json!({})).unwrap();
    assert!(i["file_bytes"].as_i64().unwrap() > 0);
    assert_eq!(
        i["schema_version"].as_i64().unwrap(),
        crate::storage::latest_schema_version() as i64
    );
    let tables = i["tables"].as_array().unwrap();
    assert!(
        tables
            .iter()
            .any(|t| t["name"] == "category" && t["rows"].as_i64() > Some(50))
    );
    let sizes: Vec<i64> = tables
        .iter()
        .map(|t| t["bytes"].as_i64().unwrap())
        .collect();
    assert!(sizes.windows(2).all(|w| w[0] >= w[1]), "largest first");
    let cat = tables.iter().find(|t| t["name"] == "txn").unwrap();
    assert_eq!(cat["group"], "lançamentos");
}

#[test]
fn purge_preview_backup_and_delete_old_history_only() {
    let (_d, api) = api();
    // Old change set (applied) and an old pending one, which stays.
    api.with_session(|s, _| {
        let c = s.db.conn();
        c.execute_batch(
            "INSERT INTO change_set (id, created_at, author_kind, reason, status) VALUES
                   ('old', '2020-01-01T00:00:00Z', 'user', 'velho', 'applied'),
                   ('pend', '2020-01-01T00:00:00Z', 'ai', 'pendente', 'pending');",
        )?;
        Ok(())
    })
    .unwrap();
    let p = api
        .call(
            "database.purge_preview",
            json!({"kind": "change_history", "older_than_days": 365}),
        )
        .unwrap();
    assert_eq!(p["rows"], 1);
    let r = api
        .call(
            "database.purge",
            json!({"kind": "change_history", "older_than_days": 365}),
        )
        .unwrap();
    assert_eq!(r["rows"], 1);
    assert!(r["backup_id"].as_str().is_some_and(|b| !b.is_empty()));
    let left: Vec<String> = api
        .with_session(|s, _| {
            Ok(s.db
                .conn()
                .prepare("SELECT id FROM change_set WHERE created_at < '2021-01-01'")?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?)
        })
        .unwrap();
    assert_eq!(left, ["pend"]);
    // The vault creation (recent) stays.
    assert!(
        !api.call("changes.list", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn maintenance_actions_and_ai_is_refused() {
    let (_d, api) = api();
    let r = api
        .call("database.run", json!({"action": "integrity_check"}))
        .unwrap();
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["messages"][0], "ok");
    for a in ["analyze", "optimize", "vacuum"] {
        assert_eq!(
            api.call("database.run", json!({"action": a})).unwrap()["ok"],
            true
        );
    }
    let agent = crate::api::Actor::Mcp {
        client: "agente".into(),
        read_only: false,
    };
    assert!(
        api.call_as(&agent, "database.purge", json!({"kind": "ai_audit"}))
            .is_err()
    );
}
