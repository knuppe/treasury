use super::*;

fn year(f: impl FnOnce(&mut Year)) -> Year {
    let mut y = Year::default();
    f(&mut y);
    y
}

#[test]
fn altman_z2_by_hand() {
    // X1 = (600−400)/2000 = 0.1; X2 = 300/2000 = 0.15; X3 = 200/2000 = 0.1;
    // X4 = 900/1100 = 0.8182 → Z'' = 0.656 + 0.489 + 0.672 + 0.8591 = 2.6761.
    let y = year(|y| {
        y.total_assets = Some(2000.0);
        y.current_assets = Some(600.0);
        y.current_liabilities = Some(400.0);
        y.retained = Some(300.0);
        y.ebit = Some(200.0);
        y.equity = Some(900.0);
        y.total_liabilities = Some(1100.0);
    });
    let z = altman_z2(&y);
    assert!((z.value.unwrap() - 2.676_090_909).abs() < 1e-6);
    assert_eq!(z.reading.as_deref(), Some("zona segura"));
    assert_eq!(altman_z2(&Year::default()).value, None);
}

#[test]
fn piotroski_counts_criteria() {
    let pp = year(|y| y.total_assets = Some(900.0));
    let p = year(|y| {
        y.net_income = Some(50.0);
        y.cfo = Some(60.0);
        y.total_assets = Some(1000.0);
        y.debt_lt = Some(300.0);
        y.current_assets = Some(400.0);
        y.current_liabilities = Some(400.0);
        y.shares = Some(100.0);
        y.revenue = Some(1000.0);
        y.gross_profit = Some(300.0);
    });
    let t = year(|y| {
        y.net_income = Some(80.0);
        y.cfo = Some(120.0);
        y.total_assets = Some(1050.0);
        y.debt_lt = Some(250.0);
        y.current_assets = Some(500.0);
        y.current_liabilities = Some(400.0);
        y.shares = Some(100.0);
        y.revenue = Some(1200.0);
        y.gross_profit = Some(400.0);
    });
    let f = piotroski(&t, &p, Some(&pp));
    assert_eq!(f.value, Some(9.0));
    assert_eq!(f.reading.as_deref(), Some("forte"));
    // Loss, negative cash flow and share issuance bring the score down.
    let bad = year(|y| {
        y.net_income = Some(-10.0);
        y.cfo = Some(-5.0);
        y.total_assets = Some(1100.0);
        y.debt_lt = Some(500.0);
        y.current_assets = Some(300.0);
        y.current_liabilities = Some(400.0);
        y.shares = Some(120.0);
        y.revenue = Some(900.0);
        y.gross_profit = Some(200.0);
    });
    let f = piotroski(&bad, &p, Some(&pp));
    assert_eq!(f.value, Some(1.0)); // only "operating cash flow ÷ assets > ROA"
    assert_eq!(f.reading.as_deref(), Some("fraco"));
}

#[test]
fn beneish_neutral_company_is_below_threshold() {
    // Stable company: all indices = 1 and TATA = 0 → M = −4.84 + 0.92 + 0.528 +
    // 0.404 + 0.892 + 0.115 − 0.172 − 0.327 = −2.48.
    let y = year(|y| {
        y.revenue = Some(1000.0);
        y.cogs = Some(600.0);
        y.receivables = Some(100.0);
        y.current_assets = Some(400.0);
        y.ppe = Some(300.0);
        y.total_assets = Some(1000.0);
        y.da = Some(30.0);
        y.sga = Some(100.0);
        y.net_income = Some(80.0);
        y.cfo = Some(80.0);
        y.current_liabilities = Some(200.0);
        y.debt_lt = Some(100.0);
    });
    let b = beneish(&y, &y);
    assert!((b.value.unwrap() - (-2.48)).abs() < 1e-9);
    assert_eq!(b.note, None);
    // Receivables soaring and profit without cash: above −1.78.
    let t = year(|n| {
        *n = y.clone();
        n.receivables = Some(300.0);
        n.cfo = Some(-200.0);
    });
    let b = beneish(&t, &y);
    assert!(b.value.unwrap() > -1.78, "{:?}", b.value);
}

#[test]
fn magic_roc_and_helpers() {
    let y = year(|y| {
        y.current_assets = Some(500.0);
        y.cash = Some(100.0);
        y.current_liabilities = Some(300.0);
        y.debt_st = Some(50.0);
        y.ppe = Some(750.0);
        y.gross_debt = Some(400.0);
        y.leases = Some(20.0);
    });
    // NWC = 400 − 250 = 150; capital = 900; ROC = 90/900.
    assert!((magic_roc(Some(90.0), &y).unwrap() - 0.1).abs() < 1e-12);
    assert_eq!(y.net_debt(), Some(320.0));
}
