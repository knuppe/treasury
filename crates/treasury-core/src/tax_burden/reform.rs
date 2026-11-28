//! Brazil's consumption tax reform (EC 132/2023, LC 214/2025): the calendar from 2026 to 2033,
//! the rates in force on a date, how each kind of purchase is treated (zero rate, reduced,
//! standard, Imposto Seletivo), the cashback rules and the points the law still leaves open.
//!
//! The data is versioned and embedded (`data/br_reform.json`), written by
//! `scripts/tax-data/br_reform.py` from the laws and from the classification tables the Receita
//! Federal publishes with its tax calculator (MIT license, see DATA_LICENSES.md). Every number
//! carries its legal basis and its sources. A rate the law has not fixed yet has no value here:
//! it shows as provisional or undefined, never as a guess.
//!
//! Everything in this module is offered only to a vault whose family lives in Brazil
//! ([`ensure_brazil`]); see docs/brazil/consumption-tax-reform.md.

use std::sync::OnceLock;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dataset::TaxSource;
use crate::error::{Error, Result};
use crate::i18n::{self, t, t_args};

const DATA: &str = include_str!("data/br_reform.json");

/// How firm a rule is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReformStatus {
    /// Fixed by a law in force.
    Law,
    /// Set by a provisional act (a provisional measure, or a calculation waiting for the
    /// Senate): it applies today and can still change.
    Provisional,
    /// Not defined yet.
    Undefined,
}

/// How CBS and IBS apply to a purchase, from the lightest to the heaviest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Treatment {
    /// Outside CBS and IBS (the seller is not a taxpayer: an individual landlord, a condominium).
    #[serde(rename = "not_taxed")]
    NotTaxed,
    #[serde(rename = "exempt")]
    Exempt,
    #[serde(rename = "zero")]
    Zero,
    #[serde(rename = "reduced_80")]
    Reduced80,
    #[serde(rename = "reduced_70")]
    Reduced70,
    #[serde(rename = "reduced_60")]
    Reduced60,
    #[serde(rename = "reduced_50")]
    Reduced50,
    #[serde(rename = "reduced_40")]
    Reduced40,
    #[serde(rename = "reduced_30")]
    Reduced30,
    /// Fuels: a fixed amount per unit, the same in the whole country.
    #[serde(rename = "fuel")]
    Fuel,
    /// Financial services: taxed on the institution's margin, not itemized per transaction.
    #[serde(rename = "financial")]
    Financial,
    #[serde(rename = "standard")]
    Standard,
}

impl Treatment {
    pub fn key(self) -> &'static str {
        match self {
            Self::NotTaxed => "not_taxed",
            Self::Exempt => "exempt",
            Self::Zero => "zero",
            Self::Reduced80 => "reduced_80",
            Self::Reduced70 => "reduced_70",
            Self::Reduced60 => "reduced_60",
            Self::Reduced50 => "reduced_50",
            Self::Reduced40 => "reduced_40",
            Self::Reduced30 => "reduced_30",
            Self::Fuel => "fuel",
            Self::Financial => "financial",
            Self::Standard => "standard",
        }
    }

    /// Reduction of the standard rate (%), when the treatment is a share of it.
    pub fn reduction(self) -> Option<f64> {
        Some(match self {
            Self::NotTaxed | Self::Exempt | Self::Zero => 100.0,
            Self::Reduced80 => 80.0,
            Self::Reduced70 => 70.0,
            Self::Reduced60 => 60.0,
            Self::Reduced50 => 50.0,
            Self::Reduced40 => 40.0,
            Self::Reduced30 => 30.0,
            Self::Standard => 0.0,
            Self::Fuel | Self::Financial => return None,
        })
    }

    /// No CBS and no IBS on the purchase.
    pub fn is_untaxed(self) -> bool {
        matches!(self, Self::NotTaxed | Self::Exempt | Self::Zero)
    }

    pub fn label(self) -> String {
        t(&format!(
            "nucleo-reforma-tratamento-{}",
            self.key().replace('_', "-")
        ))
    }
}

/// Whether a kind of purchase carries the Imposto Seletivo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SelectiveScope {
    #[default]
    None,
    /// Part of what falls in the group (sugary drinks among the beverages).
    Some,
    All,
}

/// Which cashback percentage applies to a kind of purchase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CashbackKind {
    /// Electricity, water, sewage, piped gas, telecommunications and the 13 kg gas cylinder.
    Utilities,
    #[default]
    Other,
    /// No cashback (goods under the Imposto Seletivo, purchases outside CBS and IBS).
    None,
}

