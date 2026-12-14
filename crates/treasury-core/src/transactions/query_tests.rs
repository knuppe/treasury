use super::*;
use crate::transactions::testkit::Fx;

fn plan(fx: &Fx, f: &TxnFilter) -> String {
    register_functions(fx.conn());
    let w = build_where(fx.conn(), f).unwrap();
    let sql = format!(
        "EXPLAIN QUERY PLAN {VIEW_SELECT}{}{} LIMIT 100",
        w.sql(),
        order_by(f.sort)
    );
    let mut stmt = fx.conn().prepare(&sql).unwrap();
    let rows: Vec<String> = stmt
        .query_map(params_from_iter(w.params.iter()), |r| r.get::<_, String>(3))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    rows.join("\n")
}

#[test]
fn filters_use_existing_indexes() {
    let mut fx = Fx::new();
    let acc = fx.checking("Corrente", 0);
    let by_date = plan(
        &fx,
        &TxnFilter {
            date_from: Some("2026-10-01".into()),
            date_to: Some("2026-10-31".into()),
            ..Default::default()
        },
    );
    assert!(by_date.contains("INDEX txn_date"), "{by_date}");
    let by_account = plan(
        &fx,
        &TxnFilter {
            account_ids: Some(vec![acc]),
            date_from: Some("2026-10-01".into()),
            ..Default::default()
        },
    );
    assert!(by_account.contains("INDEX txn_"), "{by_account}");
    let by_statement = plan(
        &fx,
        &TxnFilter {
            statement_id: Some("x".into()),
            ..Default::default()
        },
    );
    assert!(
        by_statement.contains("INDEX txn_statement"),
        "{by_statement}"
    );
    // Splits, tags and attachments are looked up by index, not by scan.
    assert!(!by_date.contains("SCAN x"), "{by_date}");
}

#[test]
fn text_search_works_with_statements_in_progress() {
    let mut fx = Fx::new();
    let acc = fx.checking("Corrente", 0);
    fx.txn(&acc, "2026-10-01", -100, "Pão de queijo");
    let f = TxnFilter {
        text: Some("PAO".into()),
        ..Default::default()
    };
    assert_eq!(query(fx.conn(), &f).unwrap().total, 1);
    let mut stmt = fx.conn().prepare("SELECT id FROM account").unwrap();
    let mut rows = stmt.query([]).unwrap();
    while rows.next().unwrap().is_some() {
        assert_eq!(query(fx.conn(), &f).unwrap().total, 1);
        assert_eq!(query_ids(fx.conn(), &f).unwrap().len(), 1);
    }
}
