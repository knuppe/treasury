use super::*;

#[test]
fn card_payee_strips_only_known_acquirers() {
    assert_eq!(card_payee("IFD*LOJA CIDADE BRA"), "LOJA CIDADE");
    assert_eq!(card_payee("PAG*PADARIA VILA"), "PADARIA VILA");
    assert_eq!(card_payee("CAPPTA *RESTAURANTE MAR BR"), "RESTAURANTE MAR");
    // The merchant itself before the asterisk.
    assert_eq!(card_payee("UBER *TRIP"), "UBER *TRIP");
    assert_eq!(card_payee("Depósito transferido"), "");
}

#[test]
fn detects_delimiters() {
    assert_eq!(
        detect_delimiter(
            "Data;Descrição;Valor\n01/10/2026;Padaria, centro;-12,50\n02/10/2026;Mercado;-1.234,56\n"
        ),
        b';'
    );
    assert_eq!(
        detect_delimiter(
            "date,title,amount\n2026-10-01,Padaria,12.50\n2026-10-02,\"Loja; X\",3.00\n"
        ),
        b','
    );
    assert_eq!(detect_delimiter("a\tb\tc\n1\t2\t3\n"), b'\t');
}

#[test]
fn layout_skips_preamble() {
    let t = "Extrato Conta Corrente\nConta ;12345678\nPeríodo ;01/09/2026 a 30/09/2026\n\nData Lançamento;Histórico;Descrição;Valor;Saldo\n01/09/2026;Pix enviado;Fulano;-50,00;1.184,56\n";
    let l = detect_layout(t, b';').unwrap();
    assert_eq!(l.skip_rows, 4);
    assert!(l.has_header);
    assert_eq!(l.headers[0], "Data Lançamento");
    let l = detect_layout("01/10/2026;Padaria;-1,00\n02/10/2026;X;2,00\n", b';').unwrap();
    assert!(!l.has_header);
    assert_eq!(l.headers, vec!["Coluna 1", "Coluna 2", "Coluna 3"]);
}

