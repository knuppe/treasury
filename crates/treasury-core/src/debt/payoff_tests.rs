use super::*;
use crate::reports::fixture::new_db;

fn custom(name: &str, balance: i64, rate: &str, min: i64) -> CustomDebt {
    CustomDebt {
        name: name.into(),
        balance,
        annual_rate: rate.into(),
        min_payment: min,
    }
}

#[test]
fn snowball_and_avalanche_against_minimum() {
    let t = new_db();
    let today = crate::time::parse_date("2026-10-15").unwrap();
    let args = PayoffArgs {
        extra_monthly: Some(50_000),
        loan_ids: None,
        custom: Some(vec![
            custom("Cheque especial", 300_000, "150", 30_000),
            custom("Parcelamento", 100_000, "20", 10_000),
            custom("Consignado", 800_000, "25", 25_000),
        ]),
    };
    let p = payoff_plan(t.db.conn(), &args, today).unwrap();
    assert_eq!(p.start, "2026-11");
    assert_eq!(p.monthly_budget, 115_000);
    assert!(p.minimum.feasible && p.snowball.feasible && p.avalanche.feasible);
    // Snowball starts with the smallest balance; avalanche with the highest rate.
    assert_eq!(p.snowball.debts[0].name, "Parcelamento");
    assert_eq!(p.avalanche.debts[0].name, "Cheque especial");
    assert!(p.avalanche.total_interest < p.snowball.total_interest);
    assert!(p.snowball.total_interest < p.minimum.total_interest);
    assert!(p.avalanche.months <= p.snowball.months);
    assert!(p.snowball.months < p.minimum.months);
    assert_eq!(p.recommended, PayoffStrategy::Avalanche);
    assert_eq!(
        p.avalanche.interest_saved,
        p.minimum.total_interest - p.avalanche.total_interest
    );
    // Paid = starting balance + interest.
    for r in [&p.minimum, &p.snowball, &p.avalanche] {
        assert_eq!(r.total_paid, 1_200_000 + r.total_interest);
        assert_eq!(r.series.last().unwrap().balance, 0);
        assert_eq!(
            r.debt_free.as_deref(),
            r.series.last().map(|m| m.month.as_str())
        );
    }
    assert!(p.explanation.contains("Avalanche"));
}

#[test]
fn minimum_that_does_not_cover_interest_never_ends() {
    let t = new_db();
    let today = crate::time::parse_date("2026-10-15").unwrap();
    let args = PayoffArgs {
        extra_monthly: Some(0),
        loan_ids: None,
        custom: Some(vec![custom("Rotativo", 500_000, "400", 5_000)]),
    };
    let p = payoff_plan(t.db.conn(), &args, today).unwrap();
    assert!(!p.minimum.feasible);
    assert_eq!(p.minimum.debt_free, None);
    assert_eq!(p.minimum.debts[0].paid_off, None);
    assert!(p.notes.iter().any(|n| n.contains("não cobre os juros")));
    assert!(payoff_plan(t.db.conn(), &PayoffArgs::default(), today).is_err());
}

#[test]
fn custom_debt_with_rate_plus_tr_uses_the_latest_index() {
    let t = new_db();
    let today = crate::time::parse_date("2026-10-15").unwrap();
    let args = |rate: &str| PayoffArgs {
        extra_monthly: Some(0),
        loan_ids: None,
        custom: Some(vec![custom("Limite", 100_000, rate, 10_000)]),
    };
    // Without the TR downloaded: only the contracted rate, with a notice.
    let p = payoff_plan(t.db.conn(), &args("4,75 + TR"), today).unwrap();
    assert_eq!(p.debts[0].monthly_rate, "0.3875");
    assert!(p.notes.iter().any(|n| n.contains("sem a correção")));
    t.db.conn()
        .execute(
            "INSERT INTO index_value (series_id, date, value, source, fetched_at)
                 VALUES ('tr', '2026-09-01', 0.15, 'test', '2026-10-01T00:00:00Z')",
            [],
        )
        .unwrap();
    // (1 + 0.3875%) × (1 + 0.15%) − 1 ≈ 0.538% per month
    let p = payoff_plan(t.db.conn(), &args("TR + 4,75"), today).unwrap();
    assert_eq!(p.debts[0].monthly_rate, "0.538");
    assert_eq!(p.debts[0].annual_rate, "6.65");
    assert!(p.notes.iter().any(|n| n.contains("TR de 0,15%")));
}
