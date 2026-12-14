//! Consortium × invest × finance simulator (Brazil only, nothing is saved; docs/calculators.md).
//!
//! Three ways to get the same asset, side by side, with the numbers of the proposal the person
//! has in hand:
//!
//! - **consortium**: pay the group's installments and receive the credit in the month of the
//!   contemplation (by draw or by bid);
//! - **invest**: put the same installments (and the money already saved) in an investment and
//!   buy in cash when the balance reaches the price;
//! - **finance**: buy today with a loan.
//!
//! All three end with the same asset, so the comparison is the **cost in today's money**: every
//! payment brought to today at the net return of the person's own money, plus what it costs to
//! wait without the asset (rent, when the person fills it in). Lower is better. The output
//! recommends nothing: it shows the numbers and until which contemplation month the consortium
//! costs less than each alternative, with the approximate odds of a draw until then (the screen
//! marks the lowest and the highest cost for the numbers given).
//!
//! Rules (Lei 11.795/2008 and Resolução BCB 285/2023, read on 2026-12-04):
//! - the installment is a share of the **current** credit: (1 + administration fee + reserve
//!   fund) ÷ term, and the credit follows the contract's index once a year;
//! - a free bid pays installments in advance (shorter term or smaller installment, art. 12);
//!   an embedded bid is taken out of the credit (art. 13), so the person tops up the price;
//! - who leaves the group gets back only the common-fund share, when drawn among the excluded
//!   or at the end of the group (Lei, art. 30).
//!
//! Simplifications, all stated in the notes of the result: constant rates, the asset's price
//! follows the same index as the credit, credit equal to the price, one contemplation date, and
//! draw odds from the group's monthly numbers (or the official share of draws) assuming the
//! person never bids. Income tax on the invested money: the regressive table per deposit
//! (22.5% to 15%), with the 15% long-term rate in the discount rate.
//!
//! The reference table (average fee, term and share of contemplations by bid per segment) is the
//! Banco Central's open data (`PANORAMA_DE_CONSORCIOS`, base date in [`REFERENCE_DATE`]); the
//! financing rates are the Banco Central's monthly averages (SGS 20774 and 20749).

use chrono::{Datelike, NaiveDate};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{Error, Result};
use crate::finance::fixed_income::ir_rate;
use crate::i18n::t;
use crate::portfolio::compare::RateAssumption;
use crate::score::fixed_income as fi;
use crate::time::{add_months, fmt_date, today_local};

/// Base date of the embedded consortium averages.
pub const REFERENCE_DATE: &str = "2026-06-30";
/// Month of the embedded financing rates.
pub const FINANCING_DATE: &str = "2026-10-31";

/// Longest group term accepted, in months.
pub const MAX_MONTHS: u32 = 480;
/// Longest horizon accepted, in months.
pub const MAX_HORIZON: u32 = 600;
/// Long-term income tax rate of the regressive table, used in the discount rate.
const LONG_TERM_TAX: f64 = 0.15;
/// Years of the CDI average that stands in for the return of the person's money.
pub const CDI_AVERAGE_YEARS: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConsortiumSegment {
    #[default]
    RealEstate,
    Car,
    Motorcycle,
    /// Anything else: the averages of the whole system, and no financing reference.
    Other,
}

/// Income tax on the invested money.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConsortiumTax {
    /// Regressive table per deposit (22.5%, 20%, 17.5%, 15%).
    #[default]
    Regressive,
    /// Exempt investment: the rate typed is already net.
    Exempt,
}

/// What a winning free bid does to the installments left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConsortiumBidMode {
    /// Pays the last installments: the plan ends sooner.
    #[default]
    ReduceTerm,
    /// Spreads the bid over the installments left: same term, smaller installment.
    ReduceInstallment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConsortiumFinanceSystem {
    #[default]
    Sac,
    Price,
}

