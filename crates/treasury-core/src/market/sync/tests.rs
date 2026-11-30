use super::*;
use crate::changes::{Author, record};
use crate::storage::Db;
use crate::vault::KDF_TEST;
use rust_decimal_macros::dec;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

/// Crypto comes from DefiLlama, in dollars, and becomes reais at each day's exchange rate.
#[test]
fn crypto_prices_come_from_defillama_and_are_converted() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        for (id, t, cur, provider) in [
            ("c1", "BTC", "BRL", None),
            ("c2", "ETH", "USD", None),
            ("c3", "BTC", "USD", Some("yahoo")),
            ("c4", "MOEDAINVENTADA", "USD", None),
        ] {
            tx.execute(
                "INSERT INTO asset (id, ticker, name, class, currency, price_provider, created_at, updated_at)
                     VALUES (?1, ?2, ?2, 'crypto', ?3, ?4, 'x', 'x')",
                params![id, t, cur, provider],
            )?;
            tx.execute(
                "INSERT INTO watchlist_item (id, asset_id, created_at, updated_at) VALUES (?1, ?1, 'x', 'x')",
                [id],
            )?;
        }
        tx.execute(
            "INSERT INTO fx_rate (id, base, quote, date, rate, source, fetched_at, created_at, updated_at)
                 VALUES ('f1', 'USD', 'BRL', '2026-10-09', '5.50', 'bcb_ptax_venda', 'x', 'x', 'x')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    let p = plan(db.conn(), d("2026-10-14")).unwrap();
    let of = |id: &str| {
        let t = p.iter().find(|t| t.asset.id == id).unwrap();
        (t.provider, t.symbol.clone())
    };
    assert_eq!(of("c1"), (Provider::Defillama, "bitcoin".into()));
    assert_eq!(of("c2"), (Provider::Defillama, "ethereum".into()));
    // Whoever picked Yahoo on the asset stays on it; with no known id, too.
    assert_eq!(of("c3"), (Provider::Yahoo, "BTC-USD".into()));
    assert_eq!(of("c4").0, Provider::Yahoo);
    // With DefiLlama off, the previous source applies again.
    crate::sources::set_enabled(db.conn(), crate::sources::SourceId::Defillama, false).unwrap();
    assert!(
        plan(db.conn(), d("2026-10-14"))
            .unwrap()
            .iter()
            .all(|t| t.provider == Provider::Yahoo)
    );

    let bar = |date: &str, close| PriceRow {
        date: d(date),
        open: None,
        high: None,
        low: None,
        close,
        adj_close: None,
        volume: None,
    };
    // Saturday and Sunday use Friday's rate; before the first rate, the day is left out.
    let bars = vec![
        bar("2026-10-08", dec!(60000)),
        bar("2026-10-10", dec!(62000)),
        bar("2026-10-11", dec!(64000)),
    ];
    let fetched: Vec<(PriceTask, Fetched)> = p
        .iter()
        .filter(|t| t.provider == Provider::Defillama)
        .map(|t| (t.clone(), Fetched::Defillama(Ok(bars.clone()))))
        .collect();
    let rep = apply(db.conn_mut(), &fetched).unwrap();
    assert!(rep.ok);
    let prices = |id: &str| -> Vec<(String, String, String)> {
        db.conn()
            .prepare("SELECT date, close, source FROM price WHERE asset_id = ?1 ORDER BY date")
            .unwrap()
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    assert_eq!(
        prices("c1"),
        vec![
            ("2026-10-10".into(), "341000".into(), "defillama".into()),
            ("2026-10-11".into(), "352000".into(), "defillama".into()),
        ]
    );
    assert_eq!(prices("c2").len(), 3);
    assert_eq!(prices("c2")[0].1, "60000");
}

/// With Yahoo off (or by choice on the asset), B3 papers use the already downloaded COTAHIST.
#[test]
fn b3_assets_fall_back_to_cotahist_without_yahoo() {
    use crate::sources::{SourceId, set_enabled};
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        for (id, t, class, provider) in [
            ("b1", "EXEN3", "stock_br", None),
            ("b2", "EXFI11", "fii", Some("b3_cotahist")),
            ("b3", "AAPL", "stock_us", None),
        ] {
            tx.execute(
                "INSERT INTO asset (id, ticker, name, class, currency, price_provider, created_at, updated_at)
                     VALUES (?1, ?2, ?2, ?3, 'BRL', ?4, 'x', 'x')",
                params![id, t, class, provider],
            )?;
            tx.execute(
                "INSERT INTO watchlist_item (id, asset_id, created_at, updated_at) VALUES (?1, ?1, 'x', 'x')",
                [id],
            )?;
        }
        Ok(())
    })
    .unwrap();
    db.conn()
        .execute_batch(
            "INSERT INTO research_quote (ticker, date, close, volume, trades, source, fetched_at) VALUES
                   ('EXEN3', '2026-10-12', '10.50', '1000', 10, 'b3_cotahist', 'x'),
                   ('EXEN3', '2026-10-13', '10.80', '1200', 12, 'b3_cotahist', 'x'),
                   ('EXFI11', '2026-10-13', '99.9', '500', 5, 'b3_cotahist', 'x');",
        )
        .unwrap();
    let today = d("2026-10-14");
    let p = plan(db.conn(), today).unwrap();
    let of = |p: &[PriceTask], id: &str| p.iter().find(|t| t.asset.id == id).map(|t| t.provider);
    // With Yahoo on, only whoever picked COTAHIST on the asset changes.
    assert_eq!(of(&p, "b1"), Some(Provider::Yahoo));
    assert_eq!(of(&p, "b2"), Some(Provider::B3));
    set_enabled(db.conn(), SourceId::Yahoo, false).unwrap();
    let p = plan(db.conn(), today).unwrap();
    assert_eq!(of(&p, "b1"), Some(Provider::B3));
    // Foreign paper with no key and no Yahoo: left with no source.
    assert_eq!(of(&p, "b3"), None);
    let fetched = fetch_with(&p, None, None, today, &SeriesKeys::default()).items;
    let rep = apply(db.conn_mut(), &fetched).unwrap();
    assert!(rep.ok);
    let rows: Vec<(String, String, String)> = db
        .conn()
        .prepare("SELECT asset_id, date, close FROM price WHERE source = 'b3_cotahist' ORDER BY asset_id, date")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        rows,
        vec![
            ("b1".into(), "2026-10-12".into(), "10.5".into()),
            ("b1".into(), "2026-10-13".into(), "10.8".into()),
            ("b2".into(), "2026-10-13".into(), "99.9".into()),
        ]
    );
}

