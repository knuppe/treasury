//! Cópias entre contas: o mesmo identificador do banco (`external_id`) gravado em duas contas.
//! Acontece quando o arquivo de uma conta é importado em outra (o CSV do cartão do Nubank
//! importado na conta à vista, por exemplo): a compra aparece duas vezes, entra duas vezes em
//! "sem categoria" e, categorizada, dobra o gasto no fluxo de caixa.
//!
//! Regras:
//! - Só conta como cópia entre contas da mesma instituição, ou com identificador longo: 16
//!   caracteres ou mais quando uma das contas não tem instituição, e do tamanho de um UUID
//!   (32 ou mais, como os do Nubank) entre quaisquer contas. FITIDs curtos de bancos
//!   diferentes podem coincidir por acaso.
//! - As duas pernas de uma mesma transferência não são cópia uma da outra.
//! - Fica o lançamento do cartão quando a outra conta não é cartão (a compra é do cartão);
//!   senão, o gravado primeiro. A cópia é a outra.
//! - Nada é apagado sozinho: a pessoa revisa e confirma (`remove_copies`, desfazível pelo
//!   histórico). Cópia ligada como perna de transferência a outro lançamento tem a ligação
//!   desfeita antes (o outro lado volta a ser despesa ou receita) e só então sai.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::TxnView;
use crate::error::Result;
use crate::ids::Id;

/// Identificador longo o bastante para valer quando uma das contas não tem instituição.
const LONG_ID: usize = 16;
/// Do tamanho de um UUID (32 dígitos hexadecimais ou mais): vale entre quaisquer contas, mesmo
/// com instituições diferentes (o cartão e a conta do Nubank às vezes ficam em cadastros
/// separados, "Nubank" e "Nu Pagamentos").
const GLOBAL_ID: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CrossAccountDuplicate {
    /// O lançamento que fica (da conta certa).
    pub keep: TxnView,
    /// A cópia em outra conta.
    pub copy: TxnView,
    /// A cópia está ligada como transferência ou pagamento de fatura a outro lançamento: ao
    /// apagar, a ligação é desfeita e o outro lado volta a ser despesa ou receita.
    pub copy_is_transfer_leg: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CrossAccountDuplicatesArgs {
    /// Só as cópias gravadas nesta conta.
    #[serde(default)]
    #[ts(optional)]
    pub account_id: Option<Id>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub limit: Option<i64>,
}

struct Row {
    id: Id,
    account_id: Id,
    account_kind: String,
    institution_id: Option<String>,
    transfer_id: Option<String>,
    created_at: String,
}

/// O par vale como cópia? (mesma instituição, ou id longo sem instituição numa das contas.)
fn same_source(a: &Row, b: &Row, ext: &str) -> bool {
    if ext.chars().count() >= GLOBAL_ID {
        return true;
    }
    match (&a.institution_id, &b.institution_id) {
        (Some(x), Some(y)) => x == y,
        _ => ext.chars().count() >= LONG_ID,
    }
}

/// Quem fica: o do cartão (se só um dos dois é cartão), senão o mais antigo.
fn keeper<'a>(a: &'a Row, b: &'a Row) -> (&'a Row, &'a Row) {
    let card = |r: &Row| r.account_kind == "credit_card";
    match (card(a), card(b)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ if (&a.created_at, &a.id) <= (&b.created_at, &b.id) => (a, b),
        _ => (b, a),
    }
}

