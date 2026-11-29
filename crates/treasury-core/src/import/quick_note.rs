//! Quick notes (docs/inbox.md): a `.txt` file with one expense per line, written on the phone
//! and saved in the Inbox folder (often a cloud-synced one).
//!
//! Each line is `2026-11-29;12,50;padaria` or just `12,50 padaria`, with optional `#tag` and
//! `@account`. A line is an expense unless it starts with `+` (income). A line without a date
//! takes the file's date (its modification time when it reached the Inbox).
//!
//! `import.note_preview` turns each line into a draft with the account and category suggested
//! from history (`transactions::suggest`); `import.note_commit` writes ordinary manual
//! transactions in one change set (no import batch, no bank id), so a bank statement imported
//! later adopts them as "already noted" (docs/import-matching.md). Lines that cannot be read
//! stay visible as unread and keep the item in the Inbox until the person confirms.

use std::collections::BTreeMap;
use std::time::SystemTime;

use base64::Engine as _;
use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::inbox::{self, InboxItem, InboxStatus};
use super::sniff::FileKind;
use crate::api::Ctx;
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::ids::Id;
use crate::time::{fmt_date, plausible_record_date, today_local};

/// A note bigger than this is not a quick note (a log, a book): it is left to the other readers.
const MAX_NOTE_BYTES: usize = 256 * 1024;

/// Where a note comes from: an Inbox item, or a file given directly (the import window).
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuickNoteSource {
    /// The Inbox item (`import.inbox_list`).
    #[serde(default)]
    #[ts(optional)]
    pub inbox_id: Option<Id>,
    /// Without `inbox_id`: the file name and content.
    #[serde(default)]
    #[ts(optional)]
    pub filename: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub content_base64: Option<String>,
    /// The date for lines without one (`YYYY-MM-DD`; default: the file's date, else today).
    #[serde(default)]
    #[ts(optional)]
    pub date: Option<String>,
}

/// A line read as a transaction, ready to be confirmed.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuickNoteDraft {
    /// Line number in the file (1-based).
    #[ts(type = "number")]
    pub line: u32,
    /// The line as written.
    pub text: String,
    pub date: String,
    /// Signed cents: negative for an expense, positive for income (`+` at the start).
    #[ts(type = "number")]
    pub amount: i64,
    pub description: String,
    /// `#tag` words, without the `#`.
    pub tags: Vec<String>,
    /// The `@account` as written, when present.
    pub account_hint: Option<String>,
    /// The account: the `@account` found by name, else the one history suggests.
    pub account_id: Option<Id>,
    pub account_name: Option<String>,
    /// Suggested from history (the same description in the past).
    pub category_id: Option<Id>,
    pub category_path: Option<String>,
    /// Why the account or category is missing or was guessed (`@conta` not found…).
    pub warning: Option<String>,
    /// Already written from this note: the transaction id.
    pub launched: Option<Id>,
}

/// A line that could not be read: shown as is, never dropped.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuickNoteUnread {
    #[ts(type = "number")]
    pub line: u32,
    pub text: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuickNotePreview {
    pub inbox_id: Option<Id>,
    pub filename: String,
    /// The date given to lines without one.
    pub date: String,
    pub drafts: Vec<QuickNoteDraft>,
    pub unread: Vec<QuickNoteUnread>,
}

/// The person's choice for one line (account and category may be changed in the preview).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuickNoteCommitLine {
    #[ts(type = "number")]
    pub line: u32,
    /// Default: the draft's account.
    #[serde(default)]
    #[ts(optional)]
    pub account_id: Option<Id>,
    /// Absent: the suggested category; `null`: no category.
    #[serde(default, deserialize_with = "crate::patch::double")]
    #[ts(optional, type = "string | null")]
    pub category_id: Option<Option<Id>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuickNoteCommitArgs {
    #[serde(flatten)]
    pub source: QuickNoteSource,
    /// The lines to write (one, for "confirm one by one", or all of them).
    pub lines: Vec<QuickNoteCommitLine>,
    /// The person agreed to close the item with unread lines left.
    #[serde(default)]
    #[ts(optional)]
    pub confirm_unread: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuickNoteCommitResult {
    /// The transactions written (in line order).
    pub created: Vec<Id>,
    /// The change set to undo.
    pub change_set_id: Option<Id>,
    /// Drafts still to confirm.
    #[ts(type = "number")]
    pub remaining: u32,
    /// The Inbox item, `imported` once every line is written (and the unread ones confirmed).
    pub item: Option<InboxItem>,
}

/// What the app keeps about a note item (the `setting` table: technical, outside the history):
/// the file's date and the lines already written. A written line counts only while its
/// transaction exists, so undoing the commit brings the line back.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct NoteState {
    date: Option<String>,
    #[serde(default)]
    launched: BTreeMap<u32, Id>,
}

