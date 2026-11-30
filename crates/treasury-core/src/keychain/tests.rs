use super::*;
use crate::vault::KDF_TEST;

/// Key that only exists in the old service (`dev.treasury.vault`): the first read copies it
/// to the new one and deletes the old; afterwards everything comes from the new one.
#[test]
fn a_key_only_in_the_old_service_moves_on_first_read() {
    let current = Arc::new(MemoryStore::default());
    let legacy = Arc::new(MemoryStore::default());
    legacy.set("db-inventada", "segredo-inventado").unwrap();
    let s = MigratingStore::new(current.clone(), legacy.clone());
    assert!(s.exists("db-inventada").unwrap());
    assert_eq!(
        s.get("db-inventada")
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some("segredo-inventado")
    );
    assert!(current.exists("db-inventada").unwrap());
    assert!(!legacy.exists("db-inventada").unwrap());
    // Writing and deleting apply to both services.
    legacy.set("db-outra", "velha").unwrap();
    s.set("db-outra", "nova").unwrap();
    assert!(!legacy.exists("db-outra").unwrap());
    s.delete("db-inventada").unwrap();
    assert!(!s.exists("db-inventada").unwrap());
    assert_eq!(s.get("nenhuma").unwrap(), None);
}

#[test]
fn default_store_in_tests_is_memory() {
    assert_eq!(store().name(), "memory");
    assert!(is_available());
}

#[test]
fn store_load_delete_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("treasury.db");
    let key = DbKey::derive("senha", [7u8; 16], KDF_TEST).unwrap();

    assert!(!has_key(&db).unwrap());
    assert!(load_key(&db).unwrap().is_none());
    store_key(&db, &key).unwrap();
    assert!(has_key(&db).unwrap());
    let back = load_key(&db).unwrap().unwrap();
    assert_eq!(back.key_bytes(), key.key_bytes());
    assert_eq!(back.salt(), key.salt());
    assert_eq!(back.kdf_version(), key.kdf_version());

    // Another database does not see the key.
    assert!(!has_key(&dir.path().join("outro.db")).unwrap());

    delete_key(&db).unwrap();
    assert!(!has_key(&db).unwrap());
    delete_key(&db).unwrap();
}

#[test]
fn account_is_short_stable_and_path_insensitive() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("treasury.db");
    std::fs::write(&db, b"x").unwrap();
    let a = account_for(&db);
    assert!(a.starts_with("db-"));
    assert_eq!(a.len(), 3 + 16);
    assert_eq!(a, account_for(&dir.path().join(".").join("treasury.db")));
    assert_ne!(a, account_for(&dir.path().join("outro.db")));
    assert!(
        !a.contains("treasury"),
        "the account does not expose the path"
    );
}

#[test]
fn vault_unlocks_with_keychain_through_the_api() {
    use serde_json::{Value, json};
    let dir = tempfile::tempdir().unwrap();
    let paths = crate::paths::TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = crate::Api::new_unlocked_process(paths).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "Casa"}),
    )
    .unwrap();
    let st = api.call("vault.status", Value::Null).unwrap();
    assert_eq!(st["keychain_available"], true);
    assert_eq!(st["keychain_enabled"], false);
    assert!(
        api.call(
            "vault.keychain_enable",
            json!({"password": "errada-errada"})
        )
        .is_err()
    );
    let st = api
        .call(
            "vault.keychain_enable",
            json!({"password": "senha-mestra-forte"}),
        )
        .unwrap();
    assert_eq!(st["keychain_enabled"], true);

    api.call("vault.lock", Value::Null).unwrap();
    let st = api.call("vault.unlock_keychain", Value::Null).unwrap();
    assert_eq!(st["state"], "unlocked");

    // The keychain key also opens the database in read mode (treasury mcp).
    let key = load_key(&api.paths().db_path).unwrap().unwrap();
    let ro = crate::storage::Db::open_with_key(&api.paths().db_path, key, true).unwrap();
    assert!(ro.is_read_only());
    drop(ro);

    let st = api.call("vault.keychain_disable", Value::Null).unwrap();
    assert_eq!(st["keychain_enabled"], false);
    api.call("vault.lock", Value::Null).unwrap();
    assert!(api.call("vault.unlock_keychain", Value::Null).is_err());
}

#[test]
fn unavailable_store_refuses_and_reports_nothing() {
    let s = MemoryStore::unavailable();
    assert!(!s.is_available());
    assert!(s.set("db-x", "segredo").is_err());
    assert_eq!(s.name(), "off");
}
