use super::*;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

#[test]
fn durations() {
    let today = d("2026-10-16");
    // No coupon: the term.
    let flows = [(d("2031-10-16"), 1.0)];
    let z = macaulay(today, &flows, 0.07).unwrap();
    assert!((z - years_between(today, d("2031-10-16"))).abs() < 1e-12);
    assert!((z - 5.0).abs() < 0.01);
    // Two equal flows at 1 and 2 years at 0%: duration 1.5.
    let two = [(d("2027-10-16"), 1.0), (d("2028-10-16"), 1.0)];
    assert!((macaulay(today, &two, 0.0).unwrap() - 1.5).abs() < 0.01);
    // IPCA+ with interest 2035 (6% p.a. coupon, 18 semiannual payments from 11/15/2026 to
    // 05/15/2035) at 6.82%: 6.6237 years, checked separately (Python) with the same flow.
    let c = coupon_duration(today, d("2035-05-15"), 0.06, 0.0682).unwrap();
    assert!((c - 6.623_676_810).abs() < 1e-6, "{c}");
    // Renda+ 2049: 240 monthly installments from Jan/2030 to Dec/2049 at 6.77% → 11.0823 years.
    let r = annuity_duration(today, d("2049-12-15"), 240, 0.0677).unwrap();
    assert!((r - 11.082_347_486).abs() < 1e-6, "{r}");
    // Monthly flow over 12 months at 0%: simple average of the terms.
    let a = annuity_duration(d("2026-12-01"), d("2027-12-15"), 12, 0.0).unwrap();
    let avg = (0..12)
        .map(|k| years_between(d("2026-12-01"), months_before(d("2027-12-15"), k)))
        .sum::<f64>()
        / 12.0;
    assert!((a - avg).abs() < 1e-9);
}

#[test]
fn liquidity_volatility_and_curve() {
    let today = d("2026-10-16");
    assert_eq!(
        liquidity_days(Liquidity::Daily, None, Some(d("2030-01-01")), today),
        Some(1.0)
    );
    assert_eq!(
        liquidity_days(Liquidity::AtMaturity, None, Some(d("2026-11-15")), today),
        Some(30.0)
    );
    assert_eq!(
        liquidity_days(
            Liquidity::AfterGrace,
            Some(d("2026-10-26")),
            Some(d("2030-01-01")),
            today
        ),
        Some(10.0)
    );
    assert_eq!(
        liquidity_days(Liquidity::AtMaturity, None, None, today),
        None
    );
    // Matured: cash available (1 day).
    assert_eq!(
        liquidity_days(Liquidity::AtMaturity, None, Some(d("2026-01-01")), today),
        Some(1.0)
    );
    // Price alternating +1%/−1%: returns ±ln(1.01) → deviation ≈ 0.00995 × √252.
    let mut p = vec![100.0];
    for i in 0..40 {
        let last = *p.last().unwrap();
        p.push(if i % 2 == 0 { last * 1.01 } else { last / 1.01 });
    }
    let v = annualized_volatility(&p).unwrap();
    let expected = (1.01f64).ln() * (40.0f64 / 39.0).sqrt() * 252f64.sqrt();
    assert!((v - expected).abs() < 1e-9, "{v} × {expected}");
    assert_eq!(annualized_volatility(&p[..5]), None);
    let c = [(1.0, 0.13), (3.0, 0.12), (5.0, 0.125)];
    assert_eq!(curve_rate(&c, 0.5), Some(0.13));
    assert!((curve_rate(&c, 2.0).unwrap() - 0.125).abs() < 1e-12);
    assert!((curve_rate(&c, 4.0).unwrap() - 0.1225).abs() < 1e-12);
    assert_eq!(curve_rate(&c, 9.0), Some(0.125));
    assert_eq!(curve_rate(&[], 1.0), None);
}