#[derive(Debug, Clone, Deserialize)]
struct Milestone {
    date: String,
    key: String,
    #[serde(default)]
    factor: Option<u32>,
    status: ReformStatus,
    legal: String,
    source_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Period {
    from: String,
    #[serde(default)]
    to: Option<String>,
    key: String,
    #[serde(default)]
    cbs_reference: Option<f64>,
    #[serde(default)]
    cbs: Option<f64>,
    #[serde(default)]
    ibs_state: Option<f64>,
    #[serde(default)]
    ibs_city: Option<f64>,
    legacy_factor: u32,
    status: ReformStatus,
    legal: String,
    source_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct OpenPoint {
    key: String,
    source_ids: Vec<String>,
}

/// Cashback percentages (% of the tax paid that returns).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CashbackShare {
    pub cbs: f64,
    pub ibs: f64,
}

/// The cashback rules (LC 214/2025, arts. 112 to 124).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CashbackRules {
    /// First month of purchases that count for the CBS and for the IBS (`YYYY-MM-DD`).
    pub cbs_from: String,
    pub ibs_from: String,
    /// Monthly family income per person, as a fraction of the minimum wage, up to which the
    /// family is entitled.
    pub min_wage_fraction: f64,
    pub utilities: CashbackShare,
    pub other: CashbackShare,
    pub selective: CashbackShare,
    /// Day of the following month by which the refund is paid.
    #[ts(type = "number")]
    pub pay_day: u32,
    /// Months after which a refund that could not be paid is cancelled.
    #[ts(type = "number")]
    pub expiry_months: u32,
    pub legal: String,
    pub source_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct SelectiveRate {
    key: String,
    ncm: Vec<String>,
    #[serde(default)]
    rate: Option<f64>,
    #[serde(default)]
    base_share: Option<f64>,
    #[serde(default)]
    specific: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
struct Selective {
    from: String,
    to: String,
    status: ReformStatus,
    legal: String,
    source_ids: Vec<String>,
    /// NCM prefixes the law puts under the tax (LC 214/2025, Anexo XVII).
    ncm: Vec<String>,
    rates: Vec<SelectiveRate>,
}

/// Revenue limits of a year for people who work on their own (cents).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BusinessLimit {
    pub year: i32,
    #[ts(type = "number")]
    pub mei: i64,
    #[ts(type = "number")]
    pub nano: i64,
    #[ts(type = "number")]
    pub nano_drivers: i64,
}

/// Thresholds for individuals with business-like income (LC 214/2025, arts. 26 and 251).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BusinessRules {
    pub legal: String,
    pub source_ids: Vec<String>,
    /// Rent received in the previous calendar year above which an individual landlord becomes
    /// a CBS and IBS taxpayer, when the properties also exceed `rent_properties` (cents).
    #[ts(type = "number")]
    pub rent_income: i64,
    #[ts(type = "number")]
    pub rent_properties: u32,
    pub limits: Vec<BusinessLimit>,
}

#[derive(Debug, Clone, Deserialize)]
struct GroupRule {
    group: String,
    low: Treatment,
    high: Treatment,
    #[serde(default)]
    selective: SelectiveScope,
    #[serde(default)]
    cashback: CashbackKind,
    legal: String,
    /// % of the consumer price that is ICMS plus import tax (IBGE, 2021).
    #[serde(default)]
    legacy: Option<f64>,
    source_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CategoryRule {
    category: String,
    low: Treatment,
    high: Treatment,
    #[serde(default)]
    selective: SelectiveScope,
}

/// A tax classification of the official table (`cClassTrib`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaxClass {
    pub code: String,
    /// Tax situation code (CST).
    pub cst: String,
    /// Official description, as published (Portuguese).
    pub description: String,
    pub cbs_reduction: f64,
    pub ibs_reduction: f64,
    pub treatment: Treatment,
    #[serde(default)]
    #[ts(optional)]
    pub annex: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct NcmRule {
    prefix: String,
    class: String,
    annex: String,
    #[serde(default, rename = "except")]
    except: Vec<String>,
}

/// Where the classification tables came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformUpstream {
    pub repository: String,
    pub license: String,
    pub copyright: String,
    pub commit: String,
    pub date: String,
    pub release: String,
    #[serde(default)]
    pub table: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Data {
    version: String,
    updated: String,
    sources: Vec<TaxSource>,
    upstream: ReformUpstream,
    milestones: Vec<Milestone>,
    periods: Vec<Period>,
    open_points: Vec<OpenPoint>,
    cashback: CashbackRules,
    selective: Selective,
    business: BusinessRules,
    groups: Vec<GroupRule>,
    product_categories: Vec<CategoryRule>,
    product_categories_legal: String,
    classes: Vec<TaxClass>,
    ncm: Vec<NcmRule>,
}

fn data() -> Result<&'static Data> {
    static CELL: OnceLock<std::result::Result<Data, String>> = OnceLock::new();
    CELL.get_or_init(|| {
        let d: Data = serde_json::from_str(DATA).map_err(|e| e.to_string())?;
        validate(&d)?;
        Ok(d)
    })
    .as_ref()
    .map_err(|e| Error::invalid(format!("dados da reforma tributária inválidos: {e}")))
}

