use super::*;
use rust_decimal_macros::dec;

pub const SAMPLE: &str = "NOTA DE NEGOCIAÇÃO\n\
    Nr. nota Folha Data pregão\n\
    123456 1 13/10/2026\n\
    Corretora Exemplo CTVM S.A.\n\
    Negócios realizados\n\
    Q Negociação C/V Tipo mercado Prazo Especificação do título Obs. (*) Quantidade Preço / Ajuste Valor Operação / Ajuste D/C\n\
    1-BOVESPA C VISTA PETROBRAS PN N2 100 28,50 2.850,00 D\n\
    1-BOVESPA C FRACIONARIO ITAUSA PN N1 7 10,00 70,00 D\n\
    1-BOVESPA V VISTA FII HGLG PAX HGLG11 CI # 10 160,00 1.600,00 C\n\
    Resumo dos Negócios\n\
    Taxa de liquidação 0,95 D\n\
    Taxa de Registro 0,00 D\n\
    Emolumentos 0,23 D\n\
    Taxa Operacional 0,00 D\n\
    Impostos 0,00 D\n\
    I.R.R.F. s/ operações, base R$ 1.600,00 0,08\n\
    Outras 0,00 D\n\
    Líquido para 15/10/2026 1.321,26 D\n";

#[test]
fn parses_sinacor_lines_fees_and_header() {
    let notes = parse_text(SAMPLE);
    assert_eq!(notes.len(), 1);
    let n = &notes[0];
    assert_eq!(n.number.as_deref(), Some("123456"));
    assert_eq!(n.date, NaiveDate::from_ymd_opt(2026, 10, 13));
    assert_eq!(n.lines.len(), 3);
    assert_eq!(n.lines[0].spec, "PETROBRAS PN N2");
    assert_eq!(n.lines[0].side, TradeSide::Buy);
    assert_eq!(
        (n.lines[0].quantity, n.lines[0].price),
        (dec!(100), dec!(28.50))
    );
    assert_eq!(n.lines[1].market, "FRACIONARIO");
    assert_eq!(n.lines[2].side, TradeSide::Sell);
    assert_eq!(n.lines[2].obs.as_deref(), Some("#"));
    assert_eq!(n.lines[2].spec, "FII HGLG PAX HGLG11 CI");
    assert_eq!(n.fees.settlement, dec!(0.95));
    assert_eq!(n.fees.emoluments, dec!(0.23));
    assert_eq!(
        n.fees.irrf,
        dec!(0.08),
        "IRRF is the last value on the line, not the base"
    );
    assert_eq!(n.fees.costs(), dec!(1.18));
    assert_eq!(n.net, Some(dec!(-1321.26)));
    assert!(n.warnings.is_empty(), "{:?}", n.warnings);
}

#[test]
fn joins_continuation_pages_and_splits_notes() {
    let page2 = SAMPLE
        .replace("123456", "123457")
        .replace("13/10/2026", "14/10/2026");
    let first_page_only = "NOTA DE NEGOCIACAO\nNr. nota Folha Data pregão\n999 1 01/10/2026\n\
        1-BOVESPA C VISTA VALE ON NM 10 60,00 600,00 D\nCONTINUA...\n";
    let last_page = "NOTA DE NEGOCIACAO\nNr. nota Folha Data pregão\n999 2 01/10/2026\n\
        1-BOVESPA C VISTA WEG ON NM 5 40,00 200,00 D\nTaxa de liquidação 0,22 D\nEmolumentos 0,04 D\n";
    let text = format!("{SAMPLE}\n{page2}\n{first_page_only}\n{last_page}");
    let notes = parse_text(&text);
    assert_eq!(notes.len(), 3);
    let n = notes
        .iter()
        .find(|n| n.number.as_deref() == Some("999"))
        .unwrap();
    assert_eq!(n.lines.len(), 2);
    assert_eq!(n.fees.costs(), dec!(0.26));
}

#[test]
fn day_trade_obs_and_mismatch_warning() {
    let text = "NOTA DE NEGOCIACAO\nData pregão 02/10/2026\nNr. nota 55\n\
        1-BOVESPA C VISTA BRADESCO PN N1 D 100 15,00 1.500,00 D\n\
        1-BOVESPA V VISTA BRADESCO PN N1 D 100 15,50 1.560,00 C\n";
    let n = &parse_text(text)[0];
    assert_eq!(n.lines[0].obs.as_deref(), Some("D"));
    assert_eq!(n.lines[0].spec, "BRADESCO PN N1");
    assert_eq!(n.warnings.len(), 1, "{:?}", n.warnings);
}
