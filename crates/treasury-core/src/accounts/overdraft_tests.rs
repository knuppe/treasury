use super::*;

#[test]
fn estimates_interest_and_iof_on_the_used_part() {
    let t = validate(&OverdraftTerms {
        limit: 500_000,
        monthly_rate: Some("8,00%".into()),
        discount_pct: Some("25".into()),
        annual_rate: Some("151,82".into()),
        iof_daily_rate: Some("0,0082".into()),
        iof_additional_rate: Some("0,38".into()),
        cet_month: Some("8,9".into()),
        cet_year: Some("178,5".into()),
        indexer: None,
    })
    .unwrap();
    assert_eq!(t.monthly_rate.as_deref(), Some("8"));
    assert_eq!(t.iof_daily_rate.as_deref(), Some("0.0082"));
    let s = status(&t, -100_000, None);
    assert_eq!(
        (s.used, s.available, s.spendable),
        (100_000, 400_000, 400_000)
    );
    assert_eq!(s.effective_monthly_rate.as_deref(), Some("6"));
    assert_eq!(s.estimated_interest, Some(6_000), "R$ 1,000 × 6%");
    // 0.0082% × 30 + 0.38% = 0.626% of R$ 1,000 = R$ 6.26.
    assert_eq!(s.estimated_iof, Some(626));
    // Positive balance: nothing in use.
    let s = status(&t, 25_000, None);
    assert_eq!((s.used, s.available, s.spendable), (0, 500_000, 525_000));
    assert_eq!(s.estimated_interest, Some(0));
    assert!(
        validate(&OverdraftTerms {
            limit: -1,
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        validate(&OverdraftTerms {
            limit: 1,
            monthly_rate: Some("abc".into()),
            ..Default::default()
        })
        .is_err()
    );
    // Thousands with a dot and decimals with a comma.
    let t = validate(&OverdraftTerms {
        limit: 1,
        annual_rate: Some("1.234,5".into()),
        ..Default::default()
    });
    assert!(t.is_ok());
}
