//! Monthly settlement between members (docs/household-settlement.md): of what belongs to the
//! house, how much each participant paid, how much was each one's share, and who owes whom.
//!
//! - **House expense**: an expense (or split part) in a category marked "da casa"
//!   (`category.shared`, V7). A member chosen by hand on it makes it personal; "Family" chosen
//!   by hand on an expense of another category makes it the house's.
//! - **Who paid**: the sole holder of the account or card it left from, when that holder takes
//!   part. A joint account (or one of someone outside) is the house paying: it stays outside.
//! - **Each one's share**: half and half (equal parts), proportional to each one's income of the
//!   last 12 months (`reports::month_flow_scoped`, the per-member slice) or typed percentages.
//! - **Split chosen by hand**: one expense can carry its own amounts per participant (all of it
//!   for one person, or any amounts adding up to the expense); the month's split applies to the
//!   rest.
//! - **Already settled**: transfers from one participant's sole-holder account to another's.
//!   All count unless marked "not a settlement".
//!
//! It is a report: no other number of the app changes. The configuration lives in the
//! `household.settlement` setting; only the house categories are domain data.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::budget::Basis;
use crate::error::{Error, Result};
use crate::i18n::{self, args, t_args};
use crate::ids::Id;
use crate::reports::engine::{
    current_month, month_dates, months_between, normalize_month, shift_month,
};
use crate::reports::member::MemberScope;

/// Setting with the [`SettlementConfig`].
pub const SETTING: &str = "household.settlement";

/// How the house expenses are split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SplitMode {
    /// The same part for everyone (half and half with two people).
    Equal,
    /// Proportional to each one's income of the last 12 months.
    Income,
    /// Percentages typed by the family.
    Fixed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementConfig {
    /// The members who take part (two or more).
    pub participants: Vec<Id>,
    pub mode: SplitMode,
    /// `fixed`: whole percentage of each participant, adding up to 100.
    #[serde(default)]
    #[ts(type = "Record<string, number>")]
    pub weights: BTreeMap<Id, u32>,
    /// First month of the accumulated balance (`YYYY-MM`).
    pub start_month: String,
    /// Transfers (`txn.transfer_id`) marked "not a settlement".
    #[serde(default)]
    pub excluded_transfers: Vec<Id>,
    /// House expenses whose split was chosen by hand.
    #[serde(default)]
    pub custom_splits: Vec<CustomSplit>,
}

/// One house expense (or split part) with its own amounts per participant, in place of the
/// month's split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CustomSplit {
    pub txn_id: Id,
    /// The split part, when the expense is split.
    #[serde(default)]
    pub split_id: Option<Id>,
    /// What is each participant's (same sign as the expense, adding up to it when chosen). If
    /// the expense changes later, they work as proportions.
    #[ts(type = "Record<string, number>")]
    pub amounts: BTreeMap<Id, i64>,
}

