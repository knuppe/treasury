use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn shares_survive_a_password_change() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("treasury.db");
    let mut db = Db::create(&p, "senha-antiga", KDF_TEST).unwrap();
    let rs = create_shares(db.conn(), db.key(), &p, false).unwrap();
    assert_eq!(rs.shares.len(), 3);
    // The password changes (the database key changes); unlocking rewrites the .keys.
    db.change_password("senha-nova", KDF_TEST).unwrap();
    refresh(db.conn(), db.key(), &p).unwrap();
    drop(db);
    let key = key_from_shares(&p, &[rs.shares[2].clone(), rs.shares[0].clone()]).unwrap();
    let db = Db::open_with_key(&p, key, false).unwrap();
    assert!(db.schema_version().unwrap() > 0);
    // Shares from another set do not open it.
    let other = shamir::split(&[7u8; 32], 2, 3).unwrap();
    assert!(key_from_shares(&p, &other[..2]).is_err());
}

#[test]
fn rotating_invalidates_old_shares_and_fido2() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("treasury.db");
    let db = Db::create(&p, "s", KDF_TEST).unwrap();
    let old = create_shares(db.conn(), db.key(), &p, false).unwrap();
    let hmac = [5u8; 32];
    let slot = add_fido2(
        db.conn(),
        db.key(),
        &p,
        "YubiKey",
        "treasury.local",
        "cred",
        "00",
        &hmac,
    )
    .unwrap();
    assert!(key_from_fido2(&p, &slot.id, &hmac).is_ok());
    assert!(
        key_from_fido2(&p, &slot.id, &[6u8; 32]).is_err(),
        "resposta errada"
    );
    let new = create_shares(db.conn(), db.key(), &p, true).unwrap();
    assert_eq!(new.fido2_removed, 1);
    assert!(key_from_shares(&p, &old.shares[..2]).is_err());
    assert!(key_from_shares(&p, &new.shares[1..]).is_ok());
    assert!(fido2_slots(&p).unwrap().is_empty());
}

#[test]
fn keys_file_reveals_nothing_without_r() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("treasury.db");
    let db = Db::create(&p, "s", KDF_TEST).unwrap();
    create_shares(db.conn(), db.key(), &p, false).unwrap();
    let text = std::fs::read_to_string(keys_path(&p)).unwrap();
    assert!(!text.contains(&hex::encode(db.key().key_bytes())));
    assert!(fido2_slots(&p).unwrap().is_empty());
    let st = status(db.conn(), &p).unwrap();
    assert!(st.shares_created_at.is_some());
}
