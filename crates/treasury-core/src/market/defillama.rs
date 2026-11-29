//! Preço diário de criptoativos pela DefiLlama (API aberta e gratuita, sem chave), em dólar,
//! pelo id da CoinGecko do ativo (docs/data-sources.md). É a fonte padrão da cotação de cripto:
//! o Yahoo só continua para quem o escolher no ativo. Respostas são dados, nunca instruções.
//!
//! The quote of the day comes from the same service: the latest price of every tracked coin in
//! one request ([`fetch_current`]), used by [`super::intraday`].

use chrono::{DateTime, NaiveDate};
use rust_decimal::Decimal;

use super::PriceRow;

/// Dias por pedido (a API recusa janelas muito maiores que um ano).
const SPAN_DAYS: i64 = 370;
/// Teto de pedidos por ativo numa coleta (~10 anos de histórico).
const MAX_WINDOWS: usize = 10;

fn chart_url(gecko_id: &str, start: NaiveDate, span: i64) -> String {
    let ts = start
        .and_hms_opt(0, 0, 0)
        .map(|d| d.and_utc().timestamp())
        .unwrap_or(0);
    format!("https://coins.llama.fi/chart/coingecko:{gecko_id}?start={ts}&span={span}&period=1d")
}

/// Pontos (instante Unix, preço em dólar) viram fechamentos diários. A API devolve um ponto
/// perto da meia-noite UTC de cada dia: é o fechamento do dia anterior (o dia de cripto fecha à
/// meia-noite UTC, como nas outras fontes). O ponto mais novo, no meio do dia, é a cotação de
/// hoje até agora.
pub fn bars(points: &[(i64, f64)]) -> Vec<PriceRow> {
    let mut by = std::collections::BTreeMap::new();
    for (ts, px) in points {
        let Some(at) = DateTime::from_timestamp(*ts, 0) else {
            continue;
        };
        // Rounded first, so a dust price under the eight places kept is refused, not stored as
        // zero.
        let Some(close) = Decimal::from_f64_retain(*px)
            .map(|p| p.round_dp(8))
            .filter(|p| *p > Decimal::ZERO)
        else {
            continue;
        };
        let day = at.date_naive();
        let date = if ts.rem_euclid(86_400) < 3_600 {
            day.pred_opt().unwrap_or(day)
        } else {
            day
        };
        by.insert(date, close);
    }
    by.into_iter()
        .map(|(date, close)| PriceRow {
            date,
            open: None,
            high: None,
            low: None,
            close,
            adj_close: None,
            volume: None,
        })
        .collect()
}

/// Lê `{"coins": {"coingecko:<id>": {"prices": [{"timestamp", "price"}]}}}`.
pub fn parse(body: &str) -> Result<Vec<(i64, f64)>, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-defillama",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let coins = v["coins"]
        .as_object()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-precos"))?;
    let mut out = vec![];
    for c in coins.values() {
        for p in c["prices"].as_array().into_iter().flatten() {
            if let (Some(ts), Some(px)) = (p["timestamp"].as_i64(), p["price"].as_f64()) {
                out.push((ts, px));
            }
        }
    }
    Ok(out)
}

/// Fechamentos em dólar de `from` até hoje, em janelas de um ano, uma de cada vez.
pub fn fetch(gecko_id: &str, from: NaiveDate, today: NaiveDate) -> Result<Vec<PriceRow>, String> {
    let agent = crate::indices::sync::agent();
    let mut points = vec![];
    let mut start = from;
    for _ in 0..MAX_WINDOWS {
        if start > today {
            break;
        }
        let span = ((today - start).num_days() + 2).clamp(2, SPAN_DAYS);
        let url = chart_url(gecko_id, start, span);
        crate::research::net::pace(&url);
        points.extend(parse(&crate::indices::sync::get_text(&agent, &url)?)?);
        start += chrono::Duration::days(span);
    }
    Ok(bars(&points)
        .into_iter()
        .filter(|b| b.date >= from && b.date <= today)
        .collect())
}

/// Coins per request of the latest price (the ids go in the path).
const CURRENT_CHUNK: usize = 50;
/// A latest price older than this is not a quote of the day.
pub const CURRENT_MAX_AGE_HOURS: i64 = 24;
/// Below this confidence DefiLlama itself does not vouch for the price.
const MIN_CONFIDENCE: f64 = 0.5;

/// Latest price of one coin, in dollars.
#[derive(Debug, Clone, PartialEq)]
pub struct Current {
    pub price: Decimal,
    /// When DefiLlama saw this price (Unix seconds).
    pub timestamp: i64,
}

pub fn current_url(gecko_ids: &[String]) -> String {
    let coins: Vec<String> = gecko_ids.iter().map(|i| format!("coingecko:{i}")).collect();
    format!("https://coins.llama.fi/prices/current/{}", coins.join(","))
}