/// With the person's key, US papers go to Tiingo and those of other exchanges to
/// EODHD; with no key (or with the source off), the previous source stays.
#[test]
fn keyed_sources_take_over_when_the_person_adds_a_key() {
    use crate::sources::{SourceId, set_enabled};
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        for (id, t, class, cur, market, provider) in [
            ("u1", "BRK.B", "stock_us", "USD", None, None),
            ("u2", "VOD", "stock_intl", "GBP", Some("LSE"), None),
            ("u3", "PETR4", "stock_br", "BRL", None, None),
            ("u4", "ITSA4", "stock_br", "BRL", None, Some("eodhd")),
            ("u5", "AAPL", "stock_us", "USD", None, Some("yahoo")),
            ("u6", "D05", "stock_intl", "SGD", Some("SGX"), None),
        ] {
            tx.execute(
                "INSERT INTO asset (id, ticker, name, class, currency, market, price_provider, created_at, updated_at)
                     VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?6, 'x', 'x')",
                params![id, t, class, cur, market, provider],
            )?;
            tx.execute(
                "INSERT INTO watchlist_item (id, asset_id, created_at, updated_at) VALUES (?1, ?1, 'x', 'x')",
                [id],
            )?;
        }
        Ok(())
    })
    .unwrap();
    let today = d("2026-10-14");
    let of = |c: &Connection| -> Vec<(String, Provider, String)> {
        let mut v: Vec<_> = plan(c, today)
            .unwrap()
            .into_iter()
            .map(|t| (t.asset.id.clone(), t.provider, t.symbol))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    };
    // No key: Yahoo, as before (the EODHD choice with no key finds no better source).
    assert!(of(db.conn()).iter().all(|(_, p, _)| *p == Provider::Yahoo));
    crate::settings::set(
        db.conn(),
        super::super::tiingo::TOKEN_SETTING,
        "chave-tiingo-de-teste",
    )
    .unwrap();
    crate::settings::set(
        db.conn(),
        super::super::eodhd::TOKEN_SETTING,
        "chave-eodhd-de-teste",
    )
    .unwrap();
    let got = of(db.conn());
    let p = |id: &str| {
        let (_, p, s) = got.iter().find(|(i, ..)| i == id).unwrap();
        (*p, s.as_str())
    };
    assert_eq!(p("u1"), (Provider::Tiingo, "BRK-B"));
    assert_eq!(p("u2"), (Provider::Eodhd, "VOD.LSE"));
    // B3: the reference is still the previous one, unless the person chose on the asset.
    assert_eq!(p("u3"), (Provider::Yahoo, "PETR4.SA"));
    assert_eq!(p("u4"), (Provider::Eodhd, "ITSA4.SA"));
    assert_eq!(p("u5"), (Provider::Yahoo, "AAPL"));
    // Exchange with no known code on EODHD: stays where it was.
    assert_eq!(p("u6").0, Provider::Yahoo);
    // Tiingo off: the US ones go to EODHD.
    set_enabled(db.conn(), SourceId::Tiingo, false).unwrap();
    let got = of(db.conn());
    let (_, pr, sym) = got.iter().find(|(i, ..)| i == "u1").unwrap();
    assert_eq!((*pr, sym.as_str()), (Provider::Eodhd, "BRK-B.US"));

    // The keyed source's series stores price, dividend and split under its own name.
    set_enabled(db.conn(), SourceId::Tiingo, true).unwrap();
    let task = plan(db.conn(), today)
        .unwrap()
        .into_iter()
        .find(|t| t.asset.id == "u1")
        .unwrap();
    let series = yahoo::YahooSeries {
        currency: Some("USD".into()),
        bars: vec![PriceRow {
            date: d("2026-10-13"),
            open: None,
            high: None,
            low: None,
            close: dec!(480),
            adj_close: None,
            volume: None,
        }],
        dividends: vec![yahoo::YahooDividend {
            date: d("2026-10-01"),
            amount: dec!(0.5),
        }],
        splits: vec![],
    };
    let rep = apply(db.conn_mut(), &[(task, Fetched::Keyed(Ok(series)))]).unwrap();
    assert!(rep.ok);
    assert_eq!(rep.assets[0].source, "tiingo:BRK-B");
    let (ps, ds): (String, String) = db
        .conn()
        .query_row(
            "SELECT (SELECT source FROM price WHERE asset_id = 'u1'),
                        (SELECT source FROM dividend_event WHERE asset_id = 'u1')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((ps.as_str(), ds.as_str()), ("tiingo", "tiingo"));
}

