//! The family's estimated taxes year by year (docs/tax-evolution.md): for each year with data
//! (up to ten), what `estimate()` already computes, with the same period of the previous year
//! for the current (partial) year, the amounts optionally in today's money (the country's
//! inflation, IPCA in Brazil, through `indices::deflator_factor`) and the dated rule changes of
//! the window (`changes.rs`).
//!
//! The series works for any country, with that country's data; Brazil-only blocks of the
//! estimate stay Brazil-only because each year is an ordinary `estimate()`.

use std::collections::BTreeSet;

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, params};
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::changes::{RuleChange, rule_changes};
use super::dataset::TaxDataset;
use super::{AmountTriple, EstimateArgs, RateTriple, TaxEstimate, TaxPart, estimate};
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::indices::Deflator;
use crate::time::{fmt_date, parse_date, today_local};

/// Most years the series goes back (the year selector of the screen goes as far).
pub const MAX_YEARS: u32 = 10;

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaxHistoryArgs {
    /// Years back, counting the current one (1 to 10; default 10).
    #[ts(optional)]
    pub years: Option<u32>,
    /// Amounts in today's money, corrected by the country's inflation (IPCA in Brazil).
    #[ts(optional)]
    pub real: Option<bool>,
}

/// One year of the series. Blocks that only some vaults have are optional fields, so new ones
/// (the employer totals of `employer.rs`, for example) come in as one more `Option` field
/// without changing the shape of the others.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaxHistoryYear {
    pub year: i32,
    pub from: String,
    pub to: String,
    /// The current year, counted until today.
    pub partial: bool,
    /// The year has transactions (or an income statement). A year inside the series without
    /// data keeps its place with zeros.
    pub has_data: bool,
    pub totals: AmountTriple,
    pub parts: Vec<TaxPart>,
    /// Gross income (what came in plus what was withheld).
    #[ts(type = "number")]
    pub income_base: i64,
    /// Total ÷ gross income (0–1), per scenario: the main measure of the series. It does not
    /// change with the inflation correction.
    pub share_of_income: RateTriple,
    pub work_days: Option<RateTriple>,
    /// Version of the tax data used.
    pub data_version: String,
    /// Factor applied to the amounts (1 + inflation from the middle of the period to today);
    /// `null` with `real` and no index data for the period (the amounts stay nominal).
    pub inflation_factor: Option<f64>,
    /// The factor uses months still without the official figure.
    pub inflation_estimated: bool,
    /// The consumption part used percentages that carry no date (the same in every year).
    pub undated_consumption_rates: bool,
    /// Part of the year falls before the oldest payroll table of the data.
    pub before_payroll_rules: bool,
    /// What employers paid because of the family's CLT jobs (Brazil, `employer.rs`), corrected
    /// like the other amounts. Never part of `totals`. `null` without such a job.
    pub employer: Option<EmployerYear>,
}

/// The employer block of one year of the series.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmployerYear {
    /// To social security and other entities, of the jobs whose employer is known.
    pub public_total: AmountTriple,
    /// FGTS and the domestic compensation deposit (the worker's money, not a tax).
    #[ts(type = "number")]
    pub worker_total: i64,
}

fn employer_year(e: &TaxEstimate, factor: Option<f64>) -> Option<EmployerYear> {
    let f = factor.unwrap_or(1.0);
    e.employer
        .as_ref()
        .filter(|x| !x.jobs.is_empty())
        .map(|x| EmployerYear {
            public_total: scale_triple(x.public_total, f),
            worker_total: scale(x.worker_total, f),
        })
}

/// The figures of one period, for the comparison with the same period of the previous year.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PeriodFigures {
    pub year: i32,
    pub from: String,
    pub to: String,
    pub totals: AmountTriple,
    pub parts: Vec<TaxPart>,
    #[ts(type = "number")]
    pub income_base: i64,
    pub share_of_income: RateTriple,
    pub inflation_factor: Option<f64>,
}