fn state_key(item_id: &str) -> String {
    format!("inbox_note:{item_id}")
}

fn load_state(conn: &Connection, item_id: &str) -> Result<NoteState> {
    Ok(crate::settings::get(conn, &state_key(item_id))?.unwrap_or_default())
}

fn save_state(conn: &Connection, item_id: &str, s: &NoteState) -> Result<()> {
    crate::settings::set(conn, &state_key(item_id), s)
}

/// Keeps the file's date (its modification time, local day) for a note that reached the Inbox.
pub(super) fn remember_file_date(
    conn: &Connection,
    item_id: &str,
    modified: SystemTime,
) -> Result<()> {
    let day = chrono::DateTime::<chrono::Local>::from(modified).date_naive();
    let mut s = load_state(conn, item_id)?;
    s.date = Some(fmt_date(day));
    save_state(conn, item_id, &s)
}

// ---------------------------------------------------------------------------------------------
// Parsing

/// A line read from the note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteLine {
    pub line: u32,
    pub text: String,
    pub date: NaiveDate,
    pub amount: i64,
    pub description: String,
    pub tags: Vec<String>,
    pub account: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub lines: Vec<NoteLine>,
    pub unread: Vec<QuickNoteUnread>,
}

/// Reads a note. `default_date` goes to lines without a date (and gives the year to `29/11`).
pub fn parse(text: &str, default_date: NaiveDate, today: NaiveDate) -> Parsed {
    let mut out = Parsed::default();
    for (i, raw) in text.lines().enumerate() {
        let line = i as u32 + 1;
        let trimmed = raw.trim().trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            continue;
        }
        match parse_line(trimmed, default_date, today) {
            Ok(mut l) => {
                l.line = line;
                out.lines.push(l);
            }
            Err(reason) => out.unread.push(QuickNoteUnread {
                line,
                text: trimmed.to_string(),
                reason,
            }),
        }
    }
    out
}

/// `YYYY-MM-DD`, `DD/MM/YYYY`, `DD/MM/YY` or `DD/MM` (the year of `base`).
fn parse_day(s: &str, base: NaiveDate) -> Option<NaiveDate> {
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }
    let parts: Vec<&str> = s.split('/').collect();
    if !(2..=3).contains(&parts.len())
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 4 && p.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let day: u32 = parts[0].parse().ok()?;
    let month: u32 = parts[1].parse().ok()?;
    let year: i32 = match parts.get(2) {
        None => base.year(),
        Some(y) if y.len() == 2 => 2000 + y.parse::<i32>().ok()?,
        Some(y) if y.len() == 4 => y.parse().ok()?,
        Some(_) => return None,
    };
    NaiveDate::from_ymd_opt(year, month, day)
}

/// Does the token look like a date (so a bad date is reported, not read as text)?
fn date_like(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 10 && b[4] == b'-' && b[7] == b'-')
        || (s.contains('/') && s.chars().all(|c| c.is_ascii_digit() || c == '/'))
}

/// An amount token: digits with comma or dot decimals, optionally after a currency symbol.
/// Returns the absolute value in cents and whether it carried a `+` (income).
fn parse_money(s: &str) -> Option<(i64, bool)> {
    let s = s
        .trim()
        .trim_start_matches(['€', '£'])
        .trim_end_matches(['€', '£']);
    if !s.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let v = crate::money::parse_amount(s, "BRL").ok()?;
    Some((v.abs(), s.starts_with('+')))
}