#[test]
fn plans_sources_and_applies_yahoo_with_splits() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        tx.execute(
            "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at) VALUES ('xp', 'XP', 'brokerage', 'BRL', '2024-01-01', 'x', 'x')",
            [],
        )?;
        for (id, t, class, cur) in [("a1", "PETR4", "stock_br", "BRL"), ("a2", "AAPL", "stock_us", "USD"), ("a3", "BRK.B", "stock_us", "USD"), ("a4", "VERDE", "fund", "BRL")] {
            tx.execute(
                "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at) VALUES (?1, ?2, ?2, ?3, ?4, 'x', 'x')",
                params![id, t, class, cur],
            )?;
        }
        tx.execute(
            "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, currency, created_at, updated_at)
                 VALUES ('t1', 'a1', 'xp', '2026-01-10', 'buy', '100', '30', 'BRL', 'x', 'x')",
            [],
        )?;
        tx.execute("INSERT INTO watchlist_item (id, asset_id, created_at, updated_at) VALUES ('w', 'a3', 'x', 'x')", [])?;
        tx.execute("INSERT INTO watchlist_item (id, asset_id, created_at, updated_at) VALUES ('w4', 'a4', 'x', 'x')", [])?;
        Ok(())
    })
    .unwrap();
    let p = plan(db.conn(), d("2026-10-14")).unwrap();
    assert_eq!(p.len(), 2, "only assets with a trade or on the watchlist");
    let petr = p.iter().find(|t| t.asset.id == "a1").unwrap();
    assert_eq!(petr.symbol, "PETR4.SA");
    assert_eq!(petr.from, d("2025-12-31"));
    assert_eq!(
        p.iter().find(|t| t.asset.id == "a3").unwrap().symbol,
        "BRK-B"
    );

    let series = yahoo::YahooSeries {
        currency: Some("BRL".into()),
        bars: vec![PriceRow {
            date: d("2026-10-13"),
            open: None,
            high: None,
            low: None,
            close: dec!(19),
            adj_close: None,
            volume: None,
        }],
        dividends: vec![yahoo::YahooDividend {
            date: d("2026-08-20"),
            amount: dec!(0.5),
        }],
        splits: vec![yahoo::YahooSplit {
            date: d("2026-06-01"),
            factor: dec!(2),
        }],
    };
    let rep = apply(
        db.conn_mut(),
        &[(petr.clone(), Fetched::Yahoo(Ok(series.clone())))],
    )
    .unwrap();
    assert!(rep.ok);
    assert_eq!(
        rep.without_source.len(),
        1,
        "the fund is left out, with the reason"
    );
    assert_eq!(rep.without_source[0].asset_id, "a4");
    assert!(rep.without_source[0].reason.contains("CNPJ"));
    assert_eq!(
        (
            rep.assets[0].prices,
            rep.assets[0].dividends,
            rep.assets[0].splits_added
        ),
        (1, 1, 1)
    );
    // Reapplying does not duplicate dividend or split.
    let rep2 = apply(
        db.conn_mut(),
        &[(petr.clone(), Fetched::Yahoo(Ok(series.clone())))],
    )
    .unwrap();
    assert_eq!(
        (rep2.assets[0].dividends, rep2.assets[0].splits_added),
        (0, 0)
    );
    // Undone by the user, the split does not come back in the next collection.
    let cs: String = db
        .conn()
        .query_row(
            "SELECT id FROM change_set WHERE reason LIKE 'Desdobramento informado pelo Yahoo%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    crate::changes::undo(db.conn_mut(), &cs).unwrap();
    // Even without the seen list (old vault), the history says it was undone.
    crate::settings::set(db.conn(), SEEN_SPLITS_SETTING, &Vec::<String>::new()).unwrap();
    let again = apply(
        db.conn_mut(),
        &[(petr.clone(), Fetched::Yahoo(Ok(series.clone())))],
    )
    .unwrap();
    assert_eq!(again.assets[0].splits_added, 0, "undone does not come back");
    let book = crate::portfolio::engine::load_book(db.conn(), "a1", None).unwrap();
    let st = crate::portfolio::engine::replay(db.conn(), &book, d("2026-10-14")).unwrap();
    assert_eq!(st.quantity(), dec!(100));
    // Valid again for the test below (redo).
    crate::changes::redo(db.conn_mut(), &cs).unwrap();
    // The position doubled and the new quote applies to the new quantity.
    let book = crate::portfolio::engine::load_book(db.conn(), "a1", None).unwrap();
    let st = crate::portfolio::engine::replay(db.conn(), &book, d("2026-10-14")).unwrap();
    assert_eq!(st.quantity(), dec!(200));
    let hist = crate::changes::list(db.conn(), &Default::default()).unwrap();
    assert!(
        hist.iter()
            .any(|c| c.reason.contains("Desdobramento informado pelo Yahoo"))
    );
    // Network error becomes a report item, without failing the collection.
    let rep3 = apply(
        db.conn_mut(),
        &[(petr.clone(), Fetched::Yahoo(Err("timeout".into())))],
    )
    .unwrap();
    assert!(!rep3.ok);
}

