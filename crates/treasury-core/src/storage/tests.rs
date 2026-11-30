use super::*;
use crate::vault::KDF_TEST;

#[test]
fn create_open_and_wrong_password() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("data").join("treasury.db");
    let db = Db::create(&p, "correta", KDF_TEST).unwrap();
    assert_eq!(db.schema_version().unwrap(), latest_schema_version());
    let salt = db.key().salt();
    db.conn()
        .execute("INSERT INTO setting VALUES ('k', '1', 'now')", [])
        .unwrap();
    db.close().unwrap();

    assert_eq!(
        vault::read_salt(&p).unwrap(),
        salt,
        "salt in the file header"
    );
    assert!(matches!(Db::open(&p, "errada"), Err(Error::WrongPassword)));
    let db = Db::open(&p, "correta").unwrap();
    let v: String = db
        .conn()
        .query_row("SELECT value FROM setting WHERE key = 'k'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(v, "1");
    let mode: String = db
        .conn()
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "delete");
}

#[test]
fn file_is_not_plaintext() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("t.db");
    let db = Db::create(&p, "s", KDF_TEST).unwrap();
    db.conn()
        .execute(
            "INSERT INTO setting VALUES ('segredo', '\"MARCADOR-VISIVEL\"', 'now')",
            [],
        )
        .unwrap();
    db.close().unwrap();
    let bytes = std::fs::read(&p).unwrap();
    assert!(!bytes.windows(16).any(|w| w == b"SQLite format 3\0"));
    assert!(!bytes.windows(16).any(|w| w == b"MARCADOR-VISIVEL"));
}

#[test]
fn change_password_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("t.db");
    let mut db = Db::create(&p, "antiga", KDF_TEST).unwrap();
    db.conn()
        .execute("INSERT INTO setting VALUES ('k', '2', 'now')", [])
        .unwrap();
    db.change_password("nova", KDF_TEST).unwrap();
    db.close().unwrap();
    assert!(matches!(Db::open(&p, "antiga"), Err(Error::WrongPassword)));
    let db = Db::open(&p, "nova").unwrap();
    let v: String = db
        .conn()
        .query_row("SELECT value FROM setting WHERE key = 'k'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(v, "2");
}

#[test]
fn recovery_code_opens_database() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("t.db");
    let db = Db::create(&p, "senha", KDF_TEST).unwrap();
    let code = db.key().recovery_code();
    db.close().unwrap();
    let key = DbKey::from_recovery_code(&code, vault::read_salt(&p).unwrap()).unwrap();
    let db = Db::open_with_key(&p, key, false).unwrap();
    assert!(db.schema_version().unwrap() > 0);
}

#[test]
fn read_only_open_rejects_writes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("t.db");
    let db = Db::create(&p, "senha", KDF_TEST).unwrap();
    let key = db.key().clone();
    db.close().unwrap();
    let ro = Db::open_with_key(&p, key, true).unwrap();
    assert!(
        ro.conn()
            .execute("INSERT INTO setting VALUES ('a', '1', 'now')", [])
            .is_err()
    );
}

/// Vault written by 0.1.0 and vault written by 0.9.38, the last version with the old chain
/// of migrations (test KDF, passwords below). Never regenerate: the point is to prove that
/// the current code opens real old databases.
const V010_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/vault-v0.1.0.db"
);
const V010_PASSWORD: &str = "cofre-da-versao-0.1.0";
const V0938_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/vault-v0.9.38.db"
);
const V0938_PASSWORD: &str = "cofre-da-versao-0.9.38";

fn copy(fixture: &str, dir: &tempfile::TempDir) -> PathBuf {
    let p = dir.path().join("treasury.db");
    std::fs::copy(fixture, &p).unwrap();
    p
}

/// V1 creates the same schema the old chain left: every object of a 0.9.38 vault
/// exists in V1 with the same SQL, and vice versa.
#[test]
fn v1_is_the_old_chain_schema() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&copy(V0938_FIXTURE, &dir), V0938_PASSWORD).unwrap();
    assert_eq!(objects(db.conn()).unwrap(), v1_objects().unwrap());
    // A new vault gets V1 and every migration published after it.
    let fresh = Db::create(&dir.path().join("novo.db"), "senha", KDF_TEST).unwrap();
    assert_eq!(objects(fresh.conn()).unwrap(), all_objects());
    assert_eq!(fresh.schema_version().unwrap(), latest_schema_version());
}

