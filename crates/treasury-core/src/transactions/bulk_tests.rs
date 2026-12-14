use super::*;
use crate::transactions::testkit::Fx;

#[test]
fn same_description_member_and_tags_in_bulk() {
    let mut fx = Fx::new();
    let acc = fx.checking("Conta", 0);
    let other = fx.checking("Outra", 0);
    let a = fx.txn(&acc, "2026-08-03", -3_000, "UBER *TRIP");
    let b = fx.txn(&acc, "2026-09-12", -2_500, "Uber  *trip ");
    let c = fx.txn(&other, "2026-09-20", -1_800, "uber *trip");
    let _x = fx.txn(&acc, "2026-09-21", -900, "Uber Eats");

    // Same description (ignoring case, accents and spaces), in the filter accounts.
    let r = same_description(
        fx.conn(),
        &SameDescriptionArgs {
            ids: vec![a.clone()],
            filter: Some(TxnFilter {
                account_ids: Some(vec![acc.clone()]),
                limit: Some(1),
                ..Default::default()
            }),
        },
    )
    .unwrap();
    assert_eq!(r.ids.len(), 2);
    assert!(r.ids.contains(&b) && !r.ids.contains(&c));
    assert_eq!(r.descriptions, vec!["UBER *TRIP".to_string()]);
    let all = same_description(
        fx.conn(),
        &SameDescriptionArgs {
            ids: vec![a.clone()],
            filter: None,
        },
    )
    .unwrap();
    assert_eq!(all.ids.len(), 3);

    // Holder in bulk.
    let ana = fx.member("Ana");
    let n = fx
        .write(|tx| crate::transactions::set_member(tx, &all.ids, Some(&ana)))
        .unwrap();
    assert_eq!(n, 3);
    let v = crate::transactions::get(fx.conn(), &c).unwrap();
    assert_eq!(v.member_id.as_deref(), Some(ana.as_str()));

    // Tags in bulk: add and remove.
    let n = fx
        .write(|tx| {
            edit_tags(
                tx,
                &EditTagsArgs {
                    ids: all.ids.clone(),
                    add: Some(vec!["Transporte".into(), "Trabalho".into()]),
                    remove: None,
                },
            )
        })
        .unwrap();
    assert_eq!(n, 3);
    let n = fx
        .write(|tx| {
            edit_tags(
                tx,
                &EditTagsArgs {
                    ids: vec![a.clone(), b.clone()],
                    add: None,
                    remove: Some(vec!["trabalho".into()]),
                },
            )
        })
        .unwrap();
    assert_eq!(n, 2);
    let tags = |id: &str| {
        crate::transactions::get(fx.conn(), id)
            .unwrap()
            .tags
            .into_iter()
            .map(|t| t.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(tags(&a), vec!["Transporte"]);
    assert_eq!(tags(&c), vec!["Trabalho", "Transporte"]);
    assert!(
        fx.write(|tx| edit_tags(
            tx,
            &EditTagsArgs {
                ids: vec![a.clone()],
                add: None,
                remove: None
            }
        ))
        .is_err()
    );
}
