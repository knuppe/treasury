//! Invented receipts, written as the OCR would return them (with its typical errors).

use super::*;

/// One box per line, from top to bottom.
fn ocr(rows: &[&str]) -> Vec<OcrLine> {
    let n = rows.len() as f32;
    rows.iter()
        .enumerate()
        .map(|(i, t)| OcrLine {
            text: t.to_string(),
            conf: 0.9,
            x: 0.05,
            y: 1.0 - (i as f32 + 1.0) / (n + 1.0),
            w: 0.9,
            h: 0.6 / (n + 1.0),
            tl: None,
            tr: None,
        })
        .collect()
}

#[test]
fn brazil_nfce_with_two_line_items_is_checked_by_item_count() {
    let r = read(
        &ocr(&[
            "MERCADO DO BAIRRO LTDA",
            "CNPJ: 00.000.000/0001-00",
            "DANFE NFC-e - Documento Auxiliar da Nota Fiscal de Consumidor Eletrônica",
            "001 7891234567895 ARROZ TIPO 1 5KG",
            "1 UN X 24,90  24,90",
            "002 2000123000000 BANANA PRATA KG",
            "0,734 KG X 6,99  5,13",
            "003 7890000000017 DETERGENTE 500ML  2,49G",
            "QTD. TOTAL DE ITENS  3",
            "VALOR TOTAL R$  32,52",
            "VALOR A PAGAR R$  32,52",
            "Cartão de Débito  32,52",
        ]),
        "BR",
        0.5,
    );
    let totals: Vec<i64> = r.items.iter().map(|i| i.total).collect();
    assert_eq!(totals, vec![2490, 513, 249]);
    assert_eq!(r.items[1].description, "BANANA PRATA KG");
    assert_eq!(r.items[1].quantity.as_deref(), Some("0.734"));
    assert_eq!(r.items[1].line_checked, Some(true));
    assert_eq!(r.total, Some(3252));
    assert_eq!(r.printed_count, Some(3));
    assert_eq!(r.tier, Tier::Checked);
}

#[test]
fn ocr_mistakes_in_values_are_fixed() {
    // Dot in place of the comma, "O" in place of the zero, tax-rate letter stuck on.
    let r = read(
        &ocr(&[
            "C 6% PAO DE FORMA  2.15",
            "E 23% SUMO LARANJA 1L  1,5O",
            "C 6% QUEIJO FLAMENGO  U,35",
            "Total  4,00",
        ]),
        "PT",
        0.5,
    );
    let totals: Vec<i64> = r.items.iter().map(|i| i.total).collect();
    assert_eq!(totals, vec![215, 150, 35]);
    assert_eq!(r.tier, Tier::Balanced);
}

#[test]
fn weight_line_after_item_and_total_after_savings() {
    let r = read(
        &ocr(&[
            "C 6% TOMATE C/ RAMA KG  0,54",
            "0,342 X 1,59",
            "C 6% * OVOS L 6UNID",
            "2 X 0,94  1,88",
            "Total  2,42",
            "Poupança Imediata  0,30",
            "Total  2,12",
        ]),
        "PT",
        0.5,
    );
    assert_eq!(r.items.len(), 2);
    assert_eq!(r.items[0].quantity.as_deref(), Some("0.342"));
    assert_eq!(r.items[1].description, "C 6% * OVOS L 6UNID");
    assert_eq!(r.discount, 30);
    assert_eq!(r.total, Some(212));
    assert_eq!(r.tier, Tier::Balanced);
}

#[test]
fn uk_receipt_with_tax_letters_and_card_payment() {
    let r = read(
        &ocr(&[
            "TESTCO STORES",
            "OAT BISCUITS  £1.50V",
            "MILK 2 PINT  £1.20D",
            "BANANAS",
            "0.605 kg @ 0.76/kg  £O.46D",
            "TOTAL  £3.16",
            "CARD  £3.16",
            "No. ITEMS SOLD 3",
        ]),
        "GB",
        0.5,
    );
    let totals: Vec<i64> = r.items.iter().map(|i| i.total).collect();
    assert_eq!(totals, vec![150, 120, 46]);
    assert_eq!(r.items[2].description, "BANANAS");
    assert_eq!(r.tier, Tier::Checked);
}

#[test]
fn argentina_quantity_line_before_the_item() {
    let r = read(
        &ocr(&[
            "SUPERMERCADO EJEMPLO S.A.",
            "2,000 x 1.250,00",
            "YERBA MATE 1KG (21.0)  2.500,00",
            "GALLETITAS X3 (21.0)  $ 1700.00",
            "TOTAL  $ 4.200,00",
        ]),
        "AR",
        0.5,
    );
    assert_eq!(r.items.len(), 2);
    assert_eq!(r.items[0].quantity.as_deref(), Some("2"));
    assert_eq!(r.items[0].line_checked, Some(true));
    assert_eq!(r.items[1].total, 170_000);
    assert_eq!(r.tier, Tier::Balanced);
}

