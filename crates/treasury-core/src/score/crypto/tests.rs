//! Tests of the crypto and stablecoin metrics (synthetic data) and of the end-to-end score
//! (temporary vault, no network).

use std::sync::Arc;

use serde_json::{Value, json};

use super::*;
use crate::api::Api;
use crate::market::{PriceRow, upsert_prices};
use crate::paths::TreasuryPaths;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

fn facts_for(c: &coingecko::Coin, today: NaiveDate) -> Vec<Fact> {
    let mut v = vec![];
    let mut push = |k: &str, x: Option<f64>, cur: &str| {
        if let Some(f) = x.and_then(|x| fact(k, today, x, cur, "coingecko", "teste")) {
            v.push(f);
        }
    };
    push(keys::MCAP, c.market_cap_usd, "USD");
    push(keys::FDV, c.fdv_usd, "USD");
    push(keys::VOLUME, c.volume_usd, "USD");
    push(keys::RANK, c.rank, "count");
    push(keys::CIRCULATING, c.circulating, "count");
    push(keys::MAX_SUPPLY, c.max_supply, "count");
    push(keys::WATCHLIST, c.watchlist_users, "count");
    push(keys::COMMITS, c.commits_4w, "count");
    push(keys::STARS, c.stars, "count");
    push(keys::ATH_DRAWDOWN, c.ath_drawdown, "ratio");
    v
}

/// Daily prices swinging ±3% (high volatility) for 365 days.
fn daily(today: NaiveDate, base: f64, swing: f64) -> Vec<Point> {
    (0..365)
        .map(|i| {
            let k = if i % 2 == 0 { 1.0 + swing } else { 1.0 };
            (today - chrono::Duration::days(364 - i), base * k)
        })
        .collect()
}

#[test]
fn crypto_metrics_by_hand() {
    let today = d("2026-10-16");
    let c = coingecko::parse_coin(coingecko::tests::COIN.as_bytes()).unwrap();
    let mut facts = facts_for(&c, today);
    facts.push(
        fact(
            keys::SUPPLY_GROWTH,
            today,
            0.008,
            "ratio",
            "coingecko",
            "teste",
        )
        .unwrap(),
    );
    facts.push(fact(keys::TVL, today, 4.3e9, "USD", "defillama", "teste").unwrap());
    let meta = CoinMeta {
        genesis_date: Some("2009-01-03".into()),
        ..Default::default()
    };
    let prices = daily(today, 400_000.0, 0.03);
    let o = crypto_metrics(&CryptoInput {
        id: None,
        facts: &facts,
        meta: Some(&meta),
        stable: None,
        prices: &prices,
        price_currency: "BRL",
        usd_brl: Some((5.0, "2026-10-16".into())),
        today,
    });
    let v = |k: &str| o.metrics[k].value;
    // US$ 1.6 trillion × 5 = R$ 8 trillion.
    assert!((v("crypto_market_cap").unwrap() - 8e12).abs() < 1.0);
    assert!((v("crypto_fdv_to_mcap").unwrap() - 1.05).abs() < 1e-12);
    assert!((v("crypto_supply_emitted").unwrap() - 19.9 / 21.0).abs() < 1e-12);
    assert!((v("crypto_turnover").unwrap() - 0.025).abs() < 1e-12);
    assert!((v("crypto_tvl").unwrap() - 2.15e10).abs() < 1.0);
    assert!((v("crypto_ath_discount").unwrap() - 0.365).abs() < 1e-12);
    let age = (today - d("2009-01-03")).num_days() as f64 / 365.25;
    assert!((v("crypto_age_years").unwrap() - age).abs() < 1e-12);
    // Rises 3% and comes back every day: drawdown 1 − 1/1.03.
    assert!((v("crypto_max_drawdown").unwrap() - (1.0 - 1.0 / 1.03)).abs() < 1e-9);
    assert!(v("crypto_volatility").unwrap() > 0.5);
    assert!(o.notes.iter().any(|n| n.contains("câmbio")));
    // No exchange rate: the amounts in reais are missing, with the reason.
    let o2 = crypto_metrics(&CryptoInput {
        id: None,
        facts: &facts,
        meta: None,
        stable: None,
        prices: &[],
        price_currency: "BRL",
        usd_brl: None,
        today,
    });
    assert!(
        o2.metrics["crypto_market_cap"]
            .missing
            .as_deref()
            .unwrap()
            .contains("dólar")
    );
    assert!(o2.metrics["crypto_volatility"].missing.is_some());
}

/// Price against the coin's own history and momentum, from the daily closes.
#[test]
fn attractiveness_from_the_price_history() {
    let today = d("2026-10-16");
    let c = coingecko::parse_coin(coingecko::tests::COIN.as_bytes()).unwrap();
    let facts = facts_for(&c, today);
    let input = |prices: &[Point]| {
        crypto_metrics(&CryptoInput {
            id: Some("bitcoin"),
            facts: &facts,
            meta: None,
            stable: None,
            prices,
            price_currency: "BRL",
            usd_brl: Some((5.0, "2026-10-16".into())),
            today,
        })
    };
    // 100 for 264 days, then 200 for 100 days, the last close at 150.
    let mut prices: Vec<Point> = (0..365)
        .map(|i| {
            (
                today - chrono::Duration::days(364 - i),
                if i < 264 { 100.0 } else { 200.0 },
            )
        })
        .collect();
    prices[364].1 = 150.0;
    let o = input(&prices);
    let v = |k: &str| o.metrics[k].value.unwrap();
    // Last 200 closes: 99 at 100, 100 at 200 and the last at 150.
    let mean = (99.0 * 100.0 + 100.0 * 200.0 + 150.0) / 200.0;
    assert!((v("crypto_price_to_ma200") - 150.0 / mean).abs() < 1e-12);
    // Halfway between the low (100) and the high (200) of the 12 months.
    assert!((v("crypto_range_position") - 0.5).abs() < 1e-12);
    // From 12 months back (100) to 1 month back (200): the last month is left out.
    assert!((v("crypto_momentum_12_1") - 1.0).abs() < 1e-12);
    assert!((v("crypto_ath_discount") - 0.365).abs() < 1e-12);
    // Six months of prices: no 200-day average and no 12-month momentum.
    let short = input(&prices[185..]);
    assert!(short.metrics["crypto_price_to_ma200"].value.is_none());
    assert!(short.metrics["crypto_momentum_12_1"].value.is_none());
    assert!(short.metrics["crypto_range_position"].value.is_some());
    // A flat price has no position in a range.
    let flat: Vec<Point> = prices.iter().map(|p| (p.0, 100.0)).collect();
    assert!(
        input(&flat).metrics["crypto_range_position"]
            .value
            .is_none()
    );
}