/// Trades that already carry the split (entry at zero cost, as in aggregator imports)
/// do not get the Yahoo event on top: it does not count twice.
#[test]
fn split_already_in_trades_is_not_added_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        tx.execute(
            "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at) VALUES ('nu', 'Nu', 'brokerage', 'BRL', '2020-01-01', 'x', 'x')",
            [],
        )?;
        tx.execute(
            "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at) VALUES ('b1', 'TSLA34', 'Tesla BDR', 'bdr', 'BRL', 'x', 'x')",
            [],
        )?;
        for (id, date, q, p) in [("t1", "2022-06-02", "100", "115"), ("t2", "2022-08-24", "200", "0")] {
            tx.execute(
                "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, currency, created_at, updated_at)
                     VALUES (?1, 'b1', 'nu', ?2, 'buy', ?3, ?4, 'BRL', 'x', 'x')",
                params![id, date, q, p],
            )?;
        }
        Ok(())
    })
    .unwrap();
    let task = plan(db.conn(), d("2026-10-14"))
        .unwrap()
        .into_iter()
        .find(|t| t.asset.id == "b1")
        .unwrap();
    let series = yahoo::YahooSeries {
        currency: Some("BRL".into()),
        bars: vec![],
        dividends: vec![],
        splits: vec![yahoo::YahooSplit {
            date: d("2022-08-25"),
            factor: dec!(3),
        }],
    };
    let rep = apply(db.conn_mut(), &[(task, Fetched::Yahoo(Ok(series)))]).unwrap();
    assert_eq!(rep.assets[0].splits_added, 0);
    let book = crate::portfolio::engine::load_book(db.conn(), "b1", None).unwrap();
    let st = crate::portfolio::engine::replay(db.conn(), &book, d("2026-10-14")).unwrap();
    assert_eq!(
        st.quantity(),
        dec!(300),
        "100 + 200 from the split, without ×3 on top"
    );
}

