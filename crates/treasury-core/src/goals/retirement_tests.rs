use super::*;

fn plan() -> Plan {
    Plan {
        current_age: Some(40),
        retirement_age: Some(60),
        life_expectancy: Some(90),
        current_wealth: Some(50_000_000),
        monthly_contribution: Some(300_000),
        monthly_spending: Some(1_000_000),
        inss_monthly: Some(300_000),
        ..Default::default()
    }
}

#[test]
fn deterministic_and_sensible() {
    let a = simulate(&plan(), 0).unwrap();
    let b = simulate(&plan(), 0).unwrap();
    assert_eq!(a, b, "same input, same result");
    assert_eq!(a.bands.first().unwrap().age, 40);
    assert_eq!(a.bands.last().unwrap().age, 90);
    assert!(a.success > 0.0 && a.success <= 1.0);
    // Spending more reduces success; the sustainable spending stays near the 90% limit.
    let rich = simulate(
        &Plan {
            monthly_spending: Some(3_000_000),
            ..plan()
        },
        0,
    )
    .unwrap();
    assert!(rich.success < a.success);
    let at = simulate(
        &Plan {
            monthly_spending: Some(a.sustainable_spending),
            ..plan()
        },
        0,
    )
    .unwrap();
    assert!(at.success >= 0.85, "{}", at.success);
    // An inheritance of R$ 1 million at 70 improves the result.
    let heir = simulate(
        &Plan {
            monthly_spending: Some(3_000_000),
            events: Some(vec![LifeEvent {
                age: 70,
                amount: 100_000_000,
                label: "herança".into(),
            }]),
            ..plan()
        },
        0,
    )
    .unwrap();
    assert!(heir.success > rich.success);
}

#[test]
fn public_pension_of_each_country_counts_every_payment_of_the_year() {
    let today = crate::time::parse_date("2026-10-21").unwrap();
    let base = Plan {
        inss_monthly: None,
        retirement_age: Some(67),
        ..plan()
    };
    let us = Plan {
        us_ssa_calc: Some(crate::goals::pension_us::Input {
            birth_date: None,
            pia: Some(250_000),
            aime: None,
            credits: None,
            work_until_age: None,
        }),
        ..base.clone()
    };
    let pt = Plan {
        pt_pension_calc: Some(crate::goals::pension_pt::Input {
            birth_date: None,
            contribution_years: 18.0,
            reference_salary: 150_000,
            contribute_until_age: None,
            started_before_17: None,
        }),
        ..base.clone()
    };
    for (p, system, per_year) in [(us, "us_ssa", 12), (pt, "pt_ss", 14)] {
        let s = simulate_on(&p, 0, today).unwrap();
        let e = s.inss.clone().unwrap();
        assert_eq!(e.system, system);
        assert_eq!(e.payments_per_year, per_year);
        let monthly = e.monthly.unwrap();
        // The same as entering the benefit × payments ÷ 12 at the calculated age.
        let manual = simulate_on(
            &Plan {
                inss_monthly: Some(monthly * per_year as i64 / 12),
                inss_age: e.start_age,
                ..base.clone()
            },
            0,
            today,
        )
        .unwrap();
        assert_eq!(s.success, manual.success, "{system}");
        assert_eq!(s.sustainable_spending, manual.sustainable_spending);
        assert!(s.notes.iter().any(|n| n.contains(if system == "us_ssa" {
            "Social Security"
        } else {
            "Segurança Social"
        })));
    }
}

#[test]
fn without_volatility_matches_the_closed_form() {
    // No volatility and no flows: 1,000,000 × 1.04^20.
    let s = simulate(
        &Plan {
            current_age: Some(40),
            retirement_age: Some(60),
            life_expectancy: Some(61),
            current_wealth: Some(100_000_000),
            volatility: Some(0.0),
            simulations: Some(100),
            ..Default::default()
        },
        0,
    )
    .unwrap();
    let expected = 100_000_000.0 * 1.04f64.powi(20);
    assert!((s.wealth_at_retirement as f64 - expected).abs() / expected < 1e-6);
    assert_eq!(s.success, 1.0);
}
