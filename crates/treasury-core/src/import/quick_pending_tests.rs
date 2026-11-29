//! Notes taken with the vault locked: the box outside the vault, its limits, one box per vault,
//! absorbing into the Inbox and confirming, and the crash windows in between. Invented
//! merchants and amounts only.

use serde_json::{Value, json};

use super::*;
use crate::api::{Actor, Api};

const PASSWORD: &str = "senha-mestra-forte";

fn api() -> (tempfile::TempDir, Api) {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = Api::new_unlocked_process(paths).unwrap();
    api.call(
        "vault.create",
        json!({"password": PASSWORD, "household_name": "Família", "members": ["Ana"]}),
    )
    .unwrap();
    (dir, api)
}

fn account(api: &Api, name: &str) -> String {
    api.call("accounts.create", json!({"name": name, "kind": "checking"}))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn note(api: &Api, cents: i64, description: &str) -> Result<Value> {
    api.call(
        "quick.note",
        json!({"amount": cents, "description": description, "date": "2026-11-28"}),
    )
}

fn lock(api: &Api) {
    api.call("vault.lock", Value::Null).unwrap();
}

fn unlock(api: &Api) {
    api.call("vault.unlock", json!({"password": PASSWORD}))
        .unwrap();
}

fn box_path(api: &Api) -> PathBuf {
    let p = api.paths();
    pending_file(&p.root, &key(&p.vault_id, &p.db_path))
}

fn inbox(api: &Api) -> Vec<Value> {
    api.call("import.inbox_list", json!({}))
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn txns(api: &Api, text: &str) -> i64 {
    api.call("transactions.query", json!({"text": text}))
        .unwrap()["total"]
        .as_i64()
        .unwrap()
}

#[test]
fn a_locked_note_goes_to_a_private_box_in_the_quick_note_format() {
    let (_d, api) = api();
    lock(&api);
    let db = api.paths().db_path;
    let before = std::fs::read(&db).unwrap();
    let r = note(&api, 1_250, "Padoca Zirconita").unwrap();
    // Only the count comes back: nothing derived from the vault.
    assert_eq!(r, json!({"waiting": 1}));
    assert_eq!(
        note(&api, 990, "  banca\tdo  Quelônio; jornal\n").unwrap(),
        json!({"waiting": 2})
    );
    assert!(!api.is_unlocked());
    // The vault file is not touched.
    assert_eq!(std::fs::read(&db).unwrap(), before);
    let path = box_path(&api);
    assert!(path.starts_with(api.paths().root.join("quick-notes")));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "2026-11-28;12,50;Padoca Zirconita\n2026-11-28;9,90;banca do Quelônio, jornal\n"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let dir_mode = std::fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
    }
    // No temporary file is left next to it.
    let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap(),
        json!({"waiting": 2})
    );
}

#[test]
fn the_core_refuses_what_the_window_should_not_send() {
    let (_d, api) = api();
    lock(&api);
    for (cents, desc) in [
        (0, "zero"),
        (-500, "negativo"),
        (MAX_AMOUNT_CENTS + 1, "zeros a mais"),
        (500, "   "),
        (500, "#so-etiqueta"),
        (500, &"x".repeat(MAX_DESCRIPTION_CHARS + 1)),
    ] {
        assert!(
            matches!(note(&api, cents, desc), Err(Error::Invalid(_))),
            "{cents} {desc}"
        );
    }
    let bad_date = api.call(
        "quick.note",
        json!({"amount": 100, "description": "Quiosque", "date": "1800-01-01"}),
    );
    assert!(matches!(bad_date, Err(Error::Invalid(_))));
    assert!(note(&api, MAX_AMOUNT_CENTS, &"y".repeat(MAX_DESCRIPTION_CHARS)).is_ok());
    // No date: today.
    let r = api
        .call(
            "quick.note",
            json!({"amount": 300, "description": "Quiosque Zuleica"}),
        )
        .unwrap();
    assert_eq!(r["waiting"], 2);
    let text = std::fs::read_to_string(box_path(&api)).unwrap();
    assert!(text.contains(&format!(
        "{};3,00;Quiosque Zuleica",
        fmt_date(today_local())
    )));
}

#[test]
fn the_box_holds_a_bounded_number_of_notes() {
    let (_d, api) = api();
    lock(&api);
    for i in 0..MAX_NOTES {
        note(&api, 100 + i as i64, "Bala Quimera").unwrap();
    }
    let e = note(&api, 100, "Bala Quimera").unwrap_err();
    assert!(matches!(e, Error::Invalid(_)), "{e}");
    assert!(e.to_string().contains(&MAX_NOTES.to_string()), "{e}");
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap()["waiting"],
        MAX_NOTES
    );
}

