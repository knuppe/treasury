use super::*;

fn args(name: &str, bytes: &[u8]) -> SniffArgs {
    SniffArgs {
        filename: name.into(),
        content_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    }
}

#[test]
fn recognizes_each_importer_and_leaves_the_rest_to_the_agent() {
    let ofx = sniff(&args("x.ofx", include_bytes!("fixtures/nubank_xml.ofx"))).unwrap();
    assert_eq!(
        (ofx.kind, ofx.format.as_deref()),
        (FileKind::Statement, Some("ofx"))
    );
    let csv = sniff(&args("x.csv", include_bytes!("fixtures/nubank_conta.csv"))).unwrap();
    assert_eq!(
        (csv.kind, csv.format.as_deref()),
        (FileKind::Statement, Some("csv"))
    );
    let b3 = sniff(&args(
        "n.xlsx",
        include_bytes!("b3/fixtures/negociacao.xlsx"),
    ))
    .unwrap();
    assert_eq!(b3.kind, FileKind::B3Report, "{b3:?}");
    let note = crate::import::notes::tests::pdf_with_lines(
        &crate::import::notes::tests::NOTE
            .lines()
            .collect::<Vec<_>>(),
    );
    let n = sniff(&args("nota.pdf", &note)).unwrap();
    assert_eq!(n.kind, FileKind::BrokerageNote);
    let other = crate::import::notes::tests::pdf_with_lines(&["Contrato de aluguel", "Cláusula 1"]);
    assert_eq!(
        sniff(&args("c.pdf", &other)).unwrap().kind,
        FileKind::Unknown
    );
    let txt = sniff(&args("lista.txt", b"comprar pao\nleite\n")).unwrap();
    assert_eq!(txt.kind, FileKind::Unknown);
    assert!(txt.note.is_some());
    // A note with amounts is a quick note; the same lines in a .csv are not.
    let note = sniff(&args("gastos.txt", b"12,50 padaria\n+100 venda bolo\n")).unwrap();
    assert_eq!(
        (note.kind, note.format.as_deref()),
        (FileKind::QuickNote, Some("txt"))
    );
    let mostly_text = b"comprar pao\nleite\novos\n3,00 cafe\n";
    assert_eq!(
        sniff(&args("lista.txt", mostly_text)).unwrap().kind,
        FileKind::Unknown
    );
}

#[test]
fn receipts_in_xml_and_pdf_open_the_receipt_reader() {
    let xml = sniff(&args(
        "nota.xml",
        br#"<?xml version="1.0"?><nfeProc xmlns="http://www.portalfiscal.inf.br/nfe"><NFe><infNFe Id="NFe1"></infNFe></NFe></nfeProc>"#,
    ))
    .unwrap();
    assert_eq!(
        (xml.kind, xml.format.as_deref()),
        (FileKind::Receipt, Some("xml"))
    );
    let pdf = crate::import::notes::tests::pdf_with_lines(&[
        "MERCADO BOM PRECO",
        "Documento Auxiliar da Nota Fiscal de Consumidor Eletronica",
        "NFC-e 12345",
    ]);
    let r = sniff(&args("cupom.pdf", &pdf)).unwrap();
    assert_eq!(r.kind, FileKind::Receipt, "{r:?}");
}

#[test]
fn images_go_to_the_agent() {
    let png = sniff(&args("recibo.png", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")).unwrap();
    assert_eq!(
        (png.kind, png.format.as_deref()),
        (FileKind::Image, Some("png"))
    );
    let jpg = sniff(&args("foto.JPG", &[0xFF, 0xD8, 0xFF, 0xE0, 0, 16])).unwrap();
    assert_eq!(jpg.kind, FileKind::Image);
    let heic = sniff(&args("IMG_0001.HEIC", b"\0\0\0\x18ftypheic\0\0\0\0")).unwrap();
    assert_eq!(heic.format.as_deref(), Some("heic"));
    // By content, not by extension.
    let fake = sniff(&args("x.png", b"data,valor\n2026-10-01,10\n")).unwrap();
    assert_ne!(fake.kind, FileKind::Image);
}