/// Everything is optional but the price: what is missing comes from the official averages or
/// from the vault's indices, and the result says where each number came from.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumArgs {
    #[serde(default)]
    pub segment: ConsortiumSegment,
    /// Price of the asset today = the credit, in cents (BRL).
    #[ts(type = "number")]
    pub price: i64,
    /// Group term in months.
    #[serde(default)]
    #[ts(optional)]
    pub months: Option<u32>,
    /// Administration fee for the whole term, as a fraction (0.2119 = 21.19%).
    #[serde(default)]
    #[ts(optional)]
    pub admin_fee: Option<f64>,
    /// Reserve fund for the whole term, as a fraction. Default zero.
    #[serde(default)]
    #[ts(optional)]
    pub reserve_fund: Option<f64>,
    /// Insurance per month, as a fraction of the current credit. Default zero.
    #[serde(default)]
    #[ts(optional)]
    pub insurance_monthly: Option<f64>,
    /// Share of the administration fee charged up front, as a fraction of the credit: paid at
    /// the start and taken out of the installments.
    #[serde(default)]
    #[ts(optional)]
    pub upfront_fee: Option<f64>,
    /// Yearly correction of the credit and of the asset's price, as a fraction.
    #[serde(default)]
    #[ts(optional)]
    pub index_rate: Option<f64>,
    /// Gross yearly return of the person's money, as a fraction.
    #[serde(default)]
    #[ts(optional)]
    pub invest_rate: Option<f64>,
    #[serde(default)]
    pub tax: ConsortiumTax,
    /// Money already saved, in cents: invested from day one in the invest path and used as the
    /// down payment in the finance path.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub savings: Option<i64>,
    /// Month of the contemplation shown in the consortium summary; default: half of the term.
    #[serde(default)]
    #[ts(optional)]
    pub contemplation_month: Option<u32>,
    /// Free bid, as a fraction of the credit, paid with the person's money in that month.
    #[serde(default)]
    #[ts(optional)]
    pub free_bid: Option<f64>,
    /// Embedded bid, as a fraction of the credit, taken out of the credit received.
    #[serde(default)]
    #[ts(optional)]
    pub embedded_bid: Option<f64>,
    #[serde(default)]
    pub bid_mode: ConsortiumBidMode,
    /// The group's numbers, from the assembly minutes: quotas not yet contemplated and how many
    /// are contemplated per month by draw and by bid.
    #[serde(default)]
    #[ts(optional)]
    pub active_quotas: Option<u32>,
    #[serde(default)]
    #[ts(optional)]
    pub draws_per_month: Option<f64>,
    #[serde(default)]
    #[ts(optional)]
    pub bids_per_month: Option<f64>,
    /// Total yearly cost of the financing (CET), as a fraction.
    #[serde(default)]
    #[ts(optional)]
    pub fin_rate: Option<f64>,
    #[serde(default)]
    #[ts(optional)]
    pub fin_months: Option<u32>,
    #[serde(default)]
    pub fin_system: ConsortiumFinanceSystem,
    /// Down payment in cents; default: the money saved.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub fin_down: Option<i64>,
    /// What each month without the asset costs, in cents of today (rent); follows the index.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub waiting_cost_monthly: Option<i64>,
    /// Horizon in months; never shorter than the group and the financing.
    #[serde(default)]
    #[ts(optional)]
    pub horizon_months: Option<u32>,
    /// "If I leave in month X": adds the refund estimate.
    #[serde(default)]
    #[ts(optional)]
    pub exit_month: Option<u32>,
    /// Contract penalty on the refund, as a fraction. Default zero.
    #[serde(default)]
    #[ts(optional)]
    pub exit_penalty: Option<f64>,
    /// Keep one point of the curve every `curve_step` months (the first, the last and the
    /// chosen month always stay). Default 1.
    #[serde(default)]
    #[ts(optional)]
    pub curve_step: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumAssumptions {
    pub segment: ConsortiumSegment,
    /// `source`: `user`, `reference` (official average, with its date), `vault`,
    /// `vault_average` (only `invest_rate`: the CDI's ten-year average) or `default`.
    pub months: RateAssumption,
    pub admin_fee: RateAssumption,
    pub reserve_fund: RateAssumption,
    pub index_rate: RateAssumption,
    /// Series behind `index_rate` when it came from the vault (`incc` or `ipca`), so the screen
    /// can name the index it is showing.
    pub index_series: Option<String>,
    pub invest_rate: RateAssumption,
    pub tax: ConsortiumTax,
    /// Net yearly rate that brings every payment to today's money.
    pub discount_rate: f64,
    pub fin_rate: Option<RateAssumption>,
    pub fin_months: Option<u32>,
    /// Share of the contemplations that go by draw (the rest goes to bids).
    pub draw_share: RateAssumption,
    pub horizon_months: u32,
}

/// One path, from today to the last payment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumPath {
    /// Month in which the person has the asset (0 = today); `None`: not within the horizon.
    pub acquired_month: Option<u32>,
    /// Price of the asset in that month (at the horizon when never bought).
    #[ts(type = "number")]
    pub price_at_purchase: i64,
    #[ts(type = "number")]
    pub first_installment: i64,
    #[ts(type = "number")]
    pub last_installment: i64,
    /// Monthly payments made.
    pub payments: u32,
    /// Everything that leaves the pocket, in reais of each date (down payment, bid and top-up
    /// included; in the invest path, deposits minus what is left after buying).
    #[ts(type = "number")]
    pub total_paid: i64,
    /// Rent (or other cost of waiting) until the asset arrives, in reais of each date.
    #[ts(type = "number")]
    pub waiting_cost: i64,
    /// Payments plus the cost of waiting, in today's money. Lower is better.
    #[ts(type = "number")]
    pub cost_today: i64,
}

/// Contemplation months in which the consortium costs less than the alternative.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumBreakeven {
    pub first_month: Option<u32>,
    pub last_month: Option<u32>,
    /// How many months of the term are in the set.
    pub months: u32,
    /// Approximate odds of a draw up to `last_month` without bidding, when the set starts in
    /// the first month.
    pub draw_odds: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumCurvePoint {
    pub month: u32,
    #[ts(type = "number")]
    pub cost_today: i64,
    /// Invest path's cost minus the consortium's: positive = the consortium costs less.
    #[ts(type = "number")]
    pub vs_invest: i64,
    #[ts(type = "number | null")]
    pub vs_finance: Option<i64>,
    /// Approximate odds of having been drawn up to this month without bidding.
    pub draw_odds: f64,
}

/// What the plan is worth at the two ends of the term, as a yearly rate **over the index**.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumEquivalent {
    /// Contemplated in the first month: a loan that costs index + this rate.
    pub borrow_first_month: f64,
    /// Contemplated in the last month: a savings plan that yields index + this rate (negative).
    pub save_last_month: f64,
}