/// A 0.9.38 vault opens, swaps the V1-V164 history for V1 and keeps the data; opening
/// again has nothing to migrate.
#[test]
fn a_0_9_38_vault_moves_to_the_v1_history() {
    let dir = tempfile::tempdir().unwrap();
    let p = copy(V0938_FIXTURE, &dir);
    let mut db = Db::open(&p, V0938_PASSWORD).unwrap();
    assert_eq!(db.schema_version().unwrap(), 164);
    assert!(db.needs_migration().unwrap());
    db.migrate().unwrap();
    // V1 replaces the old chain; the migrations after 1.0.0 run on top of it.
    let h = history(db.conn()).unwrap();
    assert_eq!(h[0], (1, "esquema".to_string()));
    assert_eq!(
        h.iter().map(|(v, _)| *v).collect::<Vec<_>>(),
        embedded_versions()
    );
    assert_eq!(objects(db.conn()).unwrap(), all_objects());
    let st = db.schema_status().unwrap();
    assert!(st.pending.is_empty() && st.unknown.is_empty(), "{st:?}");
    let (desc, amount): (String, i64) = db
        .conn()
        .query_row(
            "SELECT description, amount FROM txn WHERE description LIKE 'Mercado%'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((desc.as_str(), amount), ("Mercado da versão 0.9.38", -3990));
    drop(db);
    let db = Db::open(&p, V0938_PASSWORD).unwrap();
    assert!(!db.needs_migration().unwrap());
    assert_eq!(db.schema_version().unwrap(), latest_schema_version());
}

/// Schema objects after every embedded migration, in order, in an in-memory database.
fn all_objects() -> Vec<(String, String, String)> {
    let conn = Connection::open_in_memory().unwrap();
    let mut ms = embedded::migrations::runner().get_migrations().to_vec();
    ms.sort_by_key(|m| m.version());
    for m in ms {
        conn.execute_batch(m.sql().unwrap_or_default()).unwrap();
    }
    objects(&conn).unwrap()
}

/// A 0.9.38 vault with a tampered schema (one index fewer) does not swap the history.
#[test]
fn a_0_9_38_vault_with_another_schema_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = copy(V0938_FIXTURE, &dir);
    let mut db = Db::open(&p, V0938_PASSWORD).unwrap();
    let index: String = db
        .conn()
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    db.conn()
        .execute_batch(&format!("DROP INDEX \"{index}\""))
        .unwrap();
    let e = db.migrate().unwrap_err();
    assert_eq!(e.code(), "migration", "{e}");
    assert_eq!(history(db.conn()).unwrap().len(), LEGACY_HISTORY.len());
}

/// A vault from before 0.9.38 (here, the 0.1.0 one) is refused with the guidance to open it in
/// 0.9.38 first, without touching it.
#[test]
fn a_vault_older_than_0_9_38_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = copy(V010_FIXTURE, &dir);
    let e = Db::open(&p, V010_PASSWORD).unwrap_err();
    assert_eq!(e.code(), "migration", "{e}");
    assert!(e.to_string().contains("0.9.38"), "{e}");
}

#[test]
fn refuses_a_vault_from_a_newer_version() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("treasury.db");
    let db = Db::create(&p, "senha", KDF_TEST).unwrap();
    db.conn()
        .execute(
            "INSERT INTO refinery_schema_history (version, name, applied_on, checksum) VALUES (9999, 'futuro', '2030-01-01', '0')",
            [],
        )
        .unwrap();
    drop(db);
    let e = Db::open(&p, "senha").unwrap_err();
    assert_eq!(e.code(), "schema_too_new");
    assert!(e.to_string().contains("restaure um backup"), "{e}");
}

#[test]
fn released_migrations_are_frozen() {
    use sha2::{Digest, Sha256};
    let root = env!("CARGO_MANIFEST_DIR");
    let lock = std::fs::read_to_string(format!("{root}/migrations.lock")).unwrap();
    let mut released = std::collections::BTreeMap::new();
    for line in lock
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
    {
        let mut parts = line.split_whitespace();
        let (v, file, hash) = (
            parts.next().unwrap().parse::<i32>().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        let bytes = std::fs::read(format!("{root}/migrations/{file}"))
            .unwrap_or_else(|_| panic!("published migration {file} is missing"));
        assert_eq!(
            hex::encode(Sha256::digest(&bytes)),
            hash,
            "published migration {file} was changed: create a new migration instead"
        );
        assert!(
            released.insert(v, file.to_string()).is_none(),
            "version {v} repeated"
        );
    }
    let max_released = *released.keys().last().unwrap();
    for v in embedded_versions() {
        if !released.contains_key(&v) {
            assert!(
                v > max_released,
                "unpublished migration V{v} has a number lower than V{max_released}, the last published one"
            );
        }
    }
}
