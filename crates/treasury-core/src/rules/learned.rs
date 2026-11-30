//! Regras aprendidas (docs/learned-rules.md): quando a pessoa já deu a mesma categoria três
//! vezes ao mesmo estabelecimento, o app oferece a regra pronta. Categorizar é a tarefa mais
//! repetitiva do Treasury; a regra só é **oferecida**, nunca criada sozinha.
//!
//! Uma sugestão aparece quando, nos últimos 12 meses:
//!
//! - pelo menos [`MIN_SAME`] lançamentos de receita ou despesa com o mesmo trecho significativo
//!   da descrição (`significant_run`) têm categoria, e **todos a mesma**;
//! - nenhuma regra ativa já define a categoria de um lançamento desses;
//! - a pessoa não dispensou o trecho (ajuste `rules.learned_ignored`).
//!
//! A regra oferecida é a mesma de "criar regra a partir do lançamento" (`suggest_from_txn`),
//! que escolhe o menor trecho que não pega lançamentos de outra categoria.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Duration, NaiveDate};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    RuleCondition, RuleField, RuleInput, RuleOp, RuleSet, facts_for, significant_run,
    suggest_from_txn,
};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::time::fmt_date;
use crate::transactions::TxnKind;

/// Lançamentos com a mesma categoria para o app oferecer a regra.
pub const MIN_SAME: i64 = 3;
/// Janela dos lançamentos examinados.
pub const WINDOW_DAYS: i64 = 365;
/// Máximo de sugestões devolvidas.
pub const LIMIT: usize = 20;
/// Ajuste com os trechos que a pessoa dispensou.
pub const IGNORED_SETTING: &str = "rules.learned_ignored";

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LearnedRule {
    /// O trecho da descrição que identifica o estabelecimento (minúsculas, sem acentos).
    pub key: String,
    pub category_id: Id,
    /// Caminho da categoria (`Alimentação › Mercado`).
    pub category_path: String,
    /// Lançamentos já com essa categoria.
    #[ts(type = "number")]
    pub count: i64,
    /// Lançamentos com o mesmo trecho ainda sem categoria (a regra resolveria agora).
    #[ts(type = "number")]
    pub uncategorized: i64,
    /// Um lançamento de exemplo (o mais recente com categoria).
    pub sample_txn_id: Id,
    pub sample_description: String,
    /// A regra pronta para `rules.create`.
    pub rule: RuleInput,
    /// A description with only payment words ("PIX ENVIADO"): the rule goes by text, amount
    /// and account instead of the merchant. `key` is then the ignore key of this offer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by_amount: Option<AmountBasis>,
}

/// What a rule by text + amount + account looks at (`LearnedRule::by_amount`).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AmountBasis {
    pub account_id: Id,
    /// Signed amount, in cents.
    #[ts(type = "number")]
    pub amount: i64,
    pub currency: String,
    /// The text the rule looks for in the description (`pix enviado`).
    pub text: String,
    /// The payment method, as shown to the person ("Pix", "TED").
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LearnedIgnoreArgs {
    pub key: String,
}

#[derive(Default)]
struct Group {
    by_category: BTreeMap<Id, i64>,
    uncategorized: i64,
    /// O mais recente com categoria.
    sample: Option<(Id, String)>,
}

fn ignored(conn: &Connection) -> Result<BTreeSet<String>> {
    crate::settings::get_or(conn, IGNORED_SETTING, BTreeSet::new())
}

/// Não oferecer mais a regra para este trecho.
pub fn ignore(conn: &Connection, key: &str) -> Result<()> {
    let key = key.trim();
    if key.is_empty() || key.len() > 120 {
        return Err(Error::invalid(crate::i18n::t(
            "nucleo-lancamentos-regra-erro-sem-palavras",
        )));
    }
    let mut all = ignored(conn)?;
    all.insert(key.to_string());
    crate::settings::set(conn, IGNORED_SETTING, &all)
}

