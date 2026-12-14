use super::*;

fn line(text: &str, y: f32, x: f32) -> OcrLine {
    OcrLine {
        text: text.into(),
        conf: 0.9,
        x,
        y,
        w: 0.3,
        h: 0.02,
        ..Default::default()
    }
}

#[test]
fn joins_boxes_in_rows_top_down() {
    let t = from_lines(
        OcrEngine::Vision,
        &[
            line("Valor", 0.5, 0.1),
            line("R$ 50,00", 0.5, 0.6),
            line("Comprovante", 0.9, 0.1),
            line("", 0.2, 0.1),
        ],
        1.0,
    );
    assert_eq!(t.rows, vec!["Comprovante", "Valor  R$ 50,00"]);
    assert_eq!(t.engine, Some(OcrEngine::Vision));
    assert!((t.confidence - 0.9).abs() < 1e-6);
    assert_eq!(t.text(), "Comprovante\nValor  R$ 50,00");
    let empty = from_lines(OcrEngine::Vision, &[], 1.0);
    assert!(empty.is_empty() && empty.engine.is_none());
}
