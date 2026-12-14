use super::*;

/// 2025 tables (Lei 15.191/2025, from May; INSS from Portaria MPS/MF 6/2025), in cents:
/// only to check the calculation.
fn r2025() -> PayrollRules {
    PayrollRules {
        from: "2025-05".into(),
        legal_basis: String::new(),
        ir_monthly: vec![
            IrBracket {
                up_to: Some(242_880),
                rate: 0.0,
                deduction: 0,
            },
            IrBracket {
                up_to: Some(282_665),
                rate: 7.5,
                deduction: 18_216,
            },
            IrBracket {
                up_to: Some(375_105),
                rate: 15.0,
                deduction: 39_416,
            },
            IrBracket {
                up_to: Some(466_468),
                rate: 22.5,
                deduction: 67_549,
            },
            IrBracket {
                up_to: None,
                rate: 27.5,
                deduction: 90_873,
            },
        ],
        dependent_deduction: 18_959,
        simplified_discount: 60_720,
        reducer: None,
        inss_bands: vec![
            ContributionBand {
                up_to: 151_800,
                rate: 7.5,
            },
            ContributionBand {
                up_to: 279_388,
                rate: 9.0,
            },
            ContributionBand {
                up_to: 419_083,
                rate: 12.0,
            },
            ContributionBand {
                up_to: 815_741,
                rate: 14.0,
            },
        ],
        source_ids: vec![],
        region: None,
        contribution_deductible: true,
        dependent_credit: 0,
        existence: None,
        dependent_credit_phase_out: None,
        single_parent: None,
        joint: None,
        non_deductible_bands: None,
        earned_credit: None,
        periods: 12,
        fixed_deduction: None,
        personal_credit: None,
        work_reduction: None,
    }
}

#[test]
fn inss_is_progressive_by_slice_and_capped() {
    let r = r2025();
    assert_eq!(contribution(151_800, &r.inss_bands), 11_385);
    // 1518 × 7.5% + (2793.88 − 1518) × 9% + (3000 − 2793.88) × 12%
    assert_eq!(
        contribution(300_000, &r.inss_bands),
        11_385 + 11_483 + 2_473
    );
    let teto = contribution(815_741, &r.inss_bands);
    assert_eq!(contribution(2_000_000, &r.inss_bands), teto);
}

#[test]
fn irrf_uses_the_larger_deduction_and_the_bracket() {
    let r = r2025();
    // R$ 10,000: INSS at the ceiling; base = 10000 − INSS; 27.5% − 908.73.
    let (inss, irrf) = payroll(1_000_000, 0, &r);
    let base = 1_000_000 - inss;
    assert_eq!(irrf, (base as f64 * 0.275).round() as i64 - 90_873);
    // R$ 2,500: the simplified deduction (607.20) is larger than the INSS.
    let (_, irrf) = payroll(250_000, 0, &r);
    assert_eq!(irrf, 0, "base 1892.80 falls in the exempt bracket");
}

#[test]
fn reducer_exempts_up_to_the_limit_and_phases_out() {
    let mut r = r2025();
    r.reducer = Some(IrReducer {
        exempt_up_to: 500_000,
        max_reduction: 31_289,
        phase_out_up_to: 735_000,
        a: 97_862,
        b: 0.133145,
    });
    assert_eq!(payroll(500_000, 0, &r).1, 0);
    let full = {
        let mut s = r.clone();
        s.reducer = None;
        payroll(900_000, 0, &s).1
    };
    assert_eq!(
        payroll(900_000, 0, &r).1,
        full,
        "above the limit, no reduction"
    );
    let mid = payroll(600_000, 0, &r).1;
    assert!(
        mid > 0
            && mid
                < payroll(600_000, 0, &{
                    let mut s = r.clone();
                    s.reducer = None;
                    s
                })
                .1
    );
}

#[test]
fn gross_from_net_inverts_payroll() {
    let r = r2025();
    for gross in [150_000, 300_000, 650_000, 1_200_000, 3_000_000] {
        let (inss, irrf) = payroll(gross, 0, &r);
        let net = gross - inss - irrf;
        let back = gross_from_net(net, 0, &r);
        let (i2, r2) = payroll(back, 0, &r);
        assert!(
            (back - i2 - r2 - net).abs() <= 1,
            "{gross} → {net} → {back}"
        );
        assert!((back - gross).abs() <= 2, "{gross} ≈ {back}");
    }
}
