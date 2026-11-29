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
mod tests {
    use super::*;
    use crate::reports::fixture::{self, cat, expense, new_db, write};
    use crate::time::parse_date;

    #[test]
    fn three_times_the_same_category_offers_the_rule() {
        let today = parse_date("2026-10-15").unwrap();
        let mut t = new_db();
        let (market, bakery) = write(&mut t.db, |tx| {
            let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
            let market = cat(tx, "Alimentação › Mercado");
            let bakery = cat(tx, "Alimentação › Padaria");
            // Same market, three times in the same category, plus two purchases not yet categorized.
            for d in ["2026-07-05", "2026-08-05", "2026-09-05"] {
                expense(
                    tx,
                    &acc,
                    d,
                    -20_000,
                    Some(&market),
                    None,
                    "SUPERMERCADO ZAFFARI 0123",
                );
            }
            expense(
                tx,
                &acc,
                "2026-10-02",
                -18_000,
                None,
                None,
                "Supermercado Zaffari 0456",
            );
            expense(
                tx,
                &acc,
                "2026-10-09",
                -9_000,
                None,
                None,
                "SUPERMERCADO ZAFFARI 0123",
            );
            // Only twice: not yet.
            for d in ["2026-08-10", "2026-09-10"] {
                expense(
                    tx,
                    &acc,
                    d,
                    -1_500,
                    Some(&bakery),
                    None,
                    "PADARIA DO BAIRRO",
                );
            }
            // Three times, but in different categories: no pattern.
            expense(
                tx,
                &acc,
                "2026-07-20",
                -5_000,
                Some(&market),
                None,
                "LOJA MISTA CENTRO",
            );
            expense(
                tx,
                &acc,
                "2026-08-20",
                -5_000,
                Some(&bakery),
                None,
                "LOJA MISTA CENTRO",
            );
            expense(
                tx,
                &acc,
                "2026-09-20",
                -5_000,
                Some(&market),
                None,
                "LOJA MISTA CENTRO",
            );
            Ok((market, bakery))
        });
        let conn = t.db.conn();
        let found = learned(conn, today).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        let l = &found[0];
        assert_eq!(l.key, "supermercado zaffari");
        assert_eq!(l.category_id, market);
        assert_eq!(l.category_path, "Alimentação › Mercado");
        assert_eq!((l.count, l.uncategorized), (3, 2));
        assert_eq!(l.rule.actions.category_id.as_deref(), Some(market.as_str()));
        assert_eq!(l.rule.conditions.len(), 1);
        let _ = bakery;

        // Once the rule is created, the suggestion goes away: it already covers the merchant.
        let rule = l.rule.clone();
        write(&mut t.db, |tx| super::super::create(tx, &rule));
        assert!(learned(t.db.conn(), today).unwrap().is_empty());
    }

    #[test]
    fn an_ignored_merchant_is_not_offered_again() {
        let today = parse_date("2026-10-15").unwrap();
        let mut t = new_db();
        write(&mut t.db, |tx| {
            let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
            let c = cat(tx, "Transporte");
            for d in ["2026-07-05", "2026-08-05", "2026-09-05"] {
                expense(
                    tx,
                    &acc,
                    d,
                    -3_000,
                    Some(&c),
                    None,
                    "POSTO IPIRANGA AV BRASIL",
                );
            }
            // Outside the 12-month window does not count.
            for d in ["2025-01-05", "2025-02-05", "2025-03-05"] {
                expense(tx, &acc, d, -3_000, Some(&c), None, "ACADEMIA ANTIGA");
            }
            Ok(())
        });
        let conn = t.db.conn();
        let found = learned(conn, today).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        ignore(conn, &found[0].key).unwrap();
        assert!(learned(conn, today).unwrap().is_empty());
        assert!(ignore(conn, " ").is_err());
    }