fn parse_line(
    s: &str,
    default_date: NaiveDate,
    today: NaiveDate,
) -> std::result::Result<NoteLine, String> {
    let mut rest = s;
    let mut income = false;
    if let Some(r) = rest.strip_prefix('+') {
        income = true;
        rest = r.trim_start();
    }
    // A currency symbol separated from the number ("R$ 12,50") is glued to it.
    let glued = ["R$", "US$", "$", "€", "£"]
        .iter()
        .fold(rest.to_string(), |acc, sym| {
            acc.replace(&format!("{sym} "), sym)
        });
    let mut date: Option<NaiveDate> = None;
    let mut amount: Option<(i64, bool)> = None;
    let mut words: Vec<String> = vec![];
    let bad_date = |d: &str| {
        t_args(
            "nucleo-caixa-nota-data-invalida",
            &args(&[("data", d.to_string().into())]),
        )
    };
    if glued.contains(';') || glued.contains('\t') {
        let mut parts: Vec<&str> = glued.split([';', '\t']).map(str::trim).collect();
        if let Some(first) = parts.first().copied()
            && date_like(first)
        {
            date = Some(parse_day(first, default_date).ok_or_else(|| bad_date(first))?);
            parts.remove(0);
        }
        if let Some(first) = parts.first().copied() {
            amount = parse_money(first);
            if amount.is_some() {
                parts.remove(0);
            }
        }
        words = parts
            .iter()
            .flat_map(|p| p.split_whitespace())
            .map(str::to_string)
            .collect();
        if amount.is_none() {
            // `padaria;12,50`: the amount last.
            if let Some(last) = words.last()
                && let Some(m) = parse_money(last)
            {
                amount = Some(m);
                words.pop();
            }
        }
    } else {
        let mut tokens: Vec<&str> = glued.split_whitespace().collect();
        if tokens.len() > 1 && date_like(tokens[0]) {
            date = Some(parse_day(tokens[0], default_date).ok_or_else(|| bad_date(tokens[0]))?);
            tokens.remove(0);
        }
        if let Some(first) = tokens.first()
            && let Some(m) = parse_money(first)
        {
            amount = Some(m);
            tokens.remove(0);
        } else if tokens.len() > 1
            && let Some(m) = tokens.last().and_then(|l| parse_money(l))
        {
            // `padaria 12,50`: the amount last.
            amount = Some(m);
            tokens.pop();
        }
        words = tokens.into_iter().map(str::to_string).collect();
    }
    let Some((cents, plus)) = amount else {
        return Err(t("nucleo-caixa-nota-sem-valor"));
    };
    if cents == 0 {
        return Err(t("nucleo-caixa-nota-valor-zero"));
    }
    let mut tags = vec![];
    let mut account = None;
    let mut desc = vec![];
    for w in words {
        if let Some(tag) = w.strip_prefix('#').filter(|x| !x.is_empty()) {
            if !tags.iter().any(|t: &String| t.eq_ignore_ascii_case(tag)) {
                tags.push(tag.to_string());
            }
        } else if let Some(acc) = w.strip_prefix('@').filter(|x| !x.is_empty()) {
            account = Some(acc.to_string());
        } else {
            desc.push(w);
        }
    }
    let description = desc.join(" ");
    if description.is_empty() {
        return Err(t("nucleo-caixa-nota-sem-descricao"));
    }
    let date = date.unwrap_or(default_date);
    if !plausible_record_date(date, today) {
        return Err(bad_date(&fmt_date(date)));
    }
    Ok(NoteLine {
        line: 0,
        text: s.to_string(),
        date,
        amount: if income || plus { cents } else { -cents },
        description,
        tags,
        account,
    })
}

/// The file as text (UTF-8, or the legacy encodings the import already reads).
fn note_text(bytes: &[u8]) -> Option<String> {
    if bytes.len() > MAX_NOTE_BYTES || bytes.contains(&0) {
        return None;
    }
    Some(super::text::decode_auto(bytes, None).text)
}

/// Is this file a quick note? A `.txt` whose readable lines are at least half of the written
/// ones (a shopping list without amounts is not). Returns how many lines were read.
pub fn sniff_note(filename: &str, bytes: &[u8]) -> Option<usize> {
    if !filename.to_lowercase().ends_with(".txt") {
        return None;
    }
    let text = note_text(bytes)?;
    let today = today_local();
    let p = parse(&text, today, today);
    let read = p.lines.len();
    (read > 0 && read >= p.unread.len()).then_some(read)
}

// ---------------------------------------------------------------------------------------------
// Preview and commit

struct Loaded {
    item: Option<InboxItem>,
    filename: String,
    text: String,
    date: NaiveDate,
}