/// This year until today against the same days of last year.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SamePeriod {
    pub current: PeriodFigures,
    pub previous: PeriodFigures,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaxHistory {
    pub currency: String,
    /// Country of the tax data (`BR`, `US`, `EU`).
    pub country: String,
    pub data_version: String,
    /// Amounts in today's money.
    pub real: bool,
    /// The index used for `real` (the country's inflation outside Brazil).
    pub deflator: Deflator,
    /// The day today's money refers to (today, or the start of the last month the index
    /// covers); `null` when nominal or without index data.
    pub real_as_of: Option<String>,
    /// Oldest year first; the last one is the current year when it has data.
    pub years: Vec<TaxHistoryYear>,
    pub same_period: Option<SamePeriod>,
    /// Rule changes in force from the first year of the series on, oldest first.
    pub rule_changes: Vec<RuleChange>,
    /// First month of the oldest payroll table in the data (`YYYY-MM`).
    pub payroll_rules_from: Option<String>,
    /// Short notes for the screen and the agent, in the installation language.
    pub notes: Vec<String>,
}

/// Last day of an estimate's period: `end` (the end of the year, or today in the current year)
/// or an earlier day of the same year given in `to`.
pub fn period_end(year: i32, end: &str, to: Option<&str>) -> Result<String> {
    let Some(to) = to else {
        return Ok(end.to_string());
    };
    let d = parse_date(to)?;
    if d.year() != year {
        return Err(Error::invalid(t_args(
            "nucleo-evolucao-erro-ate",
            &args(&[("ano", year.to_string().into())]),
        )));
    }
    Ok(fmt_date(d).min(end.to_string()))
}

/// The note for salary months that fell before the oldest payroll table of the data.
pub fn uncovered_note(
    ds: &TaxDataset,
    region: Option<&str>,
    months: &BTreeSet<String>,
) -> Option<String> {
    if months.is_empty() {
        return None;
    }
    let first = first_rules(ds, region)?;
    Some(t_args(
        "nucleo-evolucao-nota-mes-sem-tabela",
        &args(&[
            ("n", (months.len() as i64).into()),
            ("desde", month_label(&first).into()),
        ]),
    ))
}

fn first_rules(ds: &TaxDataset, region: Option<&str>) -> Option<String> {
    ds.payroll
        .iter()
        .filter(|r| r.region.is_none() || r.region.as_deref() == region)
        .map(|r| r.from.clone())
        .min()
}

/// `2025-01` → `01/2025`.
fn month_label(m: &str) -> String {
    match m.split_once('-') {
        Some((y, mm)) => format!("{mm}/{y}"),
        None => m.to_string(),
    }
}

/// Years (from the oldest) that have transactions, payslips or an income statement.
fn years_with_data(conn: &Connection, first: i32, last: i32) -> Result<BTreeSet<i32>> {
    let (from, to) = (format!("{first}-01-01"), format!("{last}-12-31"));
    let mut out = BTreeSet::new();
    let mut stmt = conn.prepare(
        "SELECT DISTINCT CAST(substr(date, 1, 4) AS INTEGER) FROM txn
          WHERE status <> 'planned' AND date BETWEEN ?1 AND ?2
         UNION SELECT DISTINCT year FROM tax_income_report WHERE year BETWEEN ?3 AND ?4
         UNION SELECT DISTINCT CAST(substr(reference_month, 1, 4) AS INTEGER) FROM payslip
          WHERE reference_month BETWEEN ?5 AND ?6",
    )?;
    let rows = stmt.query_map(
        params![
            from,
            to,
            first,
            last,
            format!("{first}-01"),
            format!("{last}-12")
        ],
        |r| r.get::<_, i32>(0),
    )?;
    for y in rows {
        out.insert(y?);
    }
    Ok(out)
}

fn scale(v: i64, f: f64) -> i64 {
    (v as f64 * f).round() as i64
}

fn scale_triple(v: AmountTriple, f: f64) -> AmountTriple {
    AmountTriple {
        conservative: scale(v.conservative, f),
        probable: scale(v.probable, f),
        high: scale(v.high, f),
    }
}