/// What the setup and the settings screen need.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementSetup {
    /// `null` until the guided setup is done.
    pub config: Option<SettlementConfig>,
    /// Expense categories marked as the house's.
    pub shared_category_ids: Vec<Id>,
    /// Categories of the initial set that usually are the house's, for the person to confirm.
    pub suggested_category_ids: Vec<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementConfigureArgs {
    pub participants: Vec<Id>,
    pub mode: SplitMode,
    #[serde(default)]
    #[ts(optional, type = "Record<string, number>")]
    pub weights: Option<BTreeMap<Id, u32>>,
    /// Default: the month already configured, or the current month.
    #[serde(default)]
    #[ts(optional)]
    pub start_month: Option<String>,
    /// The house's expense categories: exactly these end up marked. Absent: unchanged.
    #[serde(default)]
    #[ts(optional)]
    pub category_ids: Option<Vec<Id>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementTransferArgs {
    pub transfer_id: Id,
    /// `true`: "not a settlement" (left out); `false`: counts again.
    pub excluded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementEntryArgs {
    pub txn_id: Id,
    /// The split part, required when the expense is split.
    #[serde(default)]
    #[ts(optional)]
    pub split_id: Option<Id>,
    /// Each participant's amount, adding up to the expense; absent or `null`: back to the
    /// month's split.
    #[serde(default)]
    #[ts(optional, type = "Record<string, number> | null")]
    pub amounts: Option<BTreeMap<Id, i64>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementArgs {
    /// Default: current month.
    #[serde(default)]
    #[ts(optional)]
    pub month: Option<String>,
}

/// Why an expense is the house's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EntryReason {
    /// Its category is marked as the house's.
    Category,
    /// "Family" was chosen by hand on an expense of another category.
    Family,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementEntry {
    pub txn_id: Id,
    /// The split part, when the expense is split.
    pub split_id: Option<Id>,
    pub date: String,
    pub description: String,
    /// Category path (`Moradia › Aluguel`).
    pub category: Option<String>,
    pub account_id: Id,
    pub account_name: String,
    /// What the house spent, positive (a refund in the category comes negative).
    #[ts(type = "number")]
    pub amount: i64,
    /// The participant who paid; `null`: paid by the house (joint account, or the account of
    /// someone outside the settlement), outside the split.
    pub paid_by: Option<Id>,
    pub reason: EntryReason,
    /// Each participant's part of this expense when its split was chosen by hand; `null`: it
    /// follows the month's split.
    #[ts(type = "Record<string, number> | null")]
    pub shares: Option<BTreeMap<Id, i64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementTransfer {
    pub transfer_id: Id,
    pub date: String,
    pub description: String,
    pub from_member_id: Id,
    pub to_member_id: Id,
    #[ts(type = "number")]
    pub amount: i64,
    /// `false` when marked "not a settlement".
    pub counted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementMember {
    pub member_id: Id,
    pub name: String,
    /// Part of the house expenses that is theirs this month (0 to 1).
    pub weight: f64,
    /// House expenses they paid in the month.
    #[ts(type = "number")]
    pub paid: i64,
    /// Their share of the month's house expenses.
    #[ts(type = "number")]
    pub share: i64,
    /// Settlement transfers they sent and received in the month (counted ones).
    #[ts(type = "number")]
    pub sent: i64,
    #[ts(type = "number")]
    pub received: i64,
    /// `paid − share + sent − received`: positive, the others owe them; negative, they owe.
    #[ts(type = "number")]
    pub balance: i64,
    /// The same balance added up from the start month to this month.
    #[ts(type = "number")]
    pub accumulated: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettlementDebt {
    pub from_member_id: Id,
    pub to_member_id: Id,
    #[ts(type = "number")]
    pub amount: i64,
    /// Everyday account of each one, in their name only, to fill in the transfer.
    pub from_account_id: Option<Id>,
    pub to_account_id: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Settlement {
    pub month: String,
    pub start_month: String,
    pub currency: String,
    pub mode: SplitMode,
    /// `income` with no income in the last 12 months: the split fell back to equal parts.
    pub income_fallback: bool,
    pub members: Vec<SettlementMember>,
    /// House expenses the participants paid in the month.
    #[ts(type = "number")]
    pub total: i64,
    /// Part of `total` whose split was chosen by hand; the month's split applies to the rest.
    #[ts(type = "number")]
    pub custom_total: i64,
    /// House expenses paid by the house (joint account), outside the split.
    #[ts(type = "number")]
    pub outside_total: i64,
    /// What entered, newest first.
    pub entries: Vec<SettlementEntry>,
    /// Transfers between participants in the month.
    pub transfers: Vec<SettlementTransfer>,
    /// Who owes whom for the month alone.
    pub debts: Vec<SettlementDebt>,
    /// Who owes whom adding up every month since `start_month`: what is left to settle.
    pub accumulated_debts: Vec<SettlementDebt>,
}

// ---------------------------------------------------------------------------
// Configuration

pub fn config(conn: &Connection) -> Result<Option<SettlementConfig>> {
    crate::settings::get(conn, SETTING)
}

fn require_config(conn: &Connection) -> Result<SettlementConfig> {
    config(conn)?.ok_or_else(|| Error::invalid(i18n::t("nucleo-geral-acerto-nao-configurado")))
}

fn shared_ids(conn: &Connection) -> Result<Vec<Id>> {
    let mut stmt = conn.prepare(
        "SELECT id FROM category WHERE shared = 1 AND kind = 'expense' ORDER BY sort_order, name",
    )?;
    let ids = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<Id>>>()?;
    Ok(ids)
}

pub fn setup(conn: &Connection) -> Result<SettlementSetup> {
    Ok(SettlementSetup {
        config: config(conn)?,
        shared_category_ids: shared_ids(conn)?,
        suggested_category_ids: crate::categories::house_suggestions(conn)?,
    })
}

/// Checks the answers of the setup and builds the configuration (the excluded transfers and the
/// splits chosen by hand of the current one stay).
pub fn validate(conn: &Connection, a: &SettlementConfigureArgs) -> Result<SettlementConfig> {
    let mut participants: Vec<Id> = vec![];
    for id in &a.participants {
        if participants.contains(id) {
            continue;
        }
        let m = super::get_member(conn, id)?;
        if m.archived {
            return Err(Error::invalid(t_args(
                "nucleo-geral-acerto-erro-arquivado",
                &args(&[("nome", m.name.into())]),
            )));
        }
        participants.push(id.clone());
    }
    if participants.len() < 2 {
        return Err(Error::invalid(i18n::t(
            "nucleo-geral-acerto-erro-participantes",
        )));
    }
    let weights = match a.mode {
        SplitMode::Fixed => {
            let given = a.weights.clone().unwrap_or_default();
            let w: BTreeMap<Id, u32> = participants
                .iter()
                .map(|p| (p.clone(), given.get(p).copied().unwrap_or(0)))
                .collect();
            let sum: u32 = w.values().sum();
            if sum != 100 {
                return Err(Error::invalid(t_args(
                    "nucleo-geral-acerto-erro-porcentagens",
                    &args(&[("soma", sum.to_string().into())]),
                )));
            }
            w
        }
        SplitMode::Equal | SplitMode::Income => BTreeMap::new(),
    };
    let current = config(conn)?;
    let start_month = match &a.start_month {
        Some(m) => normalize_month(m)?,
        None => current
            .as_ref()
            .map_or_else(current_month, |c| c.start_month.clone()),
    };
    let (excluded_transfers, custom_splits) = current
        .map(|c| (c.excluded_transfers, c.custom_splits))
        .unwrap_or_default();
    Ok(SettlementConfig {
        participants,
        mode: a.mode,
        weights,
        start_month,
        excluded_transfers,
        custom_splits,
    })
}

/// Marks a transfer as "not a settlement" or counts it again.
pub fn set_transfer(conn: &Connection, a: &SettlementTransferArgs) -> Result<SettlementConfig> {
    let mut cfg = require_config(conn)?;
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM txn WHERE transfer_id = ?1)",
        [&a.transfer_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(Error::not_found(t_args(
            "nucleo-geral-acerto-transferencia",
            &args(&[("id", a.transfer_id.clone().into())]),
        )));
    }
    cfg.excluded_transfers.retain(|t| *t != a.transfer_id);
    if a.excluded {
        cfg.excluded_transfers.push(a.transfer_id.clone());
    }
    crate::settings::set(conn, SETTING, &cfg)?;
    Ok(cfg)
}

/// What the house spent on one expense (or split part), when it is a house expense paid by a
/// participant; otherwise the error that explains why its split cannot be chosen.
fn house_cost(
    conn: &Connection,
    cfg: &SettlementConfig,
    txn_id: &str,
    split_id: Option<&str>,
) -> Result<i64> {
    use rusqlite::OptionalExtension;
    type Row = (Option<Id>, Option<Id>, Option<String>, i64);
    let txn: Option<(String, String, String, Id, Row)> = conn
        .query_row(
            "SELECT kind, status, currency, account_id, category_id, member_id, member_origin,
                    amount
               FROM txn WHERE id = ?1",
            [txn_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    (r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?),
                ))
            },
        )
        .optional()?;
    let Some((kind, status, currency, account_id, whole)) = txn else {
        return Err(Error::not_found(t_args(
            "nucleo-geral-acerto-lancamento",
            &args(&[("id", txn_id.to_string().into())]),
        )));
    };
    let has_parts: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM txn_split WHERE txn_id = ?1)",
        [txn_id],
        |r| r.get(0),
    )?;
    let (category, member, origin, amount) = match (has_parts, split_id) {
        (false, None) => whole,
        (true, None) => {
            return Err(Error::invalid(i18n::t("nucleo-geral-acerto-erro-parte")));
        }
        (_, Some(s)) => conn
            .query_row(
                "SELECT s.category_id, COALESCE(s.member_id, t.member_id),
                        CASE WHEN s.member_id IS NOT NULL THEN 'manual' ELSE t.member_origin END,
                        s.amount
                   FROM txn_split s JOIN txn t ON t.id = s.txn_id
                  WHERE s.id = ?1 AND s.txn_id = ?2",
                [s, txn_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| {
                Error::not_found(t_args(
                    "nucleo-geral-acerto-lancamento",
                    &args(&[("id", s.to_string().into())]),
                ))
            })?,
    };
    let shared = match &category {
        Some(c) => shared_ids(conn)?.contains(c),
        None => false,
    };
    let house = kind == "expense"
        && status != "planned"
        && currency == super::base_currency(conn)?
        && house_reason(shared, member.as_deref(), origin.as_deref()).is_some();
    if !house {
        return Err(Error::invalid(i18n::t(
            "nucleo-geral-acerto-erro-nao-e-da-casa",
        )));
    }
    let holders: Vec<Id> = conn
        .prepare("SELECT member_id FROM account_member WHERE account_id = ?1")?
        .query_map([&account_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if holders.len() != 1 || !cfg.participants.contains(&holders[0]) {
        return Err(Error::invalid(i18n::t(
            "nucleo-geral-acerto-erro-pago-pela-casa",
        )));
    }
    Ok(-amount)
}

/// Chooses by hand what is each participant's on one house expense, or takes it back to the
/// month's split (`amounts` absent).
pub fn set_entry(conn: &Connection, a: &SettlementEntryArgs) -> Result<SettlementConfig> {
    let mut cfg = require_config(conn)?;
    let split_id = a.split_id.as_deref().filter(|s| !s.is_empty());
    let same = |c: &CustomSplit| c.txn_id == a.txn_id && c.split_id.as_deref() == split_id;
    match &a.amounts {
        None => cfg.custom_splits.retain(|c| !same(c)),
        Some(given) => {
            let cost = house_cost(conn, &cfg, &a.txn_id, split_id)?;
            let mut amounts = BTreeMap::new();
            for (id, v) in given {
                if !cfg.participants.contains(id) {
                    return Err(Error::invalid(t_args(
                        "nucleo-geral-acerto-erro-fora",
                        &args(&[("nome", super::get_member(conn, id)?.name.into())]),
                    )));
                }
                if v.signum() * cost.signum() < 0 {
                    return Err(Error::invalid(i18n::t("nucleo-geral-acerto-erro-valor")));
                }
                if *v != 0 {
                    amounts.insert(id.clone(), *v);
                }
            }
            let sum: i64 = amounts.values().sum();
            if sum != cost || cost == 0 {
                let cur = super::base_currency(conn)?;
                let l = i18n::current();
                return Err(Error::invalid(t_args(
                    "nucleo-geral-acerto-erro-soma",
                    &args(&[
                        ("soma", i18n::money(l, sum, &cur).into()),
                        ("total", i18n::money(l, cost, &cur).into()),
                    ]),
                )));
            }
            let custom = CustomSplit {
                txn_id: a.txn_id.clone(),
                split_id: split_id.map(str::to_string),
                amounts,
            };
            match cfg.custom_splits.iter_mut().find(|c| same(c)) {
                Some(c) => *c = custom,
                None => cfg.custom_splits.push(custom),
            }
        }
    }
    crate::settings::set(conn, SETTING, &cfg)?;
    Ok(cfg)
}

// ---------------------------------------------------------------------------
// The report

/// What does not change from month to month.
struct Facts {
    cfg: SettlementConfig,
    names: HashMap<Id, String>,
    /// Account → its sole holder, when it has exactly one.
    sole: HashMap<Id, Id>,
    shared: HashSet<Id>,
    paths: HashMap<Id, String>,
    currency: String,
    /// Participant → income per month (`YYYY-MM`), for the `income` split.
    income: HashMap<Id, BTreeMap<String, i64>>,
    excluded: HashSet<Id>,
    /// (expense, split part) → the amounts chosen by hand.
    custom: HashMap<(Id, Option<Id>), BTreeMap<Id, i64>>,
}

/// One month, before adding up.
struct MonthPart {
    weights: Vec<i64>,
    fallback: bool,
    paid: Vec<i64>,
    share: Vec<i64>,
    sent: Vec<i64>,
    received: Vec<i64>,
    total: i64,
    custom_total: i64,
    outside: i64,
    entries: Vec<SettlementEntry>,
    transfers: Vec<SettlementTransfer>,
}

impl MonthPart {
    fn balance(&self, i: usize) -> i64 {
        self.paid[i] - self.share[i] + self.sent[i] - self.received[i]
    }
}

fn load_facts(conn: &Connection, cfg: SettlementConfig, from: &str, to: &str) -> Result<Facts> {
    let mut names = HashMap::new();
    for p in &cfg.participants {
        names.insert(p.clone(), super::get_member(conn, p)?.name);
    }
    let mut sole = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT account_id, min(member_id) FROM account_member
              GROUP BY account_id HAVING count(*) = 1",
        )?;
        for r in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, Id>(1)?)))? {
            let (a, m) = r?;
            sole.insert(a, m);
        }
    }
    let mut income = HashMap::new();
    if cfg.mode == SplitMode::Income {
        // Twelve months before the first one shown, for the trailing sum.
        let first = shift_month(from, -11)?;
        for p in &cfg.participants {
            let scope = MemberScope::load(conn, p)?;
            let flows =
                crate::reports::month_flow_scoped(conn, &first, to, Basis::Accrual, Some(&scope))?;
            income.insert(
                p.clone(),
                flows.into_iter().map(|f| (f.month, f.income)).collect(),
            );
        }
    }
    let excluded = cfg.excluded_transfers.iter().cloned().collect();
    let custom = cfg
        .custom_splits
        .iter()
        .map(|c| ((c.txn_id.clone(), c.split_id.clone()), c.amounts.clone()))
        .collect();
    Ok(Facts {
        names,
        sole,
        shared: shared_ids(conn)?.into_iter().collect(),
        paths: crate::categories::path_map(conn)?,
        currency: super::base_currency(conn)?,
        income,
        excluded,
        custom,
        cfg,
    })
}