/// Investing the same installments: when the balance buys the asset in cash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumRace {
    pub purchase_month: Option<u32>,
    /// Approximate odds of a draw before that month, without bidding.
    pub draw_odds_before: f64,
    /// Net balance at the end of the group if nothing is bought, and the credit by then.
    #[ts(type = "number")]
    pub balance_at_term: i64,
    #[ts(type = "number")]
    pub credit_at_term: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumExit {
    pub month: u32,
    /// Paid until then, in reais of each date.
    #[ts(type = "number")]
    pub paid: i64,
    /// Shares of the credit: paid, the part that went to the common fund, and the fees that do
    /// not come back.
    pub paid_pct: f64,
    pub fund_pct: f64,
    pub fees_pct: f64,
    pub penalty: f64,
    /// Share of the credit that comes back (common fund minus the penalty).
    pub refund_pct: f64,
    /// The refund at the credit of the exit month and at the credit of the group's last month.
    #[ts(type = "number")]
    pub refund_now: i64,
    #[ts(type = "number")]
    pub refund_at_end: i64,
    /// Latest month to receive it: the end of the group.
    pub latest_month: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumSimulation {
    pub assumptions: ConsortiumAssumptions,
    /// Month of the contemplation in `consortium`.
    pub contemplation_month: u32,
    /// Credit received in that month (after the embedded bid) and what the person adds to buy.
    #[ts(type = "number")]
    pub credit_received: i64,
    #[ts(type = "number")]
    pub own_top_up: i64,
    /// Free bid paid in that month, in cents.
    #[ts(type = "number")]
    pub bid_paid: i64,
    pub consortium: ConsortiumPath,
    pub invest: ConsortiumPath,
    /// `None` without a financing rate (typed or official for the segment).
    pub finance: Option<ConsortiumPath>,
    pub vs_invest: ConsortiumBreakeven,
    pub vs_finance: Option<ConsortiumBreakeven>,
    pub curve: Vec<ConsortiumCurvePoint>,
    /// `None` when there is a bid or the term is a single month.
    pub equivalent: Option<ConsortiumEquivalent>,
    pub race: ConsortiumRace,
    pub exit: Option<ConsortiumExit>,
    /// Fixed warnings and what the simulation leaves out, in the app's language.
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------------------
// Official averages

/// Averages of one segment (Banco Central, base date [`REFERENCE_DATE`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumSegmentReference {
    pub segment: ConsortiumSegment,
    pub admin_fee: f64,
    pub months: u32,
    /// Average credit, in cents.
    #[ts(type = "number")]
    pub avg_credit: i64,
    /// Share of the contemplations that went to bids.
    pub bid_share: f64,
    /// Share of the quotas excluded (left or stopped paying).
    pub exclusion_rate: f64,
    /// Average yearly rate of the financing for the same asset ([`FINANCING_DATE`]).
    pub fin_rate: Option<f64>,
}

/// Accumulated variation of an index in the vault, as a yearly rate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumIndexReference {
    /// `incc` or `ipca`.
    pub series_id: String,
    /// 12 (last twelve months) or 120 (yearly average of ten years).
    pub window_months: u32,
    pub rate: f64,
    /// Last official month in the window.
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsortiumReference {
    pub date: String,
    pub financing_date: String,
    pub segments: Vec<ConsortiumSegmentReference>,
    pub indexes: Vec<ConsortiumIndexReference>,
    /// Rent the family already pays: monthly average of the last three full months in the
    /// rent category, in cents. `None` without rent in the period.
    #[ts(type = "number | null")]
    pub family_rent: Option<i64>,
}

/// The embedded table. Metrics 78–98 (fee, credit, term), 28–39 (draw × bid) and 49–53
/// (exclusion) of the Banco Central's `PANORAMA_DE_CONSORCIOS`, June 2026; financing: SGS 20774
/// (real estate, all funding) and 20749 (vehicles), October 2026.
pub fn segment_reference(segment: ConsortiumSegment) -> ConsortiumSegmentReference {
    use ConsortiumSegment::*;
    let (admin_fee, months, avg_credit, bid_share, exclusion_rate, fin_rate) = match segment {
        RealEstate => (0.2119, 217, 19_295_000, 0.804, 0.5432, Some(0.1069)),
        Car => (0.1516, 90, 7_595_000, 0.808, 0.4595, Some(0.2632)),
        Motorcycle => (0.2107, 64, 2_072_000, 0.819, 0.4871, Some(0.2632)),
        Other => (0.1897, 167, 10_342_000, 0.798, 0.4880, None),
    };
    ConsortiumSegmentReference {
        segment,
        admin_fee,
        months,
        avg_credit,
        bid_share,
        exclusion_rate,
        fin_rate,
    }
}

/// Usual financing term per segment when the person gives none (not an official average).
fn default_fin_months(segment: ConsortiumSegment) -> u32 {
    match segment {
        ConsortiumSegment::RealEstate => 360,
        ConsortiumSegment::Motorcycle => 36,
        _ => 48,
    }
}

/// Index that usually corrects the credit of the segment.
fn index_series(segment: ConsortiumSegment) -> &'static str {
    match segment {
        ConsortiumSegment::RealEstate => "incc",
        _ => "ipca",
    }
}

/// Yearly rate of the last `window` official months of a monthly series, when the vault has all
/// of them.
fn index_window(
    conn: &Connection,
    series: &str,
    window: u32,
    today: NaiveDate,
) -> Result<Option<(f64, NaiveDate)>> {
    let first = today.with_day(1).expect("day 1");
    let m = fi::monthly(
        conn,
        series,
        add_months(first, -(window as i32) - 12),
        today,
    )?;
    let Some((&(y, mo), _)) = m.iter().next_back() else {
        return Ok(None);
    };
    let last = NaiveDate::from_ymd_opt(y, mo, 1).expect("valid month");
    let mut acc = 1.0;
    for back in 0..window {
        let d = add_months(last, -(back as i32));
        match m.get(&(d.year(), d.month())) {
            Some(v) => acc *= 1.0 + v,
            None => return Ok(None),
        }
    }
    Ok(Some((acc.powf(12.0 / window as f64) - 1.0, last)))
}