#[test]
fn columns_by_name_index_and_join() {
    let h: Vec<String> = ["Data", "Histórico", "Descrição", "Valor (R$)"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(resolve_columns("descricao", Some(&h)).unwrap(), vec![2]);
    assert_eq!(resolve_columns("VALOR (R$)", Some(&h)).unwrap(), vec![3]);
    assert_eq!(resolve_columns("0", Some(&h)).unwrap(), vec![0]);
    assert_eq!(
        resolve_columns("Histórico+Descrição", Some(&h)).unwrap(),
        vec![1, 2]
    );
    assert!(resolve_columns("Nada", Some(&h)).is_err());
    assert!(resolve_columns("Nada", None).is_err());
}

#[test]
fn dates_and_amounts() {
    assert_eq!(
        parse_date("01/10/2026 14:33", "%d/%m/%Y").map(|d| d.to_string()),
        Some("2026-10-01".into())
    );
    assert_eq!(
        parse_date("01/10/26", "%d/%m/%Y|%d/%m/%y").map(|d| d.to_string()),
        Some("2026-10-01".into())
    );
    assert_eq!(
        parse_date("2026-10-01", "%d/%m/%Y").map(|d| d.to_string()),
        Some("2026-10-01".into())
    );
    assert_eq!(parse_date("31/02/2026", "%d/%m/%Y"), None);
    assert_eq!(
        parse_cell_amount("-1.234,56", true, "BRL").unwrap(),
        -123456
    );
    assert_eq!(parse_cell_amount("R$ 10,00", true, "BRL").unwrap(), 1000);
    assert_eq!(parse_cell_amount("1,234.56", false, "BRL").unwrap(), 123456);
    assert_eq!(parse_cell_amount("-12.5", false, "BRL").unwrap(), -1250);
    assert_eq!(parse_cell_amount("45", false, "BRL").unwrap(), 4500);
    assert!(parse_cell_amount("1.234", false, "BRL").is_err());
}

#[test]
fn debit_credit_columns_and_invert() {
    let t = "Data;Desc;Débito;Crédito\n01/10/2026;Padaria;12,50;\n02/10/2026;Salário;;5.000,00\n03/10/2026;Vazio;;\n";
    let mut m = mapping(
        None,
        ("Data", "%d/%m/%Y"),
        None,
        Some(("Débito", "Crédito")),
        "Desc",
        None,
        true,
        false,
    );
    let p = parse(t, &m, "BRL").unwrap();
    assert_eq!(p.delimiter, b';');
    let amounts: Vec<Option<i64>> = p.rows.iter().map(|r| r.amount).collect();
    assert_eq!(amounts, vec![Some(-1250), Some(500000), None]);
    assert!(p.rows[2].error.is_some());
    m.invert_sign = true;
    let p = parse(t, &m, "BRL").unwrap();
    assert_eq!(p.rows[0].amount, Some(1250));
}

#[test]
fn preset_suggestion_by_header() {
    let h = |s: &str| s.split(',').map(str::to_string).collect::<Vec<_>>();
    assert_eq!(
        suggest_preset(&h("Data,Valor,Identificador,Descrição")).as_deref(),
        Some("nubank_conta")
    );
    assert_eq!(
        suggest_preset(&h("date,title,amount")).as_deref(),
        Some("nubank_cartao")
    );
    assert_eq!(
        suggest_preset(&h("Data Lançamento,Histórico,Descrição,Valor,Saldo")).as_deref(),
        Some("inter")
    );
    assert_eq!(
        suggest_preset(&h(
            "Data Lançamento,Data Contábil,Título,Descrição,Entrada(R$),Saída(R$),Saldo do Dia(R$)"
        ))
        .as_deref(),
        Some("c6")
    );
    assert_eq!(suggest_preset(&h("foo,bar")), None);
    assert!(preset("generico").is_ok());
    assert!(preset("nao_existe").is_err());
}

#[test]
fn guesses_us_and_european_bank_csvs() {
    let h = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let r = |v: &[&[&str]]| {
        v.iter()
            .map(|row| row.iter().map(|s| s.to_string()).collect())
            .collect::<Vec<Vec<String>>>()
    };
    // Made-up US bank: month before day, decimal point, balance after the amount.
    let m = guess_mapping(
        &h(&["Posting Date", "Description", "Amount", "Type", "Balance"]),
        &r(&[
            &[
                "10/03/2026",
                "COFFEE SHOP EXAMPLE",
                "-4.50",
                "DEBIT",
                "1,234.56",
            ],
            &[
                "10/15/2026",
                "PAYROLL EXAMPLE INC",
                "2,500.00",
                "CREDIT",
                "3,730.06",
            ],
        ]),
        true,
        false,
    )
    .unwrap();
    assert_eq!(m.date_column, "0");
    assert_eq!(m.date_format, "%m/%d/%Y");
    assert_eq!(m.amount_column.as_deref(), Some("2"));
    assert_eq!(m.description_column, "1");
    assert!(!m.decimal_comma);
    // Ambiguous (days up to 12): the country default decides.
    let amb = r(&[&["03/04/2026", "X", "1.00"]]);
    assert_eq!(
        guess_mapping(&h(&["Date", "Memo", "Amount"]), &amb, false, false)
            .unwrap()
            .date_format,
        "%d/%m/%Y"
    );
    // Made-up European bank: debit and credit separate, decimal comma.
    let m = guess_mapping(
        &h(&["Fecha", "Concepto", "Debe", "Haber", "Saldo"]),
        &r(&[
            &[
                "15/10/2026",
                "SUPERMERCADO EJEMPLO",
                "23,40",
                "",
                "1.200,00",
            ],
            &["16/10/2026", "NOMINA EJEMPLO", "", "1.850,00", "3.050,00"],
        ]),
        false,
        true,
    )
    .unwrap();
    assert_eq!(m.date_format, "%d/%m/%Y");
    assert_eq!(m.debit_column.as_deref(), Some("2"));
    assert_eq!(m.credit_column.as_deref(), Some("3"));
    assert!(m.decimal_comma);
    assert_eq!(
        guess_date_format(&["2026-10-01"], true).as_deref(),
        Some("%Y-%m-%d")
    );
    assert_eq!(
        parse_cell_amount("1,234.56", false, "USD").unwrap(),
        123_456
    );
}
