//! Fixed, variable, can be cut (docs/spending-shape.md): the month's expenses, exactly as the
//! dashboard's month flow counts them, split into three parts that add up to that total.
//!
//! Rules (the cash-flow rules of [`super::engine`], plus):
//! - **fixed**: expenses of a transaction tied to a recurrence (`txn.recurrence_id`), detected
//!   as a subscription or fixed-bill charge (`subscriptions::detect`), or that paid a contract
//!   installment (`loan_installment.txn_id`);
//!   - `fixed_can_cut`: the part of the fixed in the Non-essential group (subscriptions one could
//!     cancel). Contract installments count as Debt, never here;
//! - **can be cut**: the rest, in categories of the Non-essential spending group;
//! - **variable**: everything else (Essential, Debt and Future categories, uncategorized).
//!
//! The Future group follows the month flow: Future categories used on expenses (a monthly
//! private pension booked as an expense) are in the total, as fixed when recurring and variable
//! otherwise, never "can be cut". Investment contributions and transfers to goal accounts are
//! not expenses in the month flow, so they stay out (`reports.spend_groups` shows them).
//!
//! Each transaction is converted once, as in the month flow; the parts of a split in another
//! currency share that conversion (the rounding cent goes to the largest part), so the three
//! parts always add up to `expense`.
//!
//! `still_to_come` is the "fixed bills still due" of `forecast::daily_allowance` (planned
//! expenses after today and contract installments of the month): only in the current month and
//! for the family, shown beside the realised total, never added to it.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::NaiveDate;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::engine::{
    CategoryTree, FlowQuery, Fx, Key, current_month_of, month_dates, normalize_month, resolve_basis,
};
use super::member::MemberScope;
use super::spend_groups::group_of;
use crate::budget::Basis;
use crate::categories::{CategoryKind, SpendGroup};
use crate::error::Result;
use crate::household::base_currency;
use crate::ids::Id;

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SpendingShapeArgs {
    /// `YYYY-MM`. Default: the current month.
    #[ts(optional)]
    pub month: Option<String>,
    /// Default: the `budget_basis` setting (as the dashboard).
    #[ts(optional)]
    pub basis: Option<Basis>,
    /// Family member (docs/members.md): only what is theirs. Default: the family.
    #[ts(optional)]
    pub member_id: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SpendingShape {
    pub month: String,
    pub basis: Basis,
    pub currency: String,
    /// The month's expenses: the dashboard's `flow.expense` (= fixed + variable + can_cut).
    #[ts(type = "number")]
    pub expense: i64,
    /// Recurring, subscription and contract-installment expenses already paid.
    #[ts(type = "number")]
    pub fixed: i64,
    /// Part of `fixed` in the Non-essential group (subscriptions one could cancel).
    #[ts(type = "number")]
    pub fixed_can_cut: i64,
    /// Non-recurring expenses outside the Non-essential group (and uncategorized).
    #[ts(type = "number")]
    pub variable: i64,
    /// Non-recurring expenses in Non-essential categories.
    #[ts(type = "number")]
    pub can_cut: i64,
    /// Non-essential categories behind `can_cut` (for the Transactions filter).
    pub can_cut_category_ids: Vec<Id>,
    /// Fixed bills still due this month (planned expenses and contract installments); `null`
    /// outside the current month and in a member's view. Not part of `expense`.
    #[ts(type = "number | null")]
    pub still_to_come: Option<i64>,
    /// Currencies without an exchange rate (left out, as in the month flow).
    pub missing_fx: Vec<String>,
    pub estimated: bool,
}

/// Transactions charged by a detected subscription or fixed bill.
fn subscription_charges(conn: &Connection, today: NaiveDate) -> Result<HashSet<Id>> {
    Ok(crate::subscriptions::detect(conn, today)?
        .items
        .into_iter()
        .flat_map(|s| s.charges.into_iter().map(|c| c.txn_id))
        .collect())
}

pub fn spending_shape(
    conn: &Connection,
    a: &SpendingShapeArgs,
    today: NaiveDate,
) -> Result<SpendingShape> {
    let month = match a.month.as_deref() {
        Some(m) => normalize_month(m)?,
        None => current_month_of(today),
    };
    let basis = resolve_basis(conn, a.basis)?;
    let scope = a
        .member_id
        .as_deref()
        .filter(|m| !m.is_empty())
        .map(|m| MemberScope::load(conn, m))
        .transpose()?;
    let (first, last) = month_dates(&month)?;
    let base = base_currency(conn)?;
    let mut fx = Fx::new(conn, &base);
    let tree = CategoryTree::load(conn)?;

    let mut q = FlowQuery::new(&first, &last, basis);
    q.kind = Some(CategoryKind::Expense);
    q.member_ids = scope.as_ref().map(|s| s.ids.as_slice());
    // Per transaction, converted once (the month flow's grouping), and per category.
    let whole = q.aggregate(conn, &mut fx, Key::Txn, Key::None)?;
    let parts = q.aggregate(conn, &mut fx, Key::Txn, Key::Category)?;
    let mut by_txn: BTreeMap<&str, Vec<(Option<&str>, i64)>> = BTreeMap::new();
    for ((txn, cat), cell) in &parts.cells {
        if let Some(txn) = txn.as_deref() {
            by_txn
                .entry(txn)
                .or_default()
                .push((cat.as_deref(), cell.expense));
        }
    }

    let subscriptions = subscription_charges(conn, today)?;
    let mut flags = conn.prepare_cached(
        "SELECT t.recurrence_id IS NOT NULL,
                EXISTS (SELECT 1 FROM loan_installment li WHERE li.txn_id = t.id)
           FROM txn t WHERE t.id = ?1",
    )?;
    let (mut fixed, mut fixed_can_cut, mut variable, mut can_cut) = (0i64, 0i64, 0i64, 0i64);
    let mut cut_categories = BTreeSet::new();
    for ((txn, _), cell) in &whole.cells {
        let Some(txn) = txn.as_deref() else { continue };
        let mut pieces = by_txn.remove(txn).unwrap_or_default();
        if pieces.is_empty() {
            pieces.push((None, 0));
        }
        // The conversion of the whole transaction rules; the rounding cent goes to the largest
        // part.
        let diff = cell.expense - pieces.iter().map(|(_, v)| v).sum::<i64>();
        if diff != 0
            && let Some(p) = pieces.iter_mut().max_by_key(|(_, v)| v.abs())
        {
            p.1 += diff;
        }
        let (recurring, loan): (bool, bool) =
            flags.query_row([txn], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let is_fixed = recurring || loan || subscriptions.contains(txn);
        for (cat, v) in pieces {
            let group = match cat.filter(|c| tree.get(c).is_some()) {
                _ if loan => Some(SpendGroup::Debt),
                Some(c) => Some(group_of(&tree, c)),
                None => None,
            };
            let non_essential = group == Some(SpendGroup::NonEssential);
            if is_fixed {
                fixed += v;
                if non_essential {
                    fixed_can_cut += v;
                }
            } else if non_essential {
                can_cut += v;
                if v != 0
                    && let Some(c) = cat
                {
                    cut_categories.insert(c.to_string());
                }
            } else {
                variable += v;
            }
        }
    }

    let still_to_come = (scope.is_none() && month == current_month_of(today))
        .then(|| crate::forecast::daily_allowance(conn, today).map(|d| d.fixed_remaining))
        .transpose()?;
    let mut missing: BTreeSet<String> = whole.missing_fx.clone();
    missing.extend(parts.missing_fx.iter().cloned());
    Ok(SpendingShape {
        month,
        basis,
        currency: base,
        expense: fixed + variable + can_cut,
        fixed,
        fixed_can_cut,
        variable,
        can_cut,
        can_cut_category_ids: cut_categories.into_iter().collect(),
        still_to_come,
        missing_fx: missing.into_iter().collect(),
        estimated: whole.estimated,
    })
}