/// `total` split by `weights` (largest remainder: the parts add up to the total, cent by cent).
fn allocate(total: i64, weights: &[i64]) -> Vec<i64> {
    let sum: i128 = weights.iter().map(|w| *w as i128).sum();
    if sum <= 0 || weights.is_empty() {
        return vec![0; weights.len()];
    }
    let sign = total.signum() as i128;
    let abs = (total as i128).abs();
    let mut parts: Vec<i128> = weights.iter().map(|w| abs * *w as i128 / sum).collect();
    let mut left = abs - parts.iter().sum::<i128>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    // Largest remainder first; on a tie, the larger weight, then the order of the participants.
    order.sort_by_key(|&i| {
        (
            std::cmp::Reverse(abs * weights[i] as i128 % sum),
            std::cmp::Reverse(weights[i]),
            i,
        )
    });
    for &i in order.iter().cycle() {
        if left == 0 {
            break;
        }
        parts[i] += 1;
        left -= 1;
    }
    parts.into_iter().map(|p| (p * sign) as i64).collect()
}

/// The weights of the month: equal parts, income of the 12 months up to it, or the percentages.
fn weights_of(f: &Facts, month: &str) -> Result<(Vec<i64>, bool)> {
    let ps = &f.cfg.participants;
    Ok(match f.cfg.mode {
        SplitMode::Equal => (vec![1; ps.len()], false),
        SplitMode::Fixed => (
            ps.iter()
                .map(|p| f.cfg.weights.get(p).copied().unwrap_or(0) as i64)
                .collect(),
            false,
        ),
        SplitMode::Income => {
            let first = shift_month(month, -11)?;
            let w: Vec<i64> = ps
                .iter()
                .map(|p| {
                    f.income.get(p).map_or(0, |by| {
                        by.range(first.clone()..=month.to_string())
                            .map(|(_, v)| (*v).max(0))
                            .sum()
                    })
                })
                .collect();
            if w.iter().sum::<i64>() > 0 {
                (w, false)
            } else {
                (vec![1; ps.len()], true)
            }
        }
    })
}

