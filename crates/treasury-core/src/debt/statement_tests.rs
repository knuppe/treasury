use super::*;

#[test]
fn parses_caixa_sheet_with_and_without_header() {
    let header = "Data do pagamento\tValor da prestação\tN da prestação\tAmortização\tJuros\tSeguros\tTaxas\tEncargos líquido\tValor devido\tSaldo devedor\tCorreção monetária\tValor pago";
    let rows = "02/07/2026\tR$ 3.962,03\t26\tR$ 1.089,95\tR$ 2.742,83\tR$ 104,25\tR$ 25,00\tR$ 3.962,03\tR$ 3.962,03\tR$ 346.542,14\tR$ 592,62\tR$ 3.962,05\n\
                02/08/2026\tR$ 3.953,31\t1\tR$ 1.205,18\tR$ 2.621,19\tR$ 101,94\tR$ 25,00\tR$ 3.953,31\tR$ 3.953,31\tR$ 331.009,50\tR$ 154,88\tR$ 3.953,31";
    for text in [format!("{header}\n{rows}"), rows.to_string()] {
        let (r, w) = parse(&text);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].date, "2026-08-02");
        assert_eq!(r[1].amortization, 120_518);
        assert_eq!(r[1].interest, 262_119);
        assert_eq!(r[1].balance_after, 33_100_950);
        assert_eq!(r[1].adjustment, 15_488);
        assert_eq!(r[0].paid, Some(396_205));
    }
}

#[test]
fn remaining_term_from_the_price_installment() {
    let r = StatementRow {
        date: "2026-10-02".into(),
        total: 399_862,
        amortization: 122_843,
        interest: 261_096,
        insurance: 13_423,
        fees: 2_500,
        adjustment: 55_787,
        balance_after: 32_968_852,
        paid: None,
        number: Some(3),
    };
    // Bank: term 147 after 02/08/2026 → 144 after 02/10/2026.
    assert_eq!(remaining_after(AmortSystem::Price, &r), Some(144));
}
