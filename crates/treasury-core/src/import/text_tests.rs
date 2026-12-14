use super::*;

#[test]
fn detects_utf8_latin1_and_bom() {
    let latin1 = b"PADARIA S\xc3O JO\xc3O"; // "SÃO JOÃO" in Windows-1252
    let d = decode_auto(latin1, None);
    assert_eq!(d.encoding, "windows-1252");
    assert_eq!(d.text, "PADARIA SÃO JOÃO");
    let d = decode_auto(latin1, Some("8859-1"));
    assert_eq!(d.encoding, "iso-8859-1");
    assert_eq!(d.text, "PADARIA SÃO JOÃO");

    let d = decode_auto("Ação".as_bytes(), Some("1252"));
    assert_eq!(d.encoding, "utf-8", "valid UTF-8 beats the header");
    assert_eq!(d.text, "Ação");

    let d = decode_auto(b"\xEF\xBB\xBFData;Valor", None);
    assert_eq!(d.text, "Data;Valor");
    assert_eq!(d.encoding, "utf-8");

    let d = decode_with(b"caf\xe9", "latin1").unwrap();
    assert_eq!(d.text, "café");
    assert!(decode_with(b"x", "klingon").is_err());
}

#[test]
fn folds_and_compares() {
    assert_eq!(fold("PAG*Padaria São João  12"), "pag padaria sao joao 12");
    assert_eq!(fold_keep_punct("Pix ENVIADO: Joã"), "pix enviado: joa");
    assert!(very_similar("UBER *TRIP 123456789", "Uber Trip"));
    assert!(very_similar("PADARIA SAO JOAO", "PADARIA S JOAO LTDA"));
    assert!(!very_similar("NETFLIX", "SPOTIFY"));
    assert!(very_similar(
        "Compra no débito - NETFLIX.COM",
        "Netflix.com assinatura"
    ));
    assert!(!very_similar(
        "Compra no débito - PADARIA",
        "Compra no débito - FARMACIA"
    ));
    assert!(similarity("", "x") == 0.0);
}
