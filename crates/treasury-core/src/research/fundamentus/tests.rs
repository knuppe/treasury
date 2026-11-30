use super::*;

const DETAILS: &str = r##"<table><tr>
<td class="label w15"><span class="help tips" title="Código da ação">?</span><span class="txt">Papel</span></td>
<td class="data w35"><span class="txt">TEST4</span></td>
<td class="label destaque w2"><span class="help tips" title="Cotação de fechamento">?</span><span class="txt">Cotação</span></td>
<td class="data destaque w3"><span class="txt">15,56</span></td></tr><tr>
<td class="label"><span class="txt">Data últ cot</span></td><td class="data"><span class="txt">15/10/2026</span></td>
<td class="label"><span class="txt">Empresa</span></td><td class="data"><span class="txt">TESTE S.A. PN</span></td>
<td class="label"><span class="txt">Setor</span></td><td class="data"><span class="txt"><a href="x">Energia Elétrica</a></span></td>
<td class="label"><span class="txt">Subsetor</span></td><td class="data"><span class="txt">Energia</span></td></tr>
<tr><td class="label"><span class="txt">Dia</span></td><td class="data"><span class="oscil"><font color="#F75D59">-1,08%</font></span></td>
<td class="label"><span class="help tips" title="Preço dividido pelo lucro">?</span><span class="txt">P/L</span></td><td class="data"><span class="txt">9,61</span></td>
<td class="label"><span class="txt">2025</span></td><td class="data"><span class="oscil">58,33%</span></td>
<td class="label"><span class="txt">Div. Yield</span></td><td class="data"><span class="txt">7,2%</span></td>
<td class="label"><span class="txt">Valor de mercado</span></td><td class="data"><span class="txt">174.485.000.000</span></td>
<td class="label"><span class="txt">P/EBIT</span></td><td class="data"><span class="txt">-</span></td></tr>
<tr><td class="label"><span class="txt">Lucro Líquido</span></td><td class="data"><span class="txt">18.161.000.000</span></td>
<td class="label"><span class="txt">Lucro Líquido</span></td><td class="data"><span class="txt">5.244.000.000</span></td>
<td class="label"><span class="txt"></span></td><td class="data"><span class="txt"></span></td></tr></table>"##;

const DIVIDENDS: &str = r#"<table id="resultado"><thead><tr><th>Data</th><th>Valor</th><th>Tipo</th><th>Data de Pagamento</th><th>Por quantas ações</th></tr></thead>
<tbody><tr class=""><td>31/08/2026</td><td>0,0242</td><td>JRS CAP PROPRIO</td><td>01/10/2026 </td><td>1</td></tr>
<tr class="par"><td>18/06/2026</td><td>1,38</td><td>DIVIDENDO</td><td>-</td><td>100</td></tr></tbody></table>
<table><tbody><tr><td>2026</td><td>0,327</td></tr></tbody></table>"#;

const FII_DIVIDENDS: &str = r#"<table id="resultado"><tbody>
<tr><td>30/09/2026</td><td>Rendimento</td><td>15/10/2026</td><td>1,17</td></tr></tbody></table>"#;

#[test]
fn details_labels_numbers_and_repeated_periods() {
    let s = parse_details("TEST4", DETAILS);
    assert!(s.found && !s.fii);
    assert_eq!(s.price, Some(15.56));
    assert_eq!(s.price_date.as_deref(), Some("2026-10-15"));
    assert_eq!(s.name.as_deref(), Some("TESTE S.A. PN"));
    assert_eq!(s.sector.as_deref(), Some("Energia Elétrica"));
    assert_eq!(s.subsector.as_deref(), Some("Energia"));
    let get = |l: &str| s.indicators.iter().find(|x| x.label == l).cloned();
    let pl = get("P/L").unwrap();
    assert_eq!(pl.value, Some(9.61));
    assert_eq!(pl.hint.as_deref(), Some("Preço dividido pelo lucro"));
    assert_eq!(get("Div. Yield").unwrap().value, Some(7.2));
    assert_eq!(
        get("Valor de mercado").unwrap().value,
        Some(174_485_000_000.0)
    );
    assert_eq!(get("P/EBIT").unwrap().value, None);
    assert_eq!(
        get("Lucro Líquido (12m)").unwrap().value,
        Some(18_161_000_000.0)
    );
    assert_eq!(
        get("Lucro Líquido (3m)").unwrap().value,
        Some(5_244_000_000.0)
    );
    let osc: Vec<&str> = s.oscillations.iter().map(|x| x.label.as_str()).collect();
    assert_eq!(osc, ["Dia", "2025"]);
    assert_eq!(s.oscillations[0].value, Some(-1.08));
}

