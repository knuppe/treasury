use super::*;

#[test]
fn parses_weekly_and_monthly_rows() {
    let weekly: Value = serde_json::from_str(r#"{"value":[{"InicioPeriodo":"2026-09-25","FimPeriodo":"2026-10-01","Segmento":"PESSOA FÍSICA","Modalidade":"Crédito pessoal não consignado - Prefixado","Posicao":1,"InstituicaoFinanceira":"BANCO A","TaxaJurosAoMes":1.9,"TaxaJurosAoAno":25.34,"cnpj8":"00000001"}]}"#).unwrap();
    let r = rows_of(&weekly, false);
    assert_eq!(r[0].0, "2026-09-25");
    assert_eq!(r[0].5, 1.9);
    let monthly: Value = serde_json::from_str(r#"{"value":[{"Mes":"Set-2026","Modalidade":"Financiamento imobiliário com taxas de mercado - Prefixado","Posicao":1,"InstituicaoFinanceira":"CAIXA","TaxaJurosAoMes":0.87,"TaxaJurosAoAno":10.94,"cnpj8":"00360305","anoMes":"2026-09"}]}"#).unwrap();
    let r = rows_of(&monthly, true);
    assert_eq!(
        (r[0].0.as_str(), r[0].1.as_str()),
        ("2026-09-01", "2026-09-30")
    );
}

fn modality(rates: &[f64]) -> (Modality, Vec<f64>) {
    let mut s = rates.to_vec();
    s.sort_by(f64::total_cmp);
    (
        Modality {
            modality: "Crédito pessoal não consignado - Prefixado".into(),
            label: "Crédito pessoal".into(),
            period_start: "2026-09-25".into(),
            period_end: "2026-10-01".into(),
            count: s.len() as u32,
            min: s[0],
            p25: round2(percentile(&s, 0.25)),
            median: round2(percentile(&s, 0.5)),
            max: *s.last().unwrap(),
            median_year: 0.0,
            best: vec![Rate {
                institution: "BANCO A".into(),
                rate_month: s[0],
                rate_year: 0.0,
            }],
        },
        s,
    )
}

#[test]
fn a_loan_is_compared_with_the_market() {
    let (m, all) = modality(&[1.9, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0]);
    assert_eq!(m.median, 5.0);
    let c = check("l1", "Empréstimo", 9.0, &m, &all);
    assert_eq!(c.verdict, "far_above");
    assert!(
        c.summary.contains("6 de 7 bancos cobram menos"),
        "{}",
        c.summary
    );
    assert!(c.summary.contains("BANCO A"));
    let c = check("l1", "Empréstimo", 3.0, &m, &all);
    assert_eq!(c.verdict, "below");
    assert!(c.summary.contains("dentro do que o mercado cobra"));
    assert_eq!(
        modality_for(LoanKind::Mortgage, LoanIndexer::Tr),
        Some("Financiamento imobiliário com taxas de mercado - Pós-fixado referenciado em TR")
    );
    assert_eq!(modality_for(LoanKind::Mortgage, LoanIndexer::Cdi), None);
}

#[test]
#[ignore = "usa a rede: cargo test -- --ignored market_rates_live"]
fn market_rates_live() {
    let rows = fetch().unwrap();
    let mods: std::collections::BTreeSet<&str> = rows.iter().map(|r| r.2.as_str()).collect();
    eprintln!("{} linhas; {mods:#?}", rows.len());
    for (m, _) in MODALITIES {
        assert!(mods.contains(m), "faltou {m}");
    }
}