/// Each participant's part of one expense whose split was chosen by hand: the amounts as they
/// were typed, or, when the expense changed since, in the same proportions. `None` (the month's
/// split applies) when one who has a part no longer takes part, or nothing is left to split by.
fn custom_shares(amounts: &BTreeMap<Id, i64>, ps: &[Id], cost: i64) -> Option<Vec<i64>> {
    if amounts.iter().any(|(m, v)| *v != 0 && !ps.contains(m)) {
        return None;
    }
    let typed: Vec<i64> = ps
        .iter()
        .map(|p| amounts.get(p).copied().unwrap_or(0))
        .collect();
    if typed.iter().sum::<i64>() == cost {
        return Some(typed);
    }
    let weights: Vec<i64> = typed.iter().map(|v| v.abs()).collect();
    if weights.iter().sum::<i64>() == 0 {
        return None;
    }
    Some(allocate(cost, &weights))
}

/// Is this expense (or part) the house's, and why?
fn house_reason(shared: bool, member: Option<&str>, origin: Option<&str>) -> Option<EntryReason> {
    let manual = origin == Some("manual");
    match (shared, manual, member) {
        // A member chosen by hand makes it personal.
        (true, true, Some(_)) => None,
        (true, _, _) => Some(EntryReason::Category),
        // "Family" chosen by hand on another category makes it the house's.
        (false, true, None) => Some(EntryReason::Family),
        (false, _, _) => None,
    }
}

