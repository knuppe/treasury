//! SDMX em CSV (BCE `format=csvdata` e OCDE `format=csvfile`): uma linha por observação,
//! com as colunas `TIME_PERIOD` e `OBS_VALUE`. A consulta pede uma série só.

use chrono::NaiveDate;
use rust_decimal::Decimal;

use super::{parse_period, parse_value, sorted};
use crate::error::{Error, Result};

fn csv_error(e: csv::Error) -> Error {
    Error::invalid(crate::i18n::t_args(
        "nucleo-ativos-erro-sdmx-csv",
        &crate::i18n::args(&[("erro", e.to_string().into())]),
    ))
}

pub fn parse_csv(body: &str) -> Result<Vec<(NaiveDate, Decimal)>> {
    let body = body.trim_start_matches('\u{feff}');
    if body.trim().is_empty() {
        return Ok(vec![]);
    }
    if body.trim_start().starts_with('<') || body.trim() == "NoRecordsFound" {
        return Err(Error::invalid(crate::i18n::t(
            "nucleo-ativos-erro-sdmx-nao-csv",
        )));
    }
    let mut rd = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(body.as_bytes());
    let headers = rd.headers().map_err(csv_error)?.clone();
    let col = |name: &str| {
        headers.iter().position(|h| h == name).ok_or_else(|| {
            Error::invalid(crate::i18n::t_args(
                "nucleo-ativos-erro-sdmx-coluna",
                &crate::i18n::args(&[("coluna", name.to_string().into())]),
            ))
        })
    };
    let (t, v) = (col("TIME_PERIOD")?, col("OBS_VALUE")?);
    let mut out = vec![];
    for rec in rd.records() {
        let rec = rec.map_err(csv_error)?;
        let (Some(period), Some(value)) = (rec.get(t), rec.get(v)) else {
            continue;
        };
        if let Some(x) = parse_value(value)? {
            out.push((parse_period(period)?, x));
        }
    }
    Ok(sorted(out))
}

#[cfg(test)]
#[path = "sdmx_tests.rs"]
mod tests;