/// Price against use: by what the coin is, and only inside the scale.
#[test]
fn price_against_use_by_kind_and_inside_the_scale() {
    let today = d("2026-10-16");
    let c = coingecko::parse_coin(coingecko::tests::COIN.as_bytes()).unwrap();
    // Market cap of the fixture: US$ 1.6 trillion.
    let with = |extra: &[(&str, f64)], when: NaiveDate| {
        let mut facts = facts_for(&c, today);
        for (k, x) in extra {
            facts.push(fact(k, when, *x, "USD", "defillama", "teste").unwrap());
        }
        facts
    };
    let run = |id: &str, facts: &[Fact]| {
        crypto_metrics(&CryptoInput {
            id: Some(id),
            facts,
            meta: None,
            stable: None,
            prices: &[],
            price_currency: "USD",
            usd_brl: Some((5.0, "2026-10-16".into())),
            today,
        })
    };
    let network = with(
        &[
            (keys::CHAIN_FEES, 1.6e10),
            (keys::TVL, 4.0e9),
            (keys::PROTOCOL_REVENUE, 1.0e6),
            (keys::MVRV, 1.12),
        ],
        today,
    );
    let o = run("solana", &network);
    let v = |k: &str| o.metrics[k].value;
    assert!((v("crypto_mcap_to_fees").unwrap() - 100.0).abs() < 1e-9);
    assert!((v("crypto_mcap_to_tvl").unwrap() - 400.0).abs() < 1e-9);
    // 1.6 million times the revenue: past the end of the scale, so left out (not a zero).
    assert_eq!(v("crypto_protocol_mcap_to_revenue"), None);
    assert!(
        o.metrics["crypto_protocol_mcap_to_revenue"]
            .missing
            .as_deref()
            .unwrap()
            .contains("escala")
    );
    assert_eq!(v("crypto_protocol_mcap_to_tvl"), None);
    assert_eq!(v("crypto_mvrv"), Some(1.12));
    assert_eq!(kind_of(Some("solana"), &network, today), CoinKind::Network);
    // A payment coin: fees and value locked do not measure its price; the MVRV does.
    let o = run("bitcoin", &network);
    assert_eq!(o.metrics["crypto_mcap_to_fees"].value, None);
    assert_eq!(o.metrics["crypto_mcap_to_tvl"].value, None);
    assert!(
        o.metrics["crypto_mcap_to_fees"]
            .missing
            .as_deref()
            .unwrap()
            .contains("reserva de valor")
    );
    assert_eq!(o.metrics["crypto_mvrv"].value, Some(1.12));
    assert_eq!(
        kind_of(Some("bitcoin"), &network, today),
        CoinKind::Currency
    );
    // The token of a protocol: its revenue and its value locked (which is also the TVL of
    // the adoption dimension).
    let protocol = with(
        &[
            (keys::PROTOCOL_REVENUE, 8.0e10),
            (keys::PROTOCOL_TVL, 1.6e12),
        ],
        today,
    );
    let o = run("aave", &protocol);
    assert!((o.metrics["crypto_protocol_mcap_to_revenue"].value.unwrap() - 20.0).abs() < 1e-9);
    assert!((o.metrics["crypto_protocol_mcap_to_tvl"].value.unwrap() - 1.0).abs() < 1e-9);
    assert!((o.metrics["crypto_tvl"].value.unwrap() - 8.0e12).abs() < 1.0);
    assert_eq!(kind_of(Some("aave"), &protocol, today), CoinKind::Protocol);
    assert_eq!(
        kind_of(Some("pepe"), &facts_for(&c, today), today),
        CoinKind::Token
    );
    // Use data of two weeks ago is not the coin's use now.
    let old = with(
        &[(keys::PROTOCOL_REVENUE, 8.0e10), (keys::MVRV, 1.12)],
        today - chrono::Duration::days(14),
    );
    let o = run("aave", &old);
    assert_eq!(o.metrics["crypto_protocol_mcap_to_revenue"].value, None);
    assert_eq!(o.metrics["crypto_mvrv"].value, None);
    assert_eq!(kind_of(Some("aave"), &old, today), CoinKind::Token);
    // Without a genesis date, the first price on record is the age.
    let meta = CoinMeta {
        first_price: Some("2020-10-16".into()),
        ..Default::default()
    };
    let o = crypto_metrics(&CryptoInput {
        id: Some("aave"),
        facts: &protocol,
        meta: Some(&meta),
        stable: None,
        prices: &[],
        price_currency: "USD",
        usd_brl: None,
        today,
    });
    let age = (today - d("2020-10-16")).num_days() as f64 / 365.25;
    assert!((o.metrics["crypto_age_years"].value.unwrap() - age).abs() < 1e-12);
    assert!(
        o.metrics["crypto_age_years"]
            .note
            .as_deref()
            .unwrap()
            .contains("primeira cotação")
    );
}

/// Attractiveness is a sub-score apart: the price never moves the score, and a dimension
/// without data is left out of it instead of imputed.
#[test]
fn attractiveness_stays_out_of_the_score() {
    let today = d("2026-10-16");
    let m = crate::score::methodology();
    let profile = &m.profiles["crypto/default"];
    let c = coingecko::parse_coin(coingecko::tests::COIN.as_bytes()).unwrap();
    let score = |ath: f64, mvrv: Option<f64>| {
        let mut facts: Vec<Fact> = facts_for(&c, today)
            .into_iter()
            .filter(|f| f.item != keys::ATH_DRAWDOWN)
            .collect();
        facts.push(
            fact(
                keys::ATH_DRAWDOWN,
                today,
                ath,
                "ratio",
                "coingecko",
                "teste",
            )
            .unwrap(),
        );
        facts.extend(mvrv.and_then(|x| fact(keys::MVRV, today, x, "ratio", "coinmetrics", "t")));
        let o = crypto_metrics(&CryptoInput {
            id: Some("bitcoin"),
            facts: &facts,
            meta: None,
            stable: None,
            prices: &daily(today, 400_000.0, 0.03),
            price_currency: "BRL",
            usd_brl: Some((5.0, "2026-10-16".into())),
            today,
        });
        engine::run(engine::Input {
            m,
            profile,
            id: None,
            sector: None,
            sector_label: None,
            segment: "default",
            segment_label: "Criptoativo",
            metrics: &o.metrics,
            peers: &[],
            flags: vec![],
            data_date: Some(today),
            today,
            extra_confidence: vec![],
        })
    };
    let (near, far) = (score(0.05, None), score(0.9, None));
    // 90% below the all-time high: far more attractive, exactly as robust.
    assert!(far.attractiveness.unwrap() > near.attractiveness.unwrap() + 10.0);
    assert_eq!(far.score, near.score);
    assert_eq!(far.health, near.health);
    assert_eq!(far.confidence, near.confidence);
    assert_eq!(far.score, far.health);
    let dim = |o: &engine::Output, k: &str| {
        o.dimensions
            .iter()
            .find(|d| d.key == k)
            .map(|d| (d.score, d.imputed, d.attractiveness))
            .unwrap()
    };
    // No use data: the dimension has no grade and is not imputed; the attractiveness is
    // the weighted mean of the other two (weights 50 and 15).
    assert_eq!(dim(&far, "crypto_preco_uso"), (None, false, true));
    let (h, mo) = (
        dim(&far, "crypto_preco_historico").0.unwrap(),
        dim(&far, "crypto_momentum").0.unwrap(),
    );
    assert!((far.attractiveness.unwrap() - (50.0 * h + 15.0 * mo) / 65.0).abs() < 0.11);
    // Nothing of the attractiveness is listed as missing data of the score.
    assert!(!far.missing.iter().any(|x| x.key == "crypto_mvrv"));
    // One use metric is enough for the dimension to count (MVRV 0.7 = 100).
    let cheap = score(0.9, Some(0.7));
    assert_eq!(dim(&cheap, "crypto_preco_uso").0, Some(100.0));
    assert!(cheap.attractiveness.unwrap() > far.attractiveness.unwrap());
    assert_eq!(cheap.score, far.score);
}

