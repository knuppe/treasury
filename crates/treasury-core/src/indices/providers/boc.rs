//! Bank of Canada, API Valet (JSON): `{"observations":[{"d":"2026-10-14","FXUSDCAD":{"v":"1.4263"}}]}`.

use chrono::NaiveDate;
use rust_decimal::Decimal;

use super::{parse_period, parse_value, sorted};
use crate::error::{Error, Result};

pub fn parse_valet(body: &str, series: &str) -> Result<Vec<(NaiveDate, Decimal)>> {
    let v: serde_json::Value =
        serde_json::from_str(body).map_err(|e| super::bad_response("Bank of Canada", e))?;
    if let Some(m) = v.get("message").and_then(|m| m.as_str()) {
        return Err(Error::invalid(format!("Bank of Canada: {m}")));
    }
    let obs = v
        .get("observations")
        .and_then(|o| o.as_array())
        .ok_or_else(|| Error::invalid(crate::i18n::t("nucleo-ativos-erro-boc-sem-observacoes")))?;
    let mut out = vec![];
    for o in obs {
        let (Some(d), Some(val)) = (
            o.get("d").and_then(|d| d.as_str()),
            o.get(series)
                .and_then(|s| s.get("v"))
                .and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        if let Some(x) = parse_value(val)? {
            out.push((parse_period(d)?, x));
        }
    }
    Ok(sorted(out))
}

#[cfg(test)]
#[path = "boc_tests.rs"]
mod tests;