#[test]
fn chile_pesos_without_cents() {
    let r = read(
        &ocr(&[
            "PAN MARRAQUETA  $1.990",
            "LECHE ENTERA 1L  $1.250",
            "TOTAL  $3.240",
        ]),
        "CL",
        0.5,
    );
    assert_eq!(r.total, Some(324_000));
    assert_eq!(r.tier, Tier::Balanced);
}

#[test]
fn missing_line_leaves_the_receipt_unbalanced() {
    let r = read(
        &ocr(&["ARROZ 5KG  24,90", "FEIJAO 1KG  8,49", "TOTAL R$  41,38"]),
        "BR",
        0.5,
    );
    assert_eq!(r.items_sum, 3339);
    assert_eq!(r.tier, Tier::Unbalanced);
}

#[test]
fn tilted_photo_rows_are_rebuilt() {
    // Tilted photo: the description and the value of the same line come out at different heights.
    let slope = 0.08_f32;
    let mut lines = vec![];
    for (i, (d, v)) in [
        ("CAFE 500G", "15,90"),
        ("ACUCAR 1KG", "4,99"),
        ("TOTAL", "20,89"),
    ]
    .iter()
    .enumerate()
    {
        let y = 0.8 - i as f32 * 0.1;
        let corners = |x0: f32, w: f32, y0: f32| {
            (Some([x0, y0 + 0.02]), Some([x0 + w, y0 + 0.02 + w * slope]))
        };
        let (tl, tr) = corners(0.05, 0.4, y);
        lines.push(OcrLine {
            text: d.to_string(),
            conf: 0.9,
            x: 0.05,
            y,
            w: 0.4,
            h: 0.02,
            tl,
            tr,
        });
        let vy = y + 0.55 * slope;
        let (tl, tr) = corners(0.7, 0.2, vy);
        lines.push(OcrLine {
            text: v.to_string(),
            conf: 0.9,
            x: 0.7,
            y: vy,
            w: 0.2,
            h: 0.02,
            tl,
            tr,
        });
    }
    let r = read(&lines, "BR", 1.0);
    assert_eq!(r.total, Some(2089));
    assert_eq!(r.tier, Tier::Balanced);
}

/// Private test bench (docs/ocr-receipts.md §12): `TREASURY_OCR_BENCH` points to the
/// output of an engine (`vision_ocr` JSON), with the answer key next to each photo. None of it
/// stays in the repository.
#[test]
#[ignore]
fn private_bench() {
    let Ok(path) = std::env::var("TREASURY_OCR_BENCH") else {
        return;
    };
    let data: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let money = |v: &serde_json::Value, cc: &str| -> Option<i64> {
        let s = v.as_str()?;
        let d = if cc == "CL" {
            to_decimal(s, "CL")
        } else if s.rfind(',') > s.rfind('.') {
            to_decimal(s, "BR")
        } else {
            to_decimal(s, "US")
        }?;
        Some(cents(d))
    };
    let (mut n, mut ok, mut bal, mut bal_ok, mut chk, mut chk_ok) = (0, 0, 0, 0, 0, 0);
    for rec in &data {
        let file = rec["file"].as_str().unwrap();
        let Ok(g) = std::fs::read_to_string(format!("{file}.gabarito.json")) else {
            continue;
        };
        let g: serde_json::Value = serde_json::from_str(&g).unwrap();
        if g["legivel"] != "total" || g["total"].is_null() {
            continue;
        }
        let cc = file.split("recibos-amostras/").nth(1).unwrap()[..2].to_string();
        let lines: Vec<OcrLine> = serde_json::from_value(rec["lines"].clone()).unwrap();
        let aspect = rec["width"].as_f64().unwrap() / rec["height"].as_f64().unwrap();
        let r = read(&lines, &cc, aspect as f32);
        let good = r.total.is_some() && r.total == money(&g["total"], &cc);
        n += 1;
        ok += good as u32;
        if r.tier >= Tier::Balanced {
            bal += 1;
            bal_ok += good as u32;
        }
        if r.tier == Tier::Checked {
            chk += 1;
            chk_ok += good as u32;
        }
    }
    println!(
        "n={n} total certo {ok} | fechou {bal} ({bal_ok} certos) | conferido {chk} ({chk_ok} certos)"
    );
}