/// Bonus shares: Yahoo reports it as a "split" of 1.1; it becomes a 10% bonus, and does not
/// enter when the trades already carry the new shares as a purchase with an attributed cost.
#[test]
fn yahoo_bonus_is_a_bonus_and_is_not_added_over_an_imported_buy() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        tx.execute(
            "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at) VALUES ('xp', 'XP', 'brokerage', 'BRL', '2020-01-01', 'x', 'x')",
            [],
        )?;
        for (id, tk) in [("a1", "ITSA4"), ("a2", "BBDC4")] {
            tx.execute(
                "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at) VALUES (?1, ?2, ?2, 'stock_br', 'BRL', 'x', 'x')",
                params![id, tk],
            )?;
        }
        for (id, asset, date, q, p) in [
            ("t1", "a1", "2024-01-02", "1000", "10"),
            // Bonus shares imported from the aggregator, with the attributed cost.
            ("t2", "a1", "2024-12-27", "100", "18.45"),
            ("t3", "a2", "2024-01-02", "1000", "15"),
        ] {
            tx.execute(
                "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, currency, created_at, updated_at)
                     VALUES (?1, ?2, 'xp', ?3, 'buy', ?4, ?5, 'BRL', 'x', 'x')",
                params![id, asset, date, q, p],
            )?;
        }
        Ok(())
    })
    .unwrap();
    let tasks = plan(db.conn(), d("2026-10-14")).unwrap();
    let series = || yahoo::YahooSeries {
        currency: Some("BRL".into()),
        bars: vec![],
        dividends: vec![],
        splits: vec![yahoo::YahooSplit {
            date: d("2024-12-23"),
            factor: dec!(1.1),
        }],
    };
    let fetched: Vec<_> = tasks
        .into_iter()
        .filter(|t| t.asset.id == "a1" || t.asset.id == "a2")
        .map(|t| (t, Fetched::Yahoo(Ok(series()))))
        .collect();
    assert_eq!(fetched.len(), 2);
    apply(db.conn_mut(), &fetched).unwrap();
    let actions = |asset: &str| -> Vec<(String, String)> {
        db.conn()
            .prepare("SELECT kind, factor FROM corporate_action WHERE asset_id = ?1")
            .unwrap()
            .query_map([asset], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    assert!(
        actions("a1").is_empty(),
        "the imported purchase already carries the bonus"
    );
    assert_eq!(
        actions("a2"),
        vec![("bonus".to_string(), "0.1".to_string())]
    );
    let held =
        crate::portfolio::engine::quantity_held(db.conn(), "a2", None, "2026-10-14").unwrap();
    assert_eq!(held, dec!(1100));
}

#[test]
#[ignore = "usa a rede: cargo test -- --ignored live_yahoo"]
fn live_yahoo() {
    let s = yahoo::fetch("PETR4.SA", add_months(today_local(), -1)).unwrap();
    assert!(s.bars.len() > 10);
    assert_eq!(s.currency.as_deref(), Some("BRL"));
    let b = yahoo::fetch("^BVSP", add_months(today_local(), -1)).unwrap();
    assert!(!b.bars.is_empty());
}

#[test]
fn renda_and_educa_names_find_their_maturity() {
    let mut all: tesouro::Prices = std::collections::HashMap::new();
    for (t, v) in [
        ("Tesouro Renda+ Aposentadoria Extra", "2049-12-15"),
        ("Tesouro Educa+", "2030-12-15"),
        ("Tesouro IPCA+", "2035-05-15"),
    ] {
        all.insert(
            (tesouro::normalize_title(t), d(v)),
            vec![(d("2026-10-15"), dec!(100))],
        );
    }
    let asset = |code: &str| Asset {
        id: "x".into(),
        ticker: None,
        name: code.into(),
        official_name: None,
        account_id: None,
        class: AssetClass::TreasuryBr,
        class_label: String::new(),
        market: None,
        currency: "BRL".into(),
        country: None,
        isin: None,
        cnpj: None,
        treasury_code: Some(code.into()),
        sector: None,
        segment: None,
        price_provider: None,
        provider_symbol: None,
        archived: false,
        notes: None,
        fixed_income: None,
        exchange: None,
        quote_symbol: None,
        crypto_kind: None,
    };
    assert!(match_treasury(&all, &asset("Tesouro Renda+ Aposentadoria Extra 2030")).is_ok());
    assert!(match_treasury(&all, &asset("Tesouro Educa+ 2026")).is_ok());
    assert!(match_treasury(&all, &asset("Tesouro IPCA+ 2035")).is_ok());
    assert!(match_treasury(&all, &asset("Tesouro IPCA+ 2045")).is_err());
}

/// Fixed server: returns the same quote for any paper and counts the requests.
struct FixedQuote(std::sync::Mutex<Vec<String>>);
impl crate::research::net::Fetcher for FixedQuote {
    fn get(
        &self,
        url: &str,
        _c: Option<&crate::research::net::FileMeta>,
        _ua: &str,
    ) -> crate::research::net::FetchResult {
        self.0.lock().unwrap().push(url.to_string());
        Ok(crate::research::net::Fetched::Body {
            bytes:
                br#"{"results":[{"symbol":"X","data":{"currency":"BRL","regularMarketPrice":36.5,
                    "regularMarketTime":"2026-10-21T20:07:00.000Z"}}]}"#
                    .to_vec(),
            meta: Default::default(),
        })
    }
}