/// Monthly average of what the family paid in the rent category (splits included) over the
/// last three full months that had any, in the base currency.
fn family_rent(conn: &Connection, today: NaiveDate) -> Result<Option<i64>> {
    let first = today.with_day(1).expect("day 1");
    let from = fmt_date(add_months(first, -3));
    let to = fmt_date(first);
    let key = crate::categories::seed_key(Some("Moradia"), "Aluguel");
    let base = crate::household::base_currency(conn)?;
    let mut stmt = conn.prepare(
        "SELECT substr(x.date, 1, 7), -SUM(x.amount) FROM (
             SELECT t.date, t.amount, t.category_id, t.account_id FROM txn t
              WHERE t.kind = 'expense' AND t.status <> 'planned'
                AND NOT EXISTS (SELECT 1 FROM txn_split s WHERE s.txn_id = t.id)
             UNION ALL
             SELECT t.date, s.amount, s.category_id, t.account_id FROM txn_split s
               JOIN txn t ON t.id = s.txn_id
              WHERE t.kind = 'expense' AND t.status <> 'planned') x
           JOIN category c ON c.id = x.category_id
           JOIN account a ON a.id = x.account_id
          WHERE c.seed_key = ?1 AND a.currency = ?2 AND x.date >= ?3 AND x.date < ?4
          GROUP BY 1",
    )?;
    let months: Vec<i64> = stmt
        .query_map(rusqlite::params![key, base, from, to], |r| {
            r.get::<_, i64>(1)
        })?
        .collect::<rusqlite::Result<_>>()?;
    let paid: Vec<i64> = months.into_iter().filter(|v| *v > 0).collect();
    Ok(if paid.is_empty() {
        None
    } else {
        Some(paid.iter().sum::<i64>() / paid.len() as i64)
    })
}

/// Official averages per segment, the index windows the vault has and the rent the family
/// already pays (`debt.consortium_reference`).
pub fn reference(conn: &Connection) -> Result<ConsortiumReference> {
    brazil_only(conn)?;
    let today = today_local();
    let mut indexes = Vec::new();
    for series in ["incc", "ipca"] {
        for window in [12, 120] {
            if let Some((rate, date)) = index_window(conn, series, window, today)? {
                indexes.push(ConsortiumIndexReference {
                    series_id: series.into(),
                    window_months: window,
                    rate,
                    date: fmt_date(date),
                });
            }
        }
    }
    Ok(ConsortiumReference {
        date: REFERENCE_DATE.into(),
        financing_date: FINANCING_DATE.into(),
        segments: [
            ConsortiumSegment::RealEstate,
            ConsortiumSegment::Car,
            ConsortiumSegment::Motorcycle,
            ConsortiumSegment::Other,
        ]
        .into_iter()
        .map(segment_reference)
        .collect(),
        indexes,
        family_rent: family_rent(conn, today)?,
    })
}

fn brazil_only(conn: &Connection) -> Result<()> {
    if crate::country::is_brazil(conn) {
        Ok(())
    } else {
        Err(Error::invalid(t("nucleo-consorcio-erro-so-brasil")))
    }
}

// ---------------------------------------------------------------------------
// Inputs

/// What the vault knows today (empty in the pure tests).
#[derive(Debug, Clone, Default)]
pub struct VaultRates {
    /// Annualised CDI and its date.
    pub cdi: Option<(f64, NaiveDate)>,
    /// Yearly average of the CDI over [`CDI_AVERAGE_YEARS`], when the vault has all of them.
    pub cdi_average: Option<f64>,
    /// Twelve months of the segment's index and the last month.
    pub index: Option<(f64, NaiveDate)>,
}

struct Financing {
    rate: f64,
    months: u32,
    price_system: bool,
    down: f64,
}

/// Everything resolved, money in cents as `f64`.
struct Inputs {
    price: f64,
    n: u32,
    admin: f64,
    reserve: f64,
    insurance: f64,
    upfront: f64,
    index: f64,
    gross: f64,
    exempt: bool,
    savings: f64,
    free_bid: f64,
    embedded_bid: f64,
    reduce_installment: bool,
    quotas: f64,
    draws: f64,
    bids: f64,
    fin: Option<Financing>,
    waiting: f64,
    horizon: u32,
}

fn monthly(annual: f64) -> f64 {
    (1.0 + annual).powf(1.0 / 12.0) - 1.0
}

fn annual(monthly: f64) -> f64 {
    (1.0 + monthly).powi(12) - 1.0
}

fn cents(v: f64) -> i64 {
    v.round() as i64
}

impl Inputs {
    /// Credit (and price of the asset) in month `t`: corrected on each anniversary.
    fn credit(&self, t: u32) -> f64 {
        let years = if t == 0 { 0 } else { (t - 1) / 12 };
        self.price * (1.0 + self.index).powi(years as i32)
    }

    /// Share of the credit due each month without a bid.
    fn pct(&self) -> f64 {
        (1.0 + self.admin - self.upfront + self.reserve) / self.n as f64
    }

    /// Installment of month `t` for a quota that never bids.
    fn regular(&self, t: u32) -> f64 {
        (self.pct() + self.insurance) * self.credit(t)
    }

    /// Net yearly return used as the discount rate.
    fn discount_annual(&self) -> f64 {
        if self.exempt {
            self.gross
        } else {
            self.gross * (1.0 - LONG_TERM_TAX)
        }
    }

    /// Income tax rate of a deposit that is `age` months old.
    fn tax(&self, age: u32) -> f64 {
        if self.exempt {
            0.0
        } else {
            use rust_decimal::prelude::ToPrimitive;
            ir_rate(age as i64 * 30).to_f64().unwrap_or(LONG_TERM_TAX)
        }
    }
}

fn user(v: f64) -> RateAssumption {
    RateAssumption {
        value: v,
        source: "user".into(),
        date: None,
    }
}

fn from(v: f64, source: &str, date: Option<&str>) -> RateAssumption {
    RateAssumption {
        value: v,
        source: source.into(),
        date: date.map(str::to_string),
    }
}

fn check(ok: bool, key: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::invalid(t(key)))
    }
}