fn month_part(conn: &Connection, f: &Facts, month: &str) -> Result<MonthPart> {
    let (from, to) = month_dates(month)?;
    let ps = &f.cfg.participants;
    let index: HashMap<&str, usize> = ps
        .iter()
        .enumerate()
        .map(|(i, p)| (p.as_str(), i))
        .collect();
    let (weights, fallback) = weights_of(f, month)?;
    let n = ps.len();
    let mut paid = vec![0i64; n];
    let mut custom_share = vec![0i64; n];
    let mut entries = vec![];
    let (mut total, mut custom_total, mut outside) = (0i64, 0i64, 0i64);

    // Expenses not split, then the split parts (a part with no member keeps the transaction's).
    let mut stmt = conn.prepare_cached(
        "SELECT t.id, NULL, t.date, t.description, t.category_id, t.member_id, t.member_origin,
                t.amount, t.account_id, a.name
           FROM txn t JOIN account a ON a.id = t.account_id
          WHERE t.kind = 'expense' AND t.status <> 'planned' AND t.currency = ?3
            AND t.date BETWEEN ?1 AND ?2
            AND NOT EXISTS (SELECT 1 FROM txn_split s WHERE s.txn_id = t.id)
         UNION ALL
         SELECT t.id, s.id, t.date, t.description, s.category_id,
                COALESCE(s.member_id, t.member_id),
                CASE WHEN s.member_id IS NOT NULL THEN 'manual' ELSE t.member_origin END,
                s.amount, t.account_id, a.name
           FROM txn_split s JOIN txn t ON t.id = s.txn_id JOIN account a ON a.id = t.account_id
          WHERE t.kind = 'expense' AND t.status <> 'planned' AND t.currency = ?3
            AND t.date BETWEEN ?1 AND ?2
          ORDER BY 3 DESC, 1, 2",
    )?;
    let rows = stmt.query_map(params![from, to, f.currency], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            r.get::<_, Option<Id>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<Id>>(4)?,
            r.get::<_, Option<Id>>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, i64>(7)?,
            r.get::<_, Id>(8)?,
            r.get::<_, String>(9)?,
        ))
    })?;
    for r in rows {
        let (
            txn_id,
            split_id,
            date,
            description,
            category,
            member,
            origin,
            amount,
            account_id,
            account_name,
        ) = r?;
        let shared = category.as_ref().is_some_and(|c| f.shared.contains(c));
        let Some(reason) = house_reason(shared, member.as_deref(), origin.as_deref()) else {
            continue;
        };
        let cost = -amount;
        let payer = f
            .sole
            .get(&account_id)
            .filter(|m| index.contains_key(m.as_str()))
            .cloned();
        let mut shares = None;
        match payer.as_deref().and_then(|m| index.get(m)) {
            Some(&i) => {
                paid[i] += cost;
                total += cost;
                let key = (txn_id.clone(), split_id.clone());
                if let Some(parts) = f.custom.get(&key).and_then(|a| custom_shares(a, ps, cost)) {
                    for (acc, part) in custom_share.iter_mut().zip(&parts) {
                        *acc += part;
                    }
                    custom_total += cost;
                    shares = Some(ps.iter().cloned().zip(parts).collect());
                }
            }
            None => outside += cost,
        }
        entries.push(SettlementEntry {
            txn_id,
            split_id,
            date,
            description,
            category: category.and_then(|c| f.paths.get(&c).cloned()),
            account_id,
            account_name,
            amount: cost,
            paid_by: payer,
            reason,
            shares,
        });
    }
    // The month's split goes over what was not chosen by hand.
    let share: Vec<i64> = allocate(total - custom_total, &weights)
        .into_iter()
        .zip(&custom_share)
        .map(|(s, c)| s + c)
        .collect();

    // Transfers from one participant's own account to another's.
    let mut sent = vec![0i64; n];
    let mut received = vec![0i64; n];
    let mut transfers = vec![];
    let mut stmt = conn.prepare_cached(
        "SELECT o.transfer_id, o.date, o.description, -o.amount, o.account_id, i.account_id
           FROM txn o JOIN txn i ON i.transfer_id = o.transfer_id AND i.id <> o.id AND i.amount > 0
          WHERE o.transfer_id IS NOT NULL AND o.amount < 0 AND o.status <> 'planned'
            AND o.currency = ?3 AND o.date BETWEEN ?1 AND ?2
          ORDER BY o.date DESC, o.transfer_id",
    )?;
    let rows = stmt.query_map(params![from, to, f.currency], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, Id>(4)?,
            r.get::<_, Id>(5)?,
        ))
    })?;
    for r in rows {
        let (transfer_id, date, description, amount, out_acc, in_acc) = r?;
        let (Some(a), Some(b)) = (f.sole.get(&out_acc), f.sole.get(&in_acc)) else {
            continue;
        };
        let (Some(&ia), Some(&ib)) = (index.get(a.as_str()), index.get(b.as_str())) else {
            continue;
        };
        if ia == ib {
            continue;
        }
        let counted = !f.excluded.contains(&transfer_id);
        if counted {
            sent[ia] += amount;
            received[ib] += amount;
        }
        transfers.push(SettlementTransfer {
            transfer_id,
            date,
            description,
            from_member_id: a.clone(),
            to_member_id: b.clone(),
            amount,
            counted,
        });
    }
    Ok(MonthPart {
        weights,
        fallback,
        paid,
        share,
        sent,
        received,
        total,
        custom_total,
        outside,
        entries,
        transfers,
    })
}

