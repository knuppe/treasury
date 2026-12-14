use super::*;
use crate::transactions::testkit::Fx;

#[test]
fn suggests_by_word_start_with_most_used_category_and_last_amount() {
    let mut fx = Fx::new();
    let acc = fx.checking("Conta", 0);
    let mercado = fx.cat("Mercado");
    let today = crate::time::today_local();
    let day = |n: i64| crate::time::fmt_date(today - chrono::Duration::days(n));
    for (n, desc, amount) in [
        (40, "Padaria Pão Quente", -1200),
        (20, "Padaria Pão Quente", -1500),
        (5, "padaria pao quente", -1800),
        (3, "Pague Menos Farmácia", -4500),
        (2, "Supermercado Pão de Açúcar", -25000),
    ] {
        let id = fx.txn(&acc, &day(n), amount, desc);
        if desc.starts_with("Super") {
            fx.conn()
                .execute(
                    "UPDATE txn SET category_id = ?2 WHERE id = ?1",
                    params![id, mercado],
                )
                .unwrap();
        }
    }
    let s = suggest(
        fx.conn(),
        &TxnSuggestArgs {
            text: "pada".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.len(), 1, "accent and case variants become one suggestion");
    assert_eq!(s[0].count, 3);
    assert_eq!(s[0].last_amount, -1800, "the most recent amount");
    // "pao" matches both by the start of a word; accents do not matter.
    let s = suggest(
        fx.conn(),
        &TxnSuggestArgs {
            text: "pão".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.len(), 2);
    let sup = suggest(
        fx.conn(),
        &TxnSuggestArgs {
            text: "super".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sup[0].category_id.as_deref(), Some(mercado.as_str()));
    assert!(sup[0].category_path.as_deref().unwrap().contains("Mercado"));
    assert!(
        suggest(
            fx.conn(),
            &TxnSuggestArgs {
                text: "x".into(),
                ..Default::default()
            }
        )
        .unwrap()
        .is_empty(),
        "a single letter does not suggest"
    );
}