fn resolve(a: &ConsortiumArgs, vault: &VaultRates) -> Result<(Inputs, ConsortiumAssumptions)> {
    let r = segment_reference(a.segment);
    check(a.price > 0, "nucleo-consorcio-erro-valor")?;

    let months = match a.months {
        Some(m) => user(m as f64),
        None => from(r.months as f64, "reference", Some(REFERENCE_DATE)),
    };
    let n = months.value as u32;
    check((1..=MAX_MONTHS).contains(&n), "nucleo-consorcio-erro-prazo")?;

    let admin_fee = match a.admin_fee {
        Some(v) => user(v),
        None => from(r.admin_fee, "reference", Some(REFERENCE_DATE)),
    };
    let reserve_fund = match a.reserve_fund {
        Some(v) => user(v),
        None => from(0.0, "default", None),
    };
    let insurance = a.insurance_monthly.unwrap_or(0.0);
    let upfront = a.upfront_fee.unwrap_or(0.0);
    check(
        (0.0..=1.0).contains(&admin_fee.value)
            && (0.0..=0.5).contains(&reserve_fund.value)
            && (0.0..=0.05).contains(&insurance)
            && (0.0..=admin_fee.value).contains(&upfront),
        "nucleo-consorcio-erro-taxa",
    )?;

    let index_rate = match (a.index_rate, vault.index) {
        (Some(v), _) => user(v),
        (None, Some((v, d))) => from(v, "vault", Some(&fmt_date(d))),
        (None, None) => from(0.05, "default", None),
    };
    // The account holds one rate for the whole term, which can be decades: today's CDI stands
    // only while it is not above its own long average.
    let invest_rate = match (a.invest_rate, vault.cdi, vault.cdi_average) {
        (Some(v), ..) => user(v),
        (None, Some((now, d)), Some(avg)) if avg < now => {
            from(avg, "vault_average", Some(&fmt_date(d)))
        }
        (None, Some((v, d)), _) => from(v, "vault", Some(&fmt_date(d))),
        (None, None, _) => from(0.10, "default", None),
    };
    let fin_rate = match (a.fin_rate, r.fin_rate) {
        (Some(v), _) => Some(user(v)),
        (None, Some(v)) => Some(from(v, "reference", Some(FINANCING_DATE))),
        (None, None) => None,
    };
    let rate_ok = |v: f64| v.is_finite() && (-0.5..=3.0).contains(&v);
    check(
        rate_ok(index_rate.value)
            && rate_ok(invest_rate.value)
            && invest_rate.value > -0.5
            && fin_rate
                .as_ref()
                .is_none_or(|f| rate_ok(f.value) && f.value >= 0.0),
        "nucleo-consorcio-erro-taxa",
    )?;

    let free_bid = a.free_bid.unwrap_or(0.0);
    let embedded_bid = a.embedded_bid.unwrap_or(0.0);
    check(
        free_bid >= 0.0 && embedded_bid >= 0.0 && free_bid + embedded_bid <= 1.0,
        "nucleo-consorcio-erro-lance",
    )?;
    let in_term = |m: Option<u32>| m.is_none_or(|m| (1..=n).contains(&m));
    check(
        in_term(a.contemplation_month) && in_term(a.exit_month),
        "nucleo-consorcio-erro-mes",
    )?;
    check(
        (0.0..=1.0).contains(&a.exit_penalty.unwrap_or(0.0)),
        "nucleo-consorcio-erro-taxa",
    )?;

    let savings = a.savings.unwrap_or(0).max(0) as f64;
    let price = a.price as f64;
    let fin_months = a
        .fin_months
        .unwrap_or_else(|| default_fin_months(a.segment));
    check(
        (1..=MAX_HORIZON).contains(&fin_months),
        "nucleo-consorcio-erro-prazo",
    )?;
    let fin = fin_rate.as_ref().map(|f| Financing {
        rate: f.value,
        months: fin_months,
        price_system: a.fin_system == ConsortiumFinanceSystem::Price,
        down: a
            .fin_down
            .map(|d| d.max(0) as f64)
            .unwrap_or(savings)
            .min(price),
    });

    // Draw odds: the group's own numbers when the person has them; otherwise one contemplation
    // per quota-month, split by the official share of draws.
    let own_group = a.active_quotas.is_some() && a.draws_per_month.is_some();
    let draw_share = if own_group {
        let d = a.draws_per_month.unwrap_or(0.0).max(0.0);
        let b = a.bids_per_month.unwrap_or(0.0).max(0.0);
        user(if d + b > 0.0 { d / (d + b) } else { 0.0 })
    } else {
        from(1.0 - r.bid_share, "reference", Some(REFERENCE_DATE))
    };
    let (quotas, draws, bids) = if own_group {
        (
            a.active_quotas.unwrap_or(0).max(1) as f64,
            a.draws_per_month.unwrap_or(0.0).max(0.0),
            a.bids_per_month.unwrap_or(0.0).max(0.0),
        )
    } else {
        (n as f64, draw_share.value, 1.0 - draw_share.value)
    };

    let mut horizon = a.horizon_months.unwrap_or(0).max(n);
    if fin.is_some() {
        horizon = horizon.max(fin_months);
    }
    check(horizon <= MAX_HORIZON, "nucleo-consorcio-erro-prazo")?;

    let inputs = Inputs {
        price,
        n,
        admin: admin_fee.value,
        reserve: reserve_fund.value,
        insurance,
        upfront,
        index: index_rate.value,
        gross: invest_rate.value,
        exempt: a.tax == ConsortiumTax::Exempt,
        savings,
        free_bid,
        embedded_bid,
        reduce_installment: a.bid_mode == ConsortiumBidMode::ReduceInstallment,
        quotas,
        draws,
        bids,
        fin,
        waiting: a.waiting_cost_monthly.unwrap_or(0).max(0) as f64,
        horizon,
    };
    let assumptions = ConsortiumAssumptions {
        segment: a.segment,
        months,
        admin_fee,
        reserve_fund,
        index_series: (index_rate.source == "vault").then(|| index_series(a.segment).to_string()),
        index_rate,
        invest_rate,
        tax: a.tax,
        discount_rate: inputs.discount_annual(),
        fin_months: fin_rate.as_ref().map(|_| fin_months),
        fin_rate,
        draw_share,
        horizon_months: horizon,
    };
    Ok((inputs, assumptions))
}

