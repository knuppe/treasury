use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

fn count(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM member", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn propose_does_not_touch_data_until_approved() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let id = propose(db.conn_mut(), &Author::ai("agente"), "criar membro", |tx| {
        tx.execute(
            "INSERT INTO member (id, name, created_at, updated_at) VALUES ('m1', 'Ana', 'a', 'a')",
            [],
        )?;
        Ok(())
    })
    .unwrap()
    .change_set_id
    .unwrap();
    assert_eq!(count(db.conn()), 0, "nothing written before approval");
    let d = get(db.conn(), &id).unwrap();
    assert_eq!(d.summary.status, ChangeStatus::Pending);
    assert_eq!(
        d.items[0].after.as_ref().unwrap()["name"],
        "Ana",
        "exact diff available for review"
    );
    approve(db.conn_mut(), &id).unwrap();
    assert_eq!(count(db.conn()), 1);
    assert!(approve(db.conn_mut(), &id).is_err(), "cannot approve twice");
    // Approved becomes an ordinary change: it can be undone.
    undo(db.conn_mut(), &id).unwrap();
    assert_eq!(count(db.conn()), 0);
}

#[test]
fn reject_and_conflicting_approval() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::user(), "m", |tx| {
        tx.execute(
            "INSERT INTO member (id, name, created_at, updated_at) VALUES ('m1', 'Ana', 'a', 'a')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    let p = propose(db.conn_mut(), &Author::ai("agente"), "renomear", |tx| {
        tx.execute("UPDATE member SET name = 'Ana Maria' WHERE id = 'm1'", [])?;
        Ok(())
    })
    .unwrap()
    .change_set_id
    .unwrap();
    // The user changed the same row after the proposal: approving gives a conflict.
    record(db.conn_mut(), &Author::user(), "u", |tx| {
        tx.execute("UPDATE member SET name = 'Ana B' WHERE id = 'm1'", [])?;
        Ok(())
    })
    .unwrap();
    assert!(matches!(
        approve(db.conn_mut(), &p),
        Err(Error::Conflict(_))
    ));
    let r = reject(db.conn(), &p).unwrap();
    assert_eq!(r.status, ChangeStatus::Rejected);
    let name: String = db
        .conn()
        .query_row("SELECT name FROM member", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "Ana B");
    assert!(
        propose(db.conn_mut(), &Author::ai("x"), "nada", |_| Ok(()))
            .unwrap()
            .change_set_id
            .is_none()
    );
}
