//! What changed in the rules (docs/tax-evolution.md): a dated list built from the dated data
//! itself. When two consecutive versions of a rule differ, the app builds one line from a
//! sentence template in the catalog (`nucleo-evolucao.ftl`), with no adjective and no news: only
//! what has an official act and is in the app's data.
//!
//! Each source of changes is a collector (`COLLECTORS`): the payroll tables today; the dated
//! employer rates and, later, the dated consumption and IPVA rates are one more line there.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dataset::TaxDataset;
use super::rules::{ContributionBand, IrBracket, PayrollRules};
use crate::i18n::{self, args, t_args};

/// One change of a dated rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleChange {
    /// First month of the new rule (`YYYY-MM`).
    pub date: String,
    /// `income_tax`, `social_security` or `employer` (Brazil: the employer's rates).
    pub area: String,
    /// What changed inside the area: `exempt_up_to`, `simplified_discount`,
    /// `dependent_deduction`, `reduction_added`, `reduction_removed`, `reduction_changed`,
    /// `brackets`, `ceiling`, `first_band`, `bands`, `rates`.
    pub key: String,
    /// `money` (cents) or `percent`; `none` when the change has no single number.
    pub unit: String,
    /// The value before and after (cents for `money`, % for `percent`).
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// The law or act of the new rule.
    pub legal_basis: String,
    pub source_ids: Vec<String>,
    /// The sentence, in the installation language.
    pub text: String,
}

/// What a collector looks at: the country's data, its state (European Union: the member
/// country) and the window of months (`YYYY-MM`, both inclusive).
pub struct ChangeScope<'a> {
    pub ds: &'a TaxDataset,
    pub region: Option<&'a str>,
    pub from: &'a str,
    pub to: &'a str,
}

type Collector = fn(&ChangeScope<'_>) -> Vec<RuleChange>;

/// The sources of changes, in order. Each one returns its lines with an `area`; the sentences
/// are the `nucleo-evolucao-mudanca-<area>-<key>` keys of `nucleo-evolucao.ftl`.
const COLLECTORS: &[Collector] = &[payroll_changes, employer_changes];

/// The changes of the rules whose new version starts between `from` and `to` (`YYYY-MM`),
/// oldest first, each with its sentence.
pub fn rule_changes(
    ds: &TaxDataset,
    region: Option<&str>,
    from: &str,
    to: &str,
) -> Vec<RuleChange> {
    let scope = ChangeScope {
        ds,
        region,
        from,
        to,
    };
    let mut out: Vec<RuleChange> = COLLECTORS.iter().flat_map(|c| c(&scope)).collect();
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.area.cmp(&b.area)));
    for c in &mut out {
        if c.text.is_empty() {
            c.text = sentence(c, &ds.currency);
        }
    }
    out
}

/// The dated employer rates (`employer.rs`), only with Brazil's data. The window is inclusive at
/// both ends, like the payroll tables' (`employer::rate_changes` starts after `from`).
fn employer_changes(s: &ChangeScope<'_>) -> Vec<RuleChange> {
    if s.ds.country != "BR" {
        return vec![];
    }
    super::employer::rate_changes("0000-00", s.to)
        .into_iter()
        .filter(|c| c.month.as_str() >= s.from)
        .map(|c| RuleChange {
            date: c.month,
            area: "employer".into(),
            key: c.key,
            unit: "percent".into(),
            from: Some(c.from_rate),
            to: Some(c.to_rate),
            legal_basis: c.legal_basis,
            source_ids: c.source_ids,
            text: String::new(),
        })
        .collect()
}

