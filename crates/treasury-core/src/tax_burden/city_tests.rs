use super::*;

fn city() -> City {
    City {
        code: "9999999".into(),
        name: "Vila Exemplo".into(),
        uf: "SP".into(),
    }
}

/// Made-up reply in the Siconfi format (two columns, five accounts).
fn body() -> String {
    let row = |col: &str, account: &str, value: f64| {
        serde_json::json!({"exercicio": 2026, "periodo": 4, "cod_ibge": 9999999, "populacao": 20000,
            "coluna": col, "cod_conta": account, "conta": "x", "valor": value})
    };
    serde_json::json!({"items": [
        row("<MR>", TOTAL_ACCOUNT, 1.0),
        row(TOTAL_COLUMN, TOTAL_ACCOUNT, 30_000_000.50),
        row(TOTAL_COLUMN, "IPTULiquidoExcetoTransferenciasEFUNDEB", 10_000_000.0),
        row(TOTAL_COLUMN, "ISSLiquidoExcetoTransferenciasEFUNDEB", 15_000_000.0),
        row(TOTAL_COLUMN, "ITBILiquidoExcetoTransferenciasEFUNDEB", 2_000_000.0),
        row(TOTAL_COLUMN, "IRRFLiquidoExcetoTransferenciasEFUNDEB", 2_500_000.0),
        row(TOTAL_COLUMN, "OutrasReceitasTributarias", 500_000.50),
        row(TOTAL_COLUMN, "RREO3ReceitaPatrimonial", 9_999_999.0),
    ], "hasMore": false})
    .to_string()
}

#[test]
fn reads_the_twelve_month_total_by_tax_and_per_inhabitant() {
    let r = parse_rreo(&body(), &city(), 2026, 4, "2026-11-18", "https://exemplo")
        .unwrap()
        .unwrap();
    assert_eq!(r.total, 3_000_000_050);
    assert_eq!(r.population, Some(20_000));
    // R$ 30,000,000.50 ÷ 20 thousand inhabitants = R$ 1,500.00.
    assert_eq!(r.per_capita, Some(150_000));
    assert_eq!(r.until, "2026-08");
    let keys: Vec<&str> = r.lines.iter().map(|l| l.key.as_str()).collect();
    assert_eq!(keys, ["iptu", "iss", "itbi", "irrf", "outros"]);
    assert_eq!(r.lines.iter().map(|l| l.amount).sum::<i64>(), r.total);
    assert_eq!(r.lines[0].per_capita, Some(50_000));
    // Without the bimonthly report: nothing.
    let empty = r#"{"items": [], "hasMore": false}"#;
    assert!(
        parse_rreo(empty, &city(), 2026, 5, "2026-11-18", "u")
            .unwrap()
            .is_none()
    );
    assert!(parse_rreo("<html>", &city(), 2026, 5, "2026-11-18", "u").is_err());
}

#[test]
fn tries_the_latest_closed_bimesters_first() {
    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
    assert_eq!(
        periods(d(2026, 11, 18)),
        [
            (2026, 5),
            (2026, 4),
            (2026, 3),
            (2026, 2),
            (2026, 1),
            (2025, 6)
        ]
    );
    assert_eq!(periods(d(2026, 1, 10))[0], (2025, 6));
    assert_eq!(periods(d(2026, 3, 1))[..2], [(2026, 1), (2025, 6)]);
}

#[test]
fn lists_the_cities_of_a_state_sorted_by_name() {
    let body = r#"[{"id": 9999902, "nome": "Vila Exemplo"}, {"id": 9999901, "nome": "Alto Exemplo"},
                       {"id": 12, "nome": "curto demais"}]"#;
    let list = parse_cities(body, "SP").unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "Alto Exemplo");
    assert_eq!(list[1].code, "9999902");
    assert!(parse_cities("{}", "SP").is_err());
}