fn load(conn: &Connection, s: &QuickNoteSource) -> Result<Loaded> {
    let today = today_local();
    let given = match s.date.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => Some(crate::time::parse_record_date(d)?),
        None => None,
    };
    let (item, filename, bytes) = match &s.inbox_id {
        Some(id) => {
            let item = inbox::get(conn, id)?;
            if item.detected_kind != FileKind::QuickNote {
                return Err(Error::invalid(t("nucleo-caixa-nota-nao-e-nota")));
            }
            let bytes: Vec<u8> =
                conn.query_row("SELECT content FROM inbox_item WHERE id = ?1", [id], |r| {
                    r.get(0)
                })?;
            let name = item.filename.clone();
            (Some(item), name, bytes)
        }
        None => {
            let (Some(name), Some(b64)) = (&s.filename, &s.content_base64) else {
                return Err(Error::invalid(t("nucleo-caixa-nota-sem-arquivo")));
            };
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map_err(|_| Error::invalid(t("nucleo-importacao-erro-base64-curto")))?;
            (None, name.clone(), bytes)
        }
    };
    let text =
        note_text(&bytes).ok_or_else(|| Error::invalid(t("nucleo-caixa-nota-nao-e-nota")))?;
    let date = match (given, &item) {
        (Some(d), _) => d,
        (None, Some(i)) => load_state(conn, &i.id)?
            .date
            .and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok())
            .or_else(|| {
                chrono::DateTime::parse_from_rfc3339(&i.created_at)
                    .ok()
                    .map(|d| d.with_timezone(&chrono::Local).date_naive())
            })
            .unwrap_or(today),
        (None, None) => today,
    };
    Ok(Loaded {
        item,
        filename,
        text,
        date,
    })
}

struct AccountRow {
    id: Id,
    name: String,
    key: String,
}

fn active_accounts(conn: &Connection) -> Result<Vec<AccountRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, name FROM account WHERE archived = 0 ORDER BY created_at, id",
    )?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| AccountRow {
            key: super::text::fold(&name).replace(' ', ""),
            id,
            name,
        })
        .collect())
}

/// `@account` by name, ignoring case, accents, spaces and punctuation (`@contacorrente`,
/// `@Conta-Corrente`); else the only active account whose name starts with it (`@nubank` for
/// "Nubank Conta").
fn find_account<'a>(accounts: &'a [AccountRow], hint: &str) -> Option<&'a AccountRow> {
    let key = super::text::fold(hint).replace(' ', "");
    if key.is_empty() {
        return None;
    }
    if let Some(a) = accounts.iter().find(|a| a.key == key) {
        return Some(a);
    }
    let mut starts = accounts.iter().filter(|a| a.key.starts_with(&key));
    match (starts.next(), starts.next()) {
        (Some(a), None) => Some(a),
        _ => None,
    }
}

fn txn_exists(conn: &Connection, id: &str) -> Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM txn WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

fn build(conn: &Connection, l: &Loaded) -> Result<QuickNotePreview> {
    let today = today_local();
    let parsed = parse(&l.text, l.date, today);
    let accounts = active_accounts(conn)?;
    let launched = match &l.item {
        Some(i) => load_state(conn, &i.id)?.launched,
        None => BTreeMap::new(),
    };
    let mut drafts = vec![];
    for n in parsed.lines {
        let kind = if n.amount < 0 { "expense" } else { "income" };
        let mut warning = None;
        let explicit = match &n.account {
            Some(h) => {
                let found = find_account(&accounts, h);
                if found.is_none() {
                    warning = Some(t_args(
                        "nucleo-caixa-nota-conta-nao-encontrada",
                        &args(&[("conta", h.clone().into())]),
                    ));
                }
                found
            }
            None => None,
        };
        let suggestion = crate::transactions::suggest::suggest(
            conn,
            &crate::transactions::suggest::TxnSuggestArgs {
                text: n.description.clone(),
                account_id: explicit.map(|a| a.id.clone()),
                kind: Some(kind.into()),
                limit: Some(1),
            },
        )?
        .into_iter()
        .find(|s| s.kind == kind);
        let account = explicit.or_else(|| {
            suggestion
                .as_ref()
                .and_then(|s| accounts.iter().find(|a| a.id == s.account_id))
        });
        let launched = match launched.get(&n.line) {
            Some(id) if txn_exists(conn, id)? => Some(id.clone()),
            _ => None,
        };
        drafts.push(QuickNoteDraft {
            line: n.line,
            text: n.text,
            date: fmt_date(n.date),
            amount: n.amount,
            description: n.description,
            tags: n.tags,
            account_hint: n.account,
            account_id: account.map(|a| a.id.clone()),
            account_name: account.map(|a| a.name.clone()),
            category_id: suggestion.as_ref().and_then(|s| s.category_id.clone()),
            category_path: suggestion.and_then(|s| s.category_path),
            warning,
            launched,
        });
    }
    Ok(QuickNotePreview {
        inbox_id: l.item.as_ref().map(|i| i.id.clone()),
        filename: l.filename.clone(),
        date: fmt_date(l.date),
        drafts,
        unread: parsed.unread,
    })
}