/// Every rule cites a known source, rates are percentages and the periods are contiguous.
fn validate(d: &Data) -> std::result::Result<(), String> {
    let known = |ids: &[String]| {
        !ids.is_empty()
            && ids
                .iter()
                .all(|id| id == "ibge_scn_tru_2021" || d.sources.iter().any(|s| &s.id == id))
    };
    for m in &d.milestones {
        if !known(&m.source_ids) || m.legal.trim().is_empty() {
            return Err(format!("marco {} sem fonte ou base legal", m.key));
        }
    }
    let pct = |v: Option<f64>| v.is_none_or(|x| (0.0..=100.0).contains(&x));
    for (k, p) in d.periods.iter().enumerate() {
        if !known(&p.source_ids) || p.legal.trim().is_empty() {
            return Err(format!("período {} sem fonte ou base legal", p.from));
        }
        if ![p.cbs_reference, p.cbs, p.ibs_state, p.ibs_city]
            .into_iter()
            .all(pct)
            || p.legacy_factor > 100
        {
            return Err(format!("período {} com alíquota fora de 0–100%", p.from));
        }
        // A rate without a law behind it must not look settled.
        if p.status == ReformStatus::Law && p.cbs.is_none() {
            return Err(format!("período {} em lei sem alíquota", p.from));
        }
        match (d.periods.get(k + 1), &p.to) {
            (Some(next), Some(to)) => {
                let end = crate::time::parse_date(to).map_err(|e| e.to_string())?;
                if end.succ_opt().map(crate::time::fmt_date).as_deref() != Some(next.from.as_str())
                {
                    return Err(format!("períodos {} e {} não se seguem", p.from, next.from));
                }
            }
            (None, None) => {}
            _ => return Err(format!("período {} com fim errado", p.from)),
        }
    }
    for o in &d.open_points {
        if !known(&o.source_ids) {
            return Err(format!("ponto em aberto {} sem fonte", o.key));
        }
    }
    for g in &d.groups {
        if !known(&g.source_ids) || g.low > g.high || !pct(g.legacy) {
            return Err(format!("grupo {} inválido", g.group));
        }
    }
    for c in &d.product_categories {
        if c.low > c.high {
            return Err(format!("categoria de produto {} inválida", c.category));
        }
    }
    if !known(&d.cashback.source_ids) || !known(&d.selective.source_ids) {
        return Err("cashback ou Imposto Seletivo sem fonte".into());
    }
    for n in &d.ncm {
        if !d.classes.iter().any(|c| c.code == n.class)
            || n.prefix.is_empty()
            || !n.prefix.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(format!("NCM {} com classificação desconhecida", n.prefix));
        }
    }
    Ok(())
}

/// The reform only concerns families living in Brazil.
pub fn ensure_brazil(conn: &Connection) -> Result<()> {
    if crate::country::is_brazil(conn) {
        Ok(())
    } else {
        Err(Error::invalid(t("nucleo-reforma-erro-brasil")))
    }
}

fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// A classification of the official table, by its code.
pub fn class(code: &str) -> Option<TaxClass> {
    let code = digits(code);
    data()
        .ok()?
        .classes
        .iter()
        .find(|c| c.code == code)
        .cloned()
}

/// The NCM is on the list of goods under the Imposto Seletivo.
pub fn selective_ncm(ncm: &str) -> bool {
    let ncm = digits(ncm);
    !ncm.is_empty()
        && data()
            .map(|d| d.selective.ncm.iter().any(|p| ncm.starts_with(p.as_str())))
            .unwrap_or(false)
}

/// The classifications whose annex lists the NCM (longest prefix first), leaving out the
/// codes the annex excepts.
fn ncm_classes(ncm: &str) -> Vec<(TaxClass, String)> {
    let ncm = digits(ncm);
    let Ok(d) = data() else { return vec![] };
    if ncm.len() < 4 {
        return vec![];
    }
    let mut hits: Vec<&NcmRule> = d
        .ncm
        .iter()
        .filter(|r| {
            ncm.starts_with(r.prefix.as_str())
                && !r.except.iter().any(|e| ncm.starts_with(e.as_str()))
        })
        .collect();
    hits.sort_by_key(|r| std::cmp::Reverse(r.prefix.len()));
    let mut out: Vec<(TaxClass, String)> = vec![];
    for r in hits {
        if out.iter().any(|(c, _)| c.code == r.class) {
            continue;
        }
        if let Some(c) = d.classes.iter().find(|c| c.code == r.class) {
            out.push((c.clone(), r.annex.clone()));
        }
    }
    out
}

/// Where a treatment came from, from the most to the least certain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TreatmentOrigin {
    /// The classification written on the invoice.
    Document,
    /// The product's NCM code, against the annexes of the law.
    Ncm,
    /// The product category (a likely range).
    Category,
    /// The consumption group of a spending category (a possible range).
    Group,
}

/// How CBS and IBS treat a purchase.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TreatmentInfo {
    /// The lightest treatment that can apply.
    pub low: Treatment,
    /// The heaviest; equal to `low` when there is no range.
    pub high: Treatment,
    /// "Zero rate" or "from zero rate to standard rate".
    pub label: String,
    pub origin: TreatmentOrigin,
    pub selective: SelectiveScope,
    pub cashback: CashbackKind,
    /// Official classification (`cClassTrib`), when the invoice or the NCM gives one.
    pub class: Option<TaxClass>,
    /// Annex of LC 214/2025 that lists the product.
    pub annex: Option<String>,
    pub legal: Option<String>,
}

