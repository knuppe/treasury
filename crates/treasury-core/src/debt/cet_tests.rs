use super::*;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

/// 12 monthly installments of R$ 1.019,68 from 10/04/2026 (made-up loan of the design doc).
fn flows() -> Vec<(NaiveDate, i64)> {
    (0..12)
        .map(|k| (add_months(d("2026-04-10"), k), 101_968))
        .collect()
}

fn paid(number: u32, due: &str, amort: i64, interest: i64, balance_after: i64) -> Installment {
    Installment {
        id: format!("i{number}"),
        number,
        version: 1,
        version_number: number,
        due_date: due.into(),
        amortization: amort,
        interest,
        adjustment: 0,
        insurance: 0,
        insurance_mip: 0,
        insurance_dfi: 0,
        fees: 0,
        total: amort + interest,
        balance_after,
        extra_payment: 0,
        estimated: false,
        paid: true,
        paid_date: Some(due.into()),
        paid_amount: None,
        txn_id: None,
        txn_date: None,
        txn_description: None,
        txn_account_id: None,
        txn_account_name: None,
        overdue: false,
        index_factor: None,
        business_days: None,
    }
}

#[test]
fn a_balance_drop_with_no_payment_counts_as_paid() {
    // 1% a month on R$ 10.000,00; in the 2nd month the balance falls R$ 3.000,00 more than
    // the amortization (an extra payment that was never recorded).
    let inst = vec![
        paid(1, "2026-02-10", 100_000, 10_000, 900_000),
        paid(2, "2026-03-10", 100_000, 9_000, 500_000),
        paid(3, "2026-04-10", 100_000, 5_000, 400_000),
    ];
    let (r, drops) = realized(1_000_000, 1_000_000, d("2026-01-10"), &inst).unwrap();
    assert_eq!(
        drops,
        vec![UnrecordedDrop {
            number: 2,
            date: "2026-03-10".into(),
            amount: 300_000
        }]
    );
    let r = r.unwrap();
    assert!((r - 0.1268).abs() < 0.003, "{r}");
}

#[test]
fn the_open_balance_sits_on_the_last_installment_paid() {
    // Paid on the due date with nothing accrued after it: the rate is the contract's,
    // whatever today is.
    let inst = vec![
        paid(1, "2026-04-10", 100_000, 10_000, 900_000),
        paid(2, "2026-05-10", 100_000, 9_000, 800_000),
    ];
    let (r, drops) = realized(1_000_000, 1_000_000, d("2026-03-10"), &inst).unwrap();
    assert!(drops.is_empty());
    let r = r.unwrap();
    assert!((r - 0.1268).abs() < 0.003, "{r}");
}

#[test]
fn a_gap_in_the_paid_installments_is_not_a_drop() {
    let inst = vec![paid(3, "2026-04-10", 100_000, 8_000, 700_000)];
    let (_, drops) = realized(1_000_000, 1_000_000, d("2026-01-10"), &inst).unwrap();
    assert!(drops.is_empty());
}

#[test]
fn upfront_costs_come_out_of_the_released_amount() {
    let financed = rate(1_085_000, d("2026-03-10"), &flows()).unwrap();
    let released = rate(1_000_000, d("2026-03-10"), &flows()).unwrap();
    assert_eq!(round_pct(financed), "25.19");
    assert_eq!(round_pct(released), "46.49");
}

#[test]
fn a_short_first_period_raises_the_cet() {
    let r = rate(1_000_000, d("2026-03-25"), &flows()).unwrap();
    assert_eq!(round_pct(r), "51.45");
}

#[test]
fn us_apr_is_the_monthly_rate_times_twelve() {
    let apr = us_apr(1_000_000, d("2026-03-10"), &flows()).unwrap();
    assert!((apr - 0.3900).abs() < 0.0001, "{apr}");
    // A loan with no costs: the APR is the contract's nominal rate (1.9% a month × 12).
    let apr = us_apr(1_085_000, d("2026-03-10"), &flows()).unwrap();
    assert!((apr - 0.228).abs() < 0.0002, "{apr}");
}

#[test]
fn odd_days_count_over_thirty() {
    assert_eq!(months_and_days(d("1978-07-01"), d("1978-09-05")), (2, 4));
    assert_eq!(months_and_days(d("2026-03-10"), d("2026-04-10")), (1, 0));
}

#[test]
fn rounding_follows_nbr_5891() {
    assert_eq!(round_pct(0.123_449), "12.34");
    assert_eq!(round_pct(0.123_451), "12.35");
    assert_eq!(ensure_2dp(round_pct(0.1)), "10.00");
    assert_eq!(ensure_2dp("7.5".into()), "7.50");
}
