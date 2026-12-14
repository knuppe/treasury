use super::*;

const SAMPLE: &str = "\
BANCO EXEMPLO S.A. - CARTÃO DE CRÉDITO
Fatura de outubro
Vencimento: 10/11/2026     Total desta fatura R$ 1.391,40
Lançamentos
28/09 PAGAMENTO RECEBIDO 980,00 -
02/10 SUPERMERCADO BOA COMPRA 312,45
05/10 NETFLIX.COM 44,90
15 OUT POSTO SHELL 250,00
20/12/2025 LOJA DE MÓVEIS 11/12 300,00
18/10 ESTORNO LOJA X 30,00 CR
21/10 IFOOD *RESTAURANTE 98,05
Saldo anterior 980,00
Total dos lançamentos 975,40
22/10 IOF COMPRA INTERNACIONAL 4,00
22/10 AMAZON USD 80,00 412,00
";

#[test]
fn reads_the_generic_layout() {
    assert!(looks_like(SAMPLE));
    let p = parse(SAMPLE);
    assert_eq!(p.due_date, NaiveDate::from_ymd_opt(2026, 11, 10));
    assert_eq!(p.total, Some(139_140));
    assert_eq!(p.payments_skipped, 1);
    let got: Vec<(String, &str, i64)> = p
        .rows
        .iter()
        .map(|r| (r.date.to_string(), r.description.as_str(), r.amount))
        .collect();
    assert_eq!(
        got,
        [
            ("2026-10-02".to_string(), "SUPERMERCADO BOA COMPRA", -31_245),
            ("2026-10-05".to_string(), "NETFLIX.COM", -4_490),
            ("2026-10-15".to_string(), "POSTO SHELL", -25_000),
            // Installment 11 of 12 of a December purchase: charged in October.
            ("2026-10-20".to_string(), "LOJA DE MÓVEIS 11/12", -30_000),
            ("2026-10-18".to_string(), "ESTORNO LOJA X", 3_000),
            ("2026-10-21".to_string(), "IFOOD *RESTAURANTE", -9_805),
            ("2026-10-22".to_string(), "IOF COMPRA INTERNACIONAL", -400),
            ("2026-10-22".to_string(), "AMAZON USD 80,00", -41_200),
        ]
    );
    assert_eq!(p.rows[3].installment, Some((11, 12)));
    assert_eq!(p.rows[7].orig, Some((8_000, "USD".to_string())));
    assert_eq!(p.rows[0].orig, None);
    // The purchases minus the refund match the printed total.
    assert_eq!(-p.rows.iter().map(|r| r.amount).sum::<i64>(), 139_140);
    assert!(matches_generic(SAMPLE));
    assert!(!matches_generic(
        "Extrato de conta corrente\n02/10 PIX 10,00"
    ));
}

#[test]
fn reads_minimum_limit_and_previous_balance() {
    let p = parse(
        "Fatura do cartão\nVencimento 05/11/2026\nTotal desta fatura R$ 1.000,00\n\
         Pagamento mínimo R$ 150,00\nLimite total R$ 8.000,00   Limite disponível R$ 7.000,00\n\
         Total da fatura anterior R$ 900,00\n02/10 PADARIA 1.000,00",
    );
    assert_eq!(
        (p.minimum, p.credit_limit, p.previous_balance),
        (Some(15_000), Some(800_000), Some(90_000))
    );
    let p = parse(SAMPLE);
    assert_eq!((p.minimum, p.credit_limit), (None, None));
    assert_eq!(p.previous_balance, Some(98_000), "previous balance");
}

#[test]
fn reads_the_card_of_each_block() {
    let p = parse(
        "Fatura do cartão\nVencimento 05/11/2026\nCartão final 1111 - ANA EXEMPLO\n\
         02/10 PADARIA 10,00\n**** **** **** 2222 BRUNO EXEMPLO\n03/10 FARMACIA 20,00\n\
         Subtotal 20,00\nCARTAO VIRTUAL FINAL 3333\n04/10 STREAMING 30,00",
    );
    let got: Vec<Option<&str>> = p.rows.iter().map(|r| r.card_last4.as_deref()).collect();
    assert_eq!(got, [Some("1111"), Some("2222"), Some("3333")]);
    // Without blocks, no line has a last four digits.
    assert!(parse(SAMPLE).rows.iter().all(|r| r.card_last4.is_none()));
}

#[test]
fn purchases_after_the_due_month_are_from_the_year_before() {
    let p = parse(
        "Fatura do cartão\nVencimento 05/01/2027\n20/12 PRESENTE 100,00\n02/01 PADARIA 10,00",
    );
    assert_eq!(p.rows[0].date.to_string(), "2026-12-20");
    assert_eq!(p.rows[1].date.to_string(), "2027-01-02");
}
