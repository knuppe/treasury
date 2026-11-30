use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn pin_rules() {
    assert!(validate("123456").is_err(), "sequence");
    assert!(validate("000000").is_err(), "repeated");
    assert!(validate("12a456").is_err());
    assert!(validate("4071").is_err(), "too short");
    assert!(validate("407193").is_ok());
}

#[test]
fn pin_unlocks_survives_password_change_and_locks_after_five_errors() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("treasury.db");
    let mut db = Db::create(&p, "senha", KDF_TEST).unwrap();
    let r = super::super::ensure_root(db.conn(), db.key(), &p).unwrap();
    enable(&p, &r, "407193", KDF_TEST).unwrap();
    assert!(is_enabled(&p));
    db.change_password("outra", KDF_TEST).unwrap();
    super::super::refresh(db.conn(), db.key(), &p).unwrap();
    drop(db);
    let k = unlock(&p, "407193").unwrap();
    Db::open_with_key(&p, k, false).unwrap();
    for i in 1..MAX_FAILURES {
        let e = unlock(&p, "999999").unwrap_err();
        assert!(
            e.to_string()
                .contains(&format!(" {} tentativa", MAX_FAILURES - i)),
            "{e}"
        );
    }
    let e = unlock(&p, "999999").unwrap_err();
    assert!(e.to_string().contains("o PIN foi desligado"), "{e}");
    assert!(!is_enabled(&p));
    assert!(unlock(&p, "407193").is_err());
}