fn range_label(low: Treatment, high: Treatment) -> String {
    if low == high {
        low.label()
    } else {
        t_args(
            "nucleo-reforma-tratamento-faixa",
            &i18n::args(&[("de", low.label().into()), ("ate", high.label().into())]),
        )
    }
}

fn info(
    low: Treatment,
    high: Treatment,
    origin: TreatmentOrigin,
    selective: SelectiveScope,
    cashback: CashbackKind,
) -> TreatmentInfo {
    TreatmentInfo {
        low,
        high,
        label: range_label(low, high),
        origin,
        selective,
        cashback: if selective == SelectiveScope::All || high.is_untaxed() {
            CashbackKind::None
        } else {
            cashback
        },
        class: None,
        annex: None,
        legal: None,
    }
}

/// Treatment by the classification written on the invoice (`cClassTrib`), with the Imposto
/// Seletivo taken from the NCM when there is one.
pub fn by_class(code: &str, ncm: Option<&str>) -> Option<TreatmentInfo> {
    let c = class(code)?;
    let selective = if ncm.is_some_and(selective_ncm) {
        SelectiveScope::All
    } else {
        SelectiveScope::None
    };
    let mut i = info(
        c.treatment,
        c.treatment,
        TreatmentOrigin::Document,
        selective,
        CashbackKind::Other,
    );
    i.annex = c.annex.clone();
    i.class = Some(c);
    Some(i)
}

/// Treatment by the NCM alone: the annexes that list the code. An NCM in no annex and not
/// under the Imposto Seletivo has no answer here (the standard rate is the likely one, but
/// reductions also exist that do not depend on the NCM, such as medicines).
pub fn by_ncm(ncm: &str) -> Option<TreatmentInfo> {
    let found = ncm_classes(ncm);
    let selective = selective_ncm(ncm);
    if found.is_empty() {
        return selective.then(|| {
            info(
                Treatment::Standard,
                Treatment::Standard,
                TreatmentOrigin::Ncm,
                SelectiveScope::All,
                CashbackKind::None,
            )
        });
    }
    let low = found.iter().map(|(c, _)| c.treatment).min()?;
    let high = found.iter().map(|(c, _)| c.treatment).max()?;
    let mut i = info(
        low,
        high,
        TreatmentOrigin::Ncm,
        if selective {
            SelectiveScope::All
        } else {
            SelectiveScope::None
        },
        CashbackKind::Other,
    );
    let (best, annex) = found
        .iter()
        .find(|(c, _)| c.treatment == low)
        .cloned()
        .expect("found is not empty");
    i.annex = Some(annex);
    i.class = Some(best);
    Some(i)
}

/// Likely treatment of a product category of the Consumption screen, by its seed key
/// (`mercearia.cereais`); a subcategory with no rule takes its parent's.
pub fn by_product_category(seed_key: &str) -> Option<TreatmentInfo> {
    let d = data().ok()?;
    let rule = d
        .product_categories
        .iter()
        .find(|c| c.category == seed_key)
        .or_else(|| {
            let parent = seed_key.split('.').next()?;
            d.product_categories.iter().find(|c| c.category == parent)
        })?;
    let mut i = info(
        rule.low,
        rule.high,
        TreatmentOrigin::Category,
        rule.selective,
        CashbackKind::Other,
    );
    i.legal = Some(d.product_categories_legal.clone());
    Some(i)
}

/// Possible treatments of a consumption group (`tax_burden::mapping`).
pub fn by_group(group: &str) -> Option<TreatmentInfo> {
    let d = data().ok()?;
    let g = d.groups.iter().find(|g| g.group == group)?;
    let mut i = info(
        g.low,
        g.high,
        TreatmentOrigin::Group,
        g.selective,
        g.cashback,
    );
    i.legal = Some(g.legal.clone());
    Some(i)
}

/// % of the consumer price of a group that is ICMS plus import tax (IBGE, 2021), scaled by
/// how much of ICMS and ISS is still charged on `date`: the tax that stays embedded in the
/// price next to the itemized CBS and IBS. `None` for a group with no official figure.
pub fn legacy_share(group: &str, date: &str) -> Option<f64> {
    let d = data().ok()?;
    let g = d.groups.iter().find(|g| g.group == group)?;
    let factor = period_on(d, date).map_or(100, |p| p.legacy_factor);
    g.legacy.map(|l| l * f64::from(factor) / 100.0)
}

fn period_on<'a>(d: &'a Data, date: &str) -> Option<&'a Period> {
    d.periods
        .iter()
        .find(|p| p.from.as_str() <= date && p.to.as_deref().is_none_or(|to| date <= to))
}

/// CBS and IBS exist on this date (from the 2026 test on).
pub fn in_force(date: &str) -> bool {
    data().is_ok_and(|d| period_on(d, date).is_some())
}