    #[test]
    fn one_other_consistent_transaction_is_enough_after_an_edit() {
        let today = parse_date("2026-11-20").unwrap();
        let mut t = new_db();
        let (edited, alone, mixed, ruled, other_bakery) = write(&mut t.db, |tx| {
            let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
            let food = cat(tx, "Alimentação › Padaria");
            let fun = cat(tx, "Lazer");
            // The edited one, one more with the same category and two uncategorized.
            let edited = expense(
                tx,
                &acc,
                "2026-11-10",
                -900,
                Some(&food),
                None,
                "PADARIA SOL 01",
            );
            expense(
                tx,
                &acc,
                "2026-10-10",
                -800,
                Some(&food),
                None,
                "Padaria Sol 02",
            );
            expense(tx, &acc, "2026-09-10", -700, None, None, "PADARIA SOL 03");
            expense(tx, &acc, "2026-08-10", -700, None, None, "PADARIA SOL 04");
            // Alone: no other transaction of the merchant.
            let alone = expense(
                tx,
                &acc,
                "2026-11-11",
                -500,
                Some(&food),
                None,
                "QUITANDA LUA",
            );
            // Another category in the merchant's history: no pattern.
            let mixed = expense(
                tx,
                &acc,
                "2026-11-12",
                -500,
                Some(&food),
                None,
                "EMPORIO MAR 1",
            );
            expense(
                tx,
                &acc,
                "2026-10-12",
                -500,
                Some(&fun),
                None,
                "EMPORIO MAR 2",
            );
            // An active rule already covers the merchant.
            let ruled = expense(
                tx,
                &acc,
                "2026-11-13",
                -500,
                Some(&food),
                None,
                "CAFE ESTRELA 1",
            );
            expense(tx, &acc, "2026-10-13", -500, None, None, "CAFE ESTRELA 2");
            super::super::create(
                tx,
                &RuleInput {
                    name: "Café".into(),
                    priority: None,
                    active: None,
                    match_all: None,
                    conditions: vec![super::super::RuleCondition {
                        field: super::super::RuleField::Description,
                        op: super::super::RuleOp::Contains,
                        value: serde_json::json!("cafe estrela"),
                        value2: None,
                    }],
                    actions: super::super::RuleActions {
                        category_id: Some(food.clone()),
                        ..Default::default()
                    },
                },
            )?;
            // Only forecast, split or old transactions besides it: they do not count.
            let other_bakery = expense(
                tx,
                &acc,
                "2026-11-14",
                -500,
                Some(&food),
                None,
                "DOCERIA NUVEM 1",
            );
            let planned = expense(tx, &acc, "2026-12-14", -500, None, None, "DOCERIA NUVEM 2");
            tx.execute(
                "UPDATE txn SET status = 'planned' WHERE id = ?1",
                [&planned],
            )?;
            expense(tx, &acc, "2025-01-14", -500, None, None, "DOCERIA NUVEM 3");
            Ok((edited, alone, mixed, ruled, other_bakery))
        });
        let conn = t.db.conn();
        let offer = offer_for_txn(conn, std::slice::from_ref(&edited), today)
            .unwrap()
            .expect("offer");
        assert_eq!(offer.key, "padaria sol");
        assert_eq!((offer.count, offer.uncategorized), (2, 2));
        assert_eq!(offer.category_path, "Alimentação › Padaria");
        assert_eq!(
            offer.rule.actions.category_id.as_deref(),
            Some(offer.category_id.as_str())
        );
        for id in [&alone, &mixed, &ruled, &other_bakery] {
            assert!(
                offer_for_txn(conn, std::slice::from_ref(id), today)
                    .unwrap()
                    .is_none(),
                "{id}"
            );
        }
        // The passive list keeps its threshold of three.
        assert!(learned(conn, today).unwrap().is_empty());

        // Bulk: one offer at most, the one that resolves the most uncategorized.
        let both = offer_for_txn(conn, &[alone.clone(), edited.clone()], today)
            .unwrap()
            .unwrap();
        assert_eq!(both.key, "padaria sol");

        // "Do not suggest" turns it off.
        ignore(conn, "padaria sol").unwrap();
        assert!(offer_for_txn(conn, &[edited], today).unwrap().is_none());
    }

