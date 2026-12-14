use super::*;

const FIXTURE: &str = include_str!("fixtures/caixa-extrato-periodo.ocr.txt");

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

fn assert_expected(st: &Statement) {
    let got: Vec<(NaiveDate, i64, &str)> = st
        .rows
        .iter()
        .map(|r| (r.date, r.amount, r.history.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            (d("2025-03-05"), 200_000, "CRED PIX CHAVE"),
            (d("2025-03-07"), -12_050, "PAG BOLETO"),
            (d("2025-03-07"), -7_990, "COMPRA ELO"),
            (d("2025-03-12"), -320_000, "DEBITO PRESTACAO HAB"),
        ]
    );
    assert_eq!(st.opening, Some(125_000));
    assert_eq!(st.closing, Some(-15_040));
    assert_eq!(st.total_ok, Some(true));
    assert!(st.problems.is_empty(), "{:?}", st.problems);
    // Masked CPF/CNPJ in no field.
    let all = format!("{:?}", st.rows);
    assert!(!all.contains('*') && !all.contains("123.456") && !all.contains("12.345"));
}

#[test]
fn reads_the_invented_statement() {
    assert!(looks_like(FIXTURE));
    let st = parse(FIXTURE);
    assert_expected(&st);
    assert_eq!(st.period, Some((d("2025-03-01"), d("2025-03-15"))));
    assert_eq!(st.account.as_deref(), Some("0001 / 3701.000012345678-9"));
    assert_eq!(st.closings.len(), 3);
    let pix = &st.rows[0];
    assert_eq!(pix.payee.as_deref(), Some("Fulano Beltrano Si"));
    assert_eq!(pix.doc, "011926");
    assert_eq!(st.rows[2].payee.as_deref(), Some("Loja Exemplo Ltda"));
    assert_eq!(st.rows[3].payee, None);
    // The external id does not change between reads and is different per transaction.
    let again = parse(FIXTURE);
    assert_eq!(st.rows[1].external_id(), again.rows[1].external_id());
    assert_ne!(st.rows[1].external_id(), st.rows[2].external_id());
}

#[test]
fn dirty_ocr_glued_cd_and_letter_o_in_doc() {
    let dirty = FIXTURE
        .replace("79,90 D", "79,90D")
        .replace("2.000,00 C  3.250,00 C", "2.000,00C  3.250,00C")
        .replace("004417", "OO4417")
        .replace("3.200,00 D", "3200,00 D");
    let st = parse(&dirty);
    assert_expected(&st);
    assert_eq!(st.rows[2].doc, "004417");
}

#[test]
fn a_wrong_digit_is_flagged_on_its_day() {
    let st = parse(&FIXTURE.replace("120,50 D", "126,50 D"));
    assert_eq!(st.problems.len(), 1);
    assert_eq!(st.problems[0].date, d("2025-03-07"));
    assert_eq!(st.problems[0].printed, 304_960);
    assert_eq!(st.total_ok, Some(false));
    // The transaction stays there, for the person to fix.
    assert_eq!(st.rows.len(), 4);
}

#[test]
fn two_pages_with_repeated_headers_do_not_duplicate() {
    let lines: Vec<&str> = FIXTURE.lines().collect();
    let header = &lines[..9];
    let (first, second) = lines[9..16].split_at(3);
    let footer = &lines[16..];
    let two = [header, first, footer, header, second, footer]
        .concat()
        .join("\n");
    let st = parse(&two);
    assert_expected(&st);
}

#[test]
fn running_balance_line_by_line_is_accepted() {
    let corrido = FIXTURE
        .replace(
            "07/03/2025 - 10:02:11  120333  PAG BOLETO  Empresa Ficticia S  120,50 D  3.049,60 C",
            "07/03/2025 - 10:02:11  120333  PAG BOLETO  Empresa Ficticia S  120,50 D  3.129,50 C",
        )
        .replace(
            "07/03/2025 - 00:00:00  000000  SALDO DIA  0,00 C  3.049,60 C\n",
            "",
        );
    let st = parse(&corrido);
    assert_expected(&st);
}

#[test]
fn other_documents_are_not_this_layout() {
    assert!(!looks_like(
        "Extrato de conta corrente\nSaldo anterior 10,00\nSaldo dia"
    ));
    assert!(!looks_like("Comprovante de Pix\nValor R$ 10,00"));
}
