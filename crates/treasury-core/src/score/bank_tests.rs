use super::*;

fn d(v: f64) -> Decimal {
    Decimal::from_f64_retain(v).unwrap()
}

#[test]
fn prudential_metrics_from_semester_to_date_series() {
    let mut s = Series::new();
    let mut put = |p: &str, kv: &[(&str, f64)]| {
        let e = s.entry(p.to_string()).or_default();
        for (k, v) in kv {
            e.insert((*k).to_string(), d(*v));
        }
    };
    // Semester profit to date: 2025-12 (Jul-Dec) = 60; 2026-06 (Jan-Jun) = 70.
    put(
        "2025-06",
        &[
            (it::NET_INCOME, 50.0),
            (it::EQUITY, 900.0),
            (it::CREDIT_TOTAL, 4000.0),
            (it::CREDIT_PORTFOLIO, 4000.0),
            (it::PROVISION_EXPENSE, 40.0),
            (it::PERSONNEL_EXPENSE, 30.0),
            (it::ADMIN_EXPENSE, 20.0),
            (it::INTERMEDIATION_RESULT, 150.0),
            (it::FEE_INCOME, 50.0),
            (it::TOTAL_ASSETS, 10000.0),
        ],
    );
    put(
        "2025-12",
        &[
            (it::NET_INCOME, 60.0),
            (it::PROVISION_EXPENSE, 45.0),
            (it::PERSONNEL_EXPENSE, 32.0),
            (it::ADMIN_EXPENSE, 22.0),
            (it::INTERMEDIATION_RESULT, 160.0),
            (it::FEE_INCOME, 55.0),
        ],
    );
    put(
        "2026-06",
        &[
            (it::BASEL_RATIO, 0.16),
            (it::CET1_RATIO, 0.12),
            (it::LEVERAGE_RATIO, 0.08),
            (it::NET_INCOME, 70.0),
            (it::EQUITY, 1100.0),
            (it::CREDIT_TOTAL, 4600.0),
            (it::CREDIT_PORTFOLIO, 4600.0),
            (it::NPL90, 115.0),
            (it::PROBLEM_ASSETS, 230.0),
            (it::EXPECTED_LOSS, 230.0),
            (it::PROVISION_EXPENSE, 50.0),
            (it::PERSONNEL_EXPENSE, 35.0),
            (it::ADMIN_EXPENSE, 25.0),
            (it::INTERMEDIATION_RESULT, 170.0),
            (it::FEE_INCOME, 60.0),
            (it::TOTAL_ASSETS, 12000.0),
        ],
    );
    let (m, p) = prudential(&s, "Banco Teste");
    assert_eq!(p.as_deref(), Some("2026-06"));
    let v = |k: &str| m[k].value.unwrap();
    assert!((v("npl90") - 115.0 / 4600.0).abs() < 1e-12);
    assert!((v("coverage") - 2.0).abs() < 1e-12);
    assert!((v("loan_growth") - 0.15).abs() < 1e-12);
    // 12 months = Jun/26 + Dec/25 (semesters).
    assert!((v("cost_of_credit") - 95.0 / 4300.0).abs() < 1e-12);
    assert!(
        (v("efficiency_ratio")
            - (35.0 + 25.0 + 32.0 + 22.0) / (170.0 + 60.0 + 160.0 + 55.0 + 95.0))
            .abs()
            < 1e-12
    );
    assert!((v("roe") - 130.0 / 1000.0).abs() < 1e-12);
    assert!(m["lcr"].missing.is_some());
    let (empty, none) = prudential(&Series::new(), "");
    assert!(none.is_none() && empty["basel_ratio"].missing.is_some());
}