// ---------------------------------------------------------------------------
// The three paths

/// One path before rounding.
#[derive(Debug, Clone, Default)]
struct Calc {
    acquired: Option<u32>,
    price_at_purchase: f64,
    first: f64,
    last: f64,
    payments: u32,
    paid: f64,
    waiting: f64,
    cost: f64,
    /// Consortium only.
    received: f64,
    top_up: f64,
    bid: f64,
}

impl Calc {
    fn path(&self) -> ConsortiumPath {
        ConsortiumPath {
            acquired_month: self.acquired,
            price_at_purchase: cents(self.price_at_purchase),
            first_installment: cents(self.first),
            last_installment: cents(self.last),
            payments: self.payments,
            total_paid: cents(self.paid),
            waiting_cost: cents(self.waiting),
            cost_today: cents(self.cost),
        }
    }
}

/// Discount factors and the accumulated cost of waiting, month by month.
struct Timeline {
    /// `disc[t]`: today's value of 1 paid in month `t`.
    disc: Vec<f64>,
    /// Waiting cost from month 1 to `t`, in reais of each date and in today's money.
    wait: Vec<f64>,
    wait_pv: Vec<f64>,
}

impl Timeline {
    fn new(i: &Inputs) -> Self {
        let rd = monthly(i.discount_annual());
        let len = i.horizon as usize + 1;
        let mut disc = Vec::with_capacity(len);
        let mut wait = Vec::with_capacity(len);
        let mut wait_pv = Vec::with_capacity(len);
        let (mut d, mut w, mut wpv) = (1.0, 0.0, 0.0);
        disc.push(d);
        wait.push(w);
        wait_pv.push(wpv);
        for t in 1..=i.horizon {
            d /= 1.0 + rd;
            let rent = if i.price > 0.0 {
                i.waiting * i.credit(t) / i.price
            } else {
                0.0
            };
            w += rent;
            wpv += rent * d;
            disc.push(d);
            wait.push(w);
            wait_pv.push(wpv);
        }
        Timeline {
            disc,
            wait,
            wait_pv,
        }
    }
}

/// Consortium contemplated in month `k`, with the bid of the inputs paid in that month.
fn consortium_at(i: &Inputs, tl: &Timeline, k: u32) -> Calc {
    let mut owed = 1.0 + i.admin - i.upfront + i.reserve;
    let mut pct = owed / i.n as f64;
    let upfront = i.upfront * i.price;
    let mut c = Calc {
        acquired: Some(k),
        price_at_purchase: i.credit(k),
        paid: upfront,
        cost: upfront,
        ..Calc::default()
    };
    let mut embedded_used = 0.0;
    let mut t = 0u32;
    while owed > 1e-9 && t < i.n {
        t += 1;
        let credit = i.credit(t);
        let pay = pct.min(owed);
        owed -= pay;
        let installment = (pay + i.insurance) * credit;
        if t == 1 {
            c.first = installment;
        }
        c.last = installment;
        let mut out = installment;
        if t == k {
            let want = i.free_bid + i.embedded_bid;
            let extra = want.min(owed);
            if extra > 0.0 {
                owed -= extra;
                let own = extra * i.free_bid / want;
                embedded_used = extra - own;
                c.bid = own * credit;
                out += c.bid;
                if i.reduce_installment && i.n > k {
                    pct = owed / (i.n - k) as f64;
                }
            }
        }
        c.paid += out;
        c.cost += out * tl.disc[t as usize];
    }
    c.payments = t;
    // The embedded bid comes out of the credit: the person completes the price.
    c.top_up = embedded_used * c.price_at_purchase;
    c.received = c.price_at_purchase - c.top_up;
    c.paid += c.top_up;
    c.cost += c.top_up * tl.disc[k as usize];
    c.waiting = tl.wait[k as usize - 1];
    c.cost += tl.wait_pv[k as usize - 1];
    c
}

/// Deposits of the invest path: the savings (plus the up-front fee the consortium would
/// charge) today, then the same installment the consortium asks, for the same term.
fn deposit(i: &Inputs, t: u32) -> f64 {
    if t == 0 {
        i.savings + i.upfront * i.price
    } else if t <= i.n {
        i.regular(t)
    } else {
        0.0
    }
}

/// Net balance of the invest path, month by month, if nothing is bought: each deposit grows at
/// the gross rate and pays income tax on its own gain, by its own age.
fn invest_balances(i: &Inputs) -> Vec<f64> {
    let rm = monthly(i.gross);
    // (value, gross factor, month of the deposit)
    let mut deps: Vec<(f64, f64, u32)> = Vec::with_capacity(i.n as usize + 1);
    let mut out = Vec::with_capacity(i.horizon as usize + 1);
    for t in 0..=i.horizon {
        for d in deps.iter_mut() {
            d.1 *= 1.0 + rm;
        }
        let v = deposit(i, t);
        if v > 0.0 {
            deps.push((v, 1.0, t));
        }
        out.push(
            deps.iter()
                .map(|&(v, f, at)| {
                    let gain = v * (f - 1.0);
                    v + if gain > 0.0 {
                        gain * (1.0 - i.tax(t - at))
                    } else {
                        gain
                    }
                })
                .sum(),
        );
    }
    out
}