/// The middle day of a period: taxes are paid along it.
fn middle(from: &str, to: &str) -> Result<NaiveDate> {
    let (a, b) = (parse_date(from)?, parse_date(to)?);
    Ok(a + chrono::Duration::days((b - a).num_days() / 2))
}

/// 1 + the country's inflation from the middle of the period to `until`; `None` without index
/// data for some month of it.
fn inflation(
    conn: &Connection,
    from: &str,
    to: &str,
    until: NaiveDate,
) -> Result<Option<(f64, bool)>> {
    let mid = middle(from, to)?;
    if mid >= until {
        return Ok(Some((1.0, false)));
    }
    Ok(
        crate::indices::deflator_factor(conn, Deflator::Ipca, mid, until)?
            .and_then(|f| f.factor.to_f64().map(|v| (v, f.estimated))),
    )
}

/// The day "today's money" refers to: today, or the start of the most recent month the index
/// already covers (the month's figure comes out only in the next one), up to three months
/// back. `None` when the index has no data even then.
fn reference_day(
    conn: &Connection,
    since: NaiveDate,
    today: NaiveDate,
) -> Result<Option<NaiveDate>> {
    let first = today.with_day(1).unwrap_or(today);
    let candidates =
        std::iter::once(today).chain((0..3).map(|k| crate::time::add_months(first, -k)));
    for day in candidates {
        if day <= since
            || crate::indices::deflator_factor(conn, Deflator::Ipca, since, day)?.is_some()
        {
            return Ok(Some(day));
        }
    }
    Ok(None)
}

/// The amounts of an estimate in today's money (shares of income do not change).
struct Corrected {
    totals: AmountTriple,
    parts: Vec<TaxPart>,
    income_base: i64,
    factor: Option<f64>,
    estimated: bool,
}

/// `until`: the reference day of today's money (`None` = nominal amounts).
fn corrected(
    conn: &Connection,
    e: &TaxEstimate,
    real: bool,
    until: Option<NaiveDate>,
) -> Result<Corrected> {
    let (factor, estimated) = if real {
        match until {
            Some(day) => match inflation(conn, &e.from, &e.to, day)? {
                Some((f, est)) => (Some(f), est),
                None => (None, false),
            },
            None => (None, false),
        }
    } else {
        (Some(1.0), false)
    };
    let f = factor.unwrap_or(1.0);
    Ok(Corrected {
        totals: scale_triple(e.totals, f),
        parts: e
            .parts
            .iter()
            .map(|p| TaxPart {
                amount: scale_triple(p.amount, f),
                ..p.clone()
            })
            .collect(),
        income_base: scale(e.income_base, f),
        factor,
        estimated,
    })
}

fn figures(
    conn: &Connection,
    e: &TaxEstimate,
    real: bool,
    until: Option<NaiveDate>,
) -> Result<PeriodFigures> {
    let c = corrected(conn, e, real, until)?;
    Ok(PeriodFigures {
        year: e.year,
        from: e.from.clone(),
        to: e.to.clone(),
        totals: c.totals,
        parts: c.parts,
        income_base: c.income_base,
        share_of_income: e.share_of_income,
        inflation_factor: c.factor,
    })
}

/// The same day one year earlier (29 February becomes the 28th).
fn year_before(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year() - 1, d.month(), d.day())
        .or_else(|| NaiveDate::from_ymd_opt(d.year() - 1, d.month(), 28))
        .unwrap_or(d)
}

