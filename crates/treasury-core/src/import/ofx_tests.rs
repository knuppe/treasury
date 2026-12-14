use super::*;

#[test]
fn dates_with_timezone_and_variants() {
    let d = |s| parse_date(s).map(|d| d.to_string());
    assert_eq!(d("20261014120000[-3:BRT]").as_deref(), Some("2026-10-14"));
    assert_eq!(d("20261014230000[-03:EST]").as_deref(), Some("2026-10-14"));
    assert_eq!(d("20261014000000.000[-3]").as_deref(), Some("2026-10-14"));
    assert_eq!(d("20261014").as_deref(), Some("2026-10-14"));
    assert_eq!(d(" 20261014100000 ").as_deref(), Some("2026-10-14"));
    assert_eq!(d("2026-10-14").as_deref(), Some("2026-10-14"));
    assert_eq!(d("14/10/2026").as_deref(), Some("2026-10-14"));
    assert_eq!(d("20261341"), None);
    assert_eq!(d("lixo"), None);
}

#[test]
fn amounts_with_dot_or_comma() {
    assert_eq!(parse_amount("-123.45", "BRL").unwrap(), -12345);
    assert_eq!(parse_amount("-123,45", "BRL").unwrap(), -12345);
    assert_eq!(parse_amount("+50.5", "BRL").unwrap(), 5050);
    assert_eq!(parse_amount("1500", "BRL").unwrap(), 150000);
    assert_eq!(parse_amount("-12.3400", "BRL").unwrap(), -1234);
    assert_eq!(parse_amount("-1.234,56", "BRL").unwrap(), -123456);
    assert_eq!(parse_amount("1,234.56", "BRL").unwrap(), 123456);
    assert_eq!(parse_amount("1.234.567", "BRL").unwrap(), 123456700);
    assert_eq!(parse_amount("50,00-", "BRL").unwrap(), -5000);
    assert!(
        parse_amount("-1.234", "BRL").is_err(),
        "3 significant digits"
    );
    assert!(parse_amount("abc", "BRL").is_err());
}

#[test]
fn tree_tolerates_sgml_quirks() {
    let body = "<OFX><BANKTRANLIST><STMTTRN><TRNTYPE>DEBIT<MEMO><TRNAMT>-1.00<FITID>a\
                <STMTTRN><TRNTYPE>CREDIT<TRNAMT>2,00<FITID>b<PAYEE>Fulano &amp; Cia</BANKTRANLIST></OFX>";
    let doc = parse(body).unwrap();
    let t = &doc.statements[0].txns;
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].fitid.as_deref(), Some("a"));
    assert_eq!(
        t[0].memo, None,
        "an empty MEMO does not swallow its siblings"
    );
    assert_eq!(t[1].amount_raw.as_deref(), Some("2,00"));
    assert_eq!(t[1].payee.as_deref(), Some("Fulano & Cia"));
}

#[test]
fn header_and_charset() {
    let raw = b"OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:102\r\nENCODING:USASCII\r\nCHARSET:1252\r\n\r\n<OFX></OFX>";
    assert_eq!(declared_charset(raw).as_deref(), Some("windows-1252"));
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?><?OFX OFXHEADER="200" VERSION="211"?><OFX></OFX>"#;
    assert_eq!(declared_charset(xml).as_deref(), Some("utf-8"));
    let doc_head = parse_header(
        r#"<?xml version="1.0" encoding="UTF-8"?><?OFX OFXHEADER="200" VERSION="211"?>"#,
    );
    assert_eq!(doc_head.get("VERSION").map(String::as_str), Some("211"));
    assert!(looks_like_ofx(raw));
    assert!(looks_like_ofx(xml));
    assert!(!looks_like_ofx(b"Data,Valor\n01/10/2026,1.00"));
}