/// Invest and buy in cash in the first month the net balance reaches the price. When it never
/// does within the horizon, the cost is what it would take to buy at the horizon anyway, so the
/// three paths still end with the same asset.
fn invest(i: &Inputs, tl: &Timeline, balances: &[f64]) -> Calc {
    let hit = (0..=i.horizon).find(|&t| balances[t as usize] >= i.credit(t));
    let at = hit.unwrap_or(i.horizon);
    let price = i.credit(at);
    let mut c = Calc {
        acquired: hit,
        price_at_purchase: price,
        first: deposit(i, 1),
        ..Calc::default()
    };
    for t in 0..=at {
        let v = deposit(i, t);
        c.paid += v;
        c.cost += v * tl.disc[t as usize];
        if t >= 1 && v > 0.0 {
            c.payments = t;
            c.last = v;
        }
    }
    // What is left after buying comes back (negative: what is missing at the horizon).
    let left = balances[at as usize] - price;
    c.paid -= left;
    c.cost -= left * tl.disc[at as usize];
    let waited = if hit.is_some() {
        at.saturating_sub(1)
    } else {
        at
    };
    c.waiting = tl.wait[waited as usize];
    c.cost += tl.wait_pv[waited as usize];
    c
}

/// Buy today with a loan at the total yearly cost given (SAC or Price, no monetary correction).
fn finance(i: &Inputs, tl: &Timeline, f: &Financing) -> Calc {
    let loan = (i.price - f.down).max(0.0);
    let mut c = Calc {
        acquired: Some(0),
        price_at_purchase: i.price,
        paid: i.price - loan,
        cost: i.price - loan,
        ..Calc::default()
    };
    if loan <= 0.0 {
        return c;
    }
    let rate = monthly(f.rate);
    let n = f.months as f64;
    let pmt = if rate.abs() < 1e-12 {
        loan / n
    } else {
        loan * rate / (1.0 - (1.0 + rate).powf(-n))
    };
    let mut balance = loan;
    for t in 1..=f.months {
        let interest = balance * rate;
        let amortization = if f.price_system {
            pmt - interest
        } else {
            loan / n
        };
        let v = amortization + interest;
        balance -= amortization;
        if t == 1 {
            c.first = v;
        }
        c.last = v;
        c.paid += v;
        c.cost += v * tl.disc[t as usize];
    }
    c.payments = f.months;
    c
}

/// Odds of having the credit up to each month (index 0 = month 1) for a quota that never bids:
/// each month `draws` of the quotas still waiting are drawn, and `draws + bids` leave the line.
fn draw_odds(i: &Inputs) -> Vec<f64> {
    let mut waiting_prob = 1.0;
    let mut out = Vec::with_capacity(i.n as usize);
    for t in 1..=i.n {
        let remaining = i.quotas - (i.draws + i.bids) * (t - 1) as f64;
        // The last quotas in line are all contemplated: nobody ends the group without the credit.
        let hazard = if remaining <= i.draws + i.bids {
            1.0
        } else {
            i.draws / remaining
        };
        waiting_prob *= 1.0 - hazard.clamp(0.0, 1.0);
        out.push(1.0 - waiting_prob);
    }
    out
}