#[test]
fn only_the_interface_notes_and_nothing_reads_the_notes_while_locked() {
    let (_d, api) = api();
    lock(&api);
    note(&api, 700, "Feira Zabumba").unwrap();
    let agent = Actor::Mcp {
        client: "agente".into(),
        read_only: false,
    };
    for cmd in ["quick.note", "quick.waiting"] {
        assert!(matches!(
            api.call_as(&agent, cmd, json!({"amount": 100, "description": "x"})),
            Err(Error::Forbidden(_))
        ));
    }
    // The Inbox (and everything else of the vault) stays locked.
    assert!(matches!(
        api.call("import.inbox_list", json!({})),
        Err(Error::Locked)
    ));
}

#[test]
fn unlocking_brings_the_notes_to_the_inbox_and_confirming_records_each_once() {
    let (_d, api) = api();
    let wallet = account(&api, "Carteira Zinco");
    // History: the suggestion comes from here at confirmation time.
    api.call(
        "transactions.create",
        json!({"account_id": wallet, "date": "2026-11-01", "amount": -1_100, "description": "Padoca Zirconita"}),
    )
    .unwrap();
    lock(&api);
    note(&api, 1_250, "Padoca Zirconita").unwrap();
    note(&api, 990, "Banca Quelônio").unwrap();
    unlock(&api);

    let items = inbox(&api);
    assert_eq!(items.len(), 1, "{items:?}");
    let item = &items[0];
    assert_eq!(item["detected_kind"], "quick_note");
    assert_eq!(item["status"], "pending");
    // The plain copy left the disk.
    assert!(!box_path(&api).exists());
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap()["waiting"],
        0
    );
    let id = item["id"].as_str().unwrap();
    let prev = api
        .call("import.note_preview", json!({"inbox_id": id}))
        .unwrap();
    let drafts = prev["drafts"].as_array().unwrap();
    assert_eq!(drafts.len(), 2);
    assert_eq!(drafts[0]["amount"], -1_250);
    assert_eq!(drafts[0]["date"], "2026-11-28");
    assert_eq!(drafts[0]["account_id"], wallet.as_str());
    // Nothing is recorded before the confirmation.
    assert_eq!(txns(&api, "Padoca Zirconita"), 1);
    assert_eq!(txns(&api, "Banca Quelônio"), 0);

    // One by one, then a repeated confirmation (two windows, a double click): recorded once.
    api.call(
        "import.note_commit",
        json!({"inbox_id": id, "lines": [{"line": 1}]}),
    )
    .unwrap();
    let again = api
        .call(
            "import.note_commit",
            json!({"inbox_id": id, "lines": [{"line": 1}, {"line": 2, "account_id": wallet}]}),
        )
        .unwrap();
    assert_eq!(again["created"].as_array().unwrap().len(), 1);
    assert_eq!(again["item"]["status"], "imported");
    assert_eq!(txns(&api, "Padoca Zirconita"), 2);
    assert_eq!(txns(&api, "Banca Quelônio"), 1);
    // The next reads find nothing new.
    assert!(inbox(&api).is_empty());
}

#[test]
fn a_discarded_note_writes_nothing() {
    let (_d, api) = api();
    lock(&api);
    note(&api, 4_000, "Brinquedo Zepelim").unwrap();
    unlock(&api);
    let id = inbox(&api)[0]["id"].as_str().unwrap().to_string();
    api.call(
        "import.inbox_set_status",
        json!({"id": id, "status": "dismissed"}),
    )
    .unwrap();
    assert!(inbox(&api).is_empty());
    assert!(!box_path(&api).exists());
    assert_eq!(txns(&api, "Zepelim"), 0);
}

#[test]
fn a_hand_edited_box_keeps_its_unreadable_lines_visible() {
    let (_d, api) = api();
    lock(&api);
    note(&api, 500, "Pastel Quasar").unwrap();
    let path = box_path(&api);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("sem valor nenhum\n2026-02-31;3,00;data que não existe\n");
    std::fs::write(&path, text).unwrap();
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap()["waiting"],
        3
    );
    unlock(&api);
    let id = inbox(&api)[0]["id"].as_str().unwrap().to_string();
    let prev = api
        .call("import.note_preview", json!({"inbox_id": id}))
        .unwrap();
    assert_eq!(prev["drafts"].as_array().unwrap().len(), 1);
    assert_eq!(prev["unread"].as_array().unwrap().len(), 2);
}

