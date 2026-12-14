use super::*;

#[test]
fn shift_month_crosses_years() {
    assert_eq!(shift_month("2026-03", -11), "2025-04");
    assert_eq!(shift_month("2026-01", -1), "2025-12");
    assert_eq!(shift_month("2025-12", 1), "2026-01");
    assert_eq!(months_between("2025-04", "2026-03").unwrap(), 12);
}

#[test]
fn txn_limit_defaults_and_clamps() {
    let a = QueryTransactionsInput::default().to_api_args().unwrap();
    assert_eq!(a["limit"], 50);
    assert_eq!(a["offset"], 0);
    let big = QueryTransactionsInput {
        limit: Some(10_000),
        ..Default::default()
    };
    assert_eq!(big.to_api_args().unwrap()["limit"], 200);
    let bad = QueryTransactionsInput {
        date_from: Some("2026-13-01".into()),
        ..Default::default()
    };
    assert!(bad.to_api_args().is_err());
    let inverted = QueryTransactionsInput {
        date_from: Some("2026-02-01".into()),
        date_to: Some("2026-01-01".into()),
        ..Default::default()
    };
    assert!(inverted.to_api_args().is_err());
}

#[test]
fn explain_requires_metric_params() {
    let mut e = ExplainValueInput {
        metric: Metric::AccountBalance,
        account_id: None,
        as_of: None,
        from: None,
        to: None,
        basis: None,
        category_id: None,
        member_id: None,
        month: None,
        limit: None,
    };
    assert!(e.to_api_args().is_err());
    e.account_id = Some("abc".into());
    let a = e.to_api_args().unwrap();
    assert_eq!(a["metric"], "account_balance");
    assert_eq!(a["params"]["account_id"], "abc");
    e.metric = Metric::SavingsRate;
    assert!(e.to_api_args().is_err());
    e.month = Some("2026-09".into());
    assert_eq!(
        e.to_api_args().unwrap()["params"],
        json!({"month": "2026-09"})
    );
}

#[test]
fn category_filters_are_local() {
    let input = ListCategoriesInput {
        kind: Some(CategoryKind::Income),
        include_archived: None,
    };
    let out = input.post_process(json!([
        {"id": "1", "kind": "income", "archived": false},
        {"id": "2", "kind": "expense", "archived": false},
        {"id": "3", "kind": "income", "archived": true},
    ]));
    assert_eq!(
        out,
        json!([{"id": "1", "kind": "income", "archived": false}])
    );
}
