//! The AI's answer and the receipt's date and store (made-up data).

use super::*;

#[test]
fn ai_json_goes_through_the_same_checks() {
    let text = "Aqui está:\n```json\n{\"store_name\": \"Mercado Exemplo\", \"date\": \"2026-10-20\", \
        \"items\": [{\"description\": \"ARROZ 5KG\", \"quantity\": \"1\", \"unit_price\": 24.9, \"total\": 24.9}, \
        {\"description\": \"BANANA KG\", \"quantity\": 0.734, \"total\": 5.13}, \
        {\"description\": \"DESCONTO\", \"total\": -1.0}], \"total\": 29.03, \"item_count\": 2}\n```";
    let (r, m) = from_ai_json(text).unwrap();
    assert_eq!(r.items.len(), 2);
    assert_eq!(r.discount, 100);
    assert_eq!(r.total, Some(2903));
    assert_eq!(r.tier, Tier::Checked);
    assert_eq!(m.date, "2026-10-20");
    assert_eq!(m.store_name.as_deref(), Some("Mercado Exemplo"));
    assert_eq!(m.items[1].quantity.as_deref(), Some("0.734"));
    assert_eq!(m.paid, Some(2903));
    assert_eq!(m.from_photo, Some(true));
    // A sum that does not add up stays unchecked.
    let (r, _) =
        from_ai_json(r#"{"items": [{"description": "PAO", "total": 5}], "total": 9}"#).unwrap();
    assert_eq!(r.tier, Tier::Unbalanced);
    assert!(from_ai_json("não consegui ler").is_none());
}

#[test]
fn date_and_store_from_the_rows() {
    let rows: Vec<String> = [
        "MERCADO DO BAIRRO",
        "CNPJ: 00.000.000/0001-00",
        "Emissão: 21/10/2026 18:13:33",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(find_date(&rows, "BR").as_deref(), Some("2026-10-21"));
    assert_eq!(find_store(&rows).as_deref(), Some("MERCADO DO BAIRRO"));
    // US: month before day.
    let us = vec!["10/21/26 7:05 PM".to_string()];
    assert_eq!(find_date(&us, "US").as_deref(), Some("2026-10-21"));
    assert_eq!(find_date(&["sem data".to_string()], "BR"), None);
}

#[test]
fn offline_qr_total_checks_the_reading() {
    let mut r = LinesReading {
        items: vec![],
        discount: 100,
        total: Some(1990),
        items_sum: 2000,
        tier: Tier::Unbalanced,
        printed_count: None,
        tax: None,
        subtotal: None,
        rows: vec![],
    };
    // The OCR misread the printed total (19,90 for 19,00); the QR says 19,00.
    apply_qr_total(&mut r, 1900);
    assert_eq!(r.total, Some(1900));
    assert_eq!(r.tier, Tier::Checked);
    // Items that do not add up to the QR total stay unbalanced.
    r.items_sum = 2500;
    apply_qr_total(&mut r, 1900);
    assert_eq!(r.tier, Tier::Unbalanced);
}

#[test]
fn contingency_is_warned_by_the_key_or_the_printed_text() {
    let rows = vec!["EMITIDA EM CONTINGENCIA".to_string()];
    assert!(contingency_warning(None, &rows).is_some());
    assert!(contingency_warning(None, &["MERCADO".to_string()]).is_none());
}
