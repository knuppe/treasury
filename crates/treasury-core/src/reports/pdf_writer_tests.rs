use super::*;

#[test]
fn encodes_portuguese_and_spanish_in_winansi() {
    assert_eq!(encode("ção"), vec![0xE7, 0xE3, b'o']);
    assert_eq!(encode("¿Año?"), vec![0xBF, b'A', 0xF1, b'o', b'?']);
    assert_eq!(
        encode("\u{2212}R$ 1\u{202F}000 €"),
        b"\x96R$ 1 000 \x80".to_vec()
    );
    assert_eq!(encode("日"), b"?".to_vec());
}

#[test]
fn widths_wrap_and_fit() {
    assert!((text_width("AAAA", 10.0, Font::Regular) - 26.68).abs() < 0.01);
    assert_eq!(
        text_width("é", 10.0, Font::Regular),
        text_width("e", 10.0, Font::Regular)
    );
    let lines = wrap("um dois três quatro cinco seis", 60.0, 10.0, Font::Regular);
    assert!(lines.len() > 1);
    assert!(
        lines
            .iter()
            .all(|l| text_width(l, 10.0, Font::Regular) <= 60.0)
    );
    let f = fit(
        "Alimentação e bebidas fora de casa",
        80.0,
        10.0,
        Font::Regular,
    );
    assert!(f.ends_with('…') && text_width(&f, 10.0, Font::Regular) <= 80.0);
}

#[test]
fn a_document_is_a_valid_pdf_that_lopdf_reads() {
    let mut d = Document {
        title: "Relatório (teste)".into(),
        ..Default::default()
    };
    let p = d.new_page();
    p.text(
        40.0,
        60.0,
        18.0,
        Font::Bold,
        Rgb(10, 20, 30),
        "Relatório de outubro",
    );
    p.rect(40.0, 80.0, 100.0, 10.0, Rgb(200, 100, 50));
    p.polyline(
        &[(40.0, 200.0), (100.0, 150.0), (160.0, 180.0)],
        1.5,
        Rgb(0, 0, 0),
    );
    d.new_page()
        .text(40.0, 60.0, 10.0, Font::Regular, Rgb(0, 0, 0), "Página 2");
    let bytes = d.to_bytes();
    let doc = lopdf::Document::load_mem(&bytes).expect("valid PDF");
    assert_eq!(doc.get_pages().len(), 2);
    let text = doc.extract_text(&[1]).expect("text");
    assert!(text.contains("Relat"), "{text}");
}
