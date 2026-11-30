use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn converts_with_direct_inverse_and_stale_rates() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    set_manual(
        c,
        &FxRateInput {
            base: "USD".into(),
            quote: "BRL".into(),
            date: "2026-10-10".into(),
            rate: "5,4321".into(),
        },
    )
    .unwrap();
    // 100.00 USD → 543.21 BRL
    let v = convert(c, 10000, "USD", "BRL", "2026-10-14")
        .unwrap()
        .unwrap();
    assert_eq!(v.amount, 54321);
    assert!(!v.estimated);
    // Inverse: 543.21 BRL → 100.00 USD
    assert_eq!(
        convert(c, 54321, "BRL", "USD", "2026-10-14")
            .unwrap()
            .unwrap()
            .amount,
        10000
    );
    // Date much later: estimated.
    assert!(
        convert(c, 100, "USD", "BRL", "2026-12-01")
            .unwrap()
            .unwrap()
            .estimated
    );
    // Before any rate: no conversion.
    assert!(
        convert(c, 100, "USD", "BRL", "2026-01-01")
            .unwrap()
            .is_none()
    );
    assert_eq!(
        convert(c, 123, "BRL", "BRL", "2026-01-01")
            .unwrap()
            .unwrap()
            .amount,
        123
    );
    // JPY with no decimal places: 1,000 JPY at 0.0365 BRL = R$ 36.50
    set_manual(
        c,
        &FxRateInput {
            base: "JPY".into(),
            quote: "BRL".into(),
            date: "2026-10-10".into(),
            rate: "0.0365".into(),
        },
    )
    .unwrap();
    assert_eq!(
        convert(c, 1000, "JPY", "BRL", "2026-10-10")
            .unwrap()
            .unwrap()
            .amount,
        3650
    );
}
