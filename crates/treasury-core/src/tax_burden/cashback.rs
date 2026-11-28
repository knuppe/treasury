//! Cashback of Brazil's consumption tax reform (LC 214/2025, arts. 112 to 124; Decreto
//! 12.955/2026, arts. 492 to 514): the refund of CBS (from January 2027) and IBS (from January
//! 2029) to families in the CadÚnico with income of up to half a minimum wage per person.
//!
//! What the app can honestly say, and no more:
//!
//! - **May the family be entitled?** The income recorded in the app over the last three full
//!   months, per person, against half the minimum wage. The app does not query the CadÚnico:
//!   it only says "may be", and the person answers whether the family is enrolled.
//! - **What the invoices indicate.** For invoices read that itemize the taxes and identify the
//!   buyer: 20% of the CBS (and, from 2029, of the IBS) of each item, 100% of the CBS for the
//!   13 kg gas cylinder, nothing for goods under the Imposto Seletivo. The per-family limit
//!   still depends on an act of the Receita Federal, so this is an indication, not a promise.
//! - **What came in.** Transactions in the starter income category for the refund.
//!
//! The discount given on the electricity, water and phone bills is not a transaction: the bill
//! already arrives smaller. Brazilian vaults only.

use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::reform::{self, CashbackKind, CashbackRules, SelectiveScope};
use crate::error::{Error, Result};
use crate::i18n::t;

/// The family's answer to "is the family in the CadÚnico?" (a technical setting, outside the
/// change history): `yes`, `no` or `unknown`; absent while nobody answered.
const ENROLLED: &str = "tax_burden.cadunico";

/// Base name of the starter income category for the refund (`categories::INCOMES`).
pub const CATEGORY: &str = "Cashback de tributos (CBS e IBS)";
const CATEGORY_PARENT: &str = "Auxílios do governo";

/// Starter income categories that are not income for this purpose: money that only changed
/// form (redemptions, sales, loans), refunds and one-off receipts.
const NOT_INCOME: &[&str] = &[
    "Reembolsos",
    "Restituição de IR",
    "Indenizações",
    "Presentes recebidos",
    "Herança",
    "Resgate de investimentos",
    "Venda de bens",
    "Recebimento de dívidas",
    "Empréstimos recebidos",
];

/// NCM of liquefied petroleum gas: the 13 kg cylinder gets the higher percentage.
const LPG_NCM: &str = "271119";

/// Whether the family says it is enrolled in the CadÚnico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Enrollment {
    Yes,
    No,
    Unknown,
}

impl Enrollment {
    fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Unknown => "unknown",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "yes" => Some(Self::Yes),
            "no" => Some(Self::No),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

/// The income test, with what went into it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RefundIncomeTest {
    /// Active members of the family.
    #[ts(type = "number")]
    pub members: u32,
    /// First and last month counted (`YYYY-MM`): the three full months before the current one.
    pub from_month: String,
    pub to_month: String,
    /// Average monthly income recorded in those months (cents), leaving out redemptions,
    /// sales, loans, refunds and one-off receipts.
    #[ts(type = "number")]
    pub monthly_income: i64,
    /// Per person.
    #[ts(type = "number")]
    pub per_person: i64,
    /// Half the minimum wage of the app's table (cents), and the wage and its year.
    #[ts(type = "number")]
    pub limit: i64,
    #[ts(type = "number")]
    pub min_wage: i64,
    pub min_wage_year: i32,
    /// There is income recorded and it is within the limit.
    pub within: bool,
    /// Nothing recorded in the period: the test says nothing.
    pub no_income: bool,
}

/// What came in as refund in the year.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RefundReceived {
    #[ts(type = "number")]
    pub total: i64,
    #[ts(type = "number")]
    pub count: u32,
    pub last_date: Option<String>,
    /// The vault has the starter category for the refund.
    pub has_category: bool,
}

/// What the invoices read in the year indicate.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RefundIndicated {
    /// Refund of CBS and of IBS indicated by the invoices that identify the buyer (cents).
    #[ts(type = "number")]
    pub cbs: i64,
    #[ts(type = "number")]
    pub ibs: i64,
    /// Invoices that count: they itemize the taxes and identify the buyer.
    #[ts(type = "number")]
    pub receipts: u32,
    /// Invoices that itemize the taxes and do not identify the buyer: they do not count, and
    /// what they would have indicated.
    #[ts(type = "number")]
    pub unidentified: u32,
    #[ts(type = "number")]
    pub unidentified_amount: i64,
    /// Refund already given as a discount on the invoices themselves.
    #[ts(type = "number")]
    pub on_invoices: i64,
}

/// The cashback as the app shows it for a year.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaxRefund {
    pub year: i32,
    pub currency: String,
    /// The family's answer about the CadÚnico (`null`: nobody answered yet).
    pub enrollment: Option<Enrollment>,
    pub income: RefundIncomeTest,
    /// The family may be entitled: the income is within the limit and the answer is not "no".
    /// Never a statement that it is: the CadÚnico decides.
    pub may_qualify: bool,
    /// The numbers concern this family: it says it is enrolled, or it has not answered and
    /// the income is within the limit.
    pub relevant: bool,
    pub received: RefundReceived,
    pub indicated: RefundIndicated,
    pub rules: CashbackRules,
    /// The cashback already exists in the year (CBS from 2027 on).
    pub started: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct RefundArgs {
    /// Year (default: the current one).
    #[serde(default)]
    #[ts(optional)]
    pub year: Option<i32>,
}

