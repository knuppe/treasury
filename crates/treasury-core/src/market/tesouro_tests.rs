use super::*;
use chrono::Datelike;
use rust_decimal_macros::dec;

#[test]
fn parses_csv() {
    let csv = "Tipo Titulo;Data Vencimento;Data Base;Taxa Compra Manha;Taxa Venda Manha;PU Compra Manha;PU Venda Manha;PU Base Manha\n\
               Tesouro IPCA+;15/05/2035;13/10/2026;7,10;7,22;2.512,40;2.498,77;2.498,77\n\
               Tesouro IPCA+;15/05/2035;10/10/2026;7,12;7,24;2.508,00;2.494,10;2.494,10\n\
               Tesouro Selic;01/03/2031;13/10/2026;0,09;0,10;20001,60;19982,63;19982,63\n\
               Tesouro IPCA+;15/05/2035;01/01/2020;3,00;3,10;1.000,00;990,00;990,00\n";
    let p = parse(csv, dmy("01/01/2026").unwrap());
    let ipca = &p[&(normalize_title("Tesouro IPCA+"), dmy("15/05/2035").unwrap())];
    assert_eq!(ipca.len(), 2, "dates before `since` are left out");
    assert_eq!(ipca[1], (dmy("13/10/2026").unwrap(), dec!(2498.77)));
    assert!(p.contains_key(&(normalize_title("Tesouro Selic"), dmy("01/03/2031").unwrap())));
}

#[test]
fn parses_rates_into_family_medians_and_latest_curve() {
    let csv = "Tipo Titulo;Data Vencimento;Data Base;Taxa Compra Manha;Taxa Venda Manha;PU Compra Manha;PU Venda Manha;PU Base Manha\n\
               Tesouro IPCA+;15/05/2035;13/10/2026;7,10;7,22;2.512,40;2.498,77;2.498,77\n\
               Tesouro IPCA+ com Juros Semestrais;15/05/2045;13/10/2026;6,90;7,02;4.512,40;4.498,77;4.498,77\n\
               Tesouro Renda+ Aposentadoria Extra;15/12/2049;13/10/2026;6,80;6,92;2.163,88;2.136,55;2.136,55\n\
               Tesouro IPCA+;15/08/2026;10/10/2026;-1,00;-0,90;4.000,00;3.999,00;3.999,00\n\
               Tesouro IPCA+;15/05/2035;10/10/2026;7,12;7,24;2.508,00;2.494,10;2.494,10\n\
               Tesouro Prefixado;01/01/2029;13/10/2026;12,64;12,76;770,85;768,69;768,69\n\
               Tesouro Selic;01/03/2031;13/10/2026;0,09;0,10;20001,60;19982,63;19982,63\n\
               Tesouro IPCA+;15/05/2035;01/01/2010;6,00;6,10;1.000,00;990,00;990,00\n";
    let r = parse_rates(csv, dmy("01/01/2016").unwrap());
    let day = dmy("13/10/2026").unwrap();
    // Median of 7.10%, 6.90% and 6.80% (IPCA+, IPCA+ with interest and Renda+).
    assert_eq!(r.medians[&("real".to_string(), day)], dec!(0.069));
    // 10/10: the bond less than a year from maturity is left out.
    assert_eq!(
        r.medians[&("real".to_string(), dmy("10/10/2026").unwrap())],
        dec!(0.0712)
    );
    assert_eq!(r.medians[&("nominal".to_string(), day)], dec!(0.1264));
    assert!(!r.medians.keys().any(|(f, _)| f == "selic"));
    assert!(!r.medians.keys().any(|(_, d)| d.year() < 2016));
    // Curve: only the most recent day, all bonds.
    assert_eq!(r.curve.len(), 5);
    assert!(r.curve.iter().all(|q| q.date == day));
    let ipca = r.curve.iter().find(|q| q.kind == "ipca").unwrap();
    assert_eq!(ipca.rate_sell, dec!(0.0722));
    assert_eq!(ipca.pu_buy, dec!(2512.40));
    assert_eq!(
        kind_of("Tesouro IGPM+ com Juros Semestrais"),
        Some("igpm_juros")
    );
    assert_eq!(kind_of("Tesouro Educa+"), Some("educa"));
    assert_eq!(
        kind_of("Tesouro Prefixado com Juros Semestrais"),
        Some("prefixado_juros")
    );
    assert_eq!(kind_of("CDB"), None);
    assert_eq!(maturity_year("renda", 2030), 2049);
}

#[test]
fn validates_layout_rows_ranges_and_freshness() {
    let today = dmy("16/10/2026").unwrap();
    let header = "Tipo Titulo;Data Vencimento;Data Base;Taxa Compra Manha;Taxa Venda Manha;PU Compra Manha;PU Venda Manha;PU Base Manha";
    let rows = |base: &str, n: usize| {
        (0..n)
            .map(|i| {
                format!(
                    "Tesouro Selic;01/03/{};{base};0,09;0,10;20001,60;19982,63;19982,63",
                    2027 + i % 5
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let good = format!("{header}\n{}", rows("15/10/2026", 1200));
    assert!(validate(&good, today).is_ok());
    // Columns in a different order still work (found by name).
    let swapped = good.replacen(
        "Data Base;Taxa Compra Manha",
        "Taxa Compra Manha;Data Base",
        1,
    );
    assert!(columns(swapped.lines().next().unwrap()).is_some());
    let renamed = good.replacen("PU Venda Manha", "Preco Venda", 1);
    assert!(validate(&renamed, today).unwrap_err().contains("layout"));
    let few = format!("{header}\n{}", rows("15/10/2026", 10));
    assert!(validate(&few, today).unwrap_err().contains("poucas linhas"));
    let stale = format!("{header}\n{}", rows("01/09/2026", 1200));
    assert!(validate(&stale, today).unwrap_err().contains("parados"));
    let junk = format!(
        "{header}\n{}\n{}",
        rows("15/10/2026", 1000),
        "x;y;z\n".repeat(200)
    );
    assert!(validate(&junk, today).unwrap_err().contains("ilegíveis"));
}
