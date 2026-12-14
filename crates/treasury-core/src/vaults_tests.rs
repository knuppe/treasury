use serde_json::json;

use crate::api::{Actor, Api};
use crate::paths::TreasuryPaths;

const PASSWORD: &str = "senha-mestra-forte";

fn create(api: &Api, family: &str) {
    api.call(
        "vault.create",
        json!({"password": PASSWORD, "household_name": family, "members": ["Ana"]}),
    )
    .unwrap();
}

fn accounts(api: &Api) -> Vec<String> {
    api.call("accounts.list", json!({}))
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn several_vaults_with_their_own_data_and_backups() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(".t");
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(&root).unwrap()).unwrap();
    create(&api, "Família");
    api.call(
        "accounts.create",
        json!({"name": "Conta da família", "kind": "checking"}),
    )
    .unwrap();
    let st = api.call("vault.status", json!({})).unwrap();
    assert_eq!(
        (st["vault_id"].clone(), st["vault_count"].clone()),
        (json!("principal"), json!(1))
    );

    // New vault: the current one closes and the new one is ready to be created.
    let st = api
        .call(
            "vaults.new",
            json!({"name": "Empresa Ácme", "purpose": "PJ"}),
        )
        .unwrap();
    assert_eq!(st["state"], "no_vault");
    assert_eq!(
        (st["vault_id"].clone(), st["vault_name"].clone()),
        (json!("empresa-acme"), json!("Empresa Ácme"))
    );
    assert!(
        std::path::Path::new(st["db_path"].as_str().unwrap()).ends_with("data/empresa-acme.db")
    );
    create(&api, "Empresa");
    api.call(
        "accounts.create",
        json!({"name": "Conta PJ", "kind": "checking"}),
    )
    .unwrap();
    assert_eq!(accounts(&api), ["Conta PJ"]);
    api.call("backup.create", json!({})).unwrap();
    assert!(root.join("backups/empresa-acme").is_dir());

    // Back to the main one: locks, asks for its password and shows only its data.
    let st = api
        .call("vaults.select", json!({"id": "principal"}))
        .unwrap();
    assert_eq!(st["state"], "locked");
    api.call("vault.unlock", json!({"password": PASSWORD}))
        .unwrap();
    assert_eq!(accounts(&api), ["Conta da família"]);
    let list = api.call("vaults.list", json!({})).unwrap();
    assert_eq!(list["active_id"], "principal");
    assert_eq!(list["vaults"].as_array().unwrap().len(), 2);

    // A file that already exists: enters the list; the same file twice does not.
    let copy = dir.path().join("copia.db");
    std::fs::copy(root.join("data/empresa-acme.db"), &copy).unwrap();
    let st = api
        .call(
            "vaults.add",
            json!({"path": copy.to_string_lossy(), "name": "Cópia", "select": false}),
        )
        .unwrap();
    assert_eq!(st["vault_count"], 3);
    assert!(
        api.call("vaults.add", json!({"path": copy.to_string_lossy()}))
            .is_err()
    );
    assert!(
        api.call("vaults.add", json!({"path": "relativo.db"}))
            .is_err()
    );
    let plain = dir.path().join("plain.db");
    std::fs::write(&plain, b"SQLite format 3\0resto").unwrap();
    assert!(
        api.call("vaults.add", json!({"path": plain.to_string_lossy()}))
            .is_err()
    );

    // Rename, remove from the list (the file stays) and do not remove the one in use.
    api.call(
        "vaults.update",
        json!({"id": "copia", "name": "Cópia antiga", "purpose": null}),
    )
    .unwrap();
    assert!(
        api.call("vaults.remove", json!({"id": "principal"}))
            .is_err()
    );
    api.call("vaults.remove", json!({"id": "copia"})).unwrap();
    assert!(copy.exists());
    assert_eq!(
        api.call("vaults.list", json!({})).unwrap()["vaults"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // Opening the app again starts on the last chosen vault.
    api.call("vaults.select", json!({"id": "empresa-acme"}))
        .unwrap();
    let again = TreasuryPaths::with_root(&root).unwrap();
    assert_eq!(again.vault_id, "empresa-acme");
    // Only the interface manages vaults.
    let mcp = Actor::Mcp {
        client: "x".into(),
        read_only: false,
    };
    assert!(api.call_as(&mcp, "vaults.list", json!({})).is_err());
}

#[test]
fn copy_and_remove_to_trash() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(".t");
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(&root).unwrap()).unwrap();
    create(&api, "Família");
    api.call(
        "accounts.create",
        json!({"name": "Conta da família", "kind": "checking"}),
    )
    .unwrap();
    let names = |l: &serde_json::Value| -> Vec<String> {
        l["vaults"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["name"].as_str().unwrap().to_string())
            .collect()
    };
    // Copy of the open vault: same password, same data; stays in the main one.
    let l = api.call("vaults.copy", json!({"id": "principal"})).unwrap();
    assert_eq!(names(&l), ["Principal", "Principal (cópia)"]);
    assert_eq!(l["active_id"], "principal");
    let copy = l["vaults"][1].clone();
    assert_eq!(copy["exists"], true);
    // Copy of a closed vault (the copy), with another name.
    let l = api
        .call("vaults.copy", json!({"id": copy["id"], "name": "Teste"}))
        .unwrap();
    assert_eq!(names(&l), ["Principal", "Principal (cópia)", "Teste"]);
    api.call("vaults.select", json!({"id": copy["id"]}))
        .unwrap();
    api.call("vault.unlock", json!({"password": PASSWORD}))
        .unwrap();
    assert_eq!(accounts(&api), ["Conta da família"]);

    // The vault in use does not go; the others do, with the file in the Trash.
    assert!(
        api.call(
            "vaults.remove",
            json!({"id": copy["id"], "delete_file": true})
        )
        .is_err()
    );
    let teste = l["vaults"][2].clone();
    let path = std::path::PathBuf::from(teste["path"].as_str().unwrap());
    assert!(path.exists());
    let l = api
        .call(
            "vaults.remove",
            json!({"id": teste["id"], "delete_file": true}),
        )
        .unwrap();
    assert_eq!(names(&l), ["Principal", "Principal (cópia)"]);
    assert!(!path.exists());
    assert!(root.join("lixeira-testes").join("teste.db").exists());
    // Removing only from the list leaves the file.
    let principal = std::path::PathBuf::from(l["vaults"][0]["path"].as_str().unwrap());
    api.call("vaults.remove", json!({"id": "principal"}))
        .unwrap();
    assert!(principal.exists());
    assert!(
        api.call("vaults.copy", json!({"id": "nao-existe"}))
            .is_err()
    );
}

/// Names the app gives to vaults and the errors in the installation's language.
#[test]
fn names_and_errors_follow_the_installation_locale() {
    use crate::i18n::{Locale, set_current};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(".t");
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(&root).unwrap()).unwrap();
    create(&api, "Family");
    set_current(Locale::En);
    let l = api.call("vaults.copy", json!({"id": "principal"}));
    let e = api
        .call("vaults.copy", json!({"id": "nao-existe"}))
        .unwrap_err()
        .message();
    let long = api
        .call("vaults.new", json!({"name": "x".repeat(61)}))
        .unwrap_err()
        .message();
    set_current(Locale::PtBr);
    let l = l.unwrap();
    let names: Vec<&str> = l["vaults"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Main", "Main (copy)"]);
    assert_eq!(e, "not found: vault nao-existe");
    assert_eq!(long, "vault name too long (maximum 60 characters)");
}
