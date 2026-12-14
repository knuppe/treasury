use super::fixtures::*;
use super::*;
use rust_decimal_macros::dec;

#[test]
fn periods_and_urls() {
    let d = |s| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    assert_eq!(quarter_end(d("2026-10-16")), "2026-09");
    assert_eq!(quarter_end(d("2026-09-30")), "2026-09");
    assert_eq!(quarter_end(d("2026-02-10")), "2025-12");
    assert_eq!(quarter_end(d("2026-03-01")), "2026-03");
    assert_eq!(
        quarters_back("2026-06", 5),
        vec!["2026-06", "2026-03", "2025-12", "2025-09", "2025-06"]
    );
    assert_eq!(
        values_url("2026-06", "1", Some(&["C0080099".into(), "x'or 1".into()])),
        format!(
            "{BASE}/IfDataValores(AnoMes=@AnoMes,TipoInstituicao=@TipoInstituicao,Relatorio=@Relatorio)?@AnoMes=202606&@TipoInstituicao=1&@Relatorio=%271%27&$format=json&$filter=CodInst%20eq%20%27C0080099%27%20or%20CodInst%20eq%20%27xor1%27"
        )
    );
    assert!(cadastro_url("2026-06", true).ends_with("@AnoMes=202606&$format=json&$top=1"));
    let codes: Vec<String> = (0..400).map(|i| format!("C00{i:05}")).collect();
    let chunks = chunk_codes("2026-06", "4", &codes);
    assert!(chunks.len() > 1);
    assert_eq!(chunks.iter().map(Vec::len).sum::<usize>(), 400);
    for c in &chunks {
        assert!(values_url("2026-06", "4", Some(c)).len() <= MAX_URL);
    }
}

#[test]
fn parses_cadastro_and_values() {
    let cad = parse_cadastro(&cadastro("2026-06")).unwrap();
    assert_eq!(cad.len(), 5);
    let ex = cad.iter().find(|i| i.cod_inst == "C0080001").unwrap();
    assert_eq!(
        (ex.cnpj8.as_deref(), ex.segment.as_deref(), ex.active),
        (Some("22333444"), Some("S2"), true)
    );
    assert!(parse_probe(&empty()).is_ok_and(|x| !x));
    assert!(parse_probe(&cadastro("2026-06")).unwrap());
    assert!(parse_cadastro(b"<html>erro</html>").is_err());

    // Repeated row counts once; accounts summed into the same item; sign of expenses.
    let r2 = values(
        "2026-06",
        "2",
        &[
            ("C0080001", "140202", "-100.5"),
            ("C0080001", "140202", "-100.5"),
            ("C0080001", "140208", "-10"),
            ("C0080001", "145832", "-2"),
            ("C0080001", "140201", "5000"),
        ],
    );
    let v = parse_values(&r2, "2").unwrap();
    assert_eq!(
        v,
        vec![Value {
            cod_inst: "C0080001".into(),
            period: "2026-06".into(),
            item: items::EXPECTED_LOSS,
            value: dec!(112.5),
        }]
    );
    let r4 = values(
        "2026-06",
        "4",
        &[
            ("C0080001", "141842", "-30"),
            ("C0080001", "141856", "7"),
            ("C0080001", "141857", "3"),
            ("C0080001", "141858", "-12"),
            ("C0080001", "141859", "-8"),
            ("C0080001", "141851", "90"),
        ],
    );
    let v: HashMap<&str, Decimal> = parse_values(&r4, "4")
        .unwrap()
        .into_iter()
        .map(|x| (x.item, x.value))
        .collect();
    assert_eq!(v[items::PROVISION_EXPENSE], dec!(30));
    assert_eq!(v[items::FEE_INCOME], dec!(10));
    assert_eq!(v[items::PERSONNEL_EXPENSE], dec!(12));
    assert_eq!(v[items::ADMIN_EXPENSE], dec!(8));
    assert_eq!(v[items::INTERMEDIATION_RESULT], dec!(90));
    let r5 = values("2026-06", "5", &[("C0080001", "79659", "1.23e-1")]);
    assert_eq!(parse_values(&r5, "5").unwrap()[0].value, dec!(0.123));
}

/// On the network: the June 2026 quarter of Itaú prudential (`cargo test -- --ignored`).
#[test]
#[ignore]
fn live_ifdata() {
    use crate::research::net::{Fetched, Fetcher, HttpFetcher};
    let f = HttpFetcher::new();
    let get = |url: &str| match f.get(url, None, "").unwrap() {
        Fetched::Body { bytes, .. } => bytes,
        other => panic!("{url}: {other:?}"),
    };
    assert!(parse_probe(&get(&cadastro_url("2026-06", true))).unwrap());
    let codes = ["C0080099".to_string()];
    for rep in ["1", "4"] {
        let v = parse_values(&get(&values_url("2026-06", rep, Some(&codes))), rep).unwrap();
        println!("{rep}: {v:?}");
        assert!(!v.is_empty());
    }
}

#[test]
fn twelve_months_from_semester_to_date() {
    let mut s: BTreeMap<String, HashMap<String, Decimal>> = BTreeMap::new();
    for (p, v) in [
        ("2025-03", 11),
        ("2025-06", 22),
        ("2025-09", 12),
        ("2025-12", 24),
        ("2026-03", 13),
        ("2026-06", 26),
    ] {
        s.entry(p.into())
            .or_default()
            .insert(items::NET_INCOME.into(), Decimal::from(v));
    }
    let ltm = |p| twelve_months(&s, p, items::NET_INCOME);
    // December: 2nd half + 1st half.
    assert_eq!(ltm("2025-12"), Some(dec!(46)));
    assert_eq!(ltm("2026-06"), Some(dec!(50)));
    // Mar/26: 1st qtr/26 + 2nd half/25 + (1st half/25 − 1st qtr/25) = 13 + 24 + 22 − 11.
    assert_eq!(ltm("2026-03"), Some(dec!(48)));
    // Sep/25 without Dec/24 and Sep/24.
    assert_eq!(ltm("2025-09"), None);
}