#[test]
fn stablecoin_parity_from_usd_history() {
    let today = d("2026-10-16");
    let mut facts = vec![];
    for i in 0..300 {
        let px = if i == 150 {
            0.96
        } else {
            1.0 + if i % 2 == 0 { 0.001 } else { -0.001 }
        };
        facts.push(
            fact(
                keys::PRICE_DAILY,
                today - chrono::Duration::days(299 - i),
                px,
                "USD",
                "defillama",
                "teste",
            )
            .unwrap(),
        );
    }
    let stable = defillama::parse_stables(defillama::tests::STABLES.as_bytes()).unwrap()[0].clone();
    let o = crypto_metrics(&CryptoInput {
        id: None,
        facts: &facts,
        meta: None,
        stable: Some(&stable),
        prices: &[],
        price_currency: "BRL",
        usd_brl: Some((5.0, "2026-10-16".into())),
        today,
    });
    let v = |k: &str| o.metrics[k].value.unwrap();
    assert!((v("stable_max_deviation") - 0.04).abs() < 1e-9);
    // One day above 0.5% in 300 (the window is 12 months).
    assert!((v("stable_depeg_days") - 1.0 / 300.0).abs() < 1e-9);
    assert!((v("stable_mean_deviation") - (299.0 * 0.001 + 0.04) / 300.0).abs() < 1e-9);
    assert_eq!(v("stable_backing"), 75.0);
    // Market cap from DefiLlama's circulating supply (no CoinGecko).
    assert!((v("crypto_market_cap") - 183489807303.1 * 0.9993 * 5.0).abs() < 1.0);
    let m = crate::score::methodology();
    let flags = crypto_flags(m, true, Some("algorithmic"), &o.metrics);
    let keys: Vec<&str> = flags.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, vec!["stable_depeg", "stable_algorithmic"]);
}

#[test]
fn ids_from_the_asset_the_table_and_the_lists() {
    let mut a = crate::assets::Asset {
        id: "a".into(),
        ticker: Some("btc-usd".into()),
        name: "Bitcoin".into(),
        official_name: None,
        account_id: None,
        class: crate::assets::AssetClass::Crypto,
        class_label: String::new(),
        market: None,
        currency: "USD".into(),
        country: None,
        isin: None,
        cnpj: None,
        treasury_code: None,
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
    let reg = CryptoRegistry::default();
    assert_eq!(symbol_of(&a).as_deref(), Some("BTC"));
    assert_eq!(local_id(&a, &reg).as_deref(), Some("bitcoin"));
    a.price_provider = Some("coingecko".into());
    a.provider_symbol = Some("wrapped-bitcoin".into());
    assert_eq!(local_id(&a, &reg).as_deref(), Some("wrapped-bitcoin"));
    // Symbol not in the table: DefiLlama's list of chains.
    let mut reg = CryptoRegistry::default();
    reg.chains
        .insert("hyperliquid".into(), ("HYPE".into(), 1e9));
    a.price_provider = None;
    a.ticker = Some("HYPE".into());
    assert_eq!(local_id(&a, &reg).as_deref(), Some("hyperliquid"));
    assert!(is_stablecoin(&reg, None, Some("USDC")));
    assert!(!is_stablecoin(&reg, Some("hyperliquid"), Some("HYPE")));
}

// ---------------------------------------------------------------------------
// End to end

struct Env {
    _dir: tempfile::TempDir,
    api: Arc<Api>,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = Arc::new(Api::new_unlocked_process(paths).unwrap());
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "Família Teste"}),
    )
    .unwrap();
    Env { _dir: dir, api }
}

fn create(api: &Api, input: Value) -> String {
    let v = api.call("assets.create", input).unwrap();
    let id = v["id"].as_str().unwrap().to_string();
    api.call("portfolio.watch", json!({"asset_id": id}))
        .unwrap();
    id
}