#[test]
fn dividends_of_stocks_and_fiis_and_missing_papers() {
    let d = parse_dividends(DIVIDENDS, false);
    assert_eq!(d.len(), 2, "only the first table");
    assert_eq!(d[0].date_com, "2026-08-31");
    assert_eq!(d[0].value, 0.0242);
    assert_eq!(d[0].kind, "JRS CAP PROPRIO");
    assert_eq!(d[0].pay_date.as_deref(), Some("2026-10-01"));
    assert_eq!(d[1].per_shares, 100);
    assert_eq!(d[1].pay_date, None);
    let f = parse_dividends(FII_DIVIDENDS, true);
    assert_eq!(f[0].value, 1.17);
    assert_eq!(f[0].kind, "Rendimento");
    assert!(!parse_details("ZZZZ9", "<div>Nenhum papel encontrado</div>").found);
    assert_eq!(clean_ticker(" itsa4.sa ").unwrap(), "ITSA4");
    assert!(clean_ticker("../x").is_err());
}

#[test]
fn dividends_become_announced_events_without_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let db =
        crate::storage::Db::create(&dir.path().join("t.db"), "s", crate::vault::KDF_TEST).unwrap();
    let c = db.conn();
    c.execute(
        "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at)
             VALUES ('a', 'TEST4', 'Teste', 'stock_br', 'BRL', 'x', 'x')",
        [],
    )
    .unwrap();
    // The same ex-dividend date already came from Yahoo with the same per-share value.
    c.execute(
        "INSERT INTO dividend_event (id, asset_id, kind, ex_date, amount_per_share, currency, estimated, source, fetched_at)
             VALUES ('y', 'a', 'dividend', '2026-06-18', '0.0138', 'BRL', 0, 'yahoo', 'x')",
        [],
    )
    .unwrap();
    let mut snap = parse_details("TEST4", DETAILS);
    snap.dividends = parse_dividends(DIVIDENDS, false);
    // 1.38 per 100 shares = 0.0138 (already exists); JCP of 0.0242 comes in.
    assert_eq!(store_dividends(c, "a", "BRL", &snap).unwrap(), 1);
    assert_eq!(
        store_dividends(c, "a", "BRL", &snap).unwrap(),
        0,
        "does not repeat"
    );
    let (kind, pay): (String, Option<String>) = c
        .query_row(
            "SELECT kind, pay_date FROM dividend_event WHERE source = 'fundamentus'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(kind, "jcp");
    assert_eq!(pay.as_deref(), Some("2026-10-01"));
    assert_eq!(event_kind(true, "Rendimento"), "fii_income");
    assert_eq!(event_kind(true, "Amortização"), "amortization");
}

#[test]
fn cache_is_fresh_for_a_day_and_missing_for_a_week() {
    let dir = tempfile::tempdir().unwrap();
    let db =
        crate::storage::Db::create(&dir.path().join("t.db"), "s", crate::vault::KDF_TEST).unwrap();
    let c = db.conn();
    let mut s = parse_details("TEST4", DETAILS);
    store(c, &s).unwrap();
    let hit = cached(c, "TEST4").unwrap().unwrap();
    assert!(hit.from_cache);
    assert_eq!(hit.price, Some(15.56));
    s.fetched_at = (chrono::Utc::now() - chrono::Duration::hours(30)).to_rfc3339();
    store(c, &s).unwrap();
    assert!(cached(c, "TEST4").unwrap().is_none(), "stale");
    let mut missing = parse_details("ZZZZ9", "Nenhum papel encontrado");
    missing.fetched_at = (chrono::Utc::now() - chrono::Duration::days(2)).to_rfc3339();
    store(c, &missing).unwrap();
    assert!(!cached(c, "ZZZZ9").unwrap().unwrap().found);
}

/// Saved pages from the site (`FUNDAMENTUS_DIR` with details and dividends), to check the
/// parser against the real HTML: `cargo test -- --ignored real_pages`.
#[test]
#[ignore = "precisa de páginas salvas do site"]
fn real_pages_from_env() {
    let dir = std::env::var("FUNDAMENTUS_DIR").unwrap();
    let read = |f: &str| decode_latin1(&std::fs::read(format!("{dir}/{f}")).unwrap());
    let s = parse_details("ITSA4", &read("itsa4.html"));
    println!("{s:#?}");
    assert!(s.found && s.price.is_some() && s.indicators.len() > 20);
    let f = parse_details("HGLG11", &read("hglg.html"));
    assert!(f.fii, "{f:#?}");
    assert!(!parse_dividends(&read("prov.html"), false).is_empty());
    let fd = parse_dividends(&read("fiiprov.html"), true);
    println!("{:?}", &fd[..3]);
    assert!(!fd.is_empty());
}