    #[test]
    fn transfers_and_split_transactions_get_no_offer() {
        let today = parse_date("2026-11-20").unwrap();
        let mut t = new_db();
        let split = write(&mut t.db, |tx| {
            let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
            let food = cat(tx, "Alimentação");
            let split = expense(
                tx,
                &acc,
                "2026-11-10",
                -900,
                Some(&food),
                None,
                "ARMAZEM RIO 1",
            );
            expense(tx, &acc, "2026-10-10", -900, None, None, "ARMAZEM RIO 2");
            tx.execute(
                "INSERT INTO txn_split (id, txn_id, amount, category_id, created_at, updated_at)
                 VALUES ('s1', ?1, -900, ?2, 'x', 'x')",
                [&split, &food],
            )?;
            Ok(split)
        });
        assert!(
            offer_for_txn(t.db.conn(), &[split], today)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_nameless_pix_with_the_same_amount_offers_a_rule_by_amount() {
        let today = parse_date("2026-11-20").unwrap();
        let mut t = new_db();
        let (edited, alone, mixed, other_account, uncategorized) = write(&mut t.db, |tx| {
            let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
            let poup = fixture::account(tx, "Outra", "checking", "BRL", 0, "2026-01-01");
            let maid = cat(tx, "Moradia › Diarista e serviços domésticos");
            let fun = cat(tx, "Lazer");
            // Every week the same nameless Pix: two before, one still uncategorized.
            for d in ["2026-10-30", "2026-11-06"] {
                expense(tx, &acc, d, -18_000, Some(&maid), None, "PIX ENVIADO");
            }
            let uncategorized = expense(tx, &acc, "2026-11-13", -18_000, None, None, "PIX ENVIADO");
            let edited = expense(
                tx,
                &acc,
                "2026-11-20",
                -18_000,
                Some(&maid),
                None,
                "PIX ENVIADO",
            );
            // Another amount: only one other transaction, not enough.
            expense(
                tx,
                &acc,
                "2026-11-01",
                -5_000,
                Some(&fun),
                None,
                "PIX ENVIADO",
            );
            let alone = expense(
                tx,
                &acc,
                "2026-11-08",
                -5_000,
                Some(&fun),
                None,
                "PIX ENVIADO",
            );
            // Another category with the same amount and text: no pattern.
            for d in ["2026-10-02", "2026-10-09"] {
                expense(tx, &acc, d, -7_700, Some(&maid), None, "PIX ENVIADO");
            }
            expense(
                tx,
                &acc,
                "2026-10-16",
                -7_700,
                Some(&fun),
                None,
                "PIX ENVIADO",
            );
            let mixed = expense(
                tx,
                &acc,
                "2026-10-23",
                -7_700,
                Some(&maid),
                None,
                "PIX ENVIADO",
            );
            // The same in another account does not count.
            let other_account = expense(
                tx,
                &poup,
                "2026-11-20",
                -18_000,
                Some(&maid),
                None,
                "PIX ENVIADO",
            );
            Ok((edited, alone, mixed, other_account, uncategorized))
        });
        let conn = t.db.conn();
        let offer = offer_for_txn(conn, std::slice::from_ref(&edited), today)
            .unwrap()
            .expect("offer by amount");
        let basis = offer.by_amount.clone().unwrap();
        assert_eq!(
            (basis.amount, basis.text.as_str()),
            (-18_000, "pix enviado")
        );
        assert_eq!(basis.method, "Pix");
        assert_eq!((offer.count, offer.uncategorized), (3, 1));
        assert_eq!(offer.rule.conditions.len(), 3);
        assert!(offer.key.starts_with("amount:"));
        for id in [&alone, &mixed, &other_account] {
            assert!(
                offer_for_txn(conn, std::slice::from_ref(id), today)
                    .unwrap()
                    .is_none(),
                "{id}"
            );
        }
        // The rule is valid and sorts the uncategorized one.
        let mut t2 = t;
        let rule = offer.rule.clone();
        write(&mut t2.db, |tx| super::super::create(tx, &rule).map(|_| ()));
        let conn = t2.db.conn();
        let set = RuleSet::load_active(conn).unwrap();
        let facts = facts_for(conn, Some(std::slice::from_ref(&uncategorized)))
            .unwrap()
            .remove(0);
        assert_eq!(
            set.evaluate(&facts.subject()).category_id.as_deref(),
            Some(offer.category_id.as_str())
        );
        // With the rule active, nothing more to offer.
        assert!(
            offer_for_txn(conn, std::slice::from_ref(&edited), today)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn do_not_suggest_works_for_the_rule_by_amount() {
        let today = parse_date("2026-11-20").unwrap();
        let mut t = new_db();
        let edited = write(&mut t.db, |tx| {
            let acc = fixture::account(tx, "Conta", "checking", "BRL", 0, "2026-01-01");
            let maid = cat(tx, "Moradia › Diarista e serviços domésticos");
            for d in ["2026-10-30", "2026-11-06"] {
                expense(tx, &acc, d, -18_000, Some(&maid), None, "Pix enviado 0611");
            }
            Ok(expense(
                tx,
                &acc,
                "2026-11-13",
                -18_000,
                Some(&maid),
                None,
                "PIX ENVIADO",
            ))
        });
        let conn = t.db.conn();
        let offer = offer_for_txn(conn, std::slice::from_ref(&edited), today)
            .unwrap()
            .unwrap();
        ignore(conn, &offer.key).unwrap();
        assert!(
            offer_for_txn(conn, std::slice::from_ref(&edited), today)
                .unwrap()
                .is_none()
        );
        // The merchant list never groups nameless descriptions by amount.
        assert!(
            learned(conn, today)
                .unwrap()
                .iter()
                .all(|r| r.by_amount.is_none())
        );
    }
}
