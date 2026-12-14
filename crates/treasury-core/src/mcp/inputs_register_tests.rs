use super::*;

fn dto<T: serde::de::DeserializeOwned>(input: &impl ToolInput) -> T {
    serde_json::from_value(input.to_api_args().unwrap()).unwrap()
}

#[test]
fn register_inputs_match_core_dtos() {
    let _: crate::household::InstitutionInput = dto(&CreateInstitutionInput {
        name: "XP".into(),
        kind: Some(InstitutionKind::Broker),
        code: None,
        website: Some("https://www.xpi.com.br".into()),
    });
    let p: crate::household::InstitutionPatch = dto(&UpdateInstitutionInput {
        id: "i".into(),
        name: None,
        kind: None,
        code: None,
        website: None,
        clear: Some(vec![ClearableInstitutionField::Website]),
    });
    assert_eq!(p.website, Some(None));

    let card = CardDetailsInput {
        credit_limit: Some(1_000_000),
        closing_day: 3,
        due_day: 10,
        payment_account_id: None,
        network: Some("Mastercard".into()),
        last4: Some("1234".into()),
    };
    let a: crate::accounts::AccountInput = dto(&CreateAccountInput {
        name: "Nubank".into(),
        kind: AccountKind::CreditCard,
        currency: None,
        institution_id: None,
        institution_name: Some("Nubank".into()),
        member_ids: None,
        opening_balance: None,
        opening_date: None,
        include_in_net_worth: None,
        notes: None,
        card: Some(card.clone()),
        overdraft: None,
        branch: None,
        account_number: None,
        retirement_plan: None,
        retirement_coverage: None,
    });
    assert_eq!(a.card.unwrap().due_day, 10);
    assert_eq!(a.institution_name.as_deref(), Some("Nubank"));
    let no_card = CreateAccountInput {
        name: "Nu".into(),
        kind: AccountKind::CreditCard,
        currency: None,
        institution_id: None,
        institution_name: None,
        member_ids: None,
        opening_balance: None,
        opening_date: None,
        include_in_net_worth: None,
        notes: None,
        card: None,
        overdraft: None,
        branch: None,
        account_number: None,
        retirement_plan: None,
        retirement_coverage: None,
    };
    assert!(no_card.to_api_args().is_err(), "card without data");
    let bad_last4 = CreateAccountInput {
        card: Some(CardDetailsInput {
            last4: Some("5555444433332222".into()),
            ..card.clone()
        }),
        ..no_card.clone()
    };
    assert!(bad_last4.to_api_args().is_err(), "never the full number");
    let up: crate::accounts::AccountPatch = dto(&UpdateAccountInput {
        id: "a".into(),
        name: None,
        institution_id: None,
        member_ids: None,
        opening_balance: Some(10),
        opening_date: None,
        include_in_net_worth: None,
        archived: None,
        closed_on: None,
        notes: None,
        card: Some(card),
        overdraft: None,
        branch: None,
        account_number: None,
        clear: Some(vec![ClearableAccountField::InstitutionId]),
    });
    assert_eq!(up.institution_id, Some(None));
    assert_eq!(up.card.unwrap().closing_day, 3);

    let _: crate::categories::CategoryInput = dto(&CreateCategoryInput {
        name: "Pet".into(),
        kind: CategoryKind::Expense,
        parent_id: None,
        is_essential: Some(false),
        spend_group: Some(SpendGroup::Future),
    });
    let c: crate::categories::CategoryPatch = dto(&UpdateCategoryInput {
        id: "c".into(),
        name: Some("Pets".into()),
        parent_id: None,
        move_to_root: Some(true),
        is_essential: None,
        spend_group: Some(SpendGroup::NonEssential),
        archived: None,
    });
    assert_eq!(c.parent_id, Some(None));
    assert_eq!(
        c.spend_group,
        Some(crate::categories::SpendGroup::NonEssential)
    );

    let fi = FixedIncomeInput {
        kind: FixedIncomeKind::Lci,
        indexer: Indexer::Cdi,
        rate: "95".into(),
        issue_date: Some("2026-01-02".into()),
        maturity_date: Some("2028-01-02".into()),
        grace_until: None,
        liquidity: None,
        ir_exempt: None,
        issuer: Some("Banco X".into()),
    };
    let asset: crate::assets::AssetInput = dto(&CreateAssetInput {
        ticker: None,
        name: "LCI Banco X".into(),
        official_name: None,
        account_id: None,
        class: AssetClass::FixedIncome,
        market: None,
        currency: None,
        country: None,
        isin: None,
        cnpj: None,
        treasury_code: None,
        sector: None,
        segment: None,
        price_provider: None,
        provider_symbol: None,
        notes: None,
        fixed_income: Some(fi.clone()),
        crypto_kind: None,
    });
    assert!(asset.fixed_income.unwrap().ir_exempt, "LCI is exempt");
    let stock: crate::assets::AssetInput = dto(&CreateAssetInput {
        ticker: Some("PETR4".into()),
        name: "Petrobras PN".into(),
        official_name: None,
        account_id: None,
        class: AssetClass::StockBr,
        market: Some("B3".into()),
        currency: None,
        country: None,
        isin: None,
        cnpj: None,
        treasury_code: None,
        sector: None,
        segment: None,
        price_provider: Some(PriceProvider::B3Cotahist),
        provider_symbol: None,
        notes: None,
        fixed_income: None,
        crypto_kind: None,
    });
    assert_eq!(stock.price_provider.as_deref(), Some("b3_cotahist"));
    let ap: crate::assets::AssetPatch = dto(&UpdateAssetInput {
        id: "x".into(),
        name: None,
        official_name: None,
        account_id: None,
        cnpj: None,
        ticker: None,
        class: None,
        market: None,
        currency: None,
        sector: None,
        segment: None,
        price_provider: Some(PriceProvider::Yahoo),
        provider_symbol: Some("PETR4.SA".into()),
        notes: None,
        archived: None,
        crypto_kind: None,
        fixed_income: Some(fi),
        pension: Some(PensionPlanUpdate {
            plan_type: None,
            tax_regime: Some(PensionTaxRegimeInput::Progressive),
            insurer: None,
            admin_fee_pct: None,
            loading_fee_pct: None,
        }),
        clear: Some(vec![ClearableAssetField::Sector]),
    });
    assert_eq!(ap.sector, Some(None));
    // The plan's regime reaches the core (the rest of the plan stays as it was).
    let pp = ap.pension.expect("plan");
    assert_eq!(pp.tax_regime, Some(crate::pension::TaxRegime::Progressive));
    assert!(pp.plan_type.is_none());

    let r: crate::recurrence::RecurrencePatch = dto(&UpdateRecurrenceInput {
        id: "r".into(),
        description: None,
        amount: Some(-210000),
        category_id: None,
        member_id: None,
        freq: Some(Freq::Monthly),
        interval: None,
        by_month_day: Some(10),
        by_day: None,
        by_month: None,
        end_date: None,
        active: None,
        update_planned: None,
        clear: Some(vec![ClearableRecurrenceField::EndDate]),
    });
    assert_eq!(r.spec.unwrap().by_month_day, Some(10));
    assert_eq!(r.end_date, Some(None));

    let g: crate::goals::GoalPatch = dto(&UpdateGoalInput {
        id: "g".into(),
        name: None,
        kind: None,
        target_amount: Some(500000),
        target_date: None,
        initial_amount: None,
        monthly_contribution: None,
        account_ids: None,
        archived: None,
        notes: None,
        real_return: None,
        clear: Some(vec![
            ClearableGoalField::MonthlyContribution,
            ClearableGoalField::RealReturn,
        ]),
    });
    assert_eq!(g.monthly_contribution, Some(None));

    let s: crate::transactions::TxnPatch = dto(&SplitTransactionInput {
        id: "t".into(),
        splits: vec![
            SplitPartInput {
                amount: -600,
                category_id: Some("a".into()),
                member_id: None,
                notes: None,
            },
            SplitPartInput {
                amount: -400,
                category_id: Some("b".into()),
                member_id: None,
                notes: None,
            },
        ],
    });
    assert_eq!(s.splits.unwrap().len(), 2);
    let _: crate::transactions::TransferInput = dto(&CreateTransferInput {
        from_account_id: "a".into(),
        to_account_id: "b".into(),
        date: "2026-10-05".into(),
        amount: 150000,
        to_amount: None,
        description: Some("Fatura".into()),
        kind: Some(TransferKind::CardPayment),
        status: None,
        member_id: None,
    });

    let _: crate::physical::PhysicalAssetInput = dto(&CreatePhysicalAssetInput {
        name: "Apartamento".into(),
        kind: PhysicalKind::RealEstate,
        purchase_date: "2020-05-10".into(),
        purchase_price: 50_000_000,
        currency: None,
        member_ids: None,
        acquisition_costs: Some(vec![AcquisitionCostItem {
            kind: AcquisitionCostKind::Itbi,
            amount: 1_500_000,
            description: None,
        }]),
        valuation_method: Some(PhysicalValuationMethod::Index),
        index_series: Some(PhysicalIndex::Ipca),
        depreciation_rate: None,
        useful_life_years: None,
        residual_pct: None,
        address: None,
        description: None,
        notes: None,
        include_in_net_worth: None,
        loan_ids: None,
    });
    let _: crate::physical::PhysicalAssetPatch = dto(&UpdatePhysicalAssetInput {
        id: "p".into(),
        name: None,
        purchase_date: None,
        purchase_price: None,
        valuation_method: Some(PhysicalValuationMethod::Declining),
        index_series: None,
        depreciation_rate: Some("10".into()),
        useful_life_years: None,
        residual_pct: None,
        address: None,
        description: None,
        notes: None,
        include_in_net_worth: None,
        archived: None,
    });
    let _: crate::physical::PhysicalValuationInput = dto(&AddPhysicalValuationInput {
        asset_id: "p".into(),
        date: "2026-10-01".into(),
        value: 60_000_000,
        source: ValuationSource::Appraisal,
        notes: None,
    });
    let _: crate::physical::PhysicalImprovementInput = dto(&AddPhysicalImprovementInput {
        asset_id: "p".into(),
        date: "2026-10-01".into(),
        description: "Reforma".into(),
        category: ImprovementCategory::Renovation,
        amount: 2_000_000,
        txn_id: None,
        notes: None,
        project_id: Some("p1".into()),
        create_project: None,
    });
    let _: crate::projects::ProjectInput = dto(&CreateProjectInput {
        name: "Reforma da cozinha".into(),
        physical_asset_id: Some("p".into()),
        status: Some(ProjectStatus::Planned),
        budget: Some(1_000),
        start_date: Some("2026-10-01".into()),
        end_date: None,
        notes: None,
    });
    let _: crate::projects::ProjectItemInput = dto(&AddProjectItemInput {
        project_id: "p1".into(),
        date: "2026-10-01".into(),
        flow: ProjectFlow::Expense,
        amount: 1_000,
        description: "Pedreiro".into(),
        category_id: Some("c".into()),
        notes: None,
    });
    let _: crate::projects::ProjectLinkArgs = serde_json::from_value(
        LinkProjectInput {
            transaction_ids: vec!["t".into()],
            project_id: None,
        }
        .to_api_args()
        .unwrap(),
    )
    .unwrap();
}
/// Issuer CNPJ in fixed income through update_asset (the score finds the bank at the Banco
/// Central).
#[test]
fn update_asset_takes_the_issuer_cnpj() {
    let base = UpdateAssetInput {
        id: "x".into(),
        cnpj: Some("30.680.829/0001-43".into()),
        ..serde_json::from_value(json!({"id": "x"})).unwrap()
    };
    let v = base.to_api_args().unwrap();
    assert_eq!(v["cnpj"], "30.680.829/0001-43");
    let bad = UpdateAssetInput {
        cnpj: Some("123".into()),
        ..base
    };
    assert!(bad.to_api_args().is_err());
}