/// As regras que o app pode oferecer na data `today`: primeiro as que resolvem mais
/// lançamentos sem categoria, depois as mais repetidas.
pub fn learned(conn: &Connection, today: NaiveDate) -> Result<Vec<LearnedRule>> {
    let rows = window_rows(conn, today)?;

    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for (id, description, category) in rows {
        let key = significant_run(&description).join(" ");
        // Trecho curto demais pega coisa que não é o mesmo estabelecimento.
        if key.len() < 4 {
            continue;
        }
        let g = groups.entry(key).or_default();
        match category {
            Some(c) => {
                *g.by_category.entry(c).or_default() += 1;
                if g.sample.is_none() {
                    g.sample = Some((id, description));
                }
            }
            None => g.uncategorized += 1,
        }
    }

    let off = ignored(conn)?;
    let rules = RuleSet::load_active(conn)?;
    let paths = crate::categories::path_map(conn)?;
    let mut out = vec![];
    for (key, g) in groups {
        // Sempre a mesma categoria, pelo menos três vezes.
        if g.by_category.len() != 1 || off.contains(&key) {
            continue;
        }
        let Some((category_id, count)) = g.by_category.into_iter().next() else {
            continue;
        };
        let Some((sample_txn_id, sample_description)) = g.sample else {
            continue;
        };
        if count < MIN_SAME {
            continue;
        }
        // Uma regra ativa já cuida deste estabelecimento.
        let Some(facts) = facts_for(conn, Some(std::slice::from_ref(&sample_txn_id)))?
            .into_iter()
            .next()
        else {
            continue;
        };
        if rules.evaluate(&facts.subject()).category_id.is_some() {
            continue;
        }
        let Ok(rule) = suggest_from_txn(conn, &sample_txn_id) else {
            continue;
        };
        // Sem categoria na regra (tipo que segue o vínculo), não há o que oferecer.
        if rule.actions.category_id.is_none() {
            continue;
        }
        out.push(LearnedRule {
            category_path: paths.get(&category_id).cloned().unwrap_or_default(),
            key,
            category_id,
            count,
            uncategorized: g.uncategorized,
            sample_txn_id,
            sample_description,
            rule,
            by_amount: None,
        });
    }
    out.sort_by(|a, b| (b.uncategorized, b.count, &a.key).cmp(&(a.uncategorized, a.count, &b.key)));
    out.truncate(LIMIT);
    Ok(out)
}

/// Other consistent transactions of the merchant needed to offer the rule right after a
/// correction (`offer_for_txn`): one, instead of [`MIN_SAME`] for the passive list.
pub const MIN_OTHERS_AFTER_EDIT: i64 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OfferArgs {
    /// The transaction whose category the person just changed…
    #[serde(default)]
    #[ts(optional)]
    pub txn_id: Option<Id>,
    /// …or the transactions of a bulk edit: the offer that resolves the most uncategorized
    /// transactions comes back (at most one).
    #[serde(default)]
    #[ts(optional)]
    pub txn_ids: Option<Vec<Id>>,
}

