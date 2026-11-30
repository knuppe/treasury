use super::*;
use crate::changes::{Author, record};
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn seeds_tree_and_descendants() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", seed_defaults).unwrap();
    let n: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM category", [], |r| r.get(0))
        .unwrap();
    assert!(n > 60);
    let moradia: String = db
        .conn()
        .query_row(
            "SELECT id FROM category WHERE name = 'Moradia' AND parent_id IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let all = with_descendants(db.conn(), &[moradia]).unwrap();
    assert_eq!(all.len(), 10);
}

#[test]
fn missing_defaults_are_offered_and_added_without_touching_existing() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", seed_defaults).unwrap();
    assert!(missing_defaults(db.conn()).unwrap().is_empty());
    // Old vault: without "Filhos › Fraldas e higiene" and with "Filhos" renamed by hand.
    record(db.conn_mut(), &Author::system("t"), "x", |tx| {
        tx.execute("DELETE FROM category WHERE name = 'Fraldas e higiene'", [])?;
        tx.execute("DELETE FROM category WHERE name = 'Poupança dos filhos'", [])?;
        tx.execute(
            "DELETE FROM category WHERE parent_id = (SELECT id FROM category WHERE name = 'Poupança e investimentos')",
            [],
        )?;
        tx.execute("DELETE FROM category WHERE name = 'Poupança e investimentos'", [])?;
        tx.execute(
            "UPDATE category SET name = 'Crianças' WHERE name = 'Mesada' AND kind = 'expense'",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    let miss = missing_defaults(db.conn()).unwrap();
    let paths: Vec<&str> = miss.iter().map(|m| m.path.as_str()).collect();
    assert!(paths.contains(&"Filhos › Fraldas e higiene"), "{paths:?}");
    assert!(paths.contains(&"Poupança e investimentos"));
    assert!(paths.contains(&"Poupança e investimentos › Poupança dos filhos"));
    let n = record(db.conn_mut(), &Author::system("t"), "add", |tx| {
        add_missing_defaults(tx, None)
    })
    .unwrap()
    .value;
    assert_eq!(n as usize, miss.len());
    assert!(missing_defaults(db.conn()).unwrap().is_empty());
    // The renamed one is still there (and "Mesada" comes back as an added suggestion).
    let renamed: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM category WHERE name = 'Crianças'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(renamed, 1);
}

#[test]
fn adds_only_the_picked_suggestions() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", seed_defaults).unwrap();
    // Vault from before the new income categories: without "Venda de bens", "Trabalho por
    // aplicativo" or "Salário › Horas extras".
    record(db.conn_mut(), &Author::system("t"), "x", |tx| {
        for root in ["Venda de bens", "Trabalho por aplicativo"] {
            tx.execute(
                "DELETE FROM category WHERE parent_id = (SELECT id FROM category WHERE name = ?1)",
                [root],
            )?;
            tx.execute("DELETE FROM category WHERE name = ?1", [root])?;
        }
        tx.execute("DELETE FROM category WHERE name = 'Horas extras'", [])?;
        Ok(())
    })
    .unwrap();
    let miss = missing_defaults(db.conn()).unwrap();
    assert!(miss.iter().all(|m| m.kind == CategoryKind::Income));
    assert_eq!(miss.len(), 2 + 4 + 3 + 1, "{miss:?}");
    // Picks a subcategory of a new group (the group comes along) and one of an existing group,
    // spelled differently.
    let only = vec![
        "Venda de bens › Veículos".to_string(),
        "salario › horas extras".to_string(),
    ];
    let n = record(db.conn_mut(), &Author::system("t"), "add", |tx| {
        add_missing_defaults(tx, Some(&only))
    })
    .unwrap()
    .value;
    assert_eq!(n, 3);
    let left: Vec<String> = missing_defaults(db.conn())
        .unwrap()
        .into_iter()
        .map(|m| m.path)
        .collect();
    assert_eq!(left.len(), 10 - 3, "{left:?}");
    assert!(left.contains(&"Venda de bens › Imóveis".to_string()));
    assert!(left.contains(&"Trabalho por aplicativo".to_string()));
    assert!(!left.iter().any(|p| p.contains("Horas extras")));
}
