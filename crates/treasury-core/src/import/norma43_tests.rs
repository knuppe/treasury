use super::*;

#[test]
fn reads_an_invented_norma43_statement() {
    let text = sample();
    assert!(looks_like(&text));
    assert!(!looks_like("Fecha;Concepto;Importe\n01/10/2026;X;1,00\n"));
    let doc = parse(&text).unwrap();
    assert_eq!(doc.statements.len(), 1);
    let s = &doc.statements[0];
    assert_eq!(s.account_id.as_deref(), Some("2222222222"));
    assert_eq!(s.currency.as_deref(), Some("EUR"));
    assert_eq!(s.ledger_balance_raw.as_deref(), Some("3303.20"));
    assert_eq!(s.date_end, NaiveDate::from_ymd_opt(2026, 10, 31));
    assert_eq!(s.txns.len(), 3);
    let t0 = &s.txns[0];
    assert_eq!(t0.amount_raw.as_deref(), Some("-23.40"));
    assert_eq!(t0.name.as_deref(), Some("COMPRA TARJ. MERCADONA VALENCIA"));
    assert_eq!(t0.date, NaiveDate::from_ymd_opt(2026, 10, 5));
    let t1 = &s.txns[1];
    assert_eq!(t1.amount_raw.as_deref(), Some("1850.00"));
    assert_eq!(t1.name.as_deref(), Some("NOMINA EMPRESA EJEMPLO"));
    // Different, stable identifiers (the same read gives the same ones).
    let t2 = &s.txns[2];
    assert_eq!(t2.name.as_deref(), Some("BIZUM ENVIADO CENA"));
    assert_eq!(t2.memo, None);
    assert_ne!(t0.fitid, t2.fitid);
    assert_eq!(parse(&text).unwrap().statements[0].txns[2].fitid, t2.fitid);
}