pub fn enrollment(conn: &Connection) -> Result<Option<Enrollment>> {
    Ok(crate::settings::get::<String>(conn, ENROLLED)?
        .as_deref()
        .and_then(Enrollment::parse))
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct EnrollmentArgs {
    /// `null` clears the answer.
    pub enrollment: Option<Enrollment>,
}

/// Records the family's answer (a preference: outside the change history).
pub fn set_enrollment(conn: &Connection, a: &EnrollmentArgs) -> Result<()> {
    reform::ensure_brazil(conn)?;
    match a.enrollment {
        Some(e) => crate::settings::set(conn, ENROLLED, e.as_str()),
        None => crate::settings::delete(conn, ENROLLED),
    }
}

/// Seed key of a starter income category by its base name.
fn seed(parent: Option<&str>, name: &str) -> String {
    crate::categories::seed_key(parent, name)
}

fn month_of(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

/// The income test on a day: the three full months before it.
pub fn income_test(conn: &Connection, today: NaiveDate) -> Result<RefundIncomeTest> {
    let first_of_month = today.with_day(1).expect("day 1 exists");
    let from = first_of_month - Months::new(3);
    let to = first_of_month.pred_opt().expect("a day before");
    let currency = crate::household::base_currency(conn)?;
    let mut excluded: Vec<String> = NOT_INCOME.iter().map(|n| seed(None, n)).collect();
    excluded.push(seed(Some(CATEGORY_PARENT), CATEGORY));
    let excluded =
        serde_json::to_string(&excluded).map_err(|e| Error::invalid(format!("categorias: {e}")))?;
    // Income of the period, leaving out the categories above and whatever sits under them.
    let total: i64 = conn.query_row(
        "WITH RECURSIVE out(id) AS (
             SELECT id FROM category WHERE seed_key IN (SELECT value FROM json_each(?4))
             UNION ALL
             SELECT c.id FROM category c JOIN out o ON c.parent_id = o.id
         )
         SELECT coalesce(sum(amount), 0) FROM txn
          WHERE kind = 'income' AND status <> 'planned' AND currency = ?3
            AND date BETWEEN ?1 AND ?2
            AND (category_id IS NULL OR category_id NOT IN (SELECT id FROM out))",
        params![
            crate::time::fmt_date(from),
            crate::time::fmt_date(to),
            currency,
            excluded
        ],
        |r| r.get(0),
    )?;
    let members = crate::household::list_members(conn, false)?.len().max(1) as u32;
    let monthly = total / 3;
    let per_person = monthly / i64::from(members);
    let wage = crate::goals::inss::TABLE;
    let fraction = reform::cashback_rules()?.min_wage_fraction;
    let limit = (wage.min_wage as f64 * fraction).round() as i64;
    Ok(RefundIncomeTest {
        members,
        from_month: month_of(from),
        to_month: month_of(to),
        monthly_income: monthly,
        per_person,
        limit,
        min_wage: wage.min_wage,
        min_wage_year: wage.year,
        within: total > 0 && per_person <= limit,
        no_income: total <= 0,
    })
}

fn received(conn: &Connection, from: &str, to: &str, currency: &str) -> Result<RefundReceived> {
    let key = seed(Some(CATEGORY_PARENT), CATEGORY);
    let has_category: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM category WHERE seed_key = ?1)",
        [&key],
        |r| r.get(0),
    )?;
    let (total, count, last_date) = conn.query_row(
        "SELECT coalesce(sum(t.amount), 0), count(*), max(t.date) FROM txn t
           JOIN category c ON c.id = t.category_id
          WHERE c.seed_key = ?1 AND t.kind = 'income' AND t.status <> 'planned'
            AND t.currency = ?4 AND t.date BETWEEN ?2 AND ?3",
        params![key, from, to, currency],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(RefundReceived {
        total,
        count,
        last_date,
        has_category,
    })
}

/// Which percentage an invoice item gets: none under the Imposto Seletivo, the higher one for
/// the gas cylinder, the general one otherwise.
fn item_kind(ncm: Option<&str>, selective: Option<i64>) -> CashbackKind {
    if selective.is_some_and(|v| v > 0) || ncm.is_some_and(reform::selective_ncm) {
        return CashbackKind::None;
    }
    if ncm.is_some_and(|n| n.starts_with(LPG_NCM)) {
        return CashbackKind::Utilities;
    }
    if let Some(info) = ncm.and_then(reform::by_ncm)
        && info.selective == SelectiveScope::All
    {
        return CashbackKind::None;
    }
    CashbackKind::Other
}

