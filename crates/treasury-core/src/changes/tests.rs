use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

fn db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    (dir, db)
}

fn add_member(tx: &Transaction<'_>, id: &str, name: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO member (id, name, created_at, updated_at) VALUES (?1, ?2, 'a', 'a')",
        params![id, name],
    )?;
    Ok(())
}

fn names(conn: &Connection) -> Vec<String> {
    let mut s = conn.prepare("SELECT name FROM member ORDER BY id").unwrap();
    s.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn records_insert_update_delete_with_before_after() {
    let (_d, mut db) = db();
    let r = record(db.conn_mut(), &Author::user(), "criar membros", |tx| {
        add_member(tx, "m1", "Ana")?;
        add_member(tx, "m2", "Bruno")
    })
    .unwrap();
    let id1 = r.change_set_id.unwrap();
    let d = get(db.conn(), &id1).unwrap();
    assert_eq!(d.items.len(), 2);
    let ana = d.items.iter().find(|i| i.row_id == "m1").unwrap();
    assert_eq!(ana.op, ChangeOp::Insert);
    assert!(ana.before.is_none());
    assert_eq!(ana.after.as_ref().unwrap()["name"], "Ana");
    assert_eq!(d.summary.summary["insert"]["member"], 2);

    let r2 = record(db.conn_mut(), &Author::ai("cli-teste"), "renomear", |tx| {
        tx.execute("UPDATE member SET name = 'Ana Maria' WHERE id = 'm1'", [])?;
        tx.execute("DELETE FROM member WHERE id = 'm2'", [])?;
        Ok(())
    })
    .unwrap();
    let d2 = get(db.conn(), r2.change_set_id.as_ref().unwrap()).unwrap();
    let upd = d2.items.iter().find(|i| i.op == ChangeOp::Update).unwrap();
    assert_eq!(upd.row_id, "m1");
    assert_eq!(upd.before.as_ref().unwrap()["name"], "Ana");
    assert_eq!(upd.after.as_ref().unwrap()["name"], "Ana Maria");
    assert!(
        upd.after.as_ref().unwrap().get("created_at").is_none(),
        "only changed columns"
    );
    let del = d2.items.iter().find(|i| i.op == ChangeOp::Delete).unwrap();
    assert_eq!(del.before.as_ref().unwrap()["name"], "Bruno");
    assert_eq!(d2.summary.author.kind, AuthorKind::Ai);
}

#[test]
fn undo_and_redo_restore_state() {
    let (_d, mut db) = db();
    let a = record(db.conn_mut(), &Author::user(), "a", |tx| {
        add_member(tx, "m1", "Ana")
    })
    .unwrap();
    let b = record(db.conn_mut(), &Author::user(), "b", |tx| {
        tx.execute("UPDATE member SET name = 'Ana B' WHERE id = 'm1'", [])?;
        add_member(tx, "m2", "Caio")
    })
    .unwrap();
    assert_eq!(names(db.conn()), vec!["Ana B", "Caio"]);

    // Undoing "a" before "b" conflicts (b changed the same row).
    assert!(matches!(
        undo(db.conn_mut(), a.change_set_id.as_ref().unwrap()),
        Err(Error::Conflict(_))
    ));
    assert_eq!(
        names(db.conn()),
        vec!["Ana B", "Caio"],
        "conflict changes nothing"
    );

    let sb = undo(db.conn_mut(), b.change_set_id.as_ref().unwrap()).unwrap();
    assert_eq!(sb.status, ChangeStatus::Undone);
    assert_eq!(names(db.conn()), vec!["Ana"]);
    undo(db.conn_mut(), a.change_set_id.as_ref().unwrap()).unwrap();
    assert!(names(db.conn()).is_empty());

    redo(db.conn_mut(), a.change_set_id.as_ref().unwrap()).unwrap();
    redo(db.conn_mut(), b.change_set_id.as_ref().unwrap()).unwrap();
    assert_eq!(names(db.conn()), vec!["Ana B", "Caio"]);
    assert!(matches!(
        redo(db.conn_mut(), b.change_set_id.as_ref().unwrap()),
        Err(Error::Conflict(_))
    ));
}

#[test]
fn undo_and_redo_with_cascading_children() {
    let (_d, mut db) = db();
    let cat = record(db.conn_mut(), &Author::user(), "categoria", |tx| {
        tx.execute(
            "INSERT INTO category (id, name, kind, created_at, updated_at) VALUES ('c1', 'Casa', 'expense', 'a', 'a')",
            [],
        )?;
        Ok(())
    })
    .unwrap()
    .change_set_id
    .unwrap();
    // Parent and child in the same set (budget → budget_line has ON DELETE CASCADE).
    let lines = record(db.conn_mut(), &Author::user(), "orçamento", |tx| {
        tx.execute(
            "INSERT INTO budget (id, month, created_at, updated_at) VALUES ('b1', '2026-10', 'a', 'a')",
            [],
        )?;
        tx.execute(
            "INSERT INTO budget_line (id, budget_id, category_id, amount, created_at, updated_at)
                 VALUES ('l1', 'b1', 'c1', 100, 'a', 'a')",
            [],
        )?;
        Ok(())
    })
    .unwrap()
    .change_set_id
    .unwrap();
    let count = |db: &Db| -> (i64, i64) {
        db.conn()
            .query_row(
                "SELECT (SELECT count(*) FROM budget), (SELECT count(*) FROM budget_line)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    // Undoing the category before the budget would leave the row orphaned: conflict.
    assert!(matches!(undo(db.conn_mut(), &cat), Err(Error::Conflict(_))));
    assert_eq!(count(&db), (1, 1));
    undo(db.conn_mut(), &lines).unwrap();
    assert_eq!(count(&db), (0, 0));
    redo(db.conn_mut(), &lines).unwrap();
    assert_eq!(count(&db), (1, 1));
    // Deleting the parent removes the child by cascade; undoing brings both back.
    let del = record(db.conn_mut(), &Author::user(), "apagar", |tx| {
        tx.execute("DELETE FROM budget WHERE id = 'b1'", [])?;
        Ok(())
    })
    .unwrap()
    .change_set_id
    .unwrap();
    assert_eq!(count(&db), (0, 0));
    undo(db.conn_mut(), &del).unwrap();
    assert_eq!(count(&db), (1, 1));
    let fk: i64 = db
        .conn()
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk, 1, "foreign keys re-enabled");
}

#[test]
fn failed_write_records_nothing_and_settings_are_untracked() {
    let (_d, mut db) = db();
    let r: Result<Recorded<()>> = record(db.conn_mut(), &Author::user(), "x", |tx| {
        add_member(tx, "m1", "Ana")?;
        Err(Error::invalid("falhou"))
    });
    assert!(r.is_err());
    assert!(names(db.conn()).is_empty());
    let r = record(db.conn_mut(), &Author::user(), "tema", |tx| {
        tx.execute(
            "INSERT INTO setting VALUES ('theme', '\"dark\"', 'now')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    assert!(r.change_set_id.is_none());
    assert!(
        list(db.conn(), &ChangeListArgs::default())
            .unwrap()
            .is_empty()
    );
    assert!(record(db.conn_mut(), &Author::user(), "  ", |_| Ok(())).is_err());
}

#[test]
fn undo_tolerates_rows_removed_by_cascade() {
    let (_d, mut db) = db();
    db.conn()
        .execute_batch(
            "CREATE TABLE p (id TEXT PRIMARY KEY);
                 CREATE TABLE c (p_id TEXT NOT NULL REFERENCES p (id) ON DELETE CASCADE, v TEXT, PRIMARY KEY (p_id));",
        )
        .unwrap();
    let r = record(db.conn_mut(), &Author::user(), "pai e filho", |tx| {
        tx.execute("INSERT INTO p VALUES ('a')", [])?;
        tx.execute("INSERT INTO c VALUES ('a', 'x')", [])?;
        Ok(())
    })
    .unwrap();
    undo(db.conn_mut(), r.change_set_id.as_ref().unwrap()).unwrap();
    let n: i64 = db
        .conn()
        .query_row(
            "SELECT (SELECT count(*) FROM p) + (SELECT count(*) FROM c)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0);
    redo(db.conn_mut(), r.change_set_id.as_ref().unwrap()).unwrap();
    let v: String = db
        .conn()
        .query_row("SELECT v FROM c", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, "x");
}

#[test]
fn list_filters_by_row() {
    let (_d, mut db) = db();
    record(db.conn_mut(), &Author::user(), "a", |tx| {
        add_member(tx, "m1", "Ana")
    })
    .unwrap();
    record(db.conn_mut(), &Author::import("ofx"), "b", |tx| {
        add_member(tx, "m2", "Bia")
    })
    .unwrap();
    let only_m2 = list(
        db.conn(),
        &ChangeListArgs {
            table_name: Some("member".into()),
            row_id: Some("m2".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(only_m2.len(), 1);
    assert_eq!(only_m2[0].reason, "b");
    let imports = list(
        db.conn(),
        &ChangeListArgs {
            author_kind: Some(AuthorKind::Import),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(imports.len(), 1);
}
