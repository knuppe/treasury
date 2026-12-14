use super::*;

#[test]
fn write_inputs_match_core_dtos() {
    let t = CreateTransactionInput {
        account_id: "a".into(),
        date: "2026-10-01".into(),
        amount: -500,
        description: "Padaria".into(),
        kind: Some(TxnKind::Expense),
        status: Some(TxnStatus::Planned),
        payee: Some("P".into()),
        notes: None,
        category_id: Some("c".into()),
        member_id: None,
        tags: Some(vec!["x".into()]),
        project_id: Some("p".into()),
    };
    let _: crate::transactions::TxnInput =
        serde_json::from_value(t.to_api_args().unwrap()).unwrap();
    let u = UpdateTransactionInput {
        id: "t".into(),
        date: None,
        amount: Some(-10),
        description: None,
        kind: None,
        status: None,
        payee: None,
        notes: None,
        category_id: None,
        member_id: None,
        tags: None,
        project_id: None,
        transfer_account_id: None,
        transfer_amount: None,
        clear: Some(vec![ClearableTxnField::CategoryId]),
    };
    let args = u.to_api_args().unwrap();
    assert!(args["category_id"].is_null() && args.get("category_id").is_some());
    let p: crate::transactions::TxnPatch = serde_json::from_value(args).unwrap();
    assert_eq!(p.category_id, Some(None), "null clears the category");
    let r = CreateRuleInput {
        name: "Uber".into(),
        conditions: vec![RuleConditionInput {
            field: RuleField::Description,
            op: RuleOp::Contains,
            value: RuleValue::Text("uber".into()),
            value2: None,
        }],
        actions: RuleActionsInput {
            category_id: Some("c".into()),
            ..Default::default()
        },
        match_all: None,
        priority: None,
    };
    let _: crate::rules::RuleInput = serde_json::from_value(r.to_api_args().unwrap()).unwrap();
    let rec = CreateRecurrenceInput {
        description: "Aluguel".into(),
        account_id: "a".into(),
        amount: -200000,
        kind: TxnKind::Expense,
        category_id: None,
        member_id: None,
        to_account_id: None,
        freq: Freq::Monthly,
        interval: None,
        by_month_day: Some(5),
        by_day: None,
        by_month: None,
        count: None,
        start_date: "2026-11-05".into(),
        end_date: None,
    };
    let dto: crate::recurrence::RecurrenceInput =
        serde_json::from_value(rec.to_api_args().unwrap()).unwrap();
    assert_eq!(dto.spec.by_month_day, Some(5));
    let b = SetBudgetInput {
        month: "2026-11".into(),
        lines: vec![BudgetLineInput {
            category_id: "c".into(),
            amount: 100000,
        }],
    };
    let _: crate::budget::SetBudgetArgs = serde_json::from_value(b.to_api_args().unwrap()).unwrap();
    let g = CreateGoalInput {
        name: "Reserva".into(),
        kind: GoalKind::Emergency,
        target_amount: 3_000_000,
        currency: None,
        target_date: Some("2027-12-31".into()),
        initial_amount: None,
        monthly_contribution: Some(100000),
        account_ids: None,
        notes: None,
        real_return: Some(0.04),
    };
    let _: crate::goals::GoalInput = serde_json::from_value(g.to_api_args().unwrap()).unwrap();
    let tr = RecordTradeInput {
        asset_id: "x".into(),
        account_id: "b".into(),
        date: "2026-10-01".into(),
        side: TradeSide::Buy,
        quantity: "10".into(),
        price: "30.5".into(),
        fees: Some(100),
        taxes: None,
        fx_rate: None,
        day_trade: None,
        note_number: None,
        notes: None,
        cash_movement: None,
        adjustment: None,
    };
    let _: crate::portfolio::TradeInput =
        serde_json::from_value(tr.to_api_args().unwrap()).unwrap();
    let inc = RecordIncomeInput {
        asset_id: "x".into(),
        account_id: "b".into(),
        kind: IncomeKind::Jcp,
        pay_date: "2026-10-01".into(),
        ex_date: None,
        quantity: Some("10".into()),
        gross: 500,
        tax_withheld: None,
        fx_rate: None,
        status: Some(IncomeStatus::Received),
        cash_movement: None,
    };
    let _: crate::portfolio::IncomeInput =
        serde_json::from_value(inc.to_api_args().unwrap()).unwrap();
    let m = RememberInput {
        kind: MemoryKind::FamilyRule,
        content: "Aluguel vence dia 5".into(),
    };
    let _: crate::ai::RememberArgs = serde_json::from_value(m.to_api_args().unwrap()).unwrap();
    assert!(
        TradeSide::Sell != TradeSide::Buy
            && RecordTradeInput {
                quantity: "dez".into(),
                ..tr
            }
            .to_api_args()
            .is_err()
    );
}