/// Who owes whom, from the balances (positive: the others owe them). The largest debtor pays
/// the largest creditor first, so two people give a single line.
fn debts_of(conn: &Connection, f: &Facts, balances: &[i64]) -> Result<Vec<SettlementDebt>> {
    let ps = &f.cfg.participants;
    let mut creditors: Vec<(usize, i64)> = balances
        .iter()
        .enumerate()
        .filter(|(_, b)| **b > 0)
        .map(|(i, b)| (i, *b))
        .collect();
    let mut debtors: Vec<(usize, i64)> = balances
        .iter()
        .enumerate()
        .filter(|(_, b)| **b < 0)
        .map(|(i, b)| (i, -*b))
        .collect();
    creditors.sort_by_key(|(i, b)| (std::cmp::Reverse(*b), *i));
    debtors.sort_by_key(|(i, b)| (std::cmp::Reverse(*b), *i));
    let mut out = vec![];
    let (mut c, mut d) = (0, 0);
    while c < creditors.len() && d < debtors.len() {
        let amount = creditors[c].1.min(debtors[d].1);
        if amount > 0 {
            out.push(SettlementDebt {
                from_member_id: ps[debtors[d].0].clone(),
                to_member_id: ps[creditors[c].0].clone(),
                amount,
                from_account_id: own_account(conn, &ps[debtors[d].0], &f.currency)?,
                to_account_id: own_account(conn, &ps[creditors[c].0], &f.currency)?,
            });
        }
        creditors[c].1 -= amount;
        debtors[d].1 -= amount;
        if creditors[c].1 == 0 {
            c += 1;
        }
        if debtors[d].1 == 0 {
            d += 1;
        }
    }
    Ok(out)
}