/// Pares (fica, cópia) do mesmo `external_id` em contas diferentes.
pub(crate) fn pairs(conn: &Connection) -> Result<Vec<(Id, Id, bool)>> {
    let mut stmt = conn.prepare(
        "SELECT t.external_id, t.id, t.account_id, a.kind, a.institution_id, t.transfer_id,
                t.created_at
           FROM txn t JOIN account a ON a.id = t.account_id
          WHERE t.external_id IN (
                SELECT external_id FROM txn
                 WHERE external_id IS NOT NULL AND external_id <> ''
                 GROUP BY external_id HAVING COUNT(DISTINCT account_id) > 1)
          ORDER BY t.external_id, t.created_at, t.id",
    )?;
    let mut groups: Vec<(String, Vec<Row>)> = vec![];
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            Row {
                id: r.get(1)?,
                account_id: r.get(2)?,
                account_kind: r.get(3)?,
                institution_id: r.get(4)?,
                transfer_id: r.get(5)?,
                created_at: r.get(6)?,
            },
        ))
    })?;
    for x in rows {
        let (ext, row) = x?;
        match groups.last_mut() {
            Some((e, v)) if *e == ext => v.push(row),
            _ => groups.push((ext, vec![row])),
        }
    }
    let mut out = vec![];
    for (ext, rows) in groups {
        // Um lançamento por conta (o primeiro); o par é entre contas diferentes.
        let mut by_account: Vec<&Row> = vec![];
        for r in &rows {
            if !by_account.iter().any(|x| x.account_id == r.account_id) {
                by_account.push(r);
            }
        }
        for (i, a) in by_account.iter().enumerate() {
            for b in &by_account[i + 1..] {
                let linked = a.transfer_id.is_some() && a.transfer_id == b.transfer_id;
                if linked || !same_source(a, b, &ext) {
                    continue;
                }
                let (keep, copy) = keeper(a, b);
                out.push((keep.id.clone(), copy.id.clone(), copy.transfer_id.is_some()));
            }
        }
    }
    Ok(out)
}