/// Refund of CBS and IBS indicated by one invoice item on a date (cents).
pub fn item_refund(
    date: &str,
    ncm: Option<&str>,
    cbs: Option<i64>,
    ibs: Option<i64>,
    selective: Option<i64>,
) -> (i64, i64) {
    let (pc, pi) = reform::cashback_share(item_kind(ncm, selective), date);
    let part = |v: Option<i64>, pct: f64| (v.unwrap_or(0) as f64 * pct / 100.0).round() as i64;
    (part(cbs, pc), part(ibs, pi))
}

fn indicated(conn: &Connection, from: &str, to: &str) -> Result<RefundIndicated> {
    let mut out = RefundIndicated::default();
    let mut stmt = conn.prepare(
        "SELECT r.id, r.date, r.buyer_identified, coalesce(r.tax_refund, 0),
                i.ncm, i.cbs, i.ibs, i.selective
           FROM receipt r JOIN receipt_item i ON i.receipt_id = r.id
          WHERE r.date BETWEEN ?1 AND ?2
            AND (r.cbs_total IS NOT NULL OR r.ibs_total IS NOT NULL)
          ORDER BY r.id",
    )?;
    type Row = (
        String,
        String,
        Option<bool>,
        i64,
        Option<String>,
        Option<i64>,
        Option<i64>,
        Option<i64>,
    );
    let rows = stmt
        .query_map(params![from, to], |r| -> rusqlite::Result<Row> {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut last: Option<String> = None;
    for (id, date, identified, on_invoice, ncm, cbs, ibs, selective) in rows {
        let (c, i) = item_refund(&date, ncm.as_deref(), cbs, ibs, selective);
        let new = last.as_deref() != Some(id.as_str());
        // An invoice counts when it identifies the buyer. One whose reading does not say
        // (`NULL`) is left out of both counts: better to indicate less than to invent.
        match identified {
            Some(true) => {
                out.cbs += c;
                out.ibs += i;
                if new {
                    out.receipts += 1;
                    out.on_invoices += on_invoice;
                }
            }
            Some(false) => {
                out.unidentified_amount += c + i;
                if new {
                    out.unidentified += 1;
                }
            }
            None => {}
        }
        last = Some(id);
    }
    Ok(out)
}

/// The cashback of a year: the income test, the answer about the CadÚnico, what came in and
/// what the invoices indicate.
pub fn refund(conn: &Connection, a: &RefundArgs, today: NaiveDate) -> Result<TaxRefund> {
    reform::ensure_brazil(conn)?;
    let year = a.year.unwrap_or(today.year());
    if !(2000..=today.year() + 1).contains(&year) {
        return Err(Error::invalid(t("nucleo-impostos-erro-ano-futuro")));
    }
    let from = format!("{year}-01-01");
    let to = format!("{year}-12-31");
    let currency = crate::household::base_currency(conn)?;
    let rules = reform::cashback_rules()?;
    let enrollment = enrollment(conn)?;
    let income = income_test(conn, today)?;
    let may_qualify = income.within && enrollment != Some(Enrollment::No);
    let relevant = match enrollment {
        Some(Enrollment::Yes) => true,
        Some(Enrollment::No) => false,
        Some(Enrollment::Unknown) | None => income.within,
    };
    let started = to.as_str() >= rules.cbs_from.as_str();
    let indicated = indicated(conn, &from, &to)?;
    let mut notes = vec![t("nucleo-reforma-cashback-nota-cadunico")];
    if !started {
        notes.push(t("nucleo-reforma-cashback-nota-inicio"));
    }
    notes.push(t("nucleo-reforma-cashback-nota-limite"));
    notes.push(t("nucleo-reforma-cashback-nota-contas"));
    if indicated.unidentified > 0 {
        notes.push(t("nucleo-reforma-cashback-nota-sem-cpf"));
    }
    Ok(TaxRefund {
        year,
        received: received(conn, &from, &to, &currency)?,
        currency,
        enrollment,
        income,
        may_qualify,
        relevant,
        indicated,
        rules,
        started,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_gets_the_general_share_the_gas_cylinder_all_and_selective_goods_none() {
        // 2027: only the CBS returns.
        assert_eq!(
            item_refund("2027-03-10", Some("34025000"), Some(336), Some(3), None),
            (67, 0)
        );
        // 13 kg gas cylinder: 100% of the CBS.
        assert_eq!(
            item_refund("2027-03-10", Some("27111910"), Some(900), Some(10), None),
            (900, 0)
        );
        // Beer: Imposto Seletivo, no cashback.
        assert_eq!(
            item_refund("2027-03-10", Some("22030000"), Some(233), Some(2), Some(84)),
            (0, 0)
        );
        assert_eq!(
            item_refund("2027-03-10", Some("22030000"), Some(233), Some(2), None),
            (0, 0)
        );
        // From 2029 the IBS returns too.
        assert_eq!(
            item_refund("2029-03-10", Some("34025000"), Some(336), Some(300), None),
            (67, 60)
        );
        assert_eq!(
            item_refund("2029-03-10", Some("27111910"), Some(900), Some(100), None),
            (900, 20)
        );
        // Before 2027 there is no cashback.
        assert_eq!(
            item_refund("2026-12-31", Some("34025000"), Some(336), Some(3), None),
            (0, 0)
        );
    }
}