/// The cashback percentages for a kind of purchase on a date: (% of the CBS, % of the IBS).
/// Zero before each tax's start.
pub fn cashback_share(kind: CashbackKind, date: &str) -> (f64, f64) {
    let Ok(d) = data() else { return (0.0, 0.0) };
    let c = &d.cashback;
    let s = match kind {
        CashbackKind::Utilities => c.utilities,
        CashbackKind::Other => c.other,
        CashbackKind::None => c.selective,
    };
    (
        if date >= c.cbs_from.as_str() {
            s.cbs
        } else {
            0.0
        },
        if date >= c.ibs_from.as_str() {
            s.ibs
        } else {
            0.0
        },
    )
}

pub fn cashback_rules() -> Result<CashbackRules> {
    Ok(data()?.cashback.clone())
}

pub fn business_rules() -> Result<BusinessRules> {
    Ok(data()?.business.clone())
}

/// Rent received in a calendar year (the starter categories for rent, in the family's
/// currency) and how many properties the family had in it: what LC 214/2025, art. 251, looks
/// at to make an individual landlord a CBS and IBS taxpayer. The app does not know which
/// properties were rented, so the count is of all real estate and land held in the year.
pub fn rental_position(conn: &Connection, year: i32) -> Result<(i64, i64)> {
    let currency = crate::household::base_currency(conn)?;
    let keys = serde_json::to_string(&[
        crate::categories::seed_key(Some("Rendimentos"), "Aluguéis recebidos"),
        crate::categories::seed_key(Some("Rendimentos"), "Aluguel por temporada"),
    ])
    .map_err(|e| Error::invalid(format!("categorias: {e}")))?;
    let (from, to) = (format!("{year}-01-01"), format!("{year}-12-31"));
    let rent: i64 = conn.query_row(
        "SELECT coalesce(sum(t.amount), 0) FROM txn t JOIN category c ON c.id = t.category_id
          WHERE c.seed_key IN (SELECT value FROM json_each(?1))
            AND t.kind = 'income' AND t.status <> 'planned' AND t.currency = ?4
            AND t.date BETWEEN ?2 AND ?3",
        rusqlite::params![keys, from, to, currency],
        |r| r.get(0),
    )?;
    let properties: i64 = conn.query_row(
        "SELECT count(*) FROM physical_asset
          WHERE kind IN ('real_estate', 'land') AND archived = 0 AND purchase_date <= ?2
            AND (sale_date IS NULL OR sale_date >= ?1)",
        rusqlite::params![from, to],
        |r| r.get(0),
    )?;
    Ok((rent, properties))
}

// ---------------------------------------------------------------------------------------
// What the screen and the MCP tools read.
// ---------------------------------------------------------------------------------------

/// A step of the calendar.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformMilestone {
    pub date: String,
    pub key: String,
    pub title: String,
    pub detail: String,
    pub status: ReformStatus,
    pub legal: String,
    pub source_ids: Vec<String>,
    /// Already in force on the reference date.
    pub reached: bool,
}

/// The rates of a period. A rate not fixed yet is `null`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformPeriod {
    pub from: String,
    pub to: Option<String>,
    pub key: String,
    pub title: String,
    /// CBS reference rate set for the year (%).
    pub cbs_reference: Option<f64>,
    /// Standard CBS rate (%).
    pub cbs: Option<f64>,
    pub ibs_state: Option<f64>,
    pub ibs_city: Option<f64>,
    /// CBS plus IBS at the standard rate (%), when all three are known.
    pub standard_total: Option<f64>,
    /// Share of the ICMS and ISS rates still charged (%).
    #[ts(type = "number")]
    pub legacy_factor: u32,
    pub status: ReformStatus,
    pub legal: String,
    pub source_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformOpenPoint {
    pub key: String,
    pub text: String,
    pub source_ids: Vec<String>,
}

/// An Imposto Seletivo rate of the provisional rules.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformSelectiveRate {
    pub key: String,
    pub label: String,
    /// NCM prefixes the rate applies to (empty for services, such as betting).
    pub ncm: Vec<String>,
    /// Ad valorem rate (%); `null` where the rate depends on the product (vehicles).
    pub rate: Option<f64>,
    /// Share of the retail price the rate applies to (%), when it is not the whole price.
    pub base_share: Option<f64>,
    /// Fixed amount per unit, in cents (cigarettes: per pack of 20).
    #[ts(type = "number | null")]
    pub specific: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformSelective {
    pub from: String,
    pub to: String,
    pub status: ReformStatus,
    pub legal: String,
    pub source_ids: Vec<String>,
    pub rates: Vec<ReformSelectiveRate>,
}

/// The treatment of a consumption group, for the list on the Taxes screen.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformGroup {
    pub group: String,
    pub group_label: String,
    pub treatment: TreatmentInfo,
}

