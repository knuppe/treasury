//! Datas e instantes. Datas de lançamento são `YYYY-MM-DD` sem fuso; instantes técnicos
//! são UTC em RFC 3339 com milissegundos.

use chrono::{Datelike, NaiveDate, SecondsFormat, Utc};

use crate::error::{Error, Result};
use crate::i18n::{args, t_args};

pub fn now_utc() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn today_local() -> NaiveDate {
    chrono::Local::now().date_naive()
}

pub fn parse_date(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| {
        Error::invalid(t_args(
            "nucleo-base-erro-data",
            &args(&[("valor", s.to_string().into())]),
        ))
    })
}

/// Oldest year a record (transaction, trade, corporate action, distribution) may carry.
pub const MIN_RECORD_YEAR: i32 = 1900;
/// How far ahead of today a record may be dated, in years: room for installments and announced
/// payments, not for a mistyped year (2926 for 2026).
pub const MAX_RECORD_YEARS_AHEAD: i32 = 10;

/// Whether a record may carry `d`: from [`MIN_RECORD_YEAR`] to [`MAX_RECORD_YEARS_AHEAD`] years
/// after `today`.
pub fn plausible_record_date(d: NaiveDate, today: NaiveDate) -> bool {
    d.year() >= MIN_RECORD_YEAR && d <= add_months(today, 12 * MAX_RECORD_YEARS_AHEAD)
}

/// [`parse_date`] for a date about to be recorded: a valid calendar date outside the plausible
/// range (a typo in the century) is refused too. Dates only read (filters, simulations, contract
/// terms) keep using [`parse_date`].
pub fn parse_record_date(s: &str) -> Result<NaiveDate> {
    let d = parse_date(s)?;
    if !plausible_record_date(d, today_local()) {
        return Err(Error::invalid(t_args(
            "nucleo-base-erro-data-improvavel",
            &args(&[("valor", s.to_string().into())]),
        )));
    }
    Ok(d)
}

pub fn fmt_date(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// Mês no formato `YYYY-MM`.
pub fn parse_month(s: &str) -> Result<(i32, u32)> {
    let err = || {
        Error::invalid(t_args(
            "nucleo-base-erro-mes",
            &args(&[("valor", s.to_string().into())]),
        ))
    };
    let (y, m) = s.split_once('-').ok_or_else(err)?;
    let y: i32 = y.parse().map_err(|_| err())?;
    let m: u32 = m.parse().map_err(|_| err())?;
    if !(1..=12).contains(&m) || !(1900..=9999).contains(&y) {
        return Err(err());
    }
    Ok((y, m))
}

pub fn fmt_month(y: i32, m: u32) -> String {
    format!("{y:04}-{m:02}")
}

pub fn month_of(d: NaiveDate) -> String {
    fmt_month(d.year(), d.month())
}

/// Primeiro e último dia do mês.
pub fn month_bounds(y: i32, m: u32) -> (NaiveDate, NaiveDate) {
    let first = NaiveDate::from_ymd_opt(y, m, 1).expect("mês válido");
    let next = add_months(first, 1);
    (first, next.pred_opt().expect("data válida"))
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    month_bounds(y, m).1.day()
}

/// Soma meses mantendo o dia, limitado ao último dia do mês de destino
/// (31/01 + 1 mês = 28/02 ou 29/02).
pub fn add_months(d: NaiveDate, months: i32) -> NaiveDate {
    let total = d.year() * 12 + d.month0() as i32 + months;
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) as u32 + 1;
    let day = d.day().min(days_in_month_raw(y, m));
    NaiveDate::from_ymd_opt(y, m, day).expect("data válida")
}

/// Data com o dia limitado ao último dia do mês.
pub fn clamp_day(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day.clamp(1, days_in_month_raw(y, m))).expect("data válida")
}

fn days_in_month_raw(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .expect("data válida")
}

#[cfg(test)]
#[path = "time_tests.rs"]
mod tests;