/// Income and expense transactions of the window that a rule could learn from: not forecast,
/// not transfers, not split. Most recent first.
fn window_rows(conn: &Connection, today: NaiveDate) -> Result<Vec<(Id, String, Option<Id>)>> {
    let since = fmt_date(today - Duration::days(WINDOW_DAYS));
    let mut stmt = conn.prepare_cached(
        "SELECT t.id, t.description, t.category_id FROM txn t
          WHERE t.kind IN ('income', 'expense') AND t.status != 'planned'
            AND t.date BETWEEN ?1 AND ?2 AND t.transfer_id IS NULL
            AND NOT EXISTS (SELECT 1 FROM txn_split s WHERE s.txn_id = t.id)
          ORDER BY t.date DESC, t.created_at DESC, t.id DESC",
    )?;
    let rows = stmt
        .query_map([&since, &fmt_date(today)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Categorized transactions of the window, as (merchant key, kind, category): the history the
/// import preview suggests categories from.
pub(crate) fn history(conn: &Connection, today: NaiveDate) -> Result<Vec<(String, TxnKind, Id)>> {
    let since = fmt_date(today - Duration::days(WINDOW_DAYS));
    let mut stmt = conn.prepare_cached(
        "SELECT t.description, t.kind, t.category_id FROM txn t
          WHERE t.kind IN ('income', 'expense') AND t.status != 'planned'
            AND t.category_id IS NOT NULL
            AND t.date BETWEEN ?1 AND ?2 AND t.transfer_id IS NULL
            AND NOT EXISTS (SELECT 1 FROM txn_split s WHERE s.txn_id = t.id)",
    )?;
    let rows = stmt
        .query_map([&since, &fmt_date(today)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Id>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(d, k, c)| {
            let kind = TxnKind::parse(&k).ok()?;
            Some((significant_run(&d).join(" "), kind, c))
        })
        .collect())
}

/// The rule to offer right after the person changed the category of `txn_ids` (dialog, inline
/// edit or bulk bar): the merchant has no active rule and at least
/// [`MIN_OTHERS_AFTER_EDIT`] other transaction of the window has the same category or none.
/// Same exclusions as [`learned`]; any transaction of the merchant with another category means
/// no offer. With several transactions, the offer that resolves the most uncategorized ones.
pub fn offer_for_txn(
    conn: &Connection,
    txn_ids: &[Id],
    today: NaiveDate,
) -> Result<Option<LearnedRule>> {
    let window: Vec<(Id, String, Option<Id>, String)> = window_rows(conn, today)?
        .into_iter()
        .map(|(id, d, c)| {
            let key = significant_run(&d).join(" ");
            (id, d, c, key)
        })
        .collect();
    let off = ignored(conn)?;
    let rules = RuleSet::load_active(conn)?;
    let paths = crate::categories::path_map(conn)?;
    let mut seen = BTreeSet::new();
    let mut best: Option<LearnedRule> = None;
    for id in txn_ids {
        // Only a transaction the window counts (income or expense, not forecast, no split…).
        let Some((_, description, Some(category_id), key)) =
            window.iter().find(|(w, ..)| w == id).cloned()
        else {
            continue;
        };
        // Only payment words ("PIX ENVIADO"): no merchant to learn; maybe the amount.
        if !super::has_significant_word(&description) {
            if let Some(offer) = amount_offer(
                conn,
                id,
                &description,
                &category_id,
                &off,
                &rules,
                &paths,
                today,
            )? && best
                .as_ref()
                .is_none_or(|b| offer.uncategorized > b.uncategorized)
            {
                best = Some(offer);
            }
            continue;
        }
        if key.len() < 4 || off.contains(&key) || !seen.insert(key.clone()) {
            continue;
        }
        let (mut same, mut uncategorized, mut other) = (0i64, 0i64, false);
        for (w, _, c, k) in &window {
            if w == id || *k != key {
                continue;
            }
            match c {
                Some(c) if *c == category_id => same += 1,
                Some(_) => other = true,
                None => uncategorized += 1,
            }
        }
        if other || same + uncategorized < MIN_OTHERS_AFTER_EDIT {
            continue;
        }
        let Some(facts) = facts_for(conn, Some(std::slice::from_ref(id)))?
            .into_iter()
            .next()
        else {
            continue;
        };
        if rules.evaluate(&facts.subject()).category_id.is_some() {
            continue;
        }
        let Ok(rule) = suggest_from_txn(conn, id) else {
            continue;
        };
        if rule.actions.category_id.is_none() {
            continue;
        }
        let offer = LearnedRule {
            category_path: paths.get(&category_id).cloned().unwrap_or_default(),
            key,
            category_id,
            count: same + 1,
            uncategorized,
            sample_txn_id: id.clone(),
            sample_description: description,
            rule,
            by_amount: None,
        };
        if best
            .as_ref()
            .is_none_or(|b| offer.uncategorized > b.uncategorized)
        {
            best = Some(offer);
        }
    }
    Ok(best)
}

/// Other transactions with the same text, amount and account needed to offer a rule by amount
/// (a nameless Pix to the same person every week).
pub const MIN_SAME_AMOUNT: i64 = 2;

/// The text a rule by amount looks for: the first run of words without digits of the folded
/// description (`PIX ENVIADO 12/10` → `pix enviado`).
fn amount_text(description: &str) -> String {
    let folded = crate::import::text::fold(description);
    let words: Vec<&str> = folded
        .split(' ')
        .skip_while(|w| w.chars().any(|c| c.is_ascii_digit()))
        .take_while(|w| !w.is_empty() && !w.chars().any(|c| c.is_ascii_digit()))
        .collect();
    let text = words.join(" ");
    text.chars().take(60).collect::<String>().trim().to_string()
}

/// The ignore key of a rule by amount ("Do not suggest"), apart from the merchant keys.
pub fn amount_ignore_key(account_id: &str, amount: i64, text: &str) -> String {
    format!("amount:{account_id}:{amount}:{text}")
}

/// The offer for a transaction whose description has no merchant: at least
/// [`MIN_SAME_AMOUNT`] other transactions of the window in the same account with the same
/// amount (and so the same sign) and text have the same category, none another one.
#[allow(clippy::too_many_arguments)]
fn amount_offer(
    conn: &Connection,
    id: &str,
    description: &str,
    category_id: &str,
    off: &BTreeSet<String>,
    rules: &RuleSet,
    paths: &std::collections::HashMap<Id, String>,
    today: NaiveDate,
) -> Result<Option<LearnedRule>> {
    use crate::import::text::fold;
    let text = amount_text(description);
    if text.len() < 3 || !fold(description).contains(&text) {
        return Ok(None);
    }
    let (account_id, amount, currency): (Id, i64, String) = conn.query_row(
        "SELECT account_id, amount, currency FROM txn WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let key = amount_ignore_key(&account_id, amount, &text);
    if amount == 0 || off.contains(&key) {
        return Ok(None);
    }
    let since = fmt_date(today - Duration::days(WINDOW_DAYS));
    let mut stmt = conn.prepare_cached(
        "SELECT t.description, t.category_id FROM txn t
          WHERE t.account_id = ?1 AND t.amount = ?2 AND t.id <> ?3
            AND t.kind IN ('income', 'expense') AND t.status != 'planned'
            AND t.date BETWEEN ?4 AND ?5 AND t.transfer_id IS NULL
            AND NOT EXISTS (SELECT 1 FROM txn_split s WHERE s.txn_id = t.id)",
    )?;
    let others: Vec<(String, Option<Id>)> = stmt
        .query_map(
            rusqlite::params![account_id, amount, id, since, fmt_date(today)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    let (mut same, mut uncategorized) = (0i64, 0i64);
    for (_, c) in others.iter().filter(|(d, _)| fold(d).contains(&text)) {
        match c {
            Some(c) if c == category_id => same += 1,
            Some(_) => return Ok(None),
            None => uncategorized += 1,
        }
    }
    if same < MIN_SAME_AMOUNT {
        return Ok(None);
    }
    let Some(facts) = facts_for(conn, Some(&[id.to_string()]))?.into_iter().next() else {
        return Ok(None);
    };
    if rules.evaluate(&facts.subject()).category_id.is_some() {
        return Ok(None);
    }
    let method = match text.split(' ').next().unwrap_or("") {
        "pix" => "Pix".to_string(),
        w => w.to_uppercase(),
    };
    let money = crate::transactions::util::money_text(amount.abs(), &currency);
    let rule = RuleInput {
        name: crate::i18n::t_args(
            "nucleo-lancamentos-regra-nome-valor",
            &crate::i18n::args(&[
                ("trecho", text.to_uppercase().into()),
                ("valor", money.into()),
            ]),
        ),
        priority: Some(100),
        active: Some(true),
        match_all: Some(true),
        conditions: vec![
            RuleCondition {
                field: RuleField::Description,
                op: RuleOp::Contains,
                value: serde_json::Value::String(text.clone()),
                value2: None,
            },
            RuleCondition {
                field: RuleField::Amount,
                op: RuleOp::Equals,
                value: serde_json::Value::from(amount),
                value2: None,
            },
            RuleCondition {
                field: RuleField::AccountId,
                op: RuleOp::Equals,
                value: serde_json::Value::String(account_id.clone()),
                value2: None,
            },
        ],
        actions: super::RuleActions {
            category_id: Some(category_id.to_string()),
            ..Default::default()
        },
    };
    Ok(Some(LearnedRule {
        key,
        category_id: category_id.to_string(),
        category_path: paths.get(category_id).cloned().unwrap_or_default(),
        count: same + 1,
        uncategorized,
        sample_txn_id: id.to_string(),
        sample_description: description.to_string(),
        rule,
        by_amount: Some(AmountBasis {
            account_id,
            amount,
            currency,
            text,
            method,
        }),
    }))
}

#[cfg(test)]
mod tests;
