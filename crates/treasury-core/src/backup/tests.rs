use super::*;
use crate::vault::KDF_TEST;

fn setup() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("data/treasury.db"), "mestra", KDF_TEST).unwrap();
    db.conn()
        .execute(
            "INSERT INTO member (id, name, created_at, updated_at) VALUES ('m1', 'Ana', 'a', 'a')",
            [],
        )
        .unwrap();
    (dir, db)
}

#[test]
fn backup_same_key_is_verified_and_restorable() {
    let (dir, db) = setup();
    let bdir = dir.path().join("backups");
    let rec = create(&db, &bdir, BackupKind::Manual).unwrap();
    assert!(rec.verified, "{:?}", rec.verify_error);
    assert!(rec.path.ends_with(".db.enc"));
    assert_eq!(rec.key_mode, KeyMode::Same);
    let again = reverify(&db, &rec.id, None).unwrap();
    assert!(again.verified);

    // Corrupting the file invalidates the hash.
    let mut bytes = std::fs::read(&rec.path).unwrap();
    let n = bytes.len();
    bytes[n - 100] ^= 0xff;
    std::fs::write(&rec.path, &bytes).unwrap();
    let bad = reverify(&db, &rec.id, None).unwrap();
    assert!(!bad.verified);
}

#[test]
fn backups_leave_out_downloaded_public_data() {
    let (dir, db) = setup();
    db.conn()
        .execute_batch(
            "INSERT INTO research_issuer (id, kind, name, source, fetched_at) VALUES ('33000167000101', 'company_br', 'Petrobras', 'cvm', 'x');
                 INSERT INTO research_file (url, etag, fetched_at) VALUES ('https://dados.cvm.gov.br/x.zip', 'e1', 'x');",
        )
        .unwrap();
    let rec = create(&db, &dir.path().join("backups"), BackupKind::Manual).unwrap();
    assert!(rec.verified, "{:?}", rec.verify_error);
    let conn = Connection::open(&rec.path).unwrap();
    apply_key(&conn, db.key()).unwrap();
    let count = |t: &str| -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(
        count("research_file"),
        0,
        "ETags are left out so the collector redoes everything"
    );
    assert_eq!(count("research_issuer"), 1);
    assert_eq!(count("member"), 1);
    // The database in use keeps everything.
    let live: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM research_file", [], |r| r.get(0))
        .unwrap();
    assert_eq!(live, 1);
}

#[test]
fn backup_with_separate_password_and_restore() {
    let (dir, db) = setup();
    set_separate_password(db.conn(), "senha-de-backup").unwrap();
    save_settings(
        db.conn(),
        &BackupSettings {
            key_mode: KeyMode::Separate,
            ..Default::default()
        },
    )
    .unwrap();
    let rec = create(&db, &dir.path().join("backups"), BackupKind::Manual).unwrap();
    assert!(rec.verified, "{:?}", rec.verify_error);
    assert_eq!(rec.key_mode, KeyMode::Separate);
    // The master password does not open the backup.
    assert!(
        derive_any(
            "mestra",
            vault::read_salt(Path::new(&rec.path)).unwrap(),
            Path::new(&rec.path)
        )
        .is_err()
    );

    // A change made after the backup disappears on restore.
    db.conn().execute("DELETE FROM member", []).unwrap();
    let db_path = db.path().to_path_buf();
    let staged = prepare_restore(
        Path::new(&rec.path),
        "senha-de-backup",
        "nova-mestra",
        &db_path,
    )
    .unwrap();
    db.close().unwrap();
    swap_in(&staged, &db_path).unwrap();
    let restored = Db::open(&db_path, "nova-mestra").unwrap();
    let n: i64 = restored
        .conn()
        .query_row("SELECT count(*) FROM member", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}

#[test]
fn gfs_rotation_keeps_expected_slots() {
    let s = BackupSettings {
        keep_daily: 7,
        keep_weekly: 4,
        keep_monthly: 12,
        ..Default::default()
    };
    // One backup per day for 120 days + 3 extras on the last day.
    let base = DateTime::parse_from_rfc3339("2026-10-14T03:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let mut items = vec![];
    for d in 0..120 {
        items.push((
            format!("d{d}"),
            (base - chrono::Duration::days(d)).to_rfc3339(),
        ));
    }
    for h in 1..=3 {
        items.push((
            format!("x{h}"),
            (base + chrono::Duration::hours(h)).to_rfc3339(),
        ));
    }
    let keep = gfs_keep(&items, &s);
    assert!(
        keep.contains("x3") && keep.contains("x2") && keep.contains("x1"),
        "3 most recent"
    );
    for d in 1..7 {
        assert!(keep.contains(&format!("d{d}")), "daily d{d}");
    }
    assert!(!keep.contains("d10") || keep.len() < 30);
    assert!(keep.len() <= 3 + 7 + 4 + 12);
    // The oldest (about June) is only kept if it is the month's representative.
    assert!(!keep.contains("d118"));
}

#[test]
fn rotation_removes_files_but_keeps_manual() {
    let (dir, db) = setup();
    let bdir = dir.path().join("backups");
    let tight = BackupSettings {
        keep_daily: 1,
        keep_weekly: 0,
        keep_monthly: 0,
        ..Default::default()
    };
    settings::set(db.conn(), SETTINGS_KEY, &tight).unwrap();
    let manual = create(&db, &bdir, BackupKind::Manual).unwrap();
    let mut autos = vec![];
    for _ in 0..5 {
        autos.push(create(&db, &bdir, BackupKind::AutoDaily).unwrap());
    }
    let live = list(db.conn()).unwrap();
    assert!(live.iter().any(|b| b.id == manual.id));
    // The 3 most recent always stay; the oldest automatic ones go.
    assert_eq!(
        live.iter()
            .filter(|b| b.kind == BackupKind::AutoDaily)
            .count(),
        3
    );
    assert!(!Path::new(&autos[0].path).exists());
}

#[test]
fn file_names_roundtrip() {
    let t = DateTime::parse_from_rfc3339("2026-10-14T03:00:00.123Z")
        .unwrap()
        .with_timezone(&Utc);
    let n = file_name(t, BackupKind::PreMigration);
    assert_eq!(n, "treasury-2026-10-14T03-00-00.123Z-pre_migration.db.enc");
    assert_eq!(parse_file_name(&n), Some((t, BackupKind::PreMigration)));
    assert_eq!(parse_file_name("outro.db"), None);
}

#[test]
fn health_warns_without_backups() {
    let (_dir, db) = setup();
    let h = health(db.conn(), chrono::Local::now()).unwrap();
    assert!(h.warning);
    assert!(h.daily_due);
}
