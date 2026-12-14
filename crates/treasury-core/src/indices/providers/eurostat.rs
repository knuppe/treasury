//! Eurostat (API de disseminação, JSON-stat 2.0). A consulta fixa todas as dimensões menos
//! o tempo (`geo`, `unit`, `coicop18`), então cada posição de `value` é um período.

use std::collections::HashMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;

use super::{parse_period, sorted};
use crate::error::{Error, Result};

#[derive(Deserialize)]
struct Category {
    index: serde_json::Value,
}

#[derive(Deserialize)]
struct Dimension {
    category: Category,
}

#[derive(Deserialize)]
struct Dataset {
    id: Vec<String>,
    size: Vec<usize>,
    value: serde_json::Value,
    dimension: HashMap<String, Dimension>,
}

pub fn parse_json(body: &str) -> Result<Vec<(NaiveDate, Decimal)>> {
    let ds: Dataset = serde_json::from_str(body).map_err(|e| super::bad_response("Eurostat", e))?;
    let time_pos =
        ds.id.iter().position(|d| d == "time").ok_or_else(|| {
            Error::invalid(crate::i18n::t("nucleo-ativos-erro-eurostat-sem-tempo"))
        })?;
    let others: usize = ds
        .size
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != time_pos)
        .map(|(_, s)| *s)
        .product();
    if others != 1 || time_pos + 1 != ds.size.len() {
        return Err(Error::invalid(crate::i18n::t(
            "nucleo-ativos-erro-eurostat-varias-series",
        )));
    }
    // Posição → período.
    let periods: HashMap<usize, String> = match &ds.dimension["time"].category.index {
        serde_json::Value::Object(m) => m
            .iter()
            .filter_map(|(k, v)| v.as_u64().map(|i| (i as usize, k.clone())))
            .collect(),
        serde_json::Value::Array(a) => a
            .iter()
            .enumerate()
            .filter_map(|(i, k)| k.as_str().map(|k| (i, k.to_string())))
            .collect(),
        _ => {
            return Err(Error::invalid(crate::i18n::t(
                "nucleo-ativos-erro-eurostat-indice-tempo",
            )));
        }
    };
    let num = |v: &serde_json::Value| -> Result<Option<Decimal>> {
        match v {
            serde_json::Value::Number(n) => super::parse_value(&n.to_string()),
            serde_json::Value::Null => Ok(None),
            other => Err(Error::invalid(crate::i18n::t_args(
                "nucleo-ativos-erro-eurostat-valor",
                &crate::i18n::args(&[("valor", other.to_string().into())]),
            ))),
        }
    };
    let mut out = vec![];
    let mut push = |pos: usize, v: &serde_json::Value| -> Result<()> {
        if let (Some(p), Some(x)) = (periods.get(&pos), num(v)?) {
            out.push((parse_period(p)?, x));
        }
        Ok(())
    };
    match &ds.value {
        // Formato esparso: {"posição": valor}; posições sem valor não aparecem.
        serde_json::Value::Object(m) => {
            for (k, v) in m {
                let pos: usize = k.parse().map_err(|_| {
                    Error::invalid(crate::i18n::t("nucleo-ativos-erro-eurostat-posicao"))
                })?;
                push(pos, v)?;
            }
        }
        serde_json::Value::Array(a) => {
            for (pos, v) in a.iter().enumerate() {
                push(pos, v)?;
            }
        }
        _ => {
            return Err(Error::invalid(crate::i18n::t(
                "nucleo-ativos-erro-eurostat-valores",
            )));
        }
    }
    Ok(sorted(out))
}

#[cfg(test)]
#[path = "eurostat_tests.rs"]
mod tests;