/// Cópias entre contas, com os dois lançamentos para a revisão (mais recentes primeiro).
pub fn list(
    conn: &Connection,
    a: &CrossAccountDuplicatesArgs,
) -> Result<Vec<CrossAccountDuplicate>> {
    let pairs = pairs(conn)?;
    let ids: Vec<Id> = pairs
        .iter()
        .flat_map(|(k, c, _)| [k.clone(), c.clone()])
        .collect();
    let views: HashMap<Id, TxnView> = super::views(conn, &ids)?
        .into_iter()
        .map(|v| (v.id.clone(), v))
        .collect();
    let mut out: Vec<CrossAccountDuplicate> = pairs
        .into_iter()
        .filter_map(|(k, c, leg)| {
            Some(CrossAccountDuplicate {
                keep: views.get(&k)?.clone(),
                copy: views.get(&c)?.clone(),
                copy_is_transfer_leg: leg,
            })
        })
        .filter(|d| {
            a.account_id
                .as_ref()
                .is_none_or(|acc| d.copy.account_id == *acc)
        })
        .collect();
    out.sort_by(|x, y| {
        y.copy
            .date
            .cmp(&x.copy.date)
            .then(x.copy.id.cmp(&y.copy.id))
    });
    if let Some(l) = a.limit {
        out.truncate(l.clamp(1, 5000) as usize);
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RemoveCopiesResult {
    #[ts(type = "number")]
    pub removed: i64,
    /// Marcos de saldo refeitos sem as cópias (o ajuste deles diminui ou some).
    #[serde(default)]
    #[ts(type = "number")]
    pub balance_syncs_adjusted: i64,
    /// Ids pedidos que não são cópia (ou são perna de transferência) e ficaram.
    pub skipped: Vec<Id>,
    pub change_set_id: Option<Id>,
}

/// Apaga só os ids que são de fato cópias (e não pernas de transferência). O resto fica.
pub(crate) fn removable(conn: &Connection, ids: &[Id]) -> Result<(Vec<Id>, Vec<Id>)> {
    let copies: HashMap<Id, bool> = pairs(conn)?
        .into_iter()
        .map(|(_, c, leg)| (c, leg))
        .collect();
    let (ok, skip): (Vec<Id>, Vec<Id>) =
        ids.iter().cloned().partition(|id| copies.contains_key(id));
    Ok((ok, skip))
}

/// Apaga as cópias, mesmo conciliadas: o marco de saldo que as conciliou também contava com
/// elas no saldo calculado (o ajuste compensou a mais), então os marcos da conta desde a cópia
/// mais antiga são refeitos sem elas. Devolve (lançamentos apagados, marcos refeitos).
pub(crate) fn remove(tx: &Transaction<'_>, ids: &[Id], today: NaiveDate) -> Result<(usize, usize)> {
    let mut first: BTreeMap<Id, String> = BTreeMap::new();
    for id in ids {
        let (acc, date): (Id, String) = tx.query_row(
            "SELECT account_id, date FROM txn WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let e = first.entry(acc).or_insert_with(|| date.clone());
        if date < *e {
            *e = date;
        }
    }
    for id in ids {
        detach_leg(tx, id, today)?;
    }
    let n = super::write::delete_checked(tx, ids, today, false)?;
    let mut syncs = 0;
    for (acc, from) in first {
        syncs += crate::accounts::sync::recompute_from(tx, &acc, &from)?;
    }
    Ok((n, syncs))
}

/// Cópia ligada como transferência ou pagamento de fatura a outro lançamento (a ligação
/// automática juntou "IOF de X" da cópia com "IOF de volta de X" no cartão): desfaz a
/// ligação e o outro lado volta a ser despesa ou receita pelo sinal, antes de apagar.
fn detach_leg(tx: &Transaction<'_>, id: &str, today: NaiveDate) -> Result<()> {
    let linked: Option<String> =
        tx.query_row("SELECT transfer_id FROM txn WHERE id = ?1", [id], |r| {
            r.get(0)
        })?;
    if linked.is_none() {
        return Ok(());
    }
    for other in super::transfers::unlink(tx, id, today)? {
        if other == id {
            continue;
        }
        let desc: String =
            tx.query_row("SELECT description FROM txn WHERE id = ?1", [&other], |r| {
                r.get(0)
            })?;
        if crate::import::is_bill_payment(&desc, true) {
            continue;
        }
        tx.execute(
            "UPDATE txn SET kind = CASE WHEN amount < 0 THEN 'expense' ELSE 'income' END,
                    updated_at = ?2
              WHERE id = ?1",
            params![other, crate::time::now_utc()],
        )?;
    }
    Ok(())
}

/// Quantas cópias entre contas existem (para o aviso na tela de lançamentos).
pub fn count(conn: &Connection) -> Result<i64> {
    Ok(pairs(conn)?.len() as i64)
}

/// Outra conta (da mesma instituição, ou qualquer uma com id longo) que já tem este
/// `external_id`: o id do lançamento e o nome da conta. Para a importação marcar a linha.
pub(crate) fn in_other_account(
    conn: &Connection,
    account_id: &str,
    external_id: &str,
) -> Result<Option<(Id, String)>> {
    let n = external_id.chars().count();
    let long = n >= LONG_ID;
    let global = n >= GLOBAL_ID;
    let mut stmt = conn.prepare_cached(
        "SELECT t.id, a.name FROM txn t JOIN account a ON a.id = t.account_id
           JOIN account me ON me.id = ?1
          WHERE t.external_id = ?2 AND t.account_id <> ?1
            AND (?4 = 1
                 OR ?3 = 1 AND (a.institution_id IS NULL OR me.institution_id IS NULL)
                 OR a.institution_id = me.institution_id)
          ORDER BY t.created_at, t.id LIMIT 1",
    )?;
    let mut rows = stmt.query(params![account_id, external_id, long as i64, global as i64])?;
    Ok(match rows.next()? {
        Some(r) => Some((r.get(0)?, r.get(1)?)),
        None => None,
    })
}

// ---------------------------------------------------------------------------
// Old repeats: noted by hand and imported in the same account
//
// Vaults from before the import learned to adopt hand-noted transactions
// (docs/import-matching.md) may hold both: the "Bakery" the person noted and the bank's
// "PAG*BAKERY" imported later. The pair is found with the import's own rule (`manual_match`,
// same amount only) and reviewed pair by pair; nothing leaves without confirmation. By default
// the noted one stays and adopts the bank data (`adopt_manual`, as the import does) and the
// imported copy goes, taking along what the noted one lacks. When that would lose something
// (two different categories, a transfer link…), the other way round is suggested if it loses
// nothing; otherwise the pair comes unchecked with the reason.

/// Pairs the person said are not the same (`noted_id|imported_id`).
pub const REPEATS_IGNORED_SETTING: &str = "transactions.repeats_ignored";

/// Which of the two stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RepeatKeep {
    Noted,
    Imported,
}

/// What the transaction that stays takes from the one that goes, or would lose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RepeatField {
    Category,
    Splits,
    Tags,
    Attachments,
    /// Links to documents and records (receipt, payslip, loan installment, tax payment…).
    Links,
    Project,
    Member,
    /// The description of the one that goes (kept in the notes).
    Description,
    /// The one that goes is a leg of a transfer or card payment.
    Transfer,
    /// The two have different kinds (an expense and a transfer, an investment…).
    Kind,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RepeatPlan {
    /// Carried over to the one that stays.
    pub carries: Vec<RepeatField>,
    /// Lost: both have a different value. With `links` here the pair cannot be resolved here.
    pub loses: Vec<RepeatField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NotedRepeat {
    /// Noted by hand (no import batch).
    pub noted: TxnView,
    /// The same expense imported from the bank, in the same account.
    pub imported: TxnView,
    /// Keeping the noted one (it adopts the bank data).
    pub keep_noted: RepeatPlan,
    /// Keeping the imported one.
    pub keep_imported: RepeatPlan,
    /// The suggested way: the first of the two that loses nothing.
    pub keep: RepeatKeep,
    /// Checked by default: the suggested way loses nothing.
    pub checked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RepeatChoice {
    pub noted_id: Id,
    pub imported_id: Id,
    pub keep: RepeatKeep,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResolveRepeatsArgs {
    pub pairs: Vec<RepeatChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IgnoreRepeatArgs {
    pub noted_id: Id,
    pub imported_id: Id,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResolveRepeatsResult {
    #[ts(type = "number")]
    pub resolved: i64,
    /// Balance milestones redone without the copy.
    #[ts(type = "number")]
    pub balance_syncs_adjusted: i64,
    /// Imported ids of the pairs left alone (no longer a repeat, or linked on both sides).
    pub skipped: Vec<Id>,
    pub change_set_id: Option<Id>,
}

fn repeat_key(noted: &str, imported: &str) -> String {
    format!("{noted}|{imported}")
}

fn ignored_repeats(conn: &Connection) -> Result<std::collections::BTreeSet<String>> {
    crate::settings::get_or(conn, REPEATS_IGNORED_SETTING, Default::default())
}

/// "Not the same": the pair is not offered again.
pub fn ignore_repeat(conn: &Connection, a: &IgnoreRepeatArgs) -> Result<()> {
    let mut all = ignored_repeats(conn)?;
    all.insert(repeat_key(&a.noted_id, &a.imported_id));
    crate::settings::set(conn, REPEATS_IGNORED_SETTING, &all)
}

/// (noted, imported) pairs, one to one, oldest bank date first; the ignored ones are left out.
pub(crate) fn repeat_pairs(conn: &Connection) -> Result<Vec<(Id, Id)>> {
    // Only imported rows that have a hand-noted transaction of the same amount near them; the
    // import's rule then picks which one (and keeps it one to one).
    let mut stmt = conn.prepare(
        "SELECT i.id, i.account_id, i.date, i.amount, i.description
           FROM txn i
          WHERE i.import_id IS NOT NULL AND i.status <> 'planned' AND i.amount <> 0
            AND i.installment_plan_id IS NULL
            AND i.kind IN ('expense', 'income', 'transfer', 'investment')
            AND EXISTS (
                SELECT 1 FROM txn t
                 WHERE t.account_id = i.account_id AND t.amount = i.amount AND t.id <> i.id
                   AND t.import_id IS NULL AND t.external_id IS NULL AND t.status <> 'planned'
                   AND t.date BETWEEN date(i.date, '-5 days') AND date(i.date, '+3 days'))
          ORDER BY i.date, i.created_at, i.id",
    )?;
    let imported: Vec<(Id, Id, String, i64, String)> = stmt
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let off = ignored_repeats(conn)?;
    let mut taken: std::collections::HashSet<Id> = Default::default();
    let mut out = vec![];
    for (id, account, date, amount, description) in imported {
        // The ignored pairs of this row stay out of the match, so another noted one may fit.
        let mut skip = taken.clone();
        skip.extend(
            off.iter()
                .filter_map(|k| k.strip_suffix(&format!("|{id}")).map(str::to_string)),
        );
        let Some(c) =
            crate::import::manual_match(conn, &account, &date, amount, &description, &skip)?
        else {
            continue;
        };
        if c.amount != amount {
            continue;
        }
        taken.insert(c.id.clone());
        out.push((c.id, id));
    }
    Ok(out)
}

/// What the review and the resolution read of each side.
struct Facts {
    id: Id,
    account_id: Id,
    date: String,
    amount: i64,
    currency: String,
    kind: String,
    description: String,
    notes: Option<String>,
    category_id: Option<Id>,
    project_id: Option<Id>,
    member_id: Option<Id>,
    member_origin: Option<String>,
    transfer_id: Option<Id>,
    statement_id: Option<Id>,
    import_id: Option<Id>,
    external_id: Option<String>,
    fingerprint: Option<String>,
    tags: std::collections::BTreeSet<Id>,
    attachments: i64,
    /// (category, member, amount), sorted.
    splits: Vec<(Option<Id>, Option<Id>, i64)>,
    /// Tables (and columns) with a row pointing at this transaction.
    links: std::collections::BTreeSet<(String, String)>,
}

/// Tables that point at a transaction, other than its own parts (splits, tags, attachments)
/// and the balance adjustment: receipts, payslips, loan installments, tax payments,
/// portfolio operations, goal links… Read from the schema, so a new one is never forgotten.
fn link_columns(conn: &Connection) -> Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT m.name, f.\"from\" FROM sqlite_master m, pragma_foreign_key_list(m.name) f
          WHERE m.type = 'table' AND f.\"table\" = 'txn'
            AND m.name NOT IN ('txn', 'txn_split', 'txn_tag', 'attachment', 'balance_sync')
          ORDER BY m.name, f.\"from\"",
    )?;
    let v = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

fn facts(conn: &Connection, id: &str, links: &[(String, String)]) -> Result<Facts> {
    let mut f = conn.query_row(
        "SELECT id, account_id, date, amount, currency, kind, description, notes, category_id,
                project_id, member_id, member_origin, transfer_id, statement_id, import_id,
                external_id, fingerprint,
                (SELECT count(*) FROM attachment a WHERE a.txn_id = txn.id)
           FROM txn WHERE id = ?1",
        [id],
        |r| {
            Ok(Facts {
                id: r.get(0)?,
                account_id: r.get(1)?,
                date: r.get(2)?,
                amount: r.get(3)?,
                currency: r.get(4)?,
                kind: r.get(5)?,
                description: r.get(6)?,
                notes: r.get(7)?,
                category_id: r.get(8)?,
                project_id: r.get(9)?,
                member_id: r.get(10)?,
                member_origin: r.get(11)?,
                transfer_id: r.get(12)?,
                statement_id: r.get(13)?,
                import_id: r.get(14)?,
                external_id: r.get(15)?,
                fingerprint: r.get(16)?,
                attachments: r.get(17)?,
                tags: Default::default(),
                splits: vec![],
                links: Default::default(),
            })
        },
    )?;
    let mut st = conn.prepare_cached("SELECT tag_id FROM txn_tag WHERE txn_id = ?1")?;
    f.tags = st
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut st = conn.prepare_cached(
        "SELECT category_id, member_id, amount FROM txn_split WHERE txn_id = ?1
          ORDER BY category_id, member_id, amount",
    )?;
    f.splits = st
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (table, col) in links {
        let n: i64 = conn.query_row(
            &format!("SELECT count(*) FROM \"{table}\" WHERE \"{col}\" = ?1"),
            [id],
            |r| r.get(0),
        )?;
        if n > 0 {
            f.links.insert((table.clone(), col.clone()));
        }
    }
    Ok(f)
}

/// What `keep` takes from `gone`, and what would be lost.
fn plan(keep: &Facts, gone: &Facts) -> RepeatPlan {
    use RepeatField::*;
    let mut p = RepeatPlan::default();
    if keep.kind != gone.kind {
        p.loses.push(Kind);
    }
    if gone.transfer_id.is_some() {
        p.loses.push(Transfer);
    }
    // A split transaction has its categories in the parts.
    match (keep.splits.is_empty(), gone.splits.is_empty()) {
        (true, false) if keep.category_id.is_none() => p.carries.push(Splits),
        (true, false) => p.loses.push(Splits),
        (false, false) if keep.splits != gone.splits => p.loses.push(Splits),
        _ => {}
    }
    match (&keep.category_id, &gone.category_id) {
        (_, Some(_)) if !keep.splits.is_empty() && gone.splits.is_empty() => p.loses.push(Category),
        (None, Some(_)) if gone.splits.is_empty() => p.carries.push(Category),
        (Some(a), Some(b)) if a != b => p.loses.push(Category),
        _ => {}
    }
    if !gone.tags.is_subset(&keep.tags) {
        p.carries.push(Tags);
    }
    if gone.attachments > 0 {
        p.carries.push(Attachments);
    }
    if gone.links.iter().any(|l| keep.links.contains(l)) {
        p.loses.push(Links);
    } else if !gone.links.is_empty() {
        p.carries.push(Links);
    }
    match (&keep.project_id, &gone.project_id) {
        (None, Some(_)) => p.carries.push(Project),
        (Some(a), Some(b)) if a != b => p.loses.push(Project),
        _ => {}
    }
    match (&keep.member_id, &gone.member_id) {
        (None, Some(_)) => p.carries.push(Member),
        (Some(a), Some(b)) if a != b && gone.member_origin.as_deref() == Some("manual") => {
            p.loses.push(Member)
        }
        _ => {}
    }
    if crate::import::text::fold(&keep.description) != crate::import::text::fold(&gone.description)
    {
        p.carries.push(Description);
    }
    p.carries.sort();
    p.loses.sort();
    p
}

/// The suggested way and whether it comes checked.
fn suggestion(keep_noted: &RepeatPlan, keep_imported: &RepeatPlan) -> (RepeatKeep, bool) {
    if keep_noted.loses.is_empty() {
        (RepeatKeep::Noted, true)
    } else if keep_imported.loses.is_empty() {
        (RepeatKeep::Imported, true)
    } else {
        (RepeatKeep::Noted, false)
    }
}

/// Old repeats for the review (most recent first).
pub fn noted_repeats(conn: &Connection) -> Result<Vec<NotedRepeat>> {
    let pairs = repeat_pairs(conn)?;
    let ids: Vec<Id> = pairs
        .iter()
        .flat_map(|(n, i)| [n.clone(), i.clone()])
        .collect();
    let views: HashMap<Id, TxnView> = super::views(conn, &ids)?
        .into_iter()
        .map(|v| (v.id.clone(), v))
        .collect();
    let links = link_columns(conn)?;
    let mut out = vec![];
    for (n, i) in pairs {
        let (Some(noted), Some(imported)) = (views.get(&n), views.get(&i)) else {
            continue;
        };
        let (fn_, fi) = (facts(conn, &n, &links)?, facts(conn, &i, &links)?);
        let (keep_noted, keep_imported) = (plan(&fn_, &fi), plan(&fi, &fn_));
        let (keep, checked) = suggestion(&keep_noted, &keep_imported);
        out.push(NotedRepeat {
            noted: noted.clone(),
            imported: imported.clone(),
            keep_noted,
            keep_imported,
            keep,
            checked,
        });
    }
    out.sort_by(|x, y| {
        y.imported
            .date
            .cmp(&x.imported.date)
            .then(x.imported.id.cmp(&y.imported.id))
    });
    Ok(out)
}

/// How many old repeats there are (notice and "To solve").
pub fn repeats_count(conn: &Connection) -> Result<i64> {
    Ok(repeat_pairs(conn)?.len() as i64)
}

/// Both kinds of repeated transactions: copies between accounts and old repeats.
pub fn repeated_count(conn: &Connection) -> Result<i64> {
    Ok(count(conn)? + repeats_count(conn)?)
}

fn join_notes(parts: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let mut all: Vec<String> = vec![];
    for p in parts.into_iter().flatten() {
        for piece in p.split(" · ") {
            let piece = piece.trim();
            if !piece.is_empty() && !all.iter().any(|x| x == piece) {
                all.push(piece.to_string());
            }
        }
    }
    (!all.is_empty()).then(|| all.join(" · "))
}

/// `keep` takes from `gone` what it lacks (the plan's carries): tags, attachments, splits,
/// links and the empty fields. Before `gone` is deleted.
fn carry(tx: &Transaction<'_>, keep: &Facts, gone: &Facts, p: &RepeatPlan) -> Result<()> {
    use RepeatField::*;
    let has = |f: RepeatField| p.carries.contains(&f);
    tx.execute(
        "INSERT OR IGNORE INTO txn_tag (txn_id, tag_id)
         SELECT ?1, tag_id FROM txn_tag WHERE txn_id = ?2",
        params![keep.id, gone.id],
    )?;
    tx.execute(
        "UPDATE attachment SET txn_id = ?1 WHERE txn_id = ?2",
        params![keep.id, gone.id],
    )?;
    if has(Splits) {
        tx.execute(
            "UPDATE txn_split SET txn_id = ?1, updated_at = ?3 WHERE txn_id = ?2",
            params![keep.id, gone.id, crate::time::now_utc()],
        )?;
    }
    if has(Links) {
        for (table, col) in &gone.links {
            tx.execute(
                &format!("UPDATE \"{table}\" SET \"{col}\" = ?1 WHERE \"{col}\" = ?2"),
                params![keep.id, gone.id],
            )?;
        }
    }
    let described = has(Description).then(|| {
        crate::i18n::t_args(
            "nucleo-lancamentos-repetido-nota-descricao",
            &crate::i18n::args(&[("descricao", gone.description.clone().into())]),
        )
    });
    // The bank side's description goes in through the adoption (keeping the noted one).
    let described = described.filter(|_| gone.import_id.is_none());
    let notes = join_notes([keep.notes.clone(), gone.notes.clone(), described]);
    tx.execute(
        "UPDATE txn SET
            category_id = CASE WHEN ?3 THEN coalesce(txn.category_id, c.category_id)
                               ELSE txn.category_id END,
            project_id = coalesce(txn.project_id, c.project_id),
            member_origin = CASE WHEN txn.member_id IS NULL AND c.member_id IS NOT NULL
                                 THEN c.member_origin ELSE txn.member_origin END,
            member_id = coalesce(txn.member_id, c.member_id),
            payee = coalesce(txn.payee, c.payee),
            card_plastic_id = coalesce(txn.card_plastic_id, c.card_plastic_id),
            orig_currency = CASE WHEN txn.orig_amount IS NULL THEN c.orig_currency
                                 ELSE txn.orig_currency END,
            orig_amount = coalesce(txn.orig_amount, c.orig_amount),
            recurrence_id = coalesce(txn.recurrence_id, c.recurrence_id),
            notes = ?4, updated_at = ?5
           FROM (SELECT * FROM txn WHERE id = ?2) AS c
          WHERE txn.id = ?1",
        params![
            keep.id,
            gone.id,
            has(Category),
            notes,
            crate::time::now_utc()
        ],
    )?;
    Ok(())
}

/// Resolves the confirmed pairs (in the caller's change set). Each pair must still be an old
/// repeat; a pair linked on both sides to the same kind of record is left alone. Returns
/// (resolved, balance milestones redone, skipped imported ids).
pub(crate) fn resolve_repeats(
    tx: &Transaction<'_>,
    choices: &[RepeatChoice],
    today: NaiveDate,
) -> Result<(usize, usize, Vec<Id>)> {
    let current: std::collections::HashSet<(Id, Id)> = repeat_pairs(tx)?.into_iter().collect();
    let links = link_columns(tx)?;
    let mut first: BTreeMap<Id, String> = BTreeMap::new();
    let (mut done, mut skipped) = (0, vec![]);
    for c in choices {
        if !current.contains(&(c.noted_id.clone(), c.imported_id.clone())) {
            skipped.push(c.imported_id.clone());
            continue;
        }
        let noted = facts(tx, &c.noted_id, &links)?;
        let imported = facts(tx, &c.imported_id, &links)?;
        let (keep, gone) = match c.keep {
            RepeatKeep::Noted => (&noted, &imported),
            RepeatKeep::Imported => (&imported, &noted),
        };
        let p = plan(keep, gone);
        if p.loses.contains(&RepeatField::Links) {
            skipped.push(c.imported_id.clone());
            continue;
        }
        carry(tx, keep, gone, &p)?;
        detach_leg(tx, &gone.id, today)?;
        super::write::delete_checked(tx, std::slice::from_ref(&gone.id), today, false)?;
        if c.keep == RepeatKeep::Noted {
            // The same adoption as the import: the noted one takes the bank's date, amount,
            // bank id (or the bank fingerprint), batch and statement.
            let mut bank = super::NewTxn::new(
                &imported.account_id,
                &imported.date,
                imported.amount,
                &imported.currency,
                super::TxnKind::parse(&imported.kind)?,
                &imported.description,
            );
            bank.import_id = imported.import_id.clone();
            bank.statement_id = imported.statement_id.clone();
            bank.external_id = imported.external_id.clone().or_else(|| {
                imported
                    .fingerprint
                    .as_deref()
                    .map(|fp| crate::import::adopted_external_id(&imported.account_id, fp))
            });
            if !crate::import::adopt_manual(tx, &noted.id, &bank, &imported.description, today)? {
                return Err(crate::error::Error::conflict(crate::i18n::t(
                    "nucleo-lancamentos-repetido-erro-mudou",
                )));
            }
        }
        let from = noted.date.clone().min(imported.date.clone());
        let e = first
            .entry(noted.account_id.clone())
            .or_insert_with(|| from.clone());
        if from < *e {
            *e = from;
        }
        done += 1;
    }
    let mut syncs = 0;
    for (acc, from) in first {
        syncs += crate::accounts::sync::recompute_from(tx, &acc, &from)?;
    }
    Ok((done, syncs, skipped))
}