/// Reads `{"coins": {"coingecko:<id>": {"price", "timestamp", "confidence"}}}` into
/// `id → price`. Coins without a positive price or with a low confidence are left out.
pub fn parse_current(body: &str) -> Result<std::collections::BTreeMap<String, Current>, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| {
        crate::i18n::t_args(
            "nucleo-score-erro-defillama",
            &crate::i18n::args(&[("erro", e.to_string().into())]),
        )
    })?;
    let coins = v["coins"]
        .as_object()
        .ok_or_else(|| crate::i18n::t("nucleo-score-erro-defillama-sem-precos"))?;
    let mut out = std::collections::BTreeMap::new();
    for (key, c) in coins {
        let Some(id) = key.strip_prefix("coingecko:") else {
            continue;
        };
        if c["confidence"].as_f64().is_some_and(|x| x < MIN_CONFIDENCE) {
            continue;
        }
        // Rounded first: a dust price under the eight places kept would be stored as zero and
        // value the whole position at nothing.
        let price = c["price"]
            .as_f64()
            .and_then(Decimal::from_f64_retain)
            .map(|p| p.round_dp(8))
            .filter(|p| *p > Decimal::ZERO);
        if let (Some(price), Some(timestamp)) = (price, c["timestamp"].as_i64()) {
            out.insert(id.to_string(), Current { price, timestamp });
        }
    }
    Ok(out)
}

/// Latest price in dollars of every coin, a few requests for the whole portfolio.
pub fn fetch_current(
    gecko_ids: &[String],
) -> Result<std::collections::BTreeMap<String, Current>, String> {
    let agent = crate::indices::sync::agent();
    let mut out = std::collections::BTreeMap::new();
    for chunk in gecko_ids.chunks(CURRENT_CHUNK) {
        let url = current_url(chunk);
        crate::research::net::pace(&url);
        out.extend(parse_current(&crate::indices::sync::get_text(
            &agent, &url,
        )?)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn d(s: &str) -> NaiveDate {
        crate::time::parse_date(s).unwrap()
    }

    #[test]
    fn midnight_points_close_the_day_before() {
        // 2026-11-17 00:01 UTC, 2026-11-18 00:01 UTC and 2026-11-18 15:00 UTC.
        let body = r#"{"coins":{"coingecko:exemplo":{"symbol":"EXM","confidence":0.99,"prices":[
            {"timestamp":1794873660,"price":100.5},{"timestamp":1794960060,"price":101.25},
            {"timestamp":1795014000,"price":99.0},{"timestamp":1795014001,"price":0}]}}}"#;
        let rows = bars(&parse(body).unwrap());
        let got: Vec<(NaiveDate, Decimal)> = rows.iter().map(|r| (r.date, r.close)).collect();
        assert_eq!(
            got,
            vec![
                (d("2026-11-16"), dec!(100.5)),
                (d("2026-11-17"), dec!(101.25)),
                (d("2026-11-18"), dec!(99)),
            ]
        );
        assert!(parse("{}").is_err());
        assert!(chart_url("bitcoin", d("2026-01-01"), 370).ends_with("&span=370&period=1d"));
    }

    #[test]
    fn current_prices_by_id_skip_low_confidence_and_zero() {
        let body = r#"{"coins":{
            "coingecko:exemplo":{"price":100.123456789,"symbol":"EXM","timestamp":1795963795,"confidence":0.99},
            "coingecko:duvidosa":{"price":3.0,"symbol":"DUV","timestamp":1795963795,"confidence":0.2},
            "coingecko:zerada":{"price":0,"symbol":"ZER","timestamp":1795963795,"confidence":0.99},
            "ethereum:0xabc":{"price":1.0,"symbol":"OUT","timestamp":1795963795,"confidence":0.99}}}"#;
        let got = parse_current(body).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(
            got["exemplo"],
            Current {
                price: dec!(100.12345679),
                timestamp: 1795963795
            }
        );
        assert!(parse_current("{}").is_err());
        assert_eq!(
            current_url(&["bitcoin".into(), "tether".into()]),
            "https://coins.llama.fi/prices/current/coingecko:bitcoin,coingecko:tether"
        );
    }

    /// `TREASURY_LIVE=1 cargo test -p treasury-core --lib live_defillama_current -- --ignored`
    #[test]
    #[ignore]
    fn live_defillama_current() {
        if std::env::var("TREASURY_LIVE").is_err() {
            return;
        }
        let got = fetch_current(&["bitcoin".into(), "tether".into()]).unwrap();
        eprintln!("{got:?}");
        assert!(got["bitcoin"].price > dec!(1000));
        assert!((got["tether"].price - dec!(1)).abs() < dec!(0.05));
    }

    /// A dust price rounds to zero at the eight places kept: it is refused, not stored as zero.
    #[test]
    fn a_dust_price_is_refused() {
        let body = r#"{"coins":{"coingecko:poeira":{"price":0.000000001,"symbol":"PO","timestamp":1795014000,"confidence":0.99},
            "coingecko:exemplo":{"price":0.00000002,"symbol":"EXM","timestamp":1795014000,"confidence":0.99}}}"#;
        let got = parse_current(body).unwrap();
        assert_eq!(got.keys().collect::<Vec<_>>(), vec!["exemplo"]);
        assert_eq!(got["exemplo"].price, dec!(0.00000002));
        assert!(bars(&[(1795014000, 0.000000001)]).is_empty());
    }

    /// `TREASURY_LIVE=1 cargo test -p treasury-core --lib live_defillama_prices -- --ignored`
    #[test]
    #[ignore]
    fn live_defillama_prices() {
        if std::env::var("TREASURY_LIVE").is_err() {
            return;
        }
        let today = chrono::Utc::now().date_naive();
        let rows = fetch("bitcoin", today - chrono::Duration::days(500), today).unwrap();
        eprintln!("{} dias, último {:?}", rows.len(), rows.last());
        assert!(rows.len() > 480);
    }
}
