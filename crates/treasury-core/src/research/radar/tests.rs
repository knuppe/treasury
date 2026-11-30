use super::*;
use crate::changes::{Author, record};
use crate::storage::Db;
use crate::vault::KDF_TEST;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn projects_quarterly_without_duplicating_announced() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        tx.execute(
            "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at) VALUES ('a1', 'XMPL3', 'Exemplo', 'stock_br', 'BRL', 'x', 'x')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    let c = db.conn();
    let ins = |ex: &str, pay: Option<&str>, amount: &str, est: i64, src: &str| {
        c.execute(
            "INSERT INTO dividend_event (id, asset_id, kind, ex_date, pay_date, amount_per_share, currency, estimated, source, fetched_at)
                 VALUES (?1, 'a1', 'dividend', ?2, ?3, ?4, 'BRL', ?5, ?6, 'x')",
            params![new_id(), ex, pay, amount, est, src],
        )
        .unwrap();
    };
    // Quarterly: Oct/2025, Jan, Apr and Jul of 2026, payment 15 days later.
    ins("2025-10-15", Some("2025-10-30"), "0.40", 0, "yahoo");
    ins("2026-01-02", Some("2026-01-17"), "0.50", 0, "yahoo");
    ins("2026-04-01", Some("2026-04-16"), "0.50", 0, "yahoo");
    ins("2026-07-01", Some("2026-07-16"), "0.60", 0, "yahoo");
    // Already announced for 10/20 (future): the radar does not project October again and
    // continues the sequence from it.
    ins("2026-10-20", Some("2026-11-04"), "0.70", 0, "yahoo");
    // Old radar projection: it will be replaced.
    ins("2026-12-01", None, "9.99", 1, "radar");
    let today = d("2026-10-14");
    let r = run(c, &["a1".to_string()], today).unwrap();
    let a = &r.assets[0];
    assert_eq!(a.frequency.as_deref(), Some("trimestral"));
    assert_eq!(r.removed, 1);
    // Average of the events of the last 12 months: (0.40 + 0.50 + 0.50 + 0.60) ÷ 4 = 0.50.
    assert_eq!(a.average.as_deref(), Some("0.5"));
    // From the announced one (10/20/2026): 1/20, 4/20 and 7/20/2027 (10/20/2027 is past the
    // 12 months).
    let dates: Vec<&str> = a.projected.iter().map(|p| p.ex_date.as_str()).collect();
    assert_eq!(dates, vec!["2027-01-20", "2027-04-20", "2027-07-20"]);
    assert_eq!(a.projected[0].pay_date.as_deref(), Some("2027-02-04"));
    assert_eq!(r.written, 3);
    // Running again does not duplicate anything.
    let r2 = run(c, &["a1".to_string()], today).unwrap();
    assert_eq!((r2.removed, r2.written), (3, 3));
    let n: i64 = c
        .query_row(
            "SELECT count(*) FROM dividend_event WHERE asset_id = 'a1' AND source = 'radar'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 3);
    // The agenda shows the projections as estimated.
    let cal = crate::portfolio::engine::dividend_calendar(
        c,
        &crate::portfolio::DividendCalendarArgs {
            from: "2027-01-01".into(),
            to: "2027-12-31".into(),
            only_mine: Some(false),
        },
    )
    .unwrap();
    assert!(cal.iter().all(|e| e.estimated && e.source == "radar"));
    assert_eq!(cal.len(), 3);
}

#[test]
fn needs_history() {
    let ev = vec![Event {
        kind: "dividend".into(),
        ex: d("2026-05-01"),
        pay: None,
        amount: Decimal::ONE,
    }];
    let Projection {
        freq: f,
        history: n,
        events: p,
        reason,
        ..
    } = project(&ev, d("2026-10-14"));
    assert!(f.is_none() && p.is_empty());
    assert_eq!(n, 1);
    assert!(reason.unwrap().contains("insuficiente"));
}
