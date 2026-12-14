use super::*;

#[test]
fn a_failed_file_keeps_what_came_before_it() {
    let mut q = Quotes::new();
    q.insert(
        "1".into(),
        vec![(NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(), Decimal::ONE)],
    );
    // In the middle of the collection: what came stays, with the error.
    let (got, _, err) = stop(3, "CVM: timeout".into(), q.clone(), Months::new()).unwrap();
    assert_eq!(got["1"].len(), 1);
    assert_eq!(err.as_deref(), Some("CVM: timeout"));
    // Right at the first file: error.
    assert!(stop(0, "CVM: timeout".into(), q, Months::new()).is_err());
}
use rust_decimal_macros::dec;
use std::io::Write;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn files_cover_annual_history_then_months() {
    let f = files_for(d("2019-11-20"), d("2021-02-03"));
    assert_eq!(
        f,
        vec![
            format!("{BASE}/HIST/inf_diario_fi_2019.zip"),
            format!("{BASE}/HIST/inf_diario_fi_2020.zip"),
            format!("{BASE}/inf_diario_fi_202101.zip"),
            format!("{BASE}/inf_diario_fi_202102.zip"),
        ]
    );
    assert_eq!(files_for(d("2026-12-31"), d("2027-01-02")).len(), 2);
}

#[test]
fn parses_both_layouts_and_skips_subclasses() {
    let wanted: HashSet<String> = ["00017024000153".to_string(), "11111111000111".into()].into();
    let new = "TP_FUNDO_CLASSE;CNPJ_FUNDO_CLASSE;ID_SUBCLASSE;DT_COMPTC;VL_TOTAL;VL_QUOTA;VL_PATRIM_LIQ;CAPTC_DIA;RESG_DIA;NR_COTST\n\
        CLASSES - FIF;00.017.024/0001-53;;2026-09-01;1107741.39;44.636723400000;1214792.63;0.00;0.00;1\n\
        CLASSES - FIF;00.017.024/0001-53;SUB1;2026-09-01;1;99.0;1;0;0;1\n\
        CLASSES - FIF;00.017.024/0001-53;;2026-09-02;1108302.04;44.655755500000;1215310.59;0.00;0.00;1\n\
        CLASSES - FIF;22.222.222/0001-22;;2026-09-02;1;10.0;1;0;0;1\n";
    let old = "TP_FUNDO;CNPJ_FUNDO;DT_COMPTC;VL_TOTAL;VL_QUOTA;VL_PATRIM_LIQ;CAPTC_DIA;RESG_DIA;NR_COTST\n\
        FI;11.111.111/0001-11;2020-12-30;1;1.5;1;0;0;1\n\
        FI;11.111.111/0001-11;2019-01-02;1;1.0;1;0;0;1\n";
    // The same file inside a zip, as the CVM publishes it.
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        z.start_file("inf_diario_fi_202609.csv", opts).unwrap();
        z.write_all(new.as_bytes()).unwrap();
        z.finish().unwrap();
    }
    buf.set_position(0);
    let mut out = Quotes::new();
    parse_zip(buf, &wanted, d("2020-01-01"), &mut out).unwrap();
    parse_into(old.as_bytes(), &wanted, d("2020-01-01"), &mut out).unwrap();
    finish(&mut out);
    assert_eq!(
        out["00017024000153"],
        vec![
            (d("2026-09-01"), dec!(44.636723400000)),
            (d("2026-09-02"), dec!(44.655755500000))
        ]
    );
    assert_eq!(out["11111111000111"], vec![(d("2020-12-30"), dec!(1.5))]);
    assert!(!out.contains_key("22222222000122"));
    assert!(parse_into("A;B\n1;2\n".as_bytes(), &wanted, d("2020-01-01"), &mut out).is_err());
    // Month summary: net assets and shareholders of the last day, deposits summed, without the
    // cut of `since` and without the subclasses.
    let mut months = Months::new();
    let mut q = Quotes::new();
    let month = "TP_FUNDO_CLASSE;CNPJ_FUNDO_CLASSE;ID_SUBCLASSE;DT_COMPTC;VL_TOTAL;VL_QUOTA;VL_PATRIM_LIQ;CAPTC_DIA;RESG_DIA;NR_COTST\n\
        CLASSES - FIF;00.017.024/0001-53;;2026-09-02;1;44.6;1215310.59;100.00;10.50;3\n\
        CLASSES - FIF;00.017.024/0001-53;;2026-09-01;1;44.5;1214792.63;0.00;5.00;2\n\
        CLASSES - FIF;00.017.024/0001-53;SUB1;2026-09-03;1;99.0;9;999;0;9\n\
        CLASSES - FIF;00.017.024/0001-53;;2026-10-01;1;44.7;1300000;0;0;4\n\
        CLASSES - FIF;00.017.024/0001-53;;2026-10-02;1;44.8;1300001;0;0;0\n";
    parse_full(
        month.as_bytes(),
        &wanted,
        d("2026-09-02"),
        &mut q,
        Some(&mut months),
    )
    .unwrap();
    let m = &months["00017024000153"];
    let sep = &m[&(2026, 9)];
    assert_eq!(sep.last, d("2026-09-02"));
    assert_eq!(sep.nav, Some(dec!(1215310.59)));
    assert_eq!(sep.holders, Some(3));
    assert_eq!(sep.inflow, dec!(100.00));
    assert_eq!(sep.outflow, dec!(15.50));
    assert_eq!(sep.days, 2);
    // Shareholders zeroed on the last day: the last reported value holds.
    assert_eq!(m[&(2026, 10)].holders, Some(4));
    assert_eq!(m[&(2026, 10)].nav, Some(dec!(1300001)));
    assert_eq!(q["00017024000153"].len(), 3);
}

#[test]
#[ignore = "rede: baixa o informe diário da CVM"]
fn live_cvm_month() {
    let since = crate::time::add_months(crate::time::today_local(), -1);
    let q = fetch(&["00.017.024/0001-53".into()], since).unwrap();
    assert!(q.values().next().is_some_and(|v| !v.is_empty()), "{q:?}");
}
