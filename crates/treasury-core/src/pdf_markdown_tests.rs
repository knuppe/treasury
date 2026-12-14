use super::*;

fn g(x: f64, y: f64, s: &str) -> Vec<Glyph> {
    // One character per letter, 5 points each, font 10.
    s.chars()
        .enumerate()
        .map(|(i, c)| Glyph {
            x: x + i as f64 * 5.0,
            y,
            end: x + i as f64 * 5.0 + 5.0,
            size: 10.0,
            text: c.to_string(),
        })
        .collect()
}

#[test]
fn columns_become_a_table_and_text_stays_whole() {
    let mut glyphs = vec![];
    glyphs.extend(g(10.0, 10.0, "Banco Exemplo"));
    for (i, (d, desc, v)) in [
        ("Data", "Descrição", "Valor"),
        ("01/10", "PADARIA BOM PAO", "-23,90"),
        ("02/10", "PIX RECEBIDO", "1.250,00"),
        ("03/10", "LUZ", "-187,44"),
    ]
    .iter()
    .enumerate()
    {
        let y = 40.0 + i as f64 * 12.0;
        glyphs.extend(g(10.0, y, d));
        glyphs.extend(g(80.0, y, desc));
        glyphs.extend(g(200.0, y, v));
    }
    // Adjustment space inside a word (kerning) does not break the cell.
    let mut kern = g(10.0, 100.0, "Saldo");
    for k in kern.iter_mut().skip(1) {
        k.x += 1.5;
        k.end += 1.5;
    }
    glyphs.extend(kern);
    let lines = lines_of(glyphs);
    let refs: Vec<&Line> = lines.iter().collect();
    let md = page_markdown(&refs, 10.0);
    assert!(md.contains("| Data | Descrição | Valor |"), "{md}");
    assert!(md.contains("| 02/10 | PIX RECEBIDO | 1.250,00 |"), "{md}");
    assert!(md.contains("Banco Exemplo"));
    assert!(md.contains("Saldo"), "{md}");
    let all: String = refs.iter().map(|l| l.text()).collect();
    assert_eq!(fingerprint(&md), fingerprint(&all));
}

#[test]
fn page_numbers_and_repeated_headers_leave() {
    assert!(page_number("Página 3 de 10"));
    assert!(page_number("3/10"));
    assert!(page_number("- 2 -"));
    assert!(!page_number("Total 3"));
    let page = |n: usize| {
        let mut v = vec![];
        v.extend(g(10.0, 5.0, "Fundo Exemplo · Extrato"));
        v.extend(g(10.0, 300.0, &format!("Linha de conteudo {n}")));
        v.extend(g(10.0, 800.0, &format!("{n}")));
        lines_of(v)
    };
    let pages = vec![page(1), page(2), page(3)];
    let drop = running_lines(&pages, &[842.0; 3]);
    assert_eq!(drop[0], [false, false, true]);
    assert_eq!(drop[1], [true, false, true]);
    assert_eq!(drop[2], [true, false, true]);
}