/// The reform as the app shows it on a date.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReformOverview {
    pub version: String,
    pub updated: String,
    /// Reference date (`YYYY-MM-DD`): today, or the one asked for.
    pub date: String,
    pub milestones: Vec<ReformMilestone>,
    /// The period the reference date falls in (`null` before 2026).
    pub period: Option<ReformPeriod>,
    pub periods: Vec<ReformPeriod>,
    pub open_points: Vec<ReformOpenPoint>,
    pub cashback: CashbackRules,
    pub selective: ReformSelective,
    pub business: BusinessRules,
    pub groups: Vec<ReformGroup>,
    pub sources: Vec<TaxSource>,
    pub upstream: ReformUpstream,
    pub disclaimer: String,
}

fn period_view(p: &Period) -> ReformPeriod {
    ReformPeriod {
        from: p.from.clone(),
        to: p.to.clone(),
        key: p.key.clone(),
        title: t(&format!("nucleo-reforma-periodo-{}", p.key)),
        cbs_reference: p.cbs_reference,
        cbs: p.cbs,
        ibs_state: p.ibs_state,
        ibs_city: p.ibs_city,
        standard_total: match (p.cbs, p.ibs_state, p.ibs_city) {
            (Some(c), Some(s), Some(m)) => Some(((c + s + m) * 100.0).round() / 100.0),
            _ => None,
        },
        legacy_factor: p.legacy_factor,
        status: p.status,
        legal: p.legal.clone(),
        source_ids: p.source_ids.clone(),
    }
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct ReformArgs {
    /// Reference date (`YYYY-MM-DD`); default: today.
    #[serde(default)]
    #[ts(optional)]
    pub date: Option<String>,
}

/// The calendar, the rates on the reference date, the treatments and the open points.
pub fn overview(conn: &Connection, a: &ReformArgs) -> Result<ReformOverview> {
    ensure_brazil(conn)?;
    let d = data()?;
    let date = match &a.date {
        Some(s) => crate::time::fmt_date(crate::time::parse_date(s)?),
        None => crate::time::fmt_date(crate::time::today_local()),
    };
    let milestones = d
        .milestones
        .iter()
        .map(|m| {
            let factor = i18n::args(&[(
                "fator",
                m.factor.map(|f| f.to_string()).unwrap_or_default().into(),
            )]);
            ReformMilestone {
                date: m.date.clone(),
                key: m.key.clone(),
                title: t_args(&format!("nucleo-reforma-marco-{}", m.key), &factor),
                detail: t_args(&format!("nucleo-reforma-marco-{}-detalhe", m.key), &factor),
                status: m.status,
                legal: m.legal.clone(),
                source_ids: m.source_ids.clone(),
                reached: m.date <= date,
            }
        })
        .collect();
    let ds = super::dataset::get("BR")?;
    let groups = d
        .groups
        .iter()
        .filter_map(|g| {
            Some(ReformGroup {
                group: g.group.clone(),
                group_label: ds
                    .consumption
                    .iter()
                    .find(|c| c.key == g.group)
                    .map(|c| c.label.clone())?,
                treatment: by_group(&g.group)?,
            })
        })
        .collect();
    Ok(ReformOverview {
        version: d.version.clone(),
        updated: d.updated.clone(),
        milestones,
        period: period_on(d, &date).map(period_view),
        periods: d.periods.iter().map(period_view).collect(),
        open_points: d
            .open_points
            .iter()
            .map(|o| ReformOpenPoint {
                key: o.key.clone(),
                text: t(&format!("nucleo-reforma-aberto-{}", o.key)),
                source_ids: o.source_ids.clone(),
            })
            .collect(),
        cashback: d.cashback.clone(),
        selective: ReformSelective {
            from: d.selective.from.clone(),
            to: d.selective.to.clone(),
            status: d.selective.status,
            legal: d.selective.legal.clone(),
            source_ids: d.selective.source_ids.clone(),
            rates: d
                .selective
                .rates
                .iter()
                .map(|r| ReformSelectiveRate {
                    key: r.key.clone(),
                    label: t(&format!("nucleo-reforma-seletivo-{}", r.key)),
                    ncm: r.ncm.clone(),
                    rate: r.rate,
                    base_share: r.base_share,
                    specific: r.specific,
                })
                .collect(),
        },
        business: d.business.clone(),
        groups,
        sources: d.sources.clone(),
        upstream: d.upstream.clone(),
        disclaimer: t("nucleo-reforma-aviso"),
        date,
    })
}

/// What to look the treatment up by: the first field given wins, from the most to the least
/// certain.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct TreatmentArgs {
    /// Official classification written on the invoice (`cClassTrib`, six digits).
    #[serde(default)]
    #[ts(optional)]
    pub tax_class: Option<String>,
    /// NCM code of the product (four to eight digits, with or without dots).
    #[serde(default)]
    #[ts(optional)]
    pub ncm: Option<String>,
    /// A product of the vault (Consumption screen).
    #[serde(default)]
    #[ts(optional)]
    pub product_id: Option<String>,
    /// A spending category of the vault.
    #[serde(default)]
    #[ts(optional)]
    pub category_id: Option<String>,
    /// A consumption group key (`mercado`, `energia_eletrica`…).
    #[serde(default)]
    #[ts(optional)]
    pub group: Option<String>,
}