/// `import.note_preview`: the drafts and the unread lines (nothing is written).
pub fn preview(conn: &Connection, s: &QuickNoteSource) -> Result<QuickNotePreview> {
    build(conn, &load(conn, s)?)
}

/// `import.note_commit`: writes the chosen lines as manual transactions in one change set.
pub fn commit(ctx: &mut Ctx<'_>, a: &QuickNoteCommitArgs) -> Result<QuickNoteCommitResult> {
    let today = today_local();
    let loaded = load(ctx.conn(), &a.source)?;
    let prev = build(ctx.conn(), &loaded)?;
    let mut inputs: Vec<(u32, crate::transactions::TxnInput)> = vec![];
    for c in &a.lines {
        let d = prev
            .drafts
            .iter()
            .find(|d| d.line == c.line)
            .ok_or_else(|| {
                Error::invalid(t_args(
                    "nucleo-caixa-nota-linha-nao-lida",
                    &args(&[("linha", c.line.to_string().into())]),
                ))
            })?;
        // Already written (a double click, two windows): not written again.
        if d.launched.is_some() || inputs.iter().any(|(l, _)| *l == c.line) {
            continue;
        }
        let account_id = c
            .account_id
            .clone()
            .filter(|x| !x.trim().is_empty())
            .or_else(|| d.account_id.clone())
            .ok_or_else(|| {
                Error::invalid(t_args(
                    "nucleo-caixa-nota-sem-conta",
                    &args(&[("linha", c.line.to_string().into())]),
                ))
            })?;
        let category_id = match &c.category_id {
            Some(v) => v.clone(),
            None => d.category_id.clone(),
        };
        inputs.push((
            d.line,
            crate::transactions::TxnInput {
                account_id,
                date: d.date.clone(),
                amount: d.amount,
                kind: None,
                status: None,
                description: d.description.clone(),
                payee: None,
                notes: None,
                category_id,
                member_id: None,
                splits: None,
                tags: (!d.tags.is_empty()).then(|| d.tags.clone()),
                project_id: None,
                card_plastic_id: None,
                orig_amount: None,
                orig_currency: None,
            },
        ));
    }
    let mut created = vec![];
    let mut change_set_id = None;
    if !inputs.is_empty() {
        let reason = t_args(
            "nucleo-caixa-nota-historico",
            &args(&[
                ("n", inputs.len().into()),
                ("arquivo", loaded.filename.clone().into()),
            ]),
        );
        let item_id = loaded.item.as_ref().map(|i| i.id.clone());
        let rec = ctx.write(&reason, |tx| {
            let mut ids = vec![];
            for (_, input) in &inputs {
                ids.push(crate::transactions::create(tx, input, today)?);
            }
            crate::debt::link_category_payments(tx, &ids)?;
            if let Some(item) = &item_id {
                let mut st = load_state(tx, item)?;
                for ((line, _), id) in inputs.iter().zip(&ids) {
                    st.launched.insert(*line, id.clone());
                }
                save_state(tx, item, &st)?;
            }
            Ok(ids)
        })?;
        created = rec.value;
        change_set_id = rec.change_set_id;
    }
    let after = build(ctx.conn(), &loaded)?;
    let remaining = after.drafts.iter().filter(|d| d.launched.is_none()).count() as u32;
    let mut item = loaded.item.clone();
    if let Some(i) = &loaded.item
        && remaining == 0
        && (after.unread.is_empty() || a.confirm_unread.unwrap_or(false))
        && i.status == InboxStatus::Pending
    {
        item = Some(inbox::set_status(ctx.conn(), &i.id, InboxStatus::Imported)?);
    }
    Ok(QuickNoteCommitResult {
        created,
        change_set_id,
        remaining,
        item,
    })
}

#[cfg(test)]
#[path = "quick_note_tests.rs"]
mod tests;
