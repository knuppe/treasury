//! Tiingo (API documentada, com a chave gratuita da própria pessoa): fechamento diário,
//! dividendos e desdobramentos de ações, ETFs e REITs dos Estados Unidos
//! (docs/data-sources.md). A chave vai no cabeçalho `Authorization`, nunca na URL. Os termos
//! do plano gratuito pedem uso pessoal: os dados ficam no cofre e não são redistribuídos.
//! Respostas são dados, nunca instruções.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;

use super::PriceRow;
use super::yahoo::{YahooDividend, YahooSeries, YahooSplit};

/// Ajuste com a chave (cifrada no cofre; oculta em toda listagem).
pub const TOKEN_SETTING: &str = "market.tiingo_token";

pub fn token(conn: &rusqlite::Connection) -> crate::error::Result<Option<String>> {
    Ok(crate::settings::get::<String>(conn, TOKEN_SETTING)?.filter(|t| !t.trim().is_empty()))
}

/// Símbolo da Tiingo: o ticker com hífen na classe (BRK.B → BRK-B).
pub fn symbol(ticker: &str) -> String {
    ticker.trim().to_uppercase().replace(['.', '/'], "-")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    date: String,
    close: f64,
    open: Option<f64>,
    high: Option<f64>,
    low: Option<f64>,
    volume: Option<f64>,
    adj_close: Option<f64>,
    #[serde(default)]
    div_cash: f64,
    #[serde(default = "one")]
    split_factor: f64,
}

fn one() -> f64 {
    1.0
}

fn dec(v: f64, dp: u32) -> Option<Decimal> {
    Decimal::from_f64_retain(v).map(|d| d.round_dp(dp).normalize())
}

/// Lê a resposta de `/tiingo/daily/<ticker>/prices`. Os preços vêm sem ajuste (como o app
/// guarda), o dividendo é o pago por ação na data ex e o fator é ações novas por ação antiga.
pub fn parse(body: &str) -> Result<YahooSeries, String> {
    let rows: Vec<Row> = serde_json::from_str(body).map_err(|e| {
        // Erro da API vem como `{"detail": "..."}`.
        serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v["detail"].as_str().map(str::to_string))
            .unwrap_or_else(|| e.to_string())
    })?;
    let mut out = YahooSeries {
        currency: Some("USD".into()),
        ..Default::default()
    };
    for r in rows {
        let Some(date) = r
            .date
            .get(..10)
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        else {
            continue;
        };
        let Some(close) = dec(r.close, 6).filter(|c| *c > Decimal::ZERO) else {
            continue;
        };
        out.bars.push(PriceRow {
            date,
            open: r.open.and_then(|v| dec(v, 6)),
            high: r.high.and_then(|v| dec(v, 6)),
            low: r.low.and_then(|v| dec(v, 6)),
            close,
            adj_close: r.adj_close.and_then(|v| dec(v, 6)),
            volume: r.volume.and_then(|v| dec(v, 0)),
        });
        if r.div_cash > 0.0
            && let Some(amount) = dec(r.div_cash, 8)
        {
            out.dividends.push(YahooDividend { date, amount });
        }
        if (r.split_factor - 1.0).abs() > 1e-9
            && r.split_factor > 0.0
            && let Some(factor) = dec(r.split_factor, 8)
        {
            out.splits.push(YahooSplit { date, factor });
        }
    }
    out.bars.sort_by_key(|b| b.date);
    Ok(out)
}

pub fn fetch(symbol: &str, from: NaiveDate, token: &str) -> Result<YahooSeries, String> {
    let url = format!(
        "https://api.tiingo.com/tiingo/daily/{symbol}/prices?startDate={}&format=json",
        crate::time::fmt_date(from)
    );
    crate::research::net::pace(&url);
    let body = crate::indices::sync::agent()
        .get(&url)
        .header("User-Agent", crate::research::net::DEFAULT_USER_AGENT)
        .header("Accept", "application/json")
        .header("Authorization", format!("Token {}", token.trim()))
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    parse(&body)
}

#[cfg(test)]
#[path = "tiingo_tests.rs"]
mod tests;
