use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

fn params(system: System) -> Params {
    Params {
        principal: 12_000_000,            // R$ 120,000
        annual_rate_pct: dec!(12.682503), // ≈ 1% per month
        system,
        term: 120,
        grace: 0,
        first_due: d("2026-01-10"),
        insurance: 0,
        fees: 0,
        mip_rate: Decimal::ZERO,
        mip_fixed: 0,
        dfi: 0,
        index_factors: vec![],
        periods: vec![],
        extras: vec![],
    }
}

#[test]
fn monthly_rate_from_annual() {
    let i = monthly_rate(dec!(12.682503));
    assert!((i - dec!(0.01)).abs() < dec!(0.0000001), "{i}");
}

#[test]
fn sac_constant_amortization_decreasing_payment() {
    let r = build(&params(System::Sac));
    assert_eq!(r.len(), 120);
    assert_eq!(r[0].amortization, 100_000); // 120,000 / 120
    assert_eq!(r[0].interest, 120_000); // 1% of 120,000
    assert_eq!(r[0].total, 220_000);
    assert!(r[1].total < r[0].total);
    assert_eq!(r.last().unwrap().balance_after, 0);
    assert_eq!(r.iter().map(|x| x.amortization).sum::<i64>(), 12_000_000);
}

#[test]
fn price_constant_payment() {
    let r = build(&params(System::Price));
    assert_eq!(r.len(), 120);
    // PMT = 120,000 × 0.01 / (1 − 1.01^−120) ≈ 1,721.65
    assert!((r[0].total - 172_165).abs() <= 1, "{}", r[0].total);
    assert!((r[60].total - r[0].total).abs() <= 1);
    assert_eq!(r.last().unwrap().balance_after, 0);
    assert_eq!(r.iter().map(|x| x.amortization).sum::<i64>(), 12_000_000);
}

#[test]
fn grace_pays_interest_only() {
    let mut p = params(System::Sac);
    p.grace = 6;
    let r = build(&p);
    assert!(
        r[..6]
            .iter()
            .all(|x| x.amortization == 0 && x.interest == 120_000)
    );
    assert_eq!(r[6].amortization, 105_263); // 120,000 / 114 remaining installments
    assert_eq!(r.len(), 120);
    assert_eq!(r.last().unwrap().balance_after, 0);
}

#[test]
fn extra_payment_reduce_term_vs_installment() {
    let base = build(&params(System::Price));
    let mut p = params(System::Price);
    p.extras = vec![Extra {
        after_number: 12,
        amount: 2_000_000,
        mode: ExtraMode::ReduceTerm,
    }];
    let term = build(&p);
    assert!(term.len() < 120, "shortened term: {}", term.len());
    assert!(
        (term[20].total - base[0].total).abs() <= 1,
        "installment kept"
    );
    p.extras[0].mode = ExtraMode::ReduceInstallment;
    let inst = build(&p);
    assert_eq!(inst.len(), 120, "term kept");
    assert!(inst[20].total < base[20].total, "smaller installment");
    let interest = |r: &[Row]| r.iter().map(|x| x.interest).sum::<i64>();
    assert!(
        interest(&term) < interest(&inst),
        "reducing the term saves more interest"
    );
    assert!(interest(&inst) < interest(&base));
}

#[test]
fn reduce_term_with_indexer_shortens_the_contract() {
    for system in [System::Sac, System::Price] {
        let mut p = params(system);
        p.index_factors = vec![(dec!(1.003), true); 720];
        let base = build(&p);
        assert_eq!(base.len(), 120);
        p.extras = vec![Extra {
            after_number: 12,
            amount: 1_000_000,
            mode: ExtraMode::ReduceTerm,
        }];
        let term = build(&p);
        assert!(
            term.len() < base.len(),
            "{system:?}: shortened term with indexation ({} installments)",
            term.len()
        );
        assert_eq!(term.last().unwrap().balance_after, 0);
        // The kept amortization (SAC) or installment (Price) follows the index.
        let kept = |r: &Row| match system {
            System::Sac | System::Bullet => r.amortization,
            System::Price => r.amortization + r.interest,
        };
        assert!(kept(&term[30]) > kept(&term[13]));
    }
}