fn seed(api: &Api, asset: &str, id: &str, facts: &[Fact], prices: &[Point]) {
    api.with_session(|s, _| {
        let c = s.db.conn();
        store::upsert_facts(c, &issuer(id), facts, "2026-10-16T00:00:00Z")?;
        let rows: Vec<PriceRow> = prices
            .iter()
            .map(|(d, p)| PriceRow {
                date: *d,
                open: None,
                high: None,
                low: None,
                close: Decimal::from_f64(*p).unwrap().round_dp(8),
                adj_close: None,
                volume: None,
            })
            .collect();
        upsert_prices(c, asset, &rows, "teste")?;
        crate::fx::set_manual(
            c,
            &crate::fx::FxRateInput {
                base: "USD".into(),
                quote: "BRL".into(),
                date: fmt_date(crate::time::today_local()),
                rate: "5".into(),
            },
        )?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn scores_a_crypto_and_a_stablecoin() {
    let e = env();
    let today = crate::time::today_local();
    let btc = create(
        &e.api,
        json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "market": "CRYPTO"}),
    );
    let c = coingecko::parse_coin(coingecko::tests::COIN.as_bytes()).unwrap();
    let mut facts = facts_for(&c, today);
    facts.push(
        fact(
            keys::SUPPLY_GROWTH,
            today,
            0.008,
            "ratio",
            "coingecko",
            "teste",
        )
        .unwrap(),
    );
    facts.push(fact(keys::TVL, today, 4.3e9, "USD", "defillama", "teste").unwrap());
    seed(
        &e.api,
        &btc,
        "bitcoin",
        &facts,
        &daily(today, 400_000.0, 0.02),
    );
    e.api
        .with_session(|s, _| {
            let mut reg = load(s.db.conn())?;
            reg.coins.insert(
                "bitcoin".into(),
                CoinMeta {
                    name: "Bitcoin".into(),
                    symbol: "BTC".into(),
                    genesis_date: Some("2009-01-03".into()),
                    ..Default::default()
                },
            );
            save(s.db.conn(), &reg)?;
            Ok(())
        })
        .unwrap();
    let s: Value = e.api.call("score.get", json!({"asset_id": btc})).unwrap();
    assert_eq!(s["asset_class"], "crypto");
    assert_eq!(s["segment"], "default");
    assert_eq!(
        s["status"],
        "ok",
        "{}",
        serde_json::to_string_pretty(&s).unwrap()
    );
    assert!(
        s["notes"]
            .to_string()
            .contains("não se compara diretamente com ações")
    );
    // Without the paid on-chain data (active addresses, concentration, hacks…): unavailable.
    let missing: Vec<&str> = s["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["key"].as_str())
        .collect();
    assert!(missing.contains(&"crypto_active_addresses"), "{missing:?}");

    // Stablecoin: its own segment from the symbol table, parity from the dollar prices.
    let usdt = create(
        &e.api,
        json!({"ticker": "USDT", "name": "Tether", "class": "crypto", "market": "CRYPTO"}),
    );
    let t = coingecko::parse_coin(coingecko::tests::STABLE.as_bytes()).unwrap();
    let mut facts = facts_for(&t, today);
    for i in 0..300 {
        facts.push(
            fact(
                keys::PRICE_DAILY,
                today - chrono::Duration::days(299 - i),
                1.0005,
                "USD",
                "defillama",
                "teste",
            )
            .unwrap(),
        );
    }
    seed(&e.api, &usdt, "tether", &facts, &[]);
    e.api
        .with_session(|s, _| {
            let mut reg = load(s.db.conn())?;
            let st = defillama::parse_stables(defillama::tests::STABLES.as_bytes())
                .map_err(crate::error::Error::invalid)?;
            reg.stables.insert("tether".into(), st[0].clone());
            save(s.db.conn(), &reg)?;
            Ok(())
        })
        .unwrap();
    let s: Value = e.api.call("score.get", json!({"asset_id": usdt})).unwrap();
    assert_eq!(s["segment"], "stablecoin");
    assert_eq!(
        s["status"],
        "ok",
        "{}",
        serde_json::to_string_pretty(&s).unwrap()
    );
    let parity = s["dimensions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["key"] == "stable_paridade")
        .unwrap();
    assert!(parity["score"].as_f64().unwrap() > 90.0);
    // No dollar prices: the (critical) parity is missing.
    let usdc = create(
        &e.api,
        json!({"ticker": "USDC", "name": "USD Coin", "class": "crypto", "market": "CRYPTO"}),
    );
    let s: Value = e.api.call("score.get", json!({"asset_id": usdc})).unwrap();
    assert_eq!(s["status"], "insufficient_data");
    assert!(s["band_meaning"].as_str().unwrap().contains("paridade"));
}

#[test]
fn sync_collects_coingecko_and_defillama_and_backs_off() {
    use crate::research::sync::{SyncArgs, SyncSource, run_with};
    use crate::score::funds::tests::Fixtures;
    let e = env();
    let today = crate::time::today_local();
    let btc = create(
        &e.api,
        json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "market": "CRYPTO"}),
    );
    create(
        &e.api,
        json!({"ticker": "USDT", "name": "Tether", "class": "crypto", "market": "CRYPTO"}),
    );
    let day = 86_400_000i64;
    let chart = format!(
        r#"{{"prices":[[0,10.0],[{a},20.0]],"market_caps":[[0,1000.0],[{a},2040.0]]}}"#,
        a = 365 * day
    );
    let llama_chart =
        r#"{"coins":{"coingecko:x":{"prices":[{"timestamp":1792000019,"price":1.0}]}}}"#;
    let mut f = Fixtures::new(vec![
        (
            defillama::CHAINS_URL.into(),
            defillama::tests::CHAINS.as_bytes().to_vec(),
        ),
        (
            defillama::STABLES_URL.into(),
            defillama::tests::STABLES.as_bytes().to_vec(),
        ),
        (
            coingecko::coin_url("bitcoin"),
            coingecko::tests::COIN.as_bytes().to_vec(),
        ),
        (coingecko::chart_url("bitcoin"), chart.into_bytes()),
        (
            defillama::chart_url("bitcoin", today),
            llama_chart.as_bytes().to_vec(),
        ),
        (
            defillama::chart_url("tether", today),
            llama_chart.as_bytes().to_vec(),
        ),
        (
            defillama::MCAPS_URL.into(),
            br#"{"coingecko:bitcoin":{"mcap":1.6e12},"coingecko:tether":{"mcap":1.8e11}}"#.to_vec(),
        ),
        (
            onchain::HACKS_URL.into(),
            br#"[{"date":1546300800,"name":"Ethereum Classic","targetType":"Chain"}]"#.to_vec(),
        ),
        (
            onchain::CM_CATALOG_URL.into(),
            br#"{"data":[{"asset":"btc","metrics":[{"metric":"AdrActCnt","frequencies":[{"frequency":"1d","community":true}]}]}]}"#.to_vec(),
        ),
        (
            onchain::cm_addresses_url(&["btc".into()], today),
            format!(
                r#"{{"data":[{{"asset":"btc","time":"{}T00:00:00.000000000Z","AdrActCnt":"650000"}}]}}"#,
                crate::time::fmt_date(today - chrono::Duration::days(1))
            )
            .into_bytes(),
        ),
        (
            onchain::MEMPOOL_POOLS_URL.into(),
            br#"{"pools":[{"blockCount":600},{"blockCount":408}]}"#.to_vec(),
        ),
    ]);
    // CoinGecko refuses Tether: the rest goes on.
    f.errors
        .insert(coingecko::coin_url("tether"), "HTTP 429".into());
    let args = SyncArgs {
        force: None,
        sources: Some(vec![SyncSource::Crypto]),
    };
    let rep = run_with(&e.api, &args, &f, today).unwrap();
    let errors: Vec<&str> = rep
        .items
        .iter()
        .filter(|i| i.error.is_some())
        .map(|i| i.label.as_str())
        .collect();
    assert_eq!(errors, vec!["CoinGecko: tether"], "{:?}", rep.items);
    let (reg, facts) = e
        .api
        .with_session(|s, _| {
            Ok((
                load(s.db.conn())?,
                store::load_facts(s.db.conn(), &issuer("bitcoin"))?,
            ))
        })
        .unwrap();
    assert_eq!(reg.ids.get(&btc).map(String::as_str), Some("bitcoin"));
    assert!(reg.stables.contains_key("tether"));
    assert!(reg.chains.contains_key("bitcoin"));
    assert_eq!(
        reg.coins["bitcoin"].genesis_date.as_deref(),
        Some("2009-01-03")
    );
    let items: std::collections::BTreeSet<&str> = facts.iter().map(|f| f.item.as_str()).collect();
    for k in [
        keys::MCAP,
        keys::SUPPLY_GROWTH,
        keys::TVL,
        keys::MCAP_LLAMA,
        keys::PRICE_DAILY,
        keys::INCIDENTS,
        keys::ACTIVE_ADDRESSES,
        keys::NAKAMOTO,
    ] {
        assert!(items.contains(k), "{k}: {items:?}");
    }
    let val = |k: &str| {
        facts
            .iter()
            .find(|f| f.item == k)
            .map(|f| f.value.to_string())
            .unwrap_or_default()
    };
    assert_eq!(val(keys::INCIDENTS), "0");
    assert_eq!(val(keys::ACTIVE_ADDRESSES), "650000");
    assert_eq!(val(keys::NAKAMOTO), "1");
    // Tether (stablecoin) is left out of the on-chain data.
    let tether = e
        .api
        .with_session(|s, _| store::load_facts(s.db.conn(), &issuer("tether")))
        .unwrap();
    assert!(!tether.iter().any(|f| f.item == keys::INCIDENTS));
    // After the failure on tether, no other request to CoinGecko in this collection (bitcoin
    // comes first in the id order).
    let calls = f.calls.lock().unwrap().clone();
    let cg_after = calls
        .iter()
        .skip_while(|u| **u != coingecko::coin_url("tether"))
        .filter(|u| u.contains("coingecko.com"))
        .count();
    assert_eq!(cg_after, 1, "{calls:?}");
}

/// With the person's Demo key, every CoinGecko request carries it in the header and nowhere
/// else; the other sources never see it. Only the interface may store or remove the key.
#[test]
fn the_coingecko_key_goes_in_the_header_of_coingecko_requests_only() {
    use crate::research::sync::{SyncArgs, SyncSource, run_with};
    use crate::score::funds::tests::Fixtures;
    let e = env();
    let today = crate::time::today_local();
    create(
        &e.api,
        json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "market": "CRYPTO"}),
    );
    let key = "CG-chave-inventada-de-teste";
    assert_eq!(
        e.api.call("market.data_sources", json!({})).unwrap()["coingecko_key_set"],
        false
    );
    e.api
        .call("market.set_coingecko_key", json!({"key": key}))
        .unwrap();
    assert_eq!(
        e.api.call("market.data_sources", json!({})).unwrap()["coingecko_key_set"],
        true
    );
    assert!(crate::export::is_secret_setting(coingecko::KEY_SETTING));
    let f = Fixtures::new(vec![(
        coingecko::coin_url("bitcoin"),
        coingecko::tests::COIN.as_bytes().to_vec(),
    )]);
    let args = SyncArgs {
        force: None,
        sources: Some(vec![SyncSource::Crypto]),
    };
    run_with(&e.api, &args, &f, today).unwrap();
    let keyed = f.keyed.lock().unwrap().clone();
    assert!(!keyed.is_empty());
    for (url, header) in &keyed {
        assert!(url.contains("api.coingecko.com"), "{url}");
        assert_eq!(header, &format!("{}={key}", coingecko::KEY_HEADER));
    }
    let calls = f.calls.lock().unwrap().clone();
    assert!(calls.iter().any(|u| u.contains("llama.fi")));
    assert!(calls.iter().all(|u| !u.contains(key)), "{calls:?}");
    // A bad value is refused; an empty one removes the key.
    assert!(
        e.api
            .call("market.set_coingecko_key", json!({"key": "curta"}))
            .is_err()
    );
    e.api
        .call("market.set_coingecko_key", json!({"key": ""}))
        .unwrap();
    let f = Fixtures::new(vec![]);
    let forced = SyncArgs {
        force: Some(true),
        sources: Some(vec![SyncSource::Crypto]),
    };
    run_with(&e.api, &forced, &f, today).unwrap();
    assert!(f.keyed.lock().unwrap().is_empty());
}

