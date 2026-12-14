use super::*;
use crate::vault::KDF_TEST;

#[test]
fn separate_password_backup_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("t.db");
    let db = Db::create(&p, "mestra", KDF_TEST).unwrap();
    set_separate_password(db.conn(), "senha-de-backup").unwrap();
    save_settings(
        db.conn(),
        &BackupSettings {
            key_mode: KeyMode::Separate,
            ..Default::default()
        },
    )
    .unwrap();
    db.close().unwrap();
    let db = Db::open(&p, "mestra").unwrap();
    let rec = create(&db, &dir.path().join("b"), BackupKind::Manual).unwrap();
    assert!(rec.verified, "{:?}", rec.verify_error);
}