#[test]
fn reduce_term_before_the_first_installment() {
    for system in [System::Sac, System::Price] {
        let base = build(&params(system));
        let mut p = params(system);
        p.extras = vec![Extra {
            after_number: 0,
            amount: 2_000_000,
            mode: ExtraMode::ReduceTerm,
        }];
        let term = build(&p);
        assert!(term.len() < 120, "{system:?}: {} installments", term.len());
        if system == System::Price {
            assert!(
                (term[0].total - base[0].total).abs() <= 1,
                "installment kept"
            );
        } else {
            assert_eq!(term[0].amortization, base[0].amortization);
        }
        p.extras[0].mode = ExtraMode::ReduceInstallment;
        assert_eq!(build(&p).len(), 120);
    }
}

#[test]
fn reduce_installment_after_reduce_term_keeps_the_shorter_term() {
    for system in [System::Sac, System::Price] {
        let mut p = params(system);
        p.extras = vec![Extra {
            after_number: 12,
            amount: 2_000_000,
            mode: ExtraMode::ReduceTerm,
        }];
        let term = build(&p);
        p.extras.push(Extra {
            after_number: 30,
            amount: 1_000_000,
            mode: ExtraMode::ReduceInstallment,
        });
        let both = build(&p);
        assert_eq!(
            both.len(),
            term.len(),
            "{system:?}: reducing the installment keeps the already shortened term"
        );
        assert!(
            both[31].total < term[31].total,
            "{system:?}: smaller installment"
        );
        assert_eq!(both.last().unwrap().balance_after, 0);
    }
}

#[test]
fn indexed_balance_and_fees() {
    let mut p = params(System::Sac);
    p.index_factors = vec![(dec!(1.005), false); 3];
    p.insurance = 5_000;
    p.fees = 2_500;
    let r = build(&p);
    assert_eq!(r[0].adjustment, 60_000); // 0.5% of 120,000
    assert_eq!(r[0].interest, 120_600);
    assert_eq!(r[0].total, r[0].amortization + r[0].interest + 7_500);
    assert_eq!(r.last().unwrap().balance_after, 0);
}

/// Caixa financing on the Price table with TR: each month the balance is corrected by the TR
/// first; interest and amortization come from the corrected balance and the installment (A+J)
/// is the Price of the corrected balance over the remaining term, so it grows with the TR; MIP
/// on the corrected balance, DFI and administration fee on top. With a constant TR, A+J of
/// month k is that of month 1 × (1+TR)^(k−1), and the balance reaches zero at the term.
#[test]
fn caixa_price_with_tr_corrects_balance_then_recomputes_installment() {
    let mut p = params(System::Price);
    p.term = 360;
    p.principal = 30_000_000; // R$ 300,000
    p.annual_rate_pct = dec!(10.5);
    p.index_factors = vec![(dec!(1.0015), false); 360]; // TR 0.15% per month
    p.mip_rate = dec!(0.000247);
    p.dfi = 3_750;
    p.fees = 2_500;
    let r = build(&p);
    assert_eq!(r.len(), 360);
    assert_eq!(r.last().unwrap().balance_after, 0);
    let i = monthly_rate(p.annual_rate_pct);
    // Month 1: corrected balance, then interest on it.
    let corrected = Decimal::from(p.principal) * dec!(1.0015);
    assert_eq!(
        r[0].adjustment,
        round(corrected - Decimal::from(p.principal))
            .to_i64()
            .unwrap()
    );
    assert_eq!(r[0].interest, round(corrected * i).to_i64().unwrap());
    // MIP on the corrected balance (before amortizing).
    assert_eq!(
        r[0].mip,
        round(corrected * dec!(0.000247)).to_i64().unwrap()
    );
    assert_eq!(
        r[0].total,
        r[0].amortization + r[0].interest + r[0].mip + 3_750 + 2_500
    );
    // A+J grows with the TR (up to cent rounding).
    let aj = |k: usize| Decimal::from(r[k].amortization + r[k].interest);
    for k in [1usize, 12, 120, 300] {
        let expected = aj(0) * pow_dec(dec!(1.0015), Decimal::from(k as i64));
        let diff = (aj(k) - expected).abs();
        assert!(
            diff <= Decimal::from(2 + k as i64 / 50),
            "month {}: {} × {expected}",
            k + 1,
            aj(k)
        );
    }
    // Without TR, the same Price has a fixed A+J.
    p.index_factors = vec![];
    let flat = build(&p);
    assert!(
        (flat[0].amortization + flat[0].interest - flat[200].amortization - flat[200].interest)
            .abs()
            <= 1
    );
}
