use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn roundtrip_binding_and_rekey() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.db");
    let mut db = Db::create(&path, "senha", KDF_TEST).unwrap();
    let key = "sk-ant-api03-SEGREDO-abcd1234";
    let st = set(db.conn(), db.key(), "ai_engine:x", key).unwrap();
    assert_eq!(st.hint.as_deref(), Some("…1234"));
    assert!(st.set && !st.needs_reentry);
    assert_eq!(
        get(db.conn(), db.key(), "ai_engine:x")
            .unwrap()
            .unwrap()
            .as_str(),
        key
    );
    // The cipher is valid only for its own row (AAD).
    let (n, c): (Vec<u8>, Vec<u8>) = db
        .conn()
        .query_row(
            "SELECT nonce, ciphertext FROM secret WHERE id = 'ai_engine:x'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(decrypt(db.key(), "ai_engine:y", &n, &c).is_none());
    assert!(!c.windows(key.len()).any(|w| w == key.as_bytes()));
    // Same value, new nonce on every write.
    set(db.conn(), db.key(), "ai_engine:x", key).unwrap();
    let n2: Vec<u8> = db
        .conn()
        .query_row("SELECT nonce FROM secret", [], |r| r.get(0))
        .unwrap();
    assert_ne!(n, n2);
    // Changing the master password re-encrypts the secrets.
    db.change_password("outra senha", KDF_TEST).unwrap();
    assert_eq!(
        get(db.conn(), db.key(), "ai_engine:x")
            .unwrap()
            .unwrap()
            .as_str(),
        key
    );
    drop(db);
    let db = Db::open(&path, "outra senha").unwrap();
    assert!(
        !status(db.conn(), db.key(), "ai_engine:x")
            .unwrap()
            .needs_reentry
    );
    // Wrong key: shows up as "register again", with no error in the listing.
    let other = DbKey::derive("x", db.key().salt(), KDF_TEST).unwrap();
    assert!(
        status(db.conn(), &other, "ai_engine:x")
            .unwrap()
            .needs_reentry
    );
    assert!(get(db.conn(), &other, "ai_engine:x").is_err());
}
