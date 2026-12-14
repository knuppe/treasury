use super::*;

/// "4,75 + TR" (request of 2026-10-21): 4.75% a.a. spread over the TR. The effective rate
/// for the month compounds the monthly spread with the latest TR value.
#[test]
fn rate_plus_tr_is_spread_and_indexer_with_the_effective_monthly_rate() {
    let t = validate(&OverdraftTerms {
        limit: 1_000_000,
        annual_rate: Some("4,75 + TR".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(t.annual_rate.as_deref(), Some("4.75"));
    assert_eq!(t.indexer, Some(LoanIndexer::Tr));
    // Indexer on the other side too ("TR + 4,75% a.a."), and conflicting indexers.
    let t2 = validate(&OverdraftTerms {
        limit: 1,
        annual_rate: Some("TR + 4,75% a.a.".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        (t2.annual_rate.as_deref(), t2.indexer),
        (Some("4.75"), Some(LoanIndexer::Tr))
    );
    assert!(
        validate(&OverdraftTerms {
            limit: 1,
            annual_rate: Some("4,75 + TR".into()),
            monthly_rate: Some("1 + CDI".into()),
            ..Default::default()
        })
        .is_err()
    );
    let tr = IndexReading {
        indexer: LoanIndexer::Tr,
        monthly_pct: "0.15".into(),
        date: "2026-10-01".into(),
        estimated: false,
    };
    let s = status(&t, -100_000, Some(tr.clone()));
    // 1.0475^(1/12) × 1.0015 − 1 ≈ 0.538% a.m.
    let eff: Decimal = s
        .effective_monthly_rate
        .as_deref()
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        (eff - Decimal::new(538, 3)).abs() < Decimal::new(2, 4),
        "{eff}"
    );
    assert_eq!(s.estimated_interest, Some(538), "R$ 1,000 × 0.538%");
    assert_eq!(s.index, Some(tr));
    // Without the TR value in the vault: no interest estimate.
    assert_eq!(status(&t, -100_000, None).estimated_interest, None);
}