/// The treatment of one thing: an invoice classification, an NCM, a product, a spending
/// category or a consumption group. `None` when the data has no rule for it.
pub fn lookup(conn: &Connection, a: &TreatmentArgs) -> Result<Option<TreatmentInfo>> {
    ensure_brazil(conn)?;
    data()?;
    fn filled(s: &Option<String>) -> Option<&str> {
        s.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
    if let Some(code) = filled(&a.tax_class) {
        return Ok(by_class(code, filled(&a.ncm)));
    }
    if let Some(ncm) = filled(&a.ncm) {
        if digits(ncm).len() < 4 {
            return Err(Error::invalid(t("nucleo-reforma-erro-ncm")));
        }
        return Ok(by_ncm(ncm));
    }
    if let Some(id) = filled(&a.product_id) {
        return crate::food::reform_treatment(conn, id);
    }
    if let Some(id) = filled(&a.category_id) {
        let nodes = super::category_nodes(conn)?;
        let plain = nodes
            .iter()
            .map(|(id, (n, _))| {
                (
                    id.clone(),
                    super::mapping::CategoryNode {
                        name: n.name.clone(),
                        parent_id: n.parent_id.clone(),
                    },
                )
            })
            .collect();
        let id = id.to_string();
        if !nodes.contains_key(&id) {
            return Err(Error::not_found(t("nucleo-reforma-erro-categoria")));
        }
        let choices = super::choices(conn)?;
        return Ok(
            super::mapping::resolve(&id, &plain, &choices).and_then(|(group, _)| by_group(&group))
        );
    }
    if let Some(group) = filled(&a.group) {
        return Ok(by_group(group));
    }
    Err(Error::invalid(t("nucleo-reforma-erro-sem-alvo")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_loads_and_every_rule_has_a_source_and_a_legal_basis() {
        let d = data().unwrap();
        assert!(d.classes.len() > 100);
        assert!(d.ncm.len() > 100);
        assert_eq!(d.upstream.license, "MIT");
        assert_eq!(d.upstream.commit.len(), 40);
        // Each consumption group of the Brazilian dataset with a known rate has a treatment.
        let br = crate::tax_burden::dataset::get("BR").unwrap();
        for g in &br.consumption {
            if g.central.is_some() {
                assert!(
                    by_group(&g.key).is_some(),
                    "group {} has no treatment",
                    g.key
                );
            }
        }
        for g in &d.groups {
            assert!(
                br.consumption.iter().any(|c| c.key == g.group),
                "unknown group {}",
                g.group
            );
        }
    }

    #[test]
    fn rates_only_exist_where_the_law_or_a_provisional_act_fixed_them() {
        let d = data().unwrap();
        let p2026 = period_on(d, "2026-06-30").unwrap();
        assert_eq!((p2026.cbs, p2026.ibs_state), (Some(0.9), Some(0.1)));
        assert_eq!(p2026.status, ReformStatus::Law);
        // 2027: the reference calculated by the TCU, still waiting for the Senate.
        let p2027 = period_on(d, "2027-01-01").unwrap();
        assert_eq!(p2027.status, ReformStatus::Provisional);
        assert_eq!(p2027.cbs_reference, Some(11.3));
        assert_eq!(p2027.cbs, Some(11.2));
        assert_eq!(period_view(p2027).standard_total, Some(11.3));
        // From 2028 on there is no CBS rate yet, and from 2029 on no IBS rate either.
        let p2028 = period_on(d, "2028-07-01").unwrap();
        assert_eq!((p2028.cbs, p2028.ibs_state), (None, Some(0.05)));
        let p2030 = period_on(d, "2030-01-01").unwrap();
        assert_eq!(
            (p2030.cbs, p2030.ibs_state, p2030.legacy_factor),
            (None, None, 80)
        );
        assert_eq!(period_view(p2030).standard_total, None);
        assert_eq!(period_on(d, "2040-01-01").unwrap().legacy_factor, 0);
        assert!(period_on(d, "2025-12-31").is_none());
        assert!(!in_force("2025-12-31") && in_force("2026-01-01"));
    }

    #[test]
    fn ncm_finds_the_basic_basket_and_respects_the_annex_exceptions() {
        // Rice (1006.30.21) is in the national basic food basket: zero rate.
        let rice = by_ncm("1006.30.21").unwrap();
        assert_eq!((rice.low, rice.high), (Treatment::Zero, Treatment::Zero));
        assert_eq!(rice.annex.as_deref(), Some("I"));
        assert_eq!(rice.class.as_ref().unwrap().code, "200003");
        assert_eq!(rice.origin, TreatmentOrigin::Ncm);
        // Eggs (0407.21.00): Anexo XV.
        assert_eq!(by_ncm("04072100").unwrap().annex.as_deref(), Some("XV"));
        // Toothpaste (3306.10.00): hygiene, 60% reduction.
        let paste = by_ncm("33061000").unwrap();
        assert_eq!(paste.low, Treatment::Reduced60);
        assert_eq!(paste.annex.as_deref(), Some("VIII"));
        // Fresh fish is in the basket, but salmon (0302.1x) is excepted.
        assert!(by_ncm("03027100").is_some_and(|i| i.low == Treatment::Zero));
        assert!(by_ncm("03021400").is_none());
        // A television is in no annex: no answer by NCM alone.
        assert!(by_ncm("85287200").is_none());
        // Too short to mean anything.
        assert!(by_ncm("10").is_none());
    }

    #[test]
    fn selective_goods_are_flagged_and_get_no_cashback() {
        assert!(selective_ncm("2203.00.00"));
        assert!(selective_ncm("22021000"));
        assert!(!selective_ncm("22029900"));
        let beer = by_ncm("22030000").unwrap();
        assert_eq!(beer.selective, SelectiveScope::All);
        assert_eq!(beer.cashback, CashbackKind::None);
        assert_eq!(by_group("cigarros").unwrap().cashback, CashbackKind::None);
        assert_eq!(
            by_group("energia_eletrica").unwrap().cashback,
            CashbackKind::Utilities
        );
        // Cashback starts in January 2027 for the CBS and in January 2029 for the IBS.
        assert_eq!(
            cashback_share(CashbackKind::Utilities, "2026-12-31"),
            (0.0, 0.0)
        );
        assert_eq!(
            cashback_share(CashbackKind::Utilities, "2027-01-01"),
            (100.0, 0.0)
        );
        assert_eq!(
            cashback_share(CashbackKind::Other, "2029-01-01"),
            (20.0, 20.0)
        );
        assert_eq!(cashback_share(CashbackKind::None, "2030-01-01"), (0.0, 0.0));
    }

    #[test]
    fn the_invoice_classification_wins_and_carries_its_reduction() {
        let c = by_class("200003", Some("10063021")).unwrap();
        assert_eq!(c.origin, TreatmentOrigin::Document);
        assert_eq!(c.low, Treatment::Zero);
        assert_eq!(c.class.as_ref().unwrap().cbs_reduction, 100.0);
        let school = by_class("200028", None).unwrap();
        assert_eq!(school.low, Treatment::Reduced60);
        assert_eq!(by_class("000001", None).unwrap().low, Treatment::Standard);
        assert!(by_class("999999", None).is_none());
    }

    #[test]
    fn groups_and_product_categories_give_a_range() {
        let market = by_group("mercado").unwrap();
        assert_eq!(
            (market.low, market.high),
            (Treatment::Zero, Treatment::Standard)
        );
        assert_eq!(market.selective, SelectiveScope::Some);
        let school = by_group("educacao_mensalidade").unwrap();
        assert_eq!(
            (school.low, school.high),
            (Treatment::Reduced60, Treatment::Reduced60)
        );
        // A subcategory with no rule takes the parent's.
        let rice = by_product_category("mercearia.cereais").unwrap();
        assert_eq!((rice.low, rice.high), (Treatment::Zero, Treatment::Zero));
        let frozen = by_product_category("congelados.qualquer").unwrap();
        assert_eq!(frozen.low, Treatment::Reduced60);
        assert!(by_product_category("vestuario.roupas").is_none());
        // The embedded share shrinks with the calendar.
        let full = legacy_share("mercado", "2027-03-01").unwrap();
        let later = legacy_share("mercado", "2030-03-01").unwrap();
        assert!(full > 0.0 && (later - full * 0.8).abs() < 1e-9);
        assert_eq!(legacy_share("mercado", "2033-01-01"), Some(0.0));
        assert_eq!(legacy_share("gasolina", "2027-03-01"), None);
    }

    #[test]
    fn every_text_key_of_the_data_exists_in_the_catalog() {
        use crate::i18n::{Locale, has_key};
        let d = data().unwrap();
        let mut keys: Vec<String> = vec![
            "nucleo-reforma-aviso".into(),
            "nucleo-reforma-tratamento-faixa".into(),
        ];
        for m in &d.milestones {
            keys.push(format!("nucleo-reforma-marco-{}", m.key));
            keys.push(format!("nucleo-reforma-marco-{}-detalhe", m.key));
        }
        for p in &d.periods {
            keys.push(format!("nucleo-reforma-periodo-{}", p.key));
        }
        for o in &d.open_points {
            keys.push(format!("nucleo-reforma-aberto-{}", o.key));
        }
        for r in &d.selective.rates {
            keys.push(format!("nucleo-reforma-seletivo-{}", r.key));
        }
        for t in [
            Treatment::NotTaxed,
            Treatment::Exempt,
            Treatment::Zero,
            Treatment::Reduced80,
            Treatment::Reduced70,
            Treatment::Reduced60,
            Treatment::Reduced50,
            Treatment::Reduced40,
            Treatment::Reduced30,
            Treatment::Fuel,
            Treatment::Financial,
            Treatment::Standard,
        ] {
            keys.push(format!(
                "nucleo-reforma-tratamento-{}",
                t.key().replace('_', "-")
            ));
        }
        for k in keys {
            assert!(has_key(Locale::PtBr, &k), "missing text {k}");
        }
    }
}