#[test]
fn a_note_for_one_vault_never_lands_in_another() {
    let (_d, api) = api();
    lock(&api);
    note(&api, 1_500, "Sorvete Zimbro").unwrap();
    // A second vault, created and unlocked: the first vault's note is not its business.
    api.call("vaults.new", json!({"name": "Empresa Quartzo"}))
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": PASSWORD, "household_name": "Empresa", "members": ["Ana"]}),
    )
    .unwrap();
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap()["waiting"],
        0
    );
    assert!(inbox(&api).is_empty());
    lock(&api);
    note(&api, 800, "Papelaria Quixote").unwrap();
    // Back to the first one: only its own note.
    let first = api.call("vaults.list", Value::Null).unwrap()["vaults"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    api.call("vaults.select", json!({"id": first})).unwrap();
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap()["waiting"],
        1
    );
    unlock(&api);
    let items = inbox(&api);
    assert_eq!(items.len(), 1);
    let prev = api
        .call("import.note_preview", json!({"inbox_id": items[0]["id"]}))
        .unwrap();
    assert_eq!(prev["drafts"][0]["description"], "Sorvete Zimbro");
    assert_eq!(prev["drafts"].as_array().unwrap().len(), 1);
}

#[test]
fn the_same_id_for_another_file_is_another_box() {
    let a = key("cofre", Path::new("/x/cofre.db"));
    let b = key("cofre", Path::new("/y/cofre.db"));
    assert_ne!(a, b);
    assert_eq!(a, key("cofre", Path::new("/x/cofre.db")));
    // Nothing in the id escapes the folder.
    assert!(!key("../../etc", Path::new("/x")).contains('/'));
}

#[test]
fn removing_a_vault_from_the_list_drops_its_waiting_notes() {
    let (_d, api) = api();
    let first = api.paths();
    lock(&api);
    note(&api, 1_500, "Sorvete Zimbro").unwrap();
    api.call("vaults.new", json!({"name": "Empresa Quartzo"}))
        .unwrap();
    api.call("vaults.remove", json!({"id": first.vault_id}))
        .unwrap();
    assert!(!pending_file(&first.root, &key(&first.vault_id, &first.db_path)).exists());
}

/// A crash after the batch was stored and before its file was removed: the next read finds the
/// item stored before and removes the file; a note written in between gets its own batch.
#[test]
fn a_crash_between_storing_and_removing_neither_loses_nor_doubles() {
    let (_d, api) = api();
    lock(&api);
    note(&api, 1_250, "Padoca Zirconita").unwrap();
    // The box renamed to its batch, as the absorb does first, and a copy of it kept.
    let p = api.paths();
    let k = key(&p.vault_id, &p.db_path);
    let batch = dir(&p.root).join(format!("{k}.batch-1.{BATCH_EXT}"));
    std::fs::rename(box_path(&api), &batch).unwrap();
    let copy = std::fs::read(&batch).unwrap();
    // Waiting still counts the batch.
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap()["waiting"],
        1
    );
    unlock(&api);
    assert_eq!(inbox(&api).len(), 1);
    assert!(!batch.exists());
    // "Crash": the file comes back as if the removal never happened, and a new note arrives.
    lock(&api);
    std::fs::write(&batch, &copy).unwrap();
    note(&api, 300, "Chiclete Zoroastro").unwrap();
    unlock(&api);
    let items = inbox(&api);
    assert_eq!(items.len(), 2, "{items:?}");
    let mut descriptions = vec![];
    for i in &items {
        let prev = api
            .call("import.note_preview", json!({"inbox_id": i["id"]}))
            .unwrap();
        for d in prev["drafts"].as_array().unwrap() {
            descriptions.push(d["description"].as_str().unwrap().to_string());
        }
    }
    descriptions.sort();
    assert_eq!(descriptions, ["Chiclete Zoroastro", "Padoca Zirconita"]);
    assert!(!batch.exists());
    assert_eq!(
        api.call("quick.waiting", Value::Null).unwrap()["waiting"],
        0
    );
}

/// A crash after the rename and before the batch was stored: nothing is in the vault yet, and
/// the next read stores it.
#[test]
fn a_crash_before_storing_keeps_the_batch_for_the_next_read() {
    let (_d, api) = api();
    lock(&api);
    note(&api, 1_250, "Padoca Zirconita").unwrap();
    let p = api.paths();
    let k = key(&p.vault_id, &p.db_path);
    let batch = dir(&p.root).join(format!("{k}.batch-2.{BATCH_EXT}"));
    std::fs::rename(box_path(&api), &batch).unwrap();
    note(&api, 300, "Chiclete Zoroastro").unwrap();
    unlock(&api);
    let items = inbox(&api);
    assert_eq!(items.len(), 2);
    assert!(!batch.exists() && !box_path(&api).exists());
}

/// The same lines absorbed on two unlocks (the same coffee twice) are two items, not one.
#[test]
fn identical_notes_on_two_unlocks_are_both_kept() {
    let (_d, api) = api();
    for _ in 0..2 {
        lock(&api);
        note(&api, 500, "Café Quimérico").unwrap();
        unlock(&api);
        inbox(&api);
    }
    assert_eq!(inbox(&api).len(), 2);
}