/// Consecutive payroll tables of the state (or of the whole country), compared field by field.
fn payroll_changes(s: &ChangeScope<'_>) -> Vec<RuleChange> {
    let mut tables: Vec<&PayrollRules> =
        s.ds.payroll
            .iter()
            .filter(|r| r.region.is_none() || r.region.as_deref() == s.region)
            .collect();
    tables.sort_by(|a, b| a.from.cmp(&b.from));
    let mut out = vec![];
    for w in tables.windows(2) {
        let (old, new) = (w[0], w[1]);
        if new.from.as_str() < s.from || new.from.as_str() > s.to {
            continue;
        }
        let (ir_basis, ss_basis) = split_basis(&new.legal_basis);
        let line =
            |area: &str, key: &str, unit: &str, from: Option<f64>, to: Option<f64>| RuleChange {
                date: new.from.clone(),
                area: area.into(),
                key: key.into(),
                unit: unit.into(),
                from,
                to,
                legal_basis: if area == "income_tax" {
                    ir_basis.clone()
                } else {
                    ss_basis.clone()
                },
                source_ids: new.source_ids.clone(),
                text: String::new(),
            };
        // Income tax.
        let (oe, ne) = (exempt_up_to(&old.ir_monthly), exempt_up_to(&new.ir_monthly));
        if oe != ne {
            out.push(line(
                "income_tax",
                "exempt_up_to",
                "money",
                oe.map(|v| v as f64),
                ne.map(|v| v as f64),
            ));
        }
        if other_brackets_differ(&old.ir_monthly, &new.ir_monthly) {
            out.push(line("income_tax", "brackets", "none", None, None));
        }
        if old.simplified_discount != new.simplified_discount {
            out.push(line(
                "income_tax",
                "simplified_discount",
                "money",
                Some(old.simplified_discount as f64),
                Some(new.simplified_discount as f64),
            ));
        }
        if old.dependent_deduction != new.dependent_deduction {
            out.push(line(
                "income_tax",
                "dependent_deduction",
                "money",
                Some(old.dependent_deduction as f64),
                Some(new.dependent_deduction as f64),
            ));
        }
        match (&old.reducer, &new.reducer) {
            (None, Some(r)) => out.push(RuleChange {
                from: Some(r.exempt_up_to as f64),
                to: Some(r.phase_out_up_to as f64),
                ..line("income_tax", "reduction_added", "money", None, None)
            }),
            (Some(_), None) => {
                out.push(line("income_tax", "reduction_removed", "none", None, None))
            }
            (Some(a), Some(b)) if a != b => {
                out.push(line("income_tax", "reduction_changed", "none", None, None))
            }
            _ => {}
        }
        // Employee contribution.
        let (ob, nb) = (&old.inss_bands, &new.inss_bands);
        let ceiling = |b: &[ContributionBand]| b.last().map(|x| x.up_to);
        if ceiling(ob) != ceiling(nb) {
            out.push(line(
                "social_security",
                "ceiling",
                "money",
                ceiling(ob).map(|v| v as f64),
                ceiling(nb).map(|v| v as f64),
            ));
        }
        let first = |b: &[ContributionBand]| b.first().map(|x| x.up_to);
        if ob.len() > 1 && nb.len() > 1 && first(ob) != first(nb) {
            out.push(line(
                "social_security",
                "first_band",
                "money",
                first(ob).map(|v| v as f64),
                first(nb).map(|v| v as f64),
            ));
        }
        let rates = |b: &[ContributionBand]| b.iter().map(|x| x.rate).collect::<Vec<_>>();
        if rates(ob) != rates(nb) {
            out.push(line("social_security", "rates", "none", None, None));
        } else if ob.len() > 2 && ob[1..ob.len() - 1] != nb[1..nb.len() - 1] {
            out.push(line("social_security", "bands", "none", None, None));
        }
    }
    out
}

/// The exempt bracket's limit (the first bracket at 0%), when the table has one.
fn exempt_up_to(b: &[IrBracket]) -> Option<i64> {
    b.first().filter(|x| x.rate == 0.0).and_then(|x| x.up_to)
}

/// The brackets differ beyond the exempt limit and the deductions that follow from it: another
/// limit or another rate.
fn other_brackets_differ(a: &[IrBracket], b: &[IrBracket]) -> bool {
    if a.len() != b.len() {
        return true;
    }
    a.iter()
        .zip(b)
        .enumerate()
        .any(|(i, (x, y))| x.rate != y.rate || ((i > 0 || x.rate != 0.0) && x.up_to != y.up_to))
}

/// The Brazilian rules carry both acts in one text (`IR · INSS: act`): each area gets its own.
fn split_basis(basis: &str) -> (String, String) {
    match basis.split_once(" · INSS: ") {
        Some((ir, ss)) => (ir.trim().to_string(), ss.trim().to_string()),
        None => (basis.to_string(), basis.to_string()),
    }
}

/// A percentage in the installation language (`7,5`, `7.5`).
fn percent(v: f64) -> String {
    let s = i18n::number(i18n::current(), (v * 100.0).round() as i64);
    let dec = if s.contains(',') { ',' } else { '.' };
    let trimmed = s.trim_end_matches('0');
    trimmed.trim_end_matches(dec).to_string()
}

fn value(unit: &str, v: Option<f64>, currency: &str) -> String {
    match (unit, v) {
        ("money", Some(v)) => i18n::money(i18n::current(), v.round() as i64, currency),
        ("percent", Some(v)) => format!("{}%", percent(v)),
        _ => String::new(),
    }
}

/// The change in one sentence, from the catalog template of its area and key (a generic one when
/// the key has no template). The legal basis is shown apart, with the source.
fn sentence(c: &RuleChange, currency: &str) -> String {
    let key = format!(
        "nucleo-evolucao-mudanca-{}-{}",
        c.area.replace('_', "-"),
        c.key.replace('_', "-")
    );
    let a = args(&[
        ("de", value(&c.unit, c.from, currency).into()),
        ("para", value(&c.unit, c.to, currency).into()),
        (
            "tem_de",
            if c.from.is_some_and(|v| v != 0.0) {
                "sim"
            } else {
                "nao"
            }
            .into(),
        ),
    ]);
    if i18n::has_key(i18n::Locale::PtBr, &key) {
        t_args(&key, &a)
    } else {
        t_args(
            "nucleo-evolucao-mudanca-generica",
            &args(&[
                ("area", c.area.clone().into()),
                ("chave", c.key.clone().into()),
            ]),
        )
    }
}
