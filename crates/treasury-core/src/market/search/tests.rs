use super::*;
use crate::changes::{Author, record};
use crate::storage::Db;
use crate::vault::KDF_TEST;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/yahoo/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        tx.execute(
            "INSERT INTO asset (id, ticker, name, class, market, currency, created_at, updated_at)
                 VALUES ('vod', 'VOD', 'Vodafone (minha)', 'stock_intl', 'LSE', 'GBP', 'x', 'x')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    let c = db.conn();
    c.execute(
        "INSERT INTO research_issuer (id, kind, name, currency, source, fetched_at)
             VALUES ('11', 'fii', 'CSHG Logística FII', 'BRL', 't', 'x'), ('22', 'company_br', 'Petróleo Brasileiro S.A.', 'BRL', 't', 'x')",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO research_security (ticker, issuer_id, class, source, fetched_at)
             VALUES ('HGLG11', '11', 'fii', 't', 'x'), ('PETR4', '22', 'stock_br', 't', 'x'), ('PETR3', '22', 'stock_br', 't', 'x')",
        [],
    )
    .unwrap();
    (dir, db)
}

fn by_symbol<'a>(v: &'a [TickerSuggestion], s: &str) -> &'a TickerSuggestion {
    v.iter()
        .find(|x| x.symbol.as_deref() == Some(s))
        .unwrap_or_else(|| panic!("{s} in {v:?}"))
}

#[test]
fn classifies_yahoo_hits_by_exchange_and_type() {
    let (_d, db) = db();
    let c = db.conn();
    let hits = yahoo::parse_search(&fixture("search_toyota.json")).unwrap();
    let s: Vec<TickerSuggestion> = hits.iter().map(|h| classify(c, h).unwrap()).collect();
    let t = by_symbol(&s, "7203.T");
    assert_eq!(
        (
            t.ticker.as_str(),
            t.class,
            t.exchange.as_deref(),
            t.currency.as_deref(),
            t.country.as_deref()
        ),
        (
            "7203",
            Some(AssetClass::StockIntl),
            Some("TSE"),
            Some("JPY"),
            Some("JP")
        )
    );
    assert_eq!(t.type_label, "Ação");
    let tm = by_symbol(&s, "TM");
    assert_eq!(
        (tm.class, tm.exchange.as_deref(), tm.currency.as_deref()),
        (Some(AssetClass::StockUs), Some("NYSE"), Some("USD"))
    );
    let tmh = by_symbol(&s, "TMH");
    assert_eq!(
        (tmh.class, tmh.exchange.as_deref(), tmh.type_label.as_str()),
        (Some(AssetClass::EtfUs), Some("ARCA"), "ETF")
    );
    let ba = by_symbol(&s, "TM.BA");
    assert_eq!(
        (ba.class, ba.currency.as_deref()),
        (Some(AssetClass::StockIntl), Some("ARS"))
    );
    // US over-the-counter (OTC) is not in the catalog: no exchange and no class.
    let otc = by_symbol(&s, "TOYOF");
    assert_eq!((otc.exchange.as_deref(), otc.class), (None, None));
    assert_eq!(otc.exchange_name.as_deref(), Some("OTC Markets"));

    let v: Vec<TickerSuggestion> = yahoo::parse_search(&fixture("search_vodafone.json"))
        .unwrap()
        .iter()
        .map(|h| classify(c, h).unwrap())
        .collect();
    let de = by_symbol(&v, "VODI.DE");
    assert_eq!(
        (
            de.ticker.as_str(),
            de.exchange.as_deref(),
            de.currency.as_deref()
        ),
        ("VODI", Some("XETRA"), Some("EUR"))
    );
    let ns = by_symbol(&v, "IDEA.NS");
    assert_eq!(
        (ns.exchange.as_deref(), ns.currency.as_deref()),
        (Some("NSE"), Some("INR"))
    );

    // B3: class from the research universe; without it, from the importer's rules.
    let hit = |sym: &str, name: &str| SearchHit {
        symbol: sym.into(),
        name: name.into(),
        exchange: Some("SAO".into()),
        exchange_display: None,
        quote_type: "EQUITY".into(),
        sector: None,
        industry: None,
    };
    assert_eq!(
        classify(c, &hit("HGLG11.SA", "Cshg")).unwrap().class,
        Some(AssetClass::Fii)
    );
    assert_eq!(
        classify(
            c,
            &hit("XPML11.SA", "XP Malls Fundo De Investimento Imobiliario")
        )
        .unwrap()
        .class,
        Some(AssetClass::Fii)
    );
    assert_eq!(
        classify(c, &hit("AAPL34.SA", "Apple DRN")).unwrap().class,
        Some(AssetClass::Bdr)
    );
    let ivvb = classify(c, &hit("IVVB11.SA", "ISHARES S&P 500 FUNDO DE INDICE")).unwrap();
    assert_eq!(
        (ivvb.class, ivvb.ticker.as_str(), ivvb.currency.as_deref()),
        (Some(AssetClass::EtfBr), "IVVB11", Some("BRL"))
    );
    let btc = classify(
        c,
        &SearchHit {
            symbol: "BTC-USD".into(),
            name: "Bitcoin USD".into(),
            exchange: Some("CCC".into()),
            exchange_display: Some("CCC".into()),
            quote_type: "CRYPTOCURRENCY".into(),
            sector: None,
            industry: None,
        },
    )
    .unwrap();
    assert_eq!(
        (btc.ticker.as_str(), btc.class, btc.currency.as_deref()),
        ("BTC", Some(AssetClass::Crypto), Some("USD"))
    );
}

#[test]
fn merges_local_assets_research_and_yahoo() {
    let (_d, db) = db();
    let c = db.conn();
    let loc = local(c, "petr", 10).unwrap();
    assert_eq!(loc.len(), 2);
    assert!(loc.iter().all(|s| s.origin == SuggestionOrigin::Research));
    assert_eq!(loc[0].symbol.as_deref(), Some("PETR3.SA"));
    assert_eq!(loc[0].exchange.as_deref(), Some("B3"));
    let online: Vec<TickerSuggestion> = yahoo::parse_search(&fixture("search_petr4.json"))
        .unwrap()
        .iter()
        .map(|h| classify(c, h).unwrap())
        .collect();
    let m = merge("PETR4", loc, online, 10);
    assert_eq!(m[0].ticker, "PETR4", "exact ticker first");
    assert_eq!(
        m[0].origin,
        SuggestionOrigin::Research,
        "the Yahoo duplicate disappears"
    );
    assert_eq!(m.len(), 2);

    // A registered asset comes first, with its id; the same security from Yahoo disappears.
    let loc = local(c, "vod", 10).unwrap();
    assert_eq!(loc[0].asset_id.as_deref(), Some("vod"));
    assert_eq!(loc[0].symbol.as_deref(), Some("VOD.L"));
    let online: Vec<TickerSuggestion> = yahoo::parse_search(&fixture("search_vodafone.json"))
        .unwrap()
        .iter()
        .map(|h| classify(c, h).unwrap())
        .collect();
    let m = merge("vod", loc, online, 4);
    assert_eq!(m.len(), 4, "limit");
    assert_eq!(m[0].origin, SuggestionOrigin::Asset);
    assert_eq!(
        m.iter()
            .filter(|s| s.symbol.as_deref() == Some("VOD.L"))
            .count(),
        1
    );
    assert_eq!(
        m[1].symbol.as_deref(),
        Some("VOD"),
        "VOD (Nasdaq) is a different security"
    );
    assert!(local(c, "  ", 5).unwrap().is_empty());
}