#[test]
fn brapi_backs_up_yahoo_and_serves_chosen_assets_once_a_day() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        tx.execute(
            "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at) VALUES ('xp', 'XP', 'brokerage', 'BRL', '2024-01-01', 'x', 'x')",
            [],
        )?;
        for (id, t, class, provider) in [
            ("a1", "TAEE11", "stock_br", None),
            ("a2", "HGLG11", "fii", Some("brapi")),
            ("a3", "AAPL", "stock_us", None),
        ] {
            tx.execute(
                "INSERT INTO asset (id, ticker, name, class, currency, price_provider, created_at, updated_at)
                     VALUES (?1, ?2, ?2, ?3, ?4, ?5, 'x', 'x')",
                params![id, t, class, if class == "stock_us" { "USD" } else { "BRL" }, provider],
            )?;
            tx.execute(
                "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, currency, created_at, updated_at)
                     VALUES (?1, ?2, 'xp', '2026-01-10', 'buy', '10', '30', ?3, 'x', 'x')",
                params![format!("t{id}"), id, if class == "stock_us" { "USD" } else { "BRL" }],
            )?;
        }
        Ok(())
    })
    .unwrap();
    let tasks = plan(db.conn(), d("2026-10-21")).unwrap();
    let provider = |id: &str| tasks.iter().find(|t| t.asset.id == id).unwrap().provider;
    assert_eq!(provider("a1"), Provider::Yahoo);
    assert_eq!(provider("a2"), Provider::Brapi);
    // Yahoo failed for both Yahoo papers; brapi only covers the B3 one.
    let mut items: Vec<(PriceTask, Fetched)> = tasks
        .iter()
        .map(|t| {
            let f = match t.provider {
                Provider::Brapi => Fetched::Brapi(Err("pendente".into())),
                _ => Fetched::Yahoo(Err("Yahoo fora".into())),
            };
            (t.clone(), f)
        })
        .collect();
    let f = FixedQuote(Default::default());
    // No token: nothing changes.
    let mut ctx = BrapiCtx::default();
    assert!(brapi_pass(&mut items, &mut ctx, &f).is_empty());
    let mut ctx = BrapiCtx {
        token: Some("tok".into()),
        budget: 10,
        ..Default::default()
    };
    let asked = brapi_pass(&mut items, &mut ctx, &f);
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(f.0.lock().unwrap().iter().all(|u| !u.contains("AAPL")));
    let rep = apply(db.conn_mut(), &items).unwrap();
    let by = |id: &str| {
        rep.assets
            .iter()
            .find(|r| r.asset_id == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by("a1").source, "brapi:TAEE11");
    assert_eq!(by("a1").last_date.as_deref(), Some("2026-10-21"));
    assert!(by("a3").error.is_some());
    record_brapi(db.conn(), &asked).unwrap();
    let src: String = db
        .conn()
        .query_row("SELECT source FROM price WHERE asset_id = 'a2'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(src, "brapi");
    // The month's count went up and, on the same day, no paper goes back to brapi.
    assert_eq!(
        crate::research::brapi::state(db.conn())
            .unwrap()
            .since_check,
        2
    );
    let mut ctx = BrapiCtx::load(db.conn(), today_local()).unwrap();
    ctx.token = Some("tok".into());
    let mut again: Vec<(PriceTask, Fetched)> = tasks
        .iter()
        .map(|t| (t.clone(), Fetched::Yahoo(Err("Yahoo fora".into()))))
        .collect();
    assert!(brapi_pass(&mut again, &mut ctx, &f).is_empty());
    // No quota: the asset that chose brapi explains.
    let mut ctx = BrapiCtx {
        token: Some("tok".into()),
        budget: 0,
        ..Default::default()
    };
    let mut chosen: Vec<(PriceTask, Fetched)> = tasks
        .iter()
        .filter(|t| t.provider == Provider::Brapi)
        .map(|t| (t.clone(), Fetched::Brapi(Err("pendente".into()))))
        .collect();
    brapi_pass(&mut chosen, &mut ctx, &f);
    assert!(matches!(&chosen[0].1, Fetched::Brapi(Err(e)) if e.contains("limite")));
}