/// Brazilian NFC-e from a cooperative-style POS: one line per item ("{code} {description}
/// {qty}{unit} {unit price} {total}", no "X"), the discount on the line below with the net
/// total at the end, weighed items with the store's own code, and "you saved" after the total.
fn cooperative_nfce() -> Vec<OcrLine> {
    ocr(&[
        "COOPERATIVA DE CONSUMO EXEMPLO",
        "CNPJ 00.000.000/0001-00",
        "Documento Auxiliar da Nota Fiscal de Consumidor Eletronica",
        "01/02/26 10:00:00 LJ 00001 PDV 001 DOC 1234 OP 001",
        "EMITIDA EM CONTINGENCIA",
        "Pendente de autorizacao",
        "CODIGO DESCRICAO  QTDE UN VL UNIT VL TOTAL",
        "7891000000014 AMACIANTE FLORAL 2L  1UN  20,00  20,00",
        "DESCONTO  -25,00%  R$ -5,00  15,00",
        "7891000000021 SABAO LIQUIDO 1L  1UN  10,00  10,00",
        "117381 BOLO CASEIRO  0,480KG  40,00  19,20",
        "62395 MACA FUJI kg  0,734KG  6,99  5,13",
        "7891000000038 AGUA MINERAL 500ML  12UN  2,00  24,00",
        "96385074 BALA DE GOMA 20G  1UN  5,00  5,00",
        "789100000OO45 DETERGENTE 500ML  1UN  2,49  2,49",
        "7891000000053 SUCO DE UVA 1L  1UN  10,00  10,00",
        "DESCONTO  -10,00%  R$ 1,00  9,00",
        "7891000000069 PAO DE FORMA  1UN  3,50  3,50",
        "Qtde. Total de Itens  9",
        "Valor a Pagar R$  93,32",
        "FORMA PAGAMENTO  VALOR PAGO",
        "Cartao Debito  93,32",
        "VOCE ECONOMIZOU: R$ 6,00",
    ])
}

#[test]
fn brazil_one_line_items_with_discount_lines_are_checked() {
    let r = read(&cooperative_nfce(), "BR", 0.5);
    let totals: Vec<i64> = r.items.iter().map(|i| i.total).collect();
    assert_eq!(
        totals,
        vec![2000, 1000, 1920, 513, 2400, 500, 249, 1000, 350]
    );
    // The discount is the negative value, not the net total after it; with the minus sign
    // lost, the pair that agrees with the item above.
    assert_eq!(r.discount, 600);
    assert_eq!(r.total, Some(9332));
    assert_eq!(r.printed_count, Some(9));
    assert_eq!(r.tier, Tier::Checked);
}

#[test]
fn brazil_quantity_and_unit_without_x_are_read() {
    let r = read(&cooperative_nfce(), "BR", 0.5);
    let it = |i: usize| &r.items[i];
    assert_eq!(it(0).description, "AMACIANTE FLORAL 2L");
    assert_eq!(it(0).quantity.as_deref(), Some("1"));
    assert_eq!(it(0).unit.as_deref(), Some("UN"));
    assert_eq!(it(0).unit_price, Some(2000));
    assert_eq!(it(0).line_checked, Some(true));
    assert_eq!(it(2).description, "BOLO CASEIRO");
    assert_eq!(it(2).quantity.as_deref(), Some("0.48"));
    assert_eq!(it(2).unit.as_deref(), Some("KG"));
    assert_eq!(it(3).quantity.as_deref(), Some("0.734"));
    assert_eq!(it(3).line_checked, Some(true));
    assert_eq!(it(4).description, "AGUA MINERAL 500ML");
    assert_eq!(it(4).quantity.as_deref(), Some("12"));
    assert_eq!(it(4).unit_price, Some(200));
}

#[test]
fn item_codes_and_gtins_are_kept() {
    let r = read(&cooperative_nfce(), "BR", 0.5);
    let codes: Vec<(Option<&str>, Option<&str>)> = r
        .items
        .iter()
        .map(|i| (i.code.as_deref(), i.gtin.as_deref()))
        .collect();
    assert_eq!(
        codes,
        vec![
            (Some("7891000000014"), Some("7891000000014")),
            (Some("7891000000021"), Some("7891000000021")),
            // The store's own codes (bakery, scale): kept as codes, not GTINs.
            (Some("117381"), None),
            (Some("62395"), None),
            (Some("7891000000038"), Some("7891000000038")),
            // EAN-8.
            (Some("96385074"), Some("96385074")),
            // "O" read in place of "0": fixed, and the check digit confirms it.
            (Some("7891000000045"), Some("7891000000045")),
            // Wrong check digit: kept as a code, never as a GTIN.
            (Some("7891000000053"), None),
            (Some("7891000000069"), Some("7891000000069")),
        ]
    );
    assert_eq!(r.items[6].description, "DETERGENTE 500ML");
}

#[test]
fn a_word_is_not_taken_for_a_code() {
    let r = read(
        &ocr(&["BOLO SOSO 500G  12,00", "1000 FOLHAS  8,00", "TOTAL  20,00"]),
        "BR",
        0.5,
    );
    assert_eq!(r.items[0].code, None);
    assert_eq!(r.items[1].code.as_deref(), Some("1000"));
    assert_eq!(r.items[1].gtin, None);
    assert_eq!(r.tier, Tier::Balanced);
}

#[test]
fn discount_line_with_only_the_discount_still_works() {
    let r = read(
        &ocr(&[
            "ARROZ 5KG  24,90",
            "DESCONTO  1,90",
            "FEIJAO 1KG  8,49",
            "DESC. ITEM  -0,49",
            "TOTAL R$  31,00",
        ]),
        "BR",
        0.5,
    );
    assert_eq!(r.discount, 239);
    assert_eq!(r.tier, Tier::Balanced);
}
