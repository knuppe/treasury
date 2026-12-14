use serde_json::json;

use crate::api::{Actor, Api};
use crate::paths::TreasuryPaths;

#[test]
fn writes_are_announced_reads_are_not() {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    let mut rx = super::subscribe();
    api.call("accounts.list", json!({})).unwrap();
    let mcp = Actor::Mcp {
        client: "teste".into(),
        read_only: false,
    };
    api.call_as(
        &mcp,
        "accounts.create",
        json!({"name": "Conta", "kind": "checking"}),
    )
    .unwrap();
    // Other tests run in parallel in the same process: look for ours.
    let mut found = None;
    while let Ok(e) = rx.try_recv() {
        assert_ne!(e.cmd, "accounts.list");
        if e.cmd == "accounts.create" && e.client.as_deref() == Some("teste") {
            found = Some(e);
        }
    }
    let e = found.expect("write notice");
    assert_eq!(e.module, "accounts");
    assert_eq!(e.actor, "mcp");
}