/// A stablecoin in the portfolio: the position says which currency it follows, the summary
/// counts it in that currency and, away from its peg, the family gets a warning.
#[test]
fn a_held_stablecoin_counts_in_its_peg_currency_and_warns_off_the_peg() {
    let e = env();
    let today = crate::time::today_local();
    let call = |c: &str, a: Value| e.api.call(c, a).unwrap();
    let acc = call(
        "accounts.create",
        json!({"name": "Corretora", "kind": "brokerage"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let coin = |ticker: &str, name: &str| {
        create(
            &e.api,
            json!({"ticker": ticker, "name": name, "class": "crypto", "market": "CRYPTO", "currency": "BRL"}),
        )
    };
    let (usdt, btc, brz) = (
        coin("USDT", "Tether"),
        coin("BTC", "Bitcoin"),
        coin("BRZ", "Brazilian Digital Token"),
    );
    // Dollar at 5: USDT is worth 0.991 dollar (0.9% below the peg, from the score's daily
    // dollar prices); BRZ, quoted in its own peg currency, 1.002 (inside the 0.5% limit).
    let usd = fact(keys::PRICE_DAILY, today, 0.991, "USD", "defillama", "teste").unwrap();
    seed(&e.api, &usdt, "tether", &[usd], &[(today, 4.955)]);
    seed(&e.api, &btc, "bitcoin", &[], &[(today, 300_000.0)]);
    seed(&e.api, &brz, "brz", &[], &[(today, 1.002)]);
    let bought = fmt_date(today - chrono::Duration::days(30));
    for (asset, qty, price) in [
        (&usdt, "1000", "5"),
        (&btc, "0.01", "250000"),
        (&brz, "500", "1"),
    ] {
        call(
            "portfolio.create_trade",
            json!({"asset_id": asset, "account_id": acc, "date": bought, "side": "buy",
                   "quantity": qty, "price": price}),
        );
    }
    let s = call("portfolio.summary", json!({}));
    let peg = |id: &str| {
        s["positions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["asset"]["id"] == *id)
            .unwrap()["asset"]["stable_peg"]
            .clone()
    };
    assert_eq!(peg(&usdt), "USD");
    assert_eq!(peg(&brz), "BRL");
    assert!(peg(&btc).is_null());
    // The dollar line is the stablecoin; bitcoin follows no currency; the real line is BRZ.
    let lines: Vec<(Value, i64, i64)> = s["by_currency"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["currency"].clone(),
                c["market_value_base"].as_i64().unwrap(),
                c["stablecoins_base"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        vec![
            (json!("USD"), 495_500, 495_500),
            (Value::Null, 300_000, 0),
            (json!("BRL"), 50_100, 50_100),
        ]
    );
    let total: f64 = s["by_currency"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["weight"].as_f64().unwrap())
        .sum();
    assert!((total - 1.0).abs() < 1e-9);
    // The concentration report carries the peg with the asset.
    let conc = call("portfolio.concentration", json!({}));
    assert!(conc.to_string().contains(r#""stable_peg":"USD""#));

    let depeg = |api: &Api| -> Vec<crate::insights::Insight> {
        api.with_session(|s, _| crate::insights::compute(s.db.conn(), today))
            .unwrap()
            .items
            .into_iter()
            .filter(|i| i.kind == crate::insights::InsightKind::StablecoinDepeg)
            .collect()
    };
    let got = depeg(&e.api);
    assert_eq!(got.len(), 1, "{got:?}");
    let w = &got[0];
    assert_eq!(w.tone, crate::insights::InsightTone::Warning);
    assert_eq!(w.title, "USDT está 0,90% abaixo da paridade");
    assert!(w.body.contains("0,9910 USD"), "{}", w.body);
    assert!(w.body.contains("0,5%"), "{}", w.body);
    assert_eq!(w.screen.as_deref(), Some(format!("ativo/{usdt}").as_str()));
    assert_eq!(w.data["source"], "defillama");
    // It reaches the "to resolve" list with the way to the asset.
    let attention = e
        .api
        .with_session(|s, _| crate::attention::list(s.db.conn(), today))
        .unwrap();
    let item = attention
        .items
        .iter()
        .find(|i| i.kind == "stablecoin_depeg")
        .expect("depeg in the attention list");
    assert_eq!(
        item.route.as_deref(),
        Some(format!("/ativo/{usdt}").as_str())
    );
    // A reading too old says nothing about now.
    let old = fact(
        keys::PRICE_DAILY,
        today - chrono::Duration::days(PARITY_MAX_AGE_DAYS + 1),
        0.95,
        "USD",
        "defillama",
        "teste",
    )
    .unwrap();
    e.api
        .with_session(|s, _| {
            let c = s.db.conn();
            c.execute(
                "DELETE FROM fundamental WHERE issuer_id = ?1",
                [issuer("tether")],
            )?;
            store::upsert_facts(c, &issuer("tether"), &[old], "2026-10-16T00:00:00Z")?;
            Ok(())
        })
        .unwrap();
    assert!(depeg(&e.api).is_empty());
    // Back to the fresh reading, then sold: nothing held, no warning.
    let usd = fact(keys::PRICE_DAILY, today, 1.012, "USD", "defillama", "teste").unwrap();
    seed(&e.api, &usdt, "tether", &[usd], &[]);
    let got = depeg(&e.api);
    assert_eq!(got[0].title, "USDT está 1,20% acima da paridade");
    call(
        "portfolio.create_trade",
        json!({"asset_id": usdt, "account_id": acc, "date": fmt_date(today), "side": "sell",
               "quantity": "1000", "price": "5"}),
    );
    assert!(depeg(&e.api).is_empty());
}

#[test]
fn pegs_from_the_list_the_symbol_and_the_category() {
    let asset = |ticker: &str| Asset {
        id: "a".into(),
        ticker: Some(ticker.into()),
        name: "Moeda".into(),
        official_name: None,
        account_id: None,
        class: crate::assets::AssetClass::Crypto,
        class_label: String::new(),
        market: None,
        currency: "USD".into(),
        country: None,
        isin: None,
        cnpj: None,
        treasury_code: None,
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
    let mut reg = CryptoRegistry::default();
    // Known symbols, without any collected data.
    assert_eq!(stable_peg(&asset("USDC"), &reg).as_deref(), Some("USD"));
    assert_eq!(stable_peg(&asset("EURC-USD"), &reg).as_deref(), Some("EUR"));
    assert_eq!(stable_peg(&asset("BRZ"), &reg).as_deref(), Some("BRL"));
    assert_eq!(stable_peg(&asset("BTC"), &reg), None);
    // The DefiLlama list answers first: the real, a variable peg and a new coin.
    let stable = |id: &str, symbol: &str, peg: &str| defillama::Stable {
        gecko_id: id.into(),
        symbol: symbol.into(),
        peg_type: peg.into(),
        ..Default::default()
    };
    for s in [
        stable("moeda-nova", "NOVA", "peggedGBP"),
        stable("brz", "BRZ", "peggedREAL"),
        stable("variavel", "VARI", "peggedVAR"),
    ] {
        reg.stables.insert(s.gecko_id.clone(), s);
    }
    assert_eq!(stable_peg(&asset("NOVA"), &reg).as_deref(), Some("GBP"));
    assert_eq!(stable_peg(&asset("BRZ"), &reg).as_deref(), Some("BRL"));
    assert_eq!(stable_peg(&asset("VARI"), &reg), None);
    // Another class never is a stablecoin, whatever the ticker.
    let mut stock = asset("USDT");
    stock.class = crate::assets::AssetClass::StockUs;
    assert_eq!(stable_peg(&stock, &reg), None);
}

#[test]
fn coingecko_data_older_than_a_day_is_stale() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-11-18T12:00:00Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    assert!(!super::coingecko_stale("2026-11-17T12:00:01Z", now));
    assert!(super::coingecko_stale("2026-11-17T12:00:00Z", now));
    assert!(super::coingecko_stale("2026-11-10T08:00:00Z", now));
    // An unreadable date does not become a warning.
    assert!(!super::coingecko_stale("ontem", now));
}

/// A year of daily dollar prices swinging 3%, as DefiLlama answers a chart request.
fn llama_year(id: &str, today: NaiveDate, base: f64) -> Vec<u8> {
    let prices: Vec<Value> = (0..365)
        .map(|i| {
            let day = today - chrono::Duration::days(364 - i);
            let ts = day.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
            json!({"timestamp": ts, "price": if i % 2 == 0 { base * 1.03 } else { base }})
        })
        .collect();
    let mut coins = serde_json::Map::new();
    coins.insert(format!("coingecko:{id}"), json!({"prices": prices}));
    json!({ "coins": coins }).to_string().into_bytes()
}

fn top_list(coins: &[(&str, &str, &str, f64)]) -> Vec<u8> {
    let rows: Vec<Value> = coins
        .iter()
        .enumerate()
        .map(|(i, (id, sym, name, cap))| {
            json!({"id": id, "symbol": sym, "name": name, "current_price": 10.0, "market_cap": cap,
                "market_cap_rank": i + 1, "fully_diluted_valuation": cap * 1.05, "total_volume": cap * 0.03,
                "circulating_supply": 1.0e6, "total_supply": 1.05e6, "max_supply": 1.05e6,
                "ath": 20.0, "ath_change_percentage": -50.0})
        })
        .collect();
    Value::Array(rows).to_string().into_bytes()
}

/// The market map: the universe comes from one list, each coin is scored from lists and
/// batches (never the coin's own page without the person's key), and a coin that leaves the
/// universe takes its facts with it.
#[test]
fn the_universe_of_the_market_map_is_collected_scored_and_pruned() {
    use crate::research::sync::{SyncArgs, SyncSource, run_with};
    use crate::score::funds::tests::Fixtures;
    let e = env();
    let today = crate::time::today_local();
    let yesterday = crate::time::fmt_date(today - chrono::Duration::days(1));
    e.api
        .with_session(|s, _| {
            crate::fx::set_manual(
                s.db.conn(),
                &crate::fx::FxRateInput {
                    base: "USD".into(),
                    quote: "BRL".into(),
                    date: fmt_date(today),
                    rate: "5".into(),
                },
            )
        })
        .unwrap();
    let cfg = &config().universe;
    let first = top_list(&[
        ("bitcoin", "btc", "Bitcoin", 1.2e12),
        ("ethereum", "eth", "Ethereum", 2.0e11),
        ("tether", "usdt", "Tether", 1.8e11),
        (
            "ondo-us-dollar-yield",
            "usdy",
            "Ondo US Dollar Yield",
            2.0e9,
        ),
        ("aave", "aave", "Aave", 1.4e9),
    ]);
    let chains = br#"[{"gecko_id":"ethereum","tvl":3.6e10,"tokenSymbol":"ETH","name":"Ethereum"},{"gecko_id":"bitcoin","tvl":2.0e9,"tokenSymbol":"BTC","name":"Bitcoin"}]"#;
    let catalog = format!(
        r#"{{"data":[{{"asset":"btc","metrics":[{{"metric":"AdrActCnt","frequencies":[{{"frequency":"1d","community":true,"max_time":"{yesterday}T00:00:00.000000000Z"}}]}},{{"metric":"CapMVRVCur","frequencies":[{{"frequency":"1d","community":true,"max_time":"{yesterday}T00:00:00.000000000Z"}}]}}]}}]}}"#
    );
    let series = |metric: &str, value: &str| {
        format!(
            r#"{{"data":[{{"asset":"btc","time":"{yesterday}T00:00:00.000000000Z","{metric}":"{value}"}}]}}"#
        )
        .into_bytes()
    };
    let mut files: Vec<(String, Vec<u8>)> = vec![
        (defillama::CHAINS_URL.into(), chains.to_vec()),
        (
            defillama::STABLES_URL.into(),
            defillama::tests::STABLES.as_bytes().to_vec(),
        ),
        (coingecko::top_markets_url(), first),
        (
            defillama::first_prices_url(&["aave".into(), "bitcoin".into(), "ethereum".into()]),
            br#"{"coins":{"coingecko:aave":{"timestamp":1601694475},"coingecko:bitcoin":{"timestamp":1367107200},"coingecko:ethereum":{"timestamp":1438905600}}}"#.to_vec(),
        ),
        (
            defillama::FEES_URL.into(),
            defillama::tests::FEES.as_bytes().to_vec(),
        ),
        (
            defillama::REVENUE_URL.into(),
            defillama::tests::FEES.as_bytes().to_vec(),
        ),
        (
            defillama::PROTOCOLS_URL.into(),
            defillama::tests::PROTOCOLS.as_bytes().to_vec(),
        ),
        (onchain::HACKS_URL.into(), b"[]".to_vec()),
        (onchain::CM_CATALOG_URL.into(), catalog.into_bytes()),
        (
            onchain::cm_mvrv_url(&["btc".into()], today),
            series("CapMVRVCur", "1.12"),
        ),
        (
            onchain::cm_addresses_url(&["btc".into()], today),
            series("AdrActCnt", "650000"),
        ),
        (
            onchain::MEMPOOL_POOLS_URL.into(),
            br#"{"pools":[{"blockCount":600},{"blockCount":408}]}"#.to_vec(),
        ),
    ];
    for cat in &cfg.exclude_categories {
        let members: &[u8] = if cat == "tokenized-products" {
            br#"[{"id":"ondo-us-dollar-yield"}]"#
        } else {
            b"[]"
        };
        files.push((coingecko::category_url(cat), members.to_vec()));
    }
    for (id, base) in [("bitcoin", 60_000.0), ("ethereum", 1_700.0), ("aave", 90.0)] {
        files.push((defillama::chart_url(id, today), llama_year(id, today, base)));
    }
    let f = Fixtures::new(files);
    let args = SyncArgs {
        force: None,
        sources: Some(vec![SyncSource::Crypto]),
    };
    let rep = run_with(&e.api, &args, &f, today).unwrap();
    let errors: Vec<&str> = rep
        .items
        .iter()
        .filter(|i| i.error.is_some())
        .map(|i| i.label.as_str())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    // Without the person's key, no coin's own page is asked for: only lists and batches.
    let calls = f.calls.lock().unwrap().clone();
    assert!(
        !calls.iter().any(|u| u.contains("/coins/bitcoin")),
        "{calls:?}"
    );
    let facts_of = |id: &str| {
        e.api
            .with_session(|s, _| store::load_facts(s.db.conn(), &issuer(id)))
            .unwrap()
    };
    let has = |id: &str, k: &str| facts_of(id).iter().any(|f| f.item == k);
    let (uni, reg) = e
        .api
        .with_session(|s, _| Ok((universe::load(s.db.conn())?, load(s.db.conn())?)))
        .unwrap();
    // The stablecoin (DefiLlama's list) and the tokenized asset (CoinGecko's category) are out.
    assert_eq!(
        uni.coins.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["bitcoin", "ethereum", "aave"]
    );
    assert!(uni.excluded.contains("ondo-us-dollar-yield"));
    assert!(uni.stables.contains("tether"));
    // The network gets its fees, the protocol its revenue and value locked, the coin with
    // open on-chain data its MVRV; nobody gets what is not its own.
    assert!(has("ethereum", keys::CHAIN_FEES) && has("ethereum", keys::TVL));
    assert!(!has("ethereum", keys::PROTOCOL_REVENUE));
    assert!(has("aave", keys::PROTOCOL_REVENUE) && has("aave", keys::PROTOCOL_TVL));
    assert!(has("bitcoin", keys::MVRV) && has("bitcoin", keys::ACTIVE_ADDRESSES));
    assert!(!has("tether", keys::MCAP));
    assert_eq!(reg.coins["aave"].first_price.as_deref(), Some("2020-10-03"));
    assert_eq!(reg.coins["aave"].name, "Aave");
    for c in &uni.coins {
        let s = c.scored.as_ref().unwrap();
        assert!(s.health.is_some() && s.attractiveness.is_some(), "{c:?}");
        assert_eq!(s.as_of, fmt_date(today));
    }
    let kind = |id: &str| {
        uni.coins
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.scored.as_ref())
            .map(|s| s.kind)
    };
    assert_eq!(kind("bitcoin"), Some(CoinKind::Currency));
    assert_eq!(kind("ethereum"), Some(CoinKind::Network));
    assert_eq!(kind("aave"), Some(CoinKind::Protocol));

    // The map: one point per coin, in a class of its own, none of them the family's yet.
    let crypto_points = || -> Vec<Value> {
        e.api
            .call("research.market_map", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["class"] == "crypto")
            .cloned()
            .collect()
    };
    let points = crypto_points();
    assert_eq!(points.len(), 3, "{points:?}");
    let point = |ps: &[Value], t: &str| ps.iter().find(|p| p["ticker"] == t).cloned().unwrap();
    let eth = point(&points, "ETH");
    assert_eq!(eth["sector"], "Rede");
    assert_eq!(eth["asset_id"], Value::Null);
    assert_eq!(eth["held"], false);
    // Market cap in reais at the day's rate (US$ 200 billion × 5).
    assert!((eth["market_cap"].as_f64().unwrap() - 1.0e12).abs() < 1.0);
    // The data of the coin's own page is missing: a partial score, with the band it falls in.
    assert_eq!(eth["partial"], true);
    assert!(eth["band"].is_string());
    // The list was read now: its day, and not old.
    assert_eq!(eth["as_of"], fmt_date(today).as_str());
    assert_eq!(eth["stale"], false);
    assert_eq!(point(&points, "BTC")["sector"], "Moeda");
    assert_eq!(point(&points, "AAVE")["sector"], "Protocolo");

    // The family registers bitcoin and gets the key; Aave leaves the list, Pepe enters.
    let btc = create(
        &e.api,
        json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "market": "CRYPTO"}),
    );
    e.api
        .call(
            "market.set_coingecko_key",
            json!({"key": "CG-chave-inventada-de-teste"}),
        )
        .unwrap();
    let old = today - chrono::Duration::days(30);
    e.api
        .with_session(|s, _| {
            for id in ["bitcoin", "ethereum"] {
                let f = fact(keys::MCAP, old, 1.0, "USD", "coingecko", "antigo").unwrap();
                store::upsert_facts(s.db.conn(), &issuer(id), &[f], "2026-01-01T00:00:00Z")?;
            }
            Ok(())
        })
        .unwrap();
    assert!(has("aave", keys::MCAP));
    let f = Fixtures::new(vec![
        (
            coingecko::top_markets_url(),
            top_list(&[
                ("bitcoin", "btc", "Bitcoin", 1.2e12),
                ("ethereum", "eth", "Ethereum", 2.0e11),
                ("pepe", "pepe", "Pepe", 1.4e9),
            ]),
        ),
        (
            coingecko::coin_url("bitcoin"),
            coingecko::tests::COIN.as_bytes().to_vec(),
        ),
    ]);
    let forced = SyncArgs {
        force: Some(true),
        sources: Some(vec![SyncSource::Crypto]),
    };
    run_with(&e.api, &forced, &f, today).unwrap();
    let calls = f.calls.lock().unwrap().clone();
    // With the key, the coins of the universe get their own page too.
    assert!(
        calls.contains(&coingecko::coin_url("ethereum"))
            && calls.contains(&coingecko::coin_url("pepe")),
        "{calls:?}"
    );
    let uni = e
        .api
        .with_session(|s, _| universe::load(s.db.conn()))
        .unwrap();
    assert_eq!(
        uni.coins.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["bitcoin", "ethereum", "pepe"]
    );
    // Aave left the universe and is nobody's asset: its facts are gone.
    assert!(facts_of("aave").is_empty());
    // A coin only of the universe keeps a week of snapshots; a registered asset keeps all.
    let old_snapshot = |id: &str| {
        facts_of(id)
            .iter()
            .any(|f| f.item == keys::MCAP && f.end == old)
    };
    assert!(!old_snapshot("ethereum"));
    assert!(old_snapshot("bitcoin"));
    // Bitcoin is now the family's: the point opens the asset and carries the watchlist mark.
    let points = crypto_points();
    let b = point(&points, "BTC");
    assert_eq!(b["asset_id"], btc.as_str());
    assert_eq!(b["watched"], true);
    assert_eq!(b["held"], false);
    // A list read more than 24 hours ago is old data, and the map says so.
    e.api
        .with_session(|s, _| {
            let mut u = universe::load(s.db.conn())?;
            u.fetched_at = Some("2026-01-01T00:00:00Z".into());
            universe::save(s.db.conn(), &u)
        })
        .unwrap();
    assert_eq!(point(&crypto_points(), "ETH")["stale"], true);
    // Pepe has no price history yet: no score, so no point on the map.
    assert!(!points.iter().any(|p| p["ticker"] == "PEPE"), "{points:?}");
}

/// The whole collection against the real services, on an empty vault: prints the map.
/// `cargo test -p treasury-core --lib live_crypto_universe -- --ignored --nocapture`
#[test]
#[ignore = "rede: CoinGecko, DefiLlama, Coin Metrics, mempool.space (uns 3 minutos)"]
fn live_crypto_universe() {
    use crate::research::net::HttpFetcher;
    use crate::research::sync::{SyncArgs, SyncSource, run_with};
    let e = env();
    let today = crate::time::today_local();
    e.api
        .with_session(|s, _| {
            crate::fx::set_manual(
                s.db.conn(),
                &crate::fx::FxRateInput {
                    base: "USD".into(),
                    quote: "BRL".into(),
                    date: fmt_date(today),
                    rate: "5.4".into(),
                },
            )
        })
        .unwrap();
    let args = SyncArgs {
        force: None,
        sources: Some(vec![SyncSource::Crypto]),
    };
    let started = std::time::Instant::now();
    let rep = run_with(&e.api, &args, &HttpFetcher::new(), today).unwrap();
    for i in rep.items.iter().filter(|i| i.error.is_some()) {
        println!("ERRO {}: {:?}", i.label, i.error);
    }
    println!(
        "{} pedidos, {:.1} MB, {:.0} s",
        rep.items.len(),
        rep.bytes as f64 / 1e6,
        started.elapsed().as_secs_f64()
    );
    let uni = e
        .api
        .with_session(|s, _| universe::load(s.db.conn()))
        .unwrap();
    assert!(uni.coins.len() >= 50, "{}", uni.coins.len());
    println!("símbolo   tipo      saúde atrat. score faixa      status");
    for c in &uni.coins {
        match &c.scored {
            Some(s) => println!(
                "{:9} {:9} {:5.1} {:5.1} {:5.1} {:10} {:?}",
                c.symbol,
                format!("{:?}", s.kind),
                s.health.unwrap_or(f64::NAN),
                s.attractiveness.unwrap_or(f64::NAN),
                s.score.unwrap_or(f64::NAN),
                s.band.clone().unwrap_or_default(),
                s.status
            ),
            None => println!("{:9} sem score", c.symbol),
        }
    }
    let scored = uni
        .coins
        .iter()
        .filter(|c| {
            c.scored
                .as_ref()
                .is_some_and(|s| s.attractiveness.is_some())
        })
        .count();
    assert!(scored * 10 >= uni.coins.len() * 8, "{scored}");
}