/// The member's everyday account in their name only (checking first), to fill in the transfer.
fn own_account(conn: &Connection, member: &str, currency: &str) -> Result<Option<Id>> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row(
            "SELECT a.id FROM account a JOIN account_member am ON am.account_id = a.id
              WHERE am.member_id = ?1 AND a.archived = 0 AND a.currency = ?2
                AND a.kind IN ('checking', 'savings', 'cash')
                AND (SELECT count(*) FROM account_member x WHERE x.account_id = a.id) = 1
              ORDER BY a.kind <> 'checking', a.sort_order, a.name
              LIMIT 1",
            params![member, currency],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn settlement(conn: &Connection, a: &SettlementArgs) -> Result<Settlement> {
    let cfg = require_config(conn)?;
    let month = match a.month.as_deref() {
        Some(m) => normalize_month(m)?,
        None => current_month(),
    };
    let start = cfg.start_month.clone();
    // Months that add up to the accumulated balance (none before the start).
    let months = if month >= start {
        months_between(&start, &month)?
    } else {
        vec![]
    };
    let first = months.first().cloned().unwrap_or_else(|| month.clone());
    let f = load_facts(conn, cfg, &first, &month)?;
    let n = f.cfg.participants.len();
    let mut accumulated = vec![0i64; n];
    for m in months.iter().filter(|m| **m != month) {
        let part = month_part(conn, &f, m)?;
        for (i, acc) in accumulated.iter_mut().enumerate() {
            *acc += part.balance(i);
        }
    }
    let part = month_part(conn, &f, &month)?;
    if month >= start {
        for (i, acc) in accumulated.iter_mut().enumerate() {
            *acc += part.balance(i);
        }
    }
    let sum_w: i64 = part.weights.iter().sum();
    let members = f
        .cfg
        .participants
        .iter()
        .enumerate()
        .map(|(i, p)| SettlementMember {
            member_id: p.clone(),
            name: f.names.get(p).cloned().unwrap_or_default(),
            weight: if sum_w > 0 {
                (part.weights[i] as f64 / sum_w as f64 * 10_000.0).round() / 10_000.0
            } else {
                0.0
            },
            paid: part.paid[i],
            share: part.share[i],
            sent: part.sent[i],
            received: part.received[i],
            balance: part.balance(i),
            accumulated: accumulated[i],
        })
        .collect::<Vec<_>>();
    let balances: Vec<i64> = (0..n).map(|i| part.balance(i)).collect();
    Ok(Settlement {
        debts: debts_of(conn, &f, &balances)?,
        accumulated_debts: debts_of(conn, &f, &accumulated)?,
        month,
        start_month: start,
        currency: f.currency.clone(),
        mode: f.cfg.mode,
        income_fallback: part.fallback,
        members,
        total: part.total,
        custom_total: part.custom_total,
        outside_total: part.outside,
        entries: part.entries,
        transfers: part.transfers,
    })
}

#[cfg(test)]
#[path = "settlement_unit_tests.rs"]
mod unit;