/// Root of a monotonic function by bisection.
fn bisect(mut lo: f64, mut hi: f64, grows: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if grows(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

/// The plan at the two ends, in shares of the credit (so the index drops out): contemplated in
/// the first month it is a loan, in the last one it is a savings plan.
fn equivalent(i: &Inputs) -> Option<ConsortiumEquivalent> {
    if i.n < 2 || i.free_bid > 0.0 || i.embedded_bid > 0.0 {
        return None;
    }
    let p = i.pct() + i.insurance;
    let n = i.n;
    // Receives the credit minus the first installment and the up-front fee; pays n − 1 more.
    let received = 1.0 - p - i.upfront;
    if received <= 0.0 {
        return None;
    }
    let borrow = bisect(-0.02, 0.5, |x| {
        (1..n).map(|t| p / (1.0 + x).powi(t as i32)).sum::<f64>() > received
    });
    // Pays everything and receives the credit with the last installment.
    let save = bisect(-0.2, 0.2, |x| {
        i.upfront * (1.0 + x).powi(n as i32)
            + (1..=n)
                .map(|t| p * (1.0 + x).powi((n - t) as i32))
                .sum::<f64>()
            < 1.0
    });
    Some(ConsortiumEquivalent {
        borrow_first_month: annual(borrow),
        save_last_month: annual(save),
    })
}

fn breakeven(costs: &[f64], other: f64, odds: &[f64]) -> ConsortiumBreakeven {
    // Half a cent of tolerance: equal costs are not "cheaper".
    let wins: Vec<u32> = costs
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c < other - 0.5)
        .map(|(k, _)| k as u32 + 1)
        .collect();
    let first_month = wins.first().copied();
    let last_month = wins.last().copied();
    ConsortiumBreakeven {
        first_month,
        last_month,
        months: wins.len() as u32,
        draw_odds: match (first_month, last_month) {
            (Some(1), Some(last)) => odds.get(last as usize - 1).copied(),
            _ => None,
        },
    }
}

fn exit(i: &Inputs, month: u32, penalty: f64) -> ConsortiumExit {
    let paid: f64 = i.upfront * i.price + (1..=month).map(|t| i.regular(t)).sum::<f64>();
    let paid_pct = i.upfront + (i.pct() + i.insurance) * month as f64;
    let fund_pct = month as f64 / i.n as f64;
    let refund_pct = fund_pct * (1.0 - penalty);
    ConsortiumExit {
        month,
        paid: cents(paid),
        paid_pct,
        fund_pct,
        fees_pct: paid_pct - fund_pct,
        penalty,
        refund_pct,
        refund_now: cents(refund_pct * i.credit(month)),
        refund_at_end: cents(refund_pct * i.credit(i.n)),
        latest_month: i.n,
    }
}

fn notes(i: &Inputs, a: &ConsortiumAssumptions, invest_bought: bool) -> Vec<String> {
    let mut out = vec![
        t("nucleo-consorcio-nota-parcela"),
        t("nucleo-consorcio-nota-desistencia"),
        t("nucleo-consorcio-nota-garantia"),
    ];
    if i.embedded_bid > 0.0 {
        out.push(t("nucleo-consorcio-nota-embutido"));
    }
    if i.waiting <= 0.0 {
        out.push(t("nucleo-consorcio-nota-sem-espera"));
    }
    if !invest_bought {
        out.push(t("nucleo-consorcio-nota-nao-alcanca"));
    }
    if a.tax == ConsortiumTax::Regressive {
        out.push(t("nucleo-consorcio-nota-imposto"));
    }
    if a.invest_rate.source == "vault_average" {
        out.push(t("nucleo-consorcio-nota-rendimento-medio"));
    }
    out.push(t("nucleo-consorcio-nota-sorteio"));
    out.push(t("nucleo-consorcio-nota-estimativa"));
    out
}

/// The simulation with the vault's rates already read (pure: the tests call it directly).
pub fn run(a: &ConsortiumArgs, vault: &VaultRates) -> Result<ConsortiumSimulation> {
    let (i, assumptions) = resolve(a, vault)?;
    let tl = Timeline::new(&i);
    let balances = invest_balances(&i);
    let inv = invest(&i, &tl, &balances);
    let fin = i.fin.as_ref().map(|f| finance(&i, &tl, f));
    let odds = draw_odds(&i);

    let all: Vec<Calc> = (1..=i.n).map(|k| consortium_at(&i, &tl, k)).collect();
    let costs: Vec<f64> = all.iter().map(|c| c.cost).collect();
    let chosen = a.contemplation_month.unwrap_or(i.n.div_ceil(2));
    let step = a.curve_step.unwrap_or(1).max(1);
    let curve = all
        .iter()
        .enumerate()
        .map(|(idx, c)| (idx as u32 + 1, c))
        .filter(|&(k, _)| k == 1 || k == i.n || k == chosen || k % step == 0)
        .map(|(k, c)| ConsortiumCurvePoint {
            month: k,
            cost_today: cents(c.cost),
            vs_invest: cents(inv.cost - c.cost),
            vs_finance: fin.as_ref().map(|f| cents(f.cost - c.cost)),
            draw_odds: odds[k as usize - 1],
        })
        .collect();

    let cons = &all[chosen as usize - 1];
    let purchase = inv.acquired;
    let race = ConsortiumRace {
        purchase_month: purchase,
        draw_odds_before: match purchase {
            Some(m) if m >= 2 => odds[(m.min(i.n + 1) - 2) as usize],
            Some(_) => 0.0,
            None => odds[i.n as usize - 1],
        },
        balance_at_term: cents(balances[i.n as usize]),
        credit_at_term: cents(i.credit(i.n)),
    };

    Ok(ConsortiumSimulation {
        contemplation_month: chosen,
        credit_received: cents(cons.received),
        own_top_up: cents(cons.top_up),
        bid_paid: cents(cons.bid),
        consortium: cons.path(),
        vs_invest: breakeven(&costs, inv.cost, &odds),
        vs_finance: fin.as_ref().map(|f| breakeven(&costs, f.cost, &odds)),
        curve,
        equivalent: equivalent(&i),
        race,
        exit: a
            .exit_month
            .map(|m| exit(&i, m, a.exit_penalty.unwrap_or(0.0))),
        notes: notes(&i, &assumptions, inv.acquired.is_some()),
        invest: inv.path(),
        finance: fin.as_ref().map(Calc::path),
        assumptions,
    })
}

/// Yearly average of the CDI over the last [`CDI_AVERAGE_YEARS`] (geometric, 252 business days
/// a year). `None` unless the vault has the whole window: it starts where it should, reaches
/// today and has no long hole.
fn cdi_average(conn: &Connection, today: NaiveDate) -> Result<Option<f64>> {
    use rust_decimal::prelude::ToPrimitive;
    let from = add_months(today, -12 * CDI_AVERAGE_YEARS as i32);
    let days = crate::indices::daily_rates(conn, "cdi", from, today)?;
    let (Some((first, _)), Some((last, _))) = (days.first(), days.last()) else {
        return Ok(None);
    };
    if (*first - from).num_days() > 10
        || (today - *last).num_days() > 10
        || days.len() < 240 * CDI_AVERAGE_YEARS as usize
    {
        return Ok(None);
    }
    let log: f64 = days
        .iter()
        .map(|(_, r)| (1.0 + r.to_f64().unwrap_or(0.0) / 100.0).ln())
        .sum();
    Ok(Some((log * 252.0 / days.len() as f64).exp() - 1.0))
}

/// `debt.consortium_simulate`: fills what is missing with the vault's CDI (today's, or its
/// ten-year average when that is lower) and the last twelve months of the segment's index.
pub fn simulate(conn: &Connection, a: &ConsortiumArgs) -> Result<ConsortiumSimulation> {
    brazil_only(conn)?;
    let today = today_local();
    let vault = VaultRates {
        cdi: if a.invest_rate.is_none() {
            fi::cdi_annual(conn, today)?
        } else {
            None
        },
        cdi_average: if a.invest_rate.is_none() {
            cdi_average(conn, today)?
        } else {
            None
        },
        index: if a.index_rate.is_none() {
            index_window(conn, index_series(a.segment), 12, today)?
        } else {
            None
        },
    };
    run(a, &vault)
}

#[cfg(test)]
#[path = "consortium_tests.rs"]
mod tests;