pub fn history(conn: &Connection, a: &TaxHistoryArgs) -> Result<TaxHistory> {
    let n = a.years.unwrap_or(MAX_YEARS);
    if !(1..=MAX_YEARS).contains(&n) {
        return Err(Error::invalid(t("nucleo-evolucao-erro-anos")));
    }
    let real = a.real.unwrap_or(false);
    let today = today_local();
    let current = today.year();
    let s = super::settings(conn)?;
    let ds = super::dataset::get(&s.country)?;
    let currency = crate::household::base_currency(conn)?;
    let with_data = years_with_data(conn, current - n as i32 + 1, current)?;
    let first_year = with_data.first().copied();
    // Today's money: one reference day for every year of the series.
    let until = match (real, first_year) {
        (true, Some(f)) => {
            let since = middle(&format!("{f}-01-01"), &format!("{f}-12-31"))?;
            reference_day(conn, since, today)?
        }
        _ => None,
    };

    let mut years = vec![];
    let mut current_estimate = None;
    if let Some(first) = first_year {
        for y in first..=current {
            if !with_data.contains(&y) {
                let (from, to) = (format!("{y}-01-01"), format!("{y}-12-31"));
                years.push(TaxHistoryYear {
                    year: y,
                    from,
                    to,
                    partial: false,
                    has_data: false,
                    totals: AmountTriple::default(),
                    parts: vec![],
                    income_base: 0,
                    share_of_income: RateTriple::default(),
                    work_days: None,
                    data_version: ds.version.clone(),
                    inflation_factor: Some(1.0),
                    inflation_estimated: false,
                    undated_consumption_rates: false,
                    before_payroll_rules: false,
                    employer: None,
                });
                continue;
            }
            let e = estimate(
                conn,
                &EstimateArgs {
                    year: Some(y),
                    to: None,
                },
            )?;
            let c = corrected(conn, &e, real, until)?;
            let first_rules = first_rules(&ds, s.region.as_deref());
            years.push(TaxHistoryYear {
                year: y,
                from: e.from.clone(),
                to: e.to.clone(),
                partial: y == current,
                has_data: true,
                totals: c.totals,
                parts: c.parts,
                income_base: c.income_base,
                share_of_income: e.share_of_income,
                work_days: e.work_days,
                data_version: e.dataset.version.clone(),
                inflation_factor: c.factor,
                inflation_estimated: c.estimated,
                undated_consumption_rates: e.consumption_spent > 0,
                before_payroll_rules: first_rules
                    .as_deref()
                    .is_some_and(|f| format!("{y}-01").as_str() < f),
                employer: employer_year(&e, c.factor),
            });
            if y == current {
                current_estimate = Some(e);
            }
        }
    }

    // This year until today against the same days of last year.
    let same_period = match current_estimate {
        Some(e) if with_data.contains(&(current - 1)) => {
            let prev = estimate(
                conn,
                &EstimateArgs {
                    year: Some(current - 1),
                    to: Some(fmt_date(year_before(today))),
                },
            )?;
            Some(SamePeriod {
                current: figures(conn, &e, real, until)?,
                previous: figures(conn, &prev, real, until)?,
            })
        }
        _ => None,
    };

    let rule_changes = match first_year {
        Some(f) => rule_changes(
            &ds,
            s.region.as_deref(),
            &format!("{f}-01"),
            &format!("{current}-12"),
        ),
        None => vec![],
    };

    let payroll_rules_from = first_rules(&ds, s.region.as_deref());
    let mut notes = vec![];
    if years.iter().filter(|y| y.undated_consumption_rates).count() > 1 {
        notes.push(t_args(
            "nucleo-evolucao-nota-consumo",
            &args(&[("versao", ds.version.clone().into())]),
        ));
    }
    if let (Some(from), true) = (
        &payroll_rules_from,
        years.iter().any(|y| y.has_data && y.before_payroll_rules),
    ) {
        notes.push(t_args(
            "nucleo-evolucao-nota-sem-tabela",
            &args(&[("desde", month_label(from).into())]),
        ));
    }
    let uncorrected: Vec<String> = years
        .iter()
        .filter(|y| real && y.has_data && y.inflation_factor.is_none())
        .map(|y| y.year.to_string())
        .collect();
    if !uncorrected.is_empty() {
        notes.push(t_args(
            "nucleo-evolucao-nota-sem-inflacao",
            &args(&[("anos", uncorrected.join(", ").into())]),
        ));
    }

    Ok(TaxHistory {
        currency,
        country: ds.country.clone(),
        data_version: ds.version.clone(),
        real,
        real_as_of: until.map(fmt_date),
        deflator: crate::indices::effective_deflator(conn, Deflator::Ipca),
        years,
        same_period,
        rule_changes,
        payroll_rules_from,
        notes,
    })
}