#[test]
fn rates_in_pct_of_cdi() {
    // The same rate = 100% of the CDI.
    assert!((pct_of(0.149, 0.149).unwrap() - 1.0).abs() < 1e-12);
    // 12% fixed with CDI at 14.9%: ≈ 0.8159 (ratio of the daily rates).
    let p = pct_of(0.12, 0.149).unwrap();
    let expect = (1.12f64.powf(1.0 / 252.0) - 1.0) / (1.149f64.powf(1.0 / 252.0) - 1.0);
    assert!(
        (p - expect).abs() < 1e-12 && (p - 0.8159).abs() < 0.0001,
        "{p}"
    );
    // LCI at 92% of the CDI, tax-exempt, IR of 15%: 108.2% equivalent.
    assert!((gross_up(0.92, 0.15) - 1.082_352_9).abs() < 1e-6);
    // IPCA + 7% with Tesouro IPCA+ 6.8% and fixed-rate 12.8%: 12.8% × 1.07/1.068.
    let n = real_to_nominal(0.07, 0.128, 0.068);
    assert!((n - (1.07 * 1.128 / 1.068 - 1.0)).abs() < 1e-12);
    assert!((real_rate(0.15, 0.05) - (1.15 / 1.05 - 1.0)).abs() < 1e-12);
    // Poupança with Selic 15%: 0.5% a month (6.17% a year) + TR 2%.
    let s = savings_yield(0.15, 0.02, 0.085, 0.005, 0.7);
    assert!((s - (1.005f64.powi(12) * 1.02 - 1.0)).abs() < 1e-12);
    // Selic 8%: 70% × 8% = 5.6% + TR 0.
    assert!((savings_yield(0.08, 0.0, 0.085, 0.005, 0.7) - 0.056).abs() < 1e-12);
}

#[test]
fn fgc_per_holder_institution_and_global_cap() {
    let m = |kv: &[(&str, Decimal)]| -> BTreeMap<String, Decimal> {
        kv.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    };
    let limit = dec!(250000);
    let global = dec!(1000000);
    // Within the limit.
    let o = fgc_coverage(
        &m(&[("ana", dec!(100000))]),
        &m(&[("ana", dec!(200000))]),
        &m(&[("ana", dec!(200000))]),
        limit,
        global,
    );
    assert_eq!(o.coverage, 1.0);
    assert_eq!(o.excess, Decimal::ZERO);
    // Ana has 500k at the bank (this CDB: 300k) → 50%; Beto, 100k → 100%.
    let o = fgc_coverage(
        &m(&[("ana", dec!(300000)), ("beto", dec!(100000))]),
        &m(&[("ana", dec!(500000)), ("beto", dec!(100000))]),
        &m(&[("ana", dec!(250000)), ("beto", dec!(100000))]),
        limit,
        global,
    );
    assert!((o.coverage - (300000.0 * 0.5 + 100000.0) / 400000.0).abs() < 1e-12);
    assert_eq!(o.excess, dec!(250000));
    assert_eq!(o.max_exposure, dec!(500000));
    // Global cap: 1.25M covered in 5 banks → 80% of each.
    let o = fgc_coverage(
        &m(&[("ana", dec!(250000))]),
        &m(&[("ana", dec!(250000))]),
        &m(&[("ana", dec!(1250000))]),
        limit,
        global,
    );
    assert!((o.coverage - 0.8).abs() < 1e-12);
    // No position: within the limit.
    let o = fgc_coverage(&m(&[]), &m(&[]), &m(&[]), limit, global);
    assert_eq!(o.coverage, 1.0);
}

#[test]
fn issuer_names_and_years() {
    let stop: Vec<String> = ["banco", "s", "a", "sa", "prudencial", "do"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(core_name("Banco Exemplo S.A.", &stop), "exemplo");
    assert_eq!(core_name("BANCO EXEMPLO - PRUDENCIAL", &stop), "exemplo");
    assert_eq!(core_name("Banco do Brasil", &stop), "brasil");
    assert_ne!(core_name("Banco de Brasília", &stop), "brasil");
    assert_eq!(trailing_year("Tesouro IPCA+ 2035"), Some(2035));
    assert_eq!(trailing_year("Tesouro Selic"), None);
    assert_eq!(trailing_year("NTN-B 15/05/2045"), Some(2045));
}
