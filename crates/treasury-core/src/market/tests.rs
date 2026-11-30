use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;
use rust_decimal_macros::dec;

#[test]
fn close_on_uses_last_known() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    c.execute(
        "INSERT INTO asset (id, ticker, name, class, market, currency, created_at, updated_at)
             VALUES ('a1', 'PETR4', 'Petrobras PN', 'stock_br', 'B3', 'BRL', 'x', 'x')",
        [],
    )
    .unwrap();
    let row = |d: &str, c: Decimal| PriceRow {
        date: parse_date(d).unwrap(),
        open: None,
        high: None,
        low: None,
        close: c,
        adj_close: None,
        volume: None,
    };
    upsert_prices(
        c,
        "a1",
        &[
            row("2026-10-09", dec!(38.10)),
            row("2026-10-13", dec!(38.55)),
        ],
        "b3_cotahist",
    )
    .unwrap();
    let (v, p) = close_on(c, "a1", parse_date("2026-10-13").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(v, dec!(38.55));
    assert!(!p.stale);
    let (v, p) = close_on(c, "a1", parse_date("2026-10-12").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(v, dec!(38.10));
    assert!(p.stale);
    assert_eq!(p.source, "b3_cotahist");
    assert!(
        close_on(c, "a1", parse_date("2026-01-01").unwrap())
            .unwrap()
            .is_none()
    );
}
