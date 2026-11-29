//! Bringing the history from another app (docs/migration-from-another-app.md): a CSV or
//! spreadsheet with several accounts and categories becomes, in one change set, the
//! accounts, categories and transactions of the vault.
//!
//! The steps are commands: `import.migrate_detect` (the columns, recognised by their header in
//! Portuguese, English or Spanish), `import.migrate_plan` (each account and category of the
//! file, matched to the vault), `import.migrate_preview` (per account: new, already in the
//! vault, errors; the transfers between two accounts of the file) and `import.migrate_commit`.
//!
//! Recognition is by the format of the columns only: no list of other apps.
//!
//! Underneath, the rows are split per account and go through the statement import
//! (`build_rows`: duplicates, "already noted", planned, possible duplicates, rules, history).
//! The category from the file wins over rules and history; they only fill what came empty.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use rusqlite::{Connection, Transaction};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::b3::sheet::{self, Cell};
use super::csv_file::{self, CsvRow};
use super::engine::{
    self, BACKUP_THRESHOLD, Parsed, PendingRow, RawRow, StoredPreview, build_rows, counts,
    decode_base64, sha256_hex,
};
use super::text::{self, fold};
use super::{
    CsvMapping, ImportCommitArgs, ImportFormat, ImportRowError, PreviewCounts, PreviewRow,
    RowStatus,
};
use crate::accounts::AccountKind;
use crate::api::Ctx;
use crate::backup::BackupKind;
use crate::categories::CategoryKind;
use crate::changes::Author;
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::ids::{Id, new_id};
use crate::time::fmt_date;
use crate::transactions::TxnKind;

/// Rows of each account shown in the preview (the counts cover all of them).
const PREVIEW_ROWS: usize = 100;
/// Migration previews kept in the session.
const MAX_STORED: usize = 2;
const SCRATCH_KEY: &str = "import.migrate";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MigrateFormat {
    Csv,
    /// A spreadsheet (.xlsx, .xls, .ods): its largest sheet.
    Xlsx,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateDetectArgs {
    pub filename: String,
    pub content_base64: String,
    #[serde(default)]
    #[ts(optional)]
    pub encoding: Option<String>,
    /// The family's country (filled by the core): decides dates and the decimal comma when the
    /// file does not.
    #[serde(default)]
    #[ts(skip)]
    pub country: Option<String>,
}

/// The file read and its columns recognised (`import.migrate_detect`).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateDetect {
    pub format: MigrateFormat,
    pub encoding: String,
    /// Spreadsheet: the sheet read.
    pub sheet: Option<String>,
    pub headers: Vec<String>,
    /// Up to 10 rows.
    pub sample_rows: Vec<Vec<String>>,
    #[ts(type = "number")]
    pub row_count: u32,
    /// The columns recognised by their header; the person adjusts them.
    pub mapping: CsvMapping,
    /// Date, amount and description were recognised (otherwise `mapping` is only a start).
    pub recognized: bool,
}

/// The file and its columns, the same in every step after `migrate_detect`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateSourceArgs {
    pub filename: String,
    pub content_base64: String,
    pub mapping: CsvMapping,
}

/// One account name of the file.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigratePlanAccount {
    /// As written in the file; empty when the file has no account column (or the cell is
    /// empty).
    pub name: String,
    #[ts(type = "number")]
    pub rows: u32,
    /// Sum of the amounts, in the family's currency.
    #[ts(type = "number")]
    pub total: i64,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    /// The vault's account with the same name (ignoring case and accents).
    pub account_id: Option<Id>,
    /// Kind suggested for a new account, from the name.
    pub kind: AccountKind,
}

/// One category of the file (`Parent > Child`, or the category and subcategory columns).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigratePlanCategory {
    /// Identifies the category in the choices: `Parent > Child` or `Name`.
    pub key: String,
    pub parent: Option<String>,
    pub name: String,
    /// From the sign of most of its rows.
    pub kind: CategoryKind,
    #[ts(type = "number")]
    pub rows: u32,
    #[ts(type = "number")]
    pub total: i64,
    /// The vault's category with the same name, parent and kind.
    pub category_id: Option<Id>,
}

/// What the file has (`import.migrate_plan`).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigratePlan {
    #[ts(type = "number")]
    pub row_count: u32,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    /// The family's currency (`total` of accounts and categories).
    pub currency: String,
    pub accounts: Vec<MigratePlanAccount>,
    pub categories: Vec<MigratePlanCategory>,
    /// Members named in the file that are not in the family (those rows keep the member of
    /// the account).
    pub unknown_members: Vec<String>,
    /// Rows that could not be read (first 50).
    pub errors: Vec<ImportRowError>,
    #[ts(type = "number")]
    pub error_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "action", rename_all = "snake_case")]
#[ts(export)]
pub enum MigrateAccountAction {
    /// Use an account of the vault.
    Existing { account_id: Id },
    /// Create the account (credit cards also need the closing and due days).
    Create {
        name: String,
        kind: AccountKind,
        #[serde(default)]
        #[ts(optional)]
        currency: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        closing_day: Option<u32>,
        #[serde(default)]
        #[ts(optional)]
        due_day: Option<u32>,
    },
    /// Leave the account's rows out.
    Skip,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateAccountChoice {
    /// The name in the file (`MigratePlanAccount.name`).
    pub name: String,
    pub action: MigrateAccountAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "action", rename_all = "snake_case")]
#[ts(export)]
pub enum MigrateCategoryAction {
    /// "Use this one".
    Existing { category_id: Id },
    /// Create it (and its parent, when the vault does not have it).
    Create,
    /// Leave the rows uncategorised (rules and history do not fill them either).
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateCategoryChoice {
    /// `MigratePlanCategory.key`.
    pub key: String,
    pub action: MigrateCategoryAction,
}

/// The person's answers. An account left out uses the vault's account with the same name
/// (an error when there is none); a category left out uses the matched one, or is created.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateChoices {
    #[serde(default)]
    pub accounts: Vec<MigrateAccountChoice>,
    #[serde(default)]
    pub categories: Vec<MigrateCategoryChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigratePlanArgs {
    pub source: MigrateSourceArgs,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigratePreviewArgs {
    pub source: MigrateSourceArgs,
    #[serde(default)]
    pub choices: MigrateChoices,
}

/// One account in the preview.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigratePreviewAccount {
    /// The name in the file.
    pub name: String,
    /// `null` = created on commit.
    pub account_id: Option<Id>,
    /// The vault's account name, or the name of the account to create.
    pub account_name: String,
    pub currency: String,
    pub counts: PreviewCounts,
    /// The first rows (`counts` covers them all).
    pub rows: Vec<PreviewRow>,
    pub errors: Vec<ImportRowError>,
    pub first_date: Option<String>,
}

/// Two rows of the file that are the two legs of one transfer: same day, opposite amounts,
/// two accounts (and kind "transfer", when the file has the kind column).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateTransfer {
    /// Identifies the pair in `MigrateCommitArgs.skip_transfers`.
    #[ts(type = "number")]
    pub index: u32,
    pub date: String,
    /// Positive, in the family's currency.
    #[ts(type = "number")]
    pub amount: i64,
    pub from_account: String,
    pub to_account: String,
    pub from_description: String,
    pub to_description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigratePreview {
    /// Identifies the preview in `import.migrate_commit`.
    pub token: String,
    pub filename: String,
    pub accounts: Vec<MigratePreviewAccount>,
    pub transfers: Vec<MigrateTransfer>,
    pub counts: PreviewCounts,
    #[ts(type = "number")]
    pub accounts_to_create: u32,
    #[ts(type = "number")]
    pub categories_to_create: u32,
    /// The same file was brought before: what is already in the vault shows as duplicate.
    pub already_imported: bool,
    /// A backup is made before writing (a large import).
    pub backup: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateCommitArgs {
    pub token: String,
    /// Write the possible duplicates too (default: no).
    #[serde(default)]
    #[ts(optional)]
    pub include_possible_duplicates: Option<bool>,
    /// Transfer pairs not to link (`MigrateTransfer.index`).
    #[serde(default)]
    #[ts(optional, type = "number[]")]
    pub skip_transfers: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateResultAccount {
    pub name: String,
    pub account_id: Id,
    pub account_name: String,
    pub currency: String,
    pub created: bool,
    #[ts(type = "number")]
    pub inserted: u32,
    /// The first date written to the account (where the balance check puts the opening
    /// adjustment).
    pub first_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MigrateResult {
    /// Undoing the migration = `changes.undo` of this set (accounts and categories included).
    pub change_set_id: Option<Id>,
    pub backup_id: Option<Id>,
    #[ts(type = "number")]
    pub inserted: u32,
    #[ts(type = "number")]
    pub skipped: u32,
    #[ts(type = "number")]
    pub manual_matched: u32,
    #[ts(type = "number")]
    pub planned_settled: u32,
    #[ts(type = "number")]
    pub transfers_linked: u32,
    #[ts(type = "number")]
    pub accounts_created: u32,
    #[ts(type = "number")]
    pub categories_created: u32,
    pub accounts: Vec<MigrateResultAccount>,
}

// ---------------------------------------------------------------------------
// The file as text

/// The file as delimited text: a CSV as it is; a spreadsheet's largest sheet as tab-separated
/// text (dates ISO, numbers with a decimal point), so both take the same path.
struct Loaded {
    format: MigrateFormat,
    text: String,
    encoding: String,
    sheet: Option<String>,
}

fn is_spreadsheet(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"\xD0\xCF\x11\xE0")
}

fn load(filename: &str, content_base64: &str, encoding: Option<&str>) -> Result<Loaded> {
    let bytes = decode_base64(content_base64)?;
    if !is_spreadsheet(&bytes) {
        let dec = text::decode(&bytes, encoding, None)?;
        return Ok(Loaded {
            format: MigrateFormat::Csv,
            text: dec.text,
            encoding: dec.encoding,
            sheet: None,
        });
    }
    let wb = sheet::read(&bytes, filename)?;
    let Some(table) = wb.tables.into_iter().max_by_key(|t| t.rows.len()) else {
        return Err(Error::invalid(t(
            "nucleo-importacao-erro-nenhum-lancamento",
        )));
    };
    let mut w = csv::WriterBuilder::new()
        .delimiter(b'\t')
        .flexible(true)
        .from_writer(vec![]);
    for row in &table.rows {
        let cells: Vec<String> = row
            .cells
            .iter()
            .map(|c| match c {
                Cell::Date(d) => fmt_date(*d),
                other => other.text(),
            })
            .collect();
        w.write_record(&cells)
            .map_err(|e| Error::invalid(format!("{filename}: {e}")))?;
    }
    let bytes = w
        .into_inner()
        .map_err(|e| Error::invalid(format!("{filename}: {e}")))?;
    Ok(Loaded {
        format: MigrateFormat::Xlsx,
        text: String::from_utf8_lossy(&bytes).into_owned(),
        encoding: "utf-8".into(),
        sheet: Some(table.name),
    })
}

// ---------------------------------------------------------------------------
// Column recognition

/// Header words of the optional columns, folded (no accents, lower case), in Portuguese,
/// English and Spanish.
const ACCOUNT_WORDS: &[&str] = &[
    "conta",
    "contas",
    "account",
    "accounts",
    "cuenta",
    "cuentas",
    "carteira",
    "wallet",
    "billetera",
    "banco",
    "bank",
];
const SUBCATEGORY_WORDS: &[&str] = &["subcategoria", "subcategory", "subcategorias"];
const CATEGORY_WORDS: &[&str] = &["categoria", "category", "categorias", "categories"];
const TAGS_WORDS: &[&str] = &[
    "tags",
    "tag",
    "etiquetas",
    "etiqueta",
    "marcadores",
    "labels",
    "label",
];
const NOTES_WORDS: &[&str] = &[
    "notas",
    "nota",
    "notes",
    "note",
    "observacao",
    "observacoes",
    "obs",
    "comentario",
    "comentarios",
    "comments",
    "comment",
    "observaciones",
];
const KIND_WORDS: &[&str] = &["tipo", "type", "kind", "natureza", "naturaleza"];
const MEMBER_WORDS: &[&str] = &[
    "membro",
    "member",
    "miembro",
    "pessoa",
    "person",
    "persona",
    "titular",
    "responsavel",
    "responsable",
];

/// Position of the first header made of one of `words` (the whole header or one of its
/// words), skipping the columns already used.
fn find_header(headers: &[String], words: &[&str], taken: &HashSet<usize>) -> Option<usize> {
    headers.iter().enumerate().position(|(i, h)| {
        let h = fold(h);
        !taken.contains(&i)
            && words
                .iter()
                .any(|w| h == *w || h.split(' ').any(|p| p == *w))
    })
}

/// Columns the base mapping uses (as indexes).
fn used_columns(m: &CsvMapping) -> HashSet<usize> {
    [
        Some(&m.date_column),
        m.amount_column.as_ref(),
        m.debit_column.as_ref(),
        m.credit_column.as_ref(),
        Some(&m.description_column),
        m.payee_column.as_ref(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|c| c.parse::<usize>().ok())
    .collect()
}

/// The optional columns recognised by their header, added to `m`.
fn detect_extra(headers: &[String], m: &mut CsvMapping) {
    let mut taken = used_columns(m);
    let mut pick = |words: &[&str]| -> Option<String> {
        let i = find_header(headers, words, &taken)?;
        taken.insert(i);
        Some(i.to_string())
    };
    // The subcategory before the category: "Sub categoria" also has the word "categoria".
    m.subcategory_column = pick(SUBCATEGORY_WORDS);
    m.category_column = pick(CATEGORY_WORDS);
    m.account_column = pick(ACCOUNT_WORDS);
    m.tags_column = pick(TAGS_WORDS);
    m.notes_column = pick(NOTES_WORDS);
    m.kind_column = pick(KIND_WORDS);
    m.member_column = pick(MEMBER_WORDS);
}

/// `import.migrate_detect`: the file, a sample and the columns recognised.
pub fn detect(args: &MigrateDetectArgs) -> Result<MigrateDetect> {
    let loaded = load(
        &args.filename,
        &args.content_base64,
        args.encoding.as_deref(),
    )?;
    let delim = csv_file::detect_delimiter(&loaded.text);
    let layout = csv_file::detect_layout(&loaded.text, delim)?;
    let body = csv_file::skip_lines(&loaded.text, layout.skip_rows);
    let recs = csv_file::read_records(body, delim)?;
    let data = if layout.has_header {
        &recs[recs.len().min(1)..]
    } else {
        &recs[..]
    };
    let country = args.country.as_deref().unwrap_or("BR");
    let headers = if layout.has_header {
        layout.headers.clone()
    } else {
        vec![]
    };
    let rows: Vec<Vec<String>> = data.iter().take(200).map(|r| r.cells.clone()).collect();
    let guessed = csv_file::guess_mapping(
        &headers,
        &rows,
        country == "US",
        !csv_file::DOT_DECIMAL_COUNTRIES.contains(&country),
    );
    let recognized = guessed.is_some();
    let mut mapping = guessed.unwrap_or_else(|| CsvMapping {
        has_header: layout.has_header,
        date_column: "0".into(),
        date_format: "%d/%m/%Y|%Y-%m-%d".into(),
        amount_column: Some("2".into()),
        description_column: "1".into(),
        decimal_comma: !csv_file::DOT_DECIMAL_COUNTRIES.contains(&country),
        ..Default::default()
    });
    detect_extra(&headers, &mut mapping);
    mapping.delimiter = Some(csv_file::delimiter_str(delim));
    mapping.skip_rows = Some(layout.skip_rows);
    mapping.has_header = layout.has_header;
    mapping.encoding = (loaded.format == MigrateFormat::Csv).then(|| loaded.encoding.clone());
    Ok(MigrateDetect {
        format: loaded.format,
        encoding: loaded.encoding,
        sheet: loaded.sheet,
        headers: layout.headers,
        sample_rows: data.iter().take(10).map(|r| r.cells.clone()).collect(),
        row_count: data.len() as u32,
        mapping,
        recognized,
    })
}

// ---------------------------------------------------------------------------
// Rows of the file

/// The kind written in the kind column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileKind {
    Income,
    Expense,
    Transfer,
}

fn file_kind(cell: &str) -> Option<FileKind> {
    let k = fold(cell);
    let first = k.split(' ').next().unwrap_or("");
    const INCOME: &[&str] = &[
        "receita",
        "receitas",
        "entrada",
        "entradas",
        "credito",
        "renda",
        "rendimento",
        "income",
        "credit",
        "deposit",
        "revenue",
        "ingreso",
        "ingresos",
        "abono",
    ];
    const EXPENSE: &[&str] = &[
        "despesa",
        "despesas",
        "gasto",
        "gastos",
        "saida",
        "saidas",
        "debito",
        "pagamento",
        "expense",
        "expenses",
        "debit",
        "withdrawal",
        "payment",
        "egreso",
        "egresos",
        "cargo",
    ];
    const TRANSFER: &[&str] = &[
        "transferencia",
        "transferencias",
        "transfer",
        "transfers",
        "traspaso",
        "traspasos",
    ];
    if TRANSFER.contains(&first) {
        Some(FileKind::Transfer)
    } else if INCOME.contains(&first) {
        Some(FileKind::Income)
    } else if EXPENSE.contains(&first) {
        Some(FileKind::Expense)
    } else {
        None
    }
}

/// The category path of a row: `Parent > Child` in the category cell, or the category and
/// subcategory columns. `None` = no category in the file.
fn category_path(r: &CsvRow) -> Option<(Option<String>, String)> {
    let mut parts: Vec<String> = r
        .extra
        .category
        .as_deref()
        .unwrap_or("")
        .split(['>', '›'])
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .collect();
    if let Some(sub) = r.extra.subcategory.as_deref() {
        let sub = sub.split_whitespace().collect::<Vec<_>>().join(" ");
        if !sub.is_empty() {
            parts.push(sub);
        }
    }
    match parts.len() {
        0 => None,
        1 => Some((None, parts.remove(0))),
        _ => {
            let parent = parts.remove(0);
            Some((Some(parent), parts.join(" - ")))
        }
    }
}

/// The key of a category path: what the choices and the matching use.
fn path_key(parent: Option<&str>, name: &str) -> String {
    match parent {
        Some(p) => format!("{p} > {name}"),
        None => name.to_string(),
    }
}

fn folded_key(parent: Option<&str>, name: &str) -> String {
    match parent {
        Some(p) => format!("{}>{}", fold(p), fold(name)),
        None => fold(name),
    }
}

/// One row of the file, ready to go to its account.
#[derive(Debug, Clone)]
struct MRow {
    /// Position in the file (the transfer pairs use it).
    index: u32,
    account: String,
    raw: RawRow,
    /// `folded_key` of the category path.
    category: Option<String>,
    tags: Vec<String>,
    member: Option<String>,
    kind: Option<FileKind>,
}

/// Reads the file with the mapping, with amounts in `currency`'s minor unit. A kind column
/// that says expense on a positive amount (or income on a negative one) fixes the sign.
fn read_rows(text: &str, mapping: &CsvMapping, currency: &str) -> Result<Vec<MRow>> {
    let parsed = csv_file::parse(text, mapping, currency)?;
    Ok(parsed
        .rows
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let kind = r.extra.kind.as_deref().and_then(file_kind);
            let amount = match (r.amount, kind) {
                (Some(a), Some(FileKind::Expense)) if a > 0 => Some(-a),
                (Some(a), Some(FileKind::Income)) if a < 0 => Some(-a),
                (a, _) => a,
            };
            let category = category_path(&r).map(|(p, n)| folded_key(p.as_deref(), &n));
            let tags = r
                .extra
                .tags
                .as_deref()
                .unwrap_or("")
                .split([',', ';', '|'])
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect();
            MRow {
                index: i as u32,
                account: r
                    .extra
                    .account
                    .clone()
                    .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
                    .unwrap_or_default(),
                category,
                tags,
                member: r.extra.member.clone(),
                kind,
                raw: RawRow {
                    line: Some(r.line),
                    date: r.date.map(fmt_date),
                    amount,
                    description: r.description,
                    payee: r.payee,
                    notes: r.extra.notes,
                    external_id: r.external_id,
                    error: r.error,
                    ..Default::default()
                },
            }
        })
        .collect())
}

fn guess_kind(name: &str) -> AccountKind {
    let n = fold(name);
    let has = |words: &[&str]| n.split(' ').any(|w| words.contains(&w));
    if has(&[
        "cartao",
        "card",
        "tarjeta",
        "credito",
        "credit",
        "visa",
        "mastercard",
    ]) {
        AccountKind::CreditCard
    } else if has(&["poupanca", "savings", "ahorro", "ahorros"]) {
        AccountKind::Savings
    } else if has(&[
        "dinheiro",
        "cash",
        "efectivo",
        "carteira",
        "wallet",
        "billetera",
    ]) {
        AccountKind::Cash
    } else {
        AccountKind::Checking
    }
}

/// The vault's active accounts: folded name → (id, name, kind, currency).
fn vault_accounts(conn: &Connection) -> Result<Vec<(Id, String, AccountKind, String)>> {
    let mut st = conn.prepare(
        "SELECT id, name, kind, currency FROM account WHERE archived = 0 ORDER BY sort_order, name",
    )?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(id, name, kind, cur)| Ok((id, name, AccountKind::parse(&kind)?, cur)))
        .collect()
}

/// A category of the vault: (id, parent id, name, kind).
type VaultCategory = (Id, Option<Id>, String, CategoryKind);

/// The vault's active categories.
fn vault_categories(conn: &Connection) -> Result<Vec<VaultCategory>> {
    let mut st = conn.prepare(
        "SELECT id, parent_id, name, kind FROM category WHERE archived = 0 ORDER BY sort_order, name",
    )?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                CategoryKind::parse(&r.get::<_, String>(3)?),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The vault's category for a path: same name and kind and, with a parent, under a parent of
/// that name. Without a parent, a top-level category is preferred.
fn match_category(
    cats: &[VaultCategory],
    parent: Option<&str>,
    name: &str,
    kind: CategoryKind,
) -> Option<Id> {
    let same = |c: &&VaultCategory, n: &str| c.3 == kind && fold(&c.2) == fold(n);
    match parent {
        Some(p) => {
            let parents: Vec<&Id> = cats
                .iter()
                .filter(|c| same(c, p) && c.1.is_none())
                .map(|c| &c.0)
                .collect();
            cats.iter()
                .find(|c| same(c, name) && c.1.as_ref().is_some_and(|pid| parents.contains(&pid)))
                .map(|c| c.0.clone())
        }
        None => cats
            .iter()
            .filter(|c| same(c, name))
            .min_by_key(|c| c.1.is_some())
            .map(|c| c.0.clone()),
    }
}

/// The family's members: folded name → id.
fn vault_members(conn: &Connection) -> Result<HashMap<String, Id>> {
    let mut st = conn.prepare("SELECT id, name FROM member WHERE archived = 0")?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.into_iter().map(|(id, n)| (fold(&n), id)).collect())
}

/// Categories of the file in order of appearance: folded key → (parent, name, rows, total,
/// negatives, positives).
struct FileCategory {
    parent: Option<String>,
    name: String,
    rows: u32,
    total: i64,
    negatives: u32,
    positives: u32,
}

impl FileCategory {
    fn kind(&self) -> CategoryKind {
        if self.positives > self.negatives {
            CategoryKind::Income
        } else {
            CategoryKind::Expense
        }
    }
}

fn file_categories(
    text: &str,
    mapping: &CsvMapping,
    currency: &str,
) -> Result<Vec<(String, FileCategory)>> {
    let parsed = csv_file::parse(text, mapping, currency)?;
    let mut order: Vec<(String, FileCategory)> = vec![];
    let mut pos: HashMap<String, usize> = HashMap::new();
    for r in &parsed.rows {
        let Some((parent, name)) = category_path(r) else {
            continue;
        };
        let key = folded_key(parent.as_deref(), &name);
        let i = *pos.entry(key.clone()).or_insert_with(|| {
            order.push((
                key,
                FileCategory {
                    parent,
                    name,
                    rows: 0,
                    total: 0,
                    negatives: 0,
                    positives: 0,
                },
            ));
            order.len() - 1
        });
        let kind = r.extra.kind.as_deref().and_then(file_kind);
        let amount = match (r.amount, kind) {
            (Some(a), Some(FileKind::Expense)) if a > 0 => -a,
            (Some(a), Some(FileKind::Income)) if a < 0 => -a,
            (a, _) => a.unwrap_or(0),
        };
        let c = &mut order[i].1;
        c.rows += 1;
        c.total += amount;
        if kind != Some(FileKind::Transfer) {
            if amount < 0 {
                c.negatives += 1;
            } else if amount > 0 {
                c.positives += 1;
            }
        }
    }
    Ok(order)
}

/// `import.migrate_plan`: each account and category of the file, matched to the vault.
pub fn plan(conn: &Connection, args: &MigratePlanArgs) -> Result<MigratePlan> {
    let src = &args.source;
    let loaded = load(
        &src.filename,
        &src.content_base64,
        src.mapping.encoding.as_deref(),
    )?;
    let currency = crate::household::base_currency(conn)?;
    let rows = read_rows(&loaded.text, &src.mapping, &currency)?;
    if rows.is_empty() {
        return Err(Error::invalid(t(
            "nucleo-importacao-erro-nenhum-lancamento",
        )));
    }
    let accounts = vault_accounts(conn)?;
    let cats = vault_categories(conn)?;
    let members = vault_members(conn)?;

    let mut plan_accounts: Vec<MigratePlanAccount> = vec![];
    let mut errors = vec![];
    let mut error_count = 0u32;
    let mut unknown: Vec<String> = vec![];
    let (mut first, mut last): (Option<String>, Option<String>) = (None, None);
    for r in &rows {
        if let Some(e) = &r.raw.error {
            error_count += 1;
            if errors.len() < 50 {
                errors.push(ImportRowError {
                    index: r.index,
                    line: r.raw.line,
                    message: e.clone(),
                });
            }
        }
        let i = match plan_accounts
            .iter()
            .position(|a| fold(&a.name) == fold(&r.account))
        {
            Some(i) => i,
            None => {
                plan_accounts.push(MigratePlanAccount {
                    name: r.account.clone(),
                    rows: 0,
                    total: 0,
                    first_date: None,
                    last_date: None,
                    account_id: (!r.account.is_empty())
                        .then(|| {
                            accounts
                                .iter()
                                .find(|a| fold(&a.1) == fold(&r.account))
                                .map(|a| a.0.clone())
                        })
                        .flatten(),
                    kind: guess_kind(&r.account),
                });
                plan_accounts.len() - 1
            }
        };
        let a = &mut plan_accounts[i];
        a.rows += 1;
        a.total += r.raw.amount.unwrap_or(0);
        if let Some(d) = &r.raw.date {
            let lo = |x: &mut Option<String>| {
                if x.as_ref().is_none_or(|v| d < v) {
                    *x = Some(d.clone());
                }
            };
            let hi = |x: &mut Option<String>| {
                if x.as_ref().is_none_or(|v| d > v) {
                    *x = Some(d.clone());
                }
            };
            lo(&mut a.first_date);
            hi(&mut a.last_date);
            lo(&mut first);
            hi(&mut last);
        }
        if let Some(m) = r.member.as_deref().map(str::trim).filter(|m| !m.is_empty())
            && !members.contains_key(&fold(m))
            && !unknown.iter().any(|u| fold(u) == fold(m))
        {
            unknown.push(m.to_string());
        }
    }
    let categories = file_categories(&loaded.text, &src.mapping, &currency)?
        .into_iter()
        .map(|(_, c)| {
            let kind = c.kind();
            MigratePlanCategory {
                key: path_key(c.parent.as_deref(), &c.name),
                category_id: match_category(&cats, c.parent.as_deref(), &c.name, kind),
                parent: c.parent,
                name: c.name,
                kind,
                rows: c.rows,
                total: c.total,
            }
        })
        .collect();
    Ok(MigratePlan {
        row_count: rows.len() as u32,
        first_date: first,
        last_date: last,
        currency,
        accounts: plan_accounts,
        categories,
        unknown_members: unknown,
        errors,
        error_count,
    })
}

// ---------------------------------------------------------------------------
// Preview and commit

/// Where the rows of one file account go.
#[derive(Debug, Clone)]
enum Target {
    Existing {
        id: Id,
        name: String,
        kind: AccountKind,
        currency: String,
    },
    Create {
        name: String,
        kind: AccountKind,
        currency: String,
        card: Option<(u32, u32)>,
    },
    Skip,
}

impl Target {
    fn currency(&self) -> Option<&str> {
        match self {
            Target::Existing { currency, .. } | Target::Create { currency, .. } => Some(currency),
            Target::Skip => None,
        }
    }
    fn kind(&self) -> AccountKind {
        match self {
            Target::Existing { kind, .. } | Target::Create { kind, .. } => *kind,
            Target::Skip => AccountKind::Other,
        }
    }
    fn name(&self) -> String {
        match self {
            Target::Existing { name, .. } | Target::Create { name, .. } => name.clone(),
            Target::Skip => String::new(),
        }
    }
}

/// What a category of the file becomes.
#[derive(Debug, Clone)]
enum CatTarget {
    Existing(Id),
    Create {
        parent: Option<String>,
        name: String,
        kind: CategoryKind,
    },
    None,
}

/// One account of the file with its rows (amounts in the account's currency).
#[derive(Debug, Clone)]
struct AccountRows {
    name: String,
    target: Target,
    rows: Vec<MRow>,
}

#[derive(Debug, Clone)]
struct Pair {
    index: u32,
    /// (account position, row position) of the outgoing and the incoming leg.
    from: (usize, usize),
    to: (usize, usize),
}

/// A preview kept in the session until `migrate_commit`.
#[derive(Debug, Clone)]
struct StoredMigration {
    token: String,
    filename: String,
    sha: String,
    accounts: Vec<AccountRows>,
    categories: HashMap<String, CatTarget>,
    members: HashMap<String, Id>,
    pairs: Vec<Pair>,
    /// Rows the preview would write (for the backup decision).
    to_write: usize,
    created: Instant,
}

#[derive(Default)]
struct MigrateScratch {
    stored: Vec<StoredMigration>,
}

fn resolve_targets(
    conn: &Connection,
    plan: &MigratePlan,
    choices: &MigrateChoices,
) -> Result<Vec<(String, Target)>> {
    let accounts = vault_accounts(conn)?;
    let base = plan.currency.clone();
    plan.accounts
        .iter()
        .map(|a| {
            let choice = choices
                .accounts
                .iter()
                .find(|c| fold(&c.name) == fold(&a.name))
                .map(|c| c.action.clone());
            let existing = |id: &str| -> Result<Target> {
                let (id, name, kind, currency) = accounts
                    .iter()
                    .find(|x| x.0 == id)
                    .cloned()
                    .ok_or_else(|| Error::not_found(crate::accounts::account_ref(id)))?;
                Ok(Target::Existing {
                    id,
                    name,
                    kind,
                    currency,
                })
            };
            let target = match choice {
                Some(MigrateAccountAction::Existing { account_id }) => existing(&account_id)?,
                Some(MigrateAccountAction::Create {
                    name,
                    kind,
                    currency,
                    closing_day,
                    due_day,
                }) => {
                    let name = name.trim().to_string();
                    if name.is_empty() {
                        return Err(Error::invalid(t("nucleo-importacao-migracao-erro-nome")));
                    }
                    let card = match (kind, closing_day, due_day) {
                        (AccountKind::CreditCard, Some(c), Some(d)) => Some((c, d)),
                        (AccountKind::CreditCard, _, _) => {
                            return Err(Error::invalid(t_args(
                                "nucleo-importacao-migracao-erro-cartao",
                                &args(&[("nome", name.into())]),
                            )));
                        }
                        _ => None,
                    };
                    let currency =
                        match currency.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                            Some(c) => crate::money::validate_currency(c)?,
                            None => base.clone(),
                        };
                    Target::Create {
                        name,
                        kind,
                        currency,
                        card,
                    }
                }
                Some(MigrateAccountAction::Skip) => Target::Skip,
                None => match &a.account_id {
                    Some(id) => existing(id)?,
                    None => {
                        return Err(Error::invalid(t_args(
                            "nucleo-importacao-migracao-erro-conta",
                            &args(&[("nome", a.name.clone().into())]),
                        )));
                    }
                },
            };
            Ok((a.name.clone(), target))
        })
        .collect()
}

fn resolve_categories(
    conn: &Connection,
    plan: &MigratePlan,
    choices: &MigrateChoices,
) -> Result<HashMap<String, CatTarget>> {
    let mut out = HashMap::new();
    for c in &plan.categories {
        let choice = choices
            .categories
            .iter()
            .find(|x| x.key == c.key)
            .map(|x| x.action.clone());
        let create = || CatTarget::Create {
            parent: c.parent.clone(),
            name: c.name.clone(),
            kind: c.kind,
        };
        let target = match choice {
            Some(MigrateCategoryAction::Existing { category_id }) => {
                crate::categories::get(conn, &category_id)?;
                CatTarget::Existing(category_id)
            }
            Some(MigrateCategoryAction::Create) => create(),
            Some(MigrateCategoryAction::None) => CatTarget::None,
            None => match &c.category_id {
                Some(id) => CatTarget::Existing(id.clone()),
                None => create(),
            },
        };
        out.insert(folded_key(c.parent.as_deref(), &c.name), target);
    }
    Ok(out)
}

/// Rows of each account, read with the account's currency (a file with a currency of other
/// minor units is read once more for it).
fn split_rows(
    text: &str,
    mapping: &CsvMapping,
    targets: Vec<(String, Target)>,
) -> Result<Vec<AccountRows>> {
    let mut by_currency: HashMap<String, Vec<MRow>> = HashMap::new();
    for (_, t) in &targets {
        if let Some(c) = t.currency()
            && !by_currency.contains_key(c)
        {
            by_currency.insert(c.to_string(), read_rows(text, mapping, c)?);
        }
    }
    Ok(targets
        .into_iter()
        .map(|(name, target)| {
            let rows = match target.currency() {
                Some(c) => by_currency[c]
                    .iter()
                    .filter(|r| fold(&r.account) == fold(&name))
                    .cloned()
                    .collect(),
                None => vec![],
            };
            AccountRows { name, target, rows }
        })
        .collect())
}

/// Transfers between two accounts of the file: same day, opposite amounts, different accounts
/// and, when the file has the kind column, both of kind transfer. Each row is in one pair at
/// most, in file order.
fn pair_transfers(accounts: &[AccountRows], kind_column: bool) -> Vec<Pair> {
    // (date, amount) → legs: (account position, row position, amount, file index).
    type Leg = (usize, usize, i64, u32);
    let mut groups: HashMap<(&str, i64), Vec<Leg>> = HashMap::new();
    for (ai, a) in accounts.iter().enumerate() {
        if matches!(a.target, Target::Skip) {
            continue;
        }
        for (ri, r) in a.rows.iter().enumerate() {
            let (Some(date), Some(amount)) = (r.raw.date.as_deref(), r.raw.amount) else {
                continue;
            };
            if r.raw.error.is_some() || amount == 0 {
                continue;
            }
            if kind_column && r.kind != Some(FileKind::Transfer) {
                continue;
            }
            groups
                .entry((date, amount.abs()))
                .or_default()
                .push((ai, ri, amount, r.index));
        }
    }
    let mut keys: Vec<_> = groups.keys().copied().collect();
    keys.sort();
    let mut pairs = vec![];
    for k in keys {
        let mut legs = groups.remove(&k).unwrap_or_default();
        legs.sort_by_key(|l| l.3);
        let mut used = vec![false; legs.len()];
        for i in 0..legs.len() {
            if used[i] || legs[i].2 >= 0 {
                continue;
            }
            if let Some(j) =
                (0..legs.len()).find(|&j| !used[j] && legs[j].2 > 0 && legs[j].0 != legs[i].0)
            {
                used[i] = true;
                used[j] = true;
                pairs.push((legs[i].3, (legs[i].0, legs[i].1), (legs[j].0, legs[j].1)));
            }
        }
    }
    pairs.sort_by_key(|p| p.0);
    pairs
        .into_iter()
        .enumerate()
        .map(|(i, (_, from, to))| Pair {
            index: i as u32,
            from,
            to,
        })
        .collect()
}

/// The statement import's rows for one account, with what the file says on top: its category
/// wins over rules and history ("leave uncategorised" clears it), its tags and member replace
/// the suggested ones, and a transfer row (kind in the file, or one leg of a pair) is a
/// transfer.
struct FileFacts<'a> {
    categories: &'a HashMap<String, CatTarget>,
    /// Folded key → id of the categories created (or placeholders in the preview).
    created: &'a HashMap<String, Id>,
    members: &'a HashMap<String, Id>,
    /// (account position, row position) of the legs of the transfer pairs to link.
    paired: &'a HashSet<(usize, usize)>,
}

fn account_rows(
    conn: &Connection,
    account_id: &str,
    a: &AccountRows,
    account_pos: usize,
    facts: &FileFacts<'_>,
) -> Result<Vec<PendingRow>> {
    let FileFacts {
        categories,
        created,
        members,
        paired,
    } = facts;
    let currency = a.target.currency().unwrap_or("BRL").to_string();
    let mut parsed = Parsed {
        format: ImportFormat::Csv,
        encoding: "utf-8".into(),
        rows: a.rows.iter().map(|r| r.raw.clone()).collect(),
        warnings: vec![],
        ofx: None,
        mapping: None,
        preset_id: None,
    };
    let mut rows = build_rows(conn, account_id, &mut parsed, a.target.kind(), &currency)?;
    for (i, (p, r)) in rows.iter_mut().zip(&a.rows).enumerate() {
        let importable = matches!(
            p.row.status,
            RowStatus::New | RowStatus::PossibleDuplicate | RowStatus::AlreadyNoted
        );
        if !importable {
            continue;
        }
        let transfer = r.kind == Some(FileKind::Transfer) || paired.contains(&(account_pos, i));
        if transfer
            && p.row
                .kind
                .is_some_and(|k| matches!(k, TxnKind::Income | TxnKind::Expense))
        {
            p.row.kind = Some(TxnKind::Transfer);
        }
        if let Some(key) = &r.category {
            match categories.get(key) {
                Some(CatTarget::Existing(id)) => {
                    p.row.suggested_category_id = Some(id.clone());
                    p.row.category_source = None;
                }
                Some(CatTarget::Create { .. }) => {
                    p.row.suggested_category_id = created.get(key).cloned();
                    p.row.category_source = None;
                }
                Some(CatTarget::None) => {
                    p.row.suggested_category_id = None;
                    p.row.category_source = None;
                    p.row.history_count = 0;
                }
                None => {}
            }
        }
        if !r.tags.is_empty() {
            p.row.suggested_tags = r.tags.clone();
        }
        if let Some(m) = r.member.as_deref().and_then(|m| members.get(&fold(m))) {
            p.row.suggested_member_id = Some(m.clone());
        }
    }
    Ok(rows)
}

fn stored_preview(
    account_id: &str,
    currency: &str,
    filename: &str,
    sha: &str,
    rows: Vec<PendingRow>,
) -> StoredPreview {
    StoredPreview {
        token: String::new(),
        account_id: account_id.to_string(),
        currency: currency.to_string(),
        filename: filename.to_string(),
        format: ImportFormat::Csv,
        file_sha256: sha.to_string(),
        rows,
        ofx: None,
        statement: None,
        created: Instant::now(),
    }
}

fn add_counts(total: &mut PreviewCounts, c: &PreviewCounts) {
    total.new += c.new;
    total.duplicate += c.duplicate;
    total.possible_duplicate += c.possible_duplicate;
    total.error += c.error;
    total.ignored += c.ignored;
    total.already_noted += c.already_noted;
}

/// `import.migrate_preview`: per account, what is new, already in the vault and with errors,
/// and the transfers to link. Nothing is written.
pub fn preview(ctx: &mut Ctx<'_>, a: &MigratePreviewArgs) -> Result<MigratePreview> {
    let src = &a.source;
    let conn = ctx.conn();
    let plan = plan(
        conn,
        &MigratePlanArgs {
            source: src.clone(),
        },
    )?;
    let loaded = load(
        &src.filename,
        &src.content_base64,
        src.mapping.encoding.as_deref(),
    )?;
    let targets = resolve_targets(conn, &plan, &a.choices)?;
    let categories = resolve_categories(conn, &plan, &a.choices)?;
    let members = vault_members(conn)?;
    let accounts = split_rows(&loaded.text, &src.mapping, targets)?;
    let kind_column = src
        .mapping
        .kind_column
        .as_deref()
        .is_some_and(|c| !c.trim().is_empty());
    let pairs = pair_transfers(&accounts, kind_column);
    let paired: HashSet<(usize, usize)> = pairs.iter().flat_map(|p| [p.from, p.to]).collect();
    let sha = sha256_hex(loaded.text.as_bytes());
    let already: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM import_batch WHERE file_sha256 = ?1)",
        [&sha],
        |r| r.get(0),
    )?;
    let mut warnings = vec![];
    if already {
        warnings.push(t("nucleo-importacao-migracao-aviso-repetido"));
    }
    if !plan.unknown_members.is_empty() {
        warnings.push(t_args(
            "nucleo-importacao-migracao-aviso-membros",
            &args(&[("nomes", plan.unknown_members.join(", ").into())]),
        ));
    }
    // Ids for the categories to create: in the preview they only need to differ.
    let to_create: HashMap<String, Id> = categories
        .iter()
        .filter(|(_, c)| matches!(c, CatTarget::Create { .. }))
        .map(|(k, _)| (k.clone(), format!("new:{k}")))
        .collect();
    let facts = FileFacts {
        categories: &categories,
        created: &to_create,
        members: &members,
        paired: &paired,
    };
    let mut out = vec![];
    let mut total = PreviewCounts::default();
    let mut to_write = 0usize;
    for (pos, acc) in accounts.iter().enumerate() {
        let (id, account_id) = match &acc.target {
            Target::Skip => continue,
            Target::Existing { id, .. } => (id.clone(), Some(id.clone())),
            Target::Create { .. } => (format!("new:{pos}"), None),
        };
        let rows = account_rows(conn, &id, acc, pos, &facts)?;
        let c = counts(&rows);
        add_counts(&mut total, &c);
        to_write += (c.new + c.already_noted) as usize;
        out.push(MigratePreviewAccount {
            name: acc.name.clone(),
            account_id,
            account_name: acc.target.name(),
            currency: acc.target.currency().unwrap_or_default().to_string(),
            errors: rows
                .iter()
                .filter(|p| p.row.status == RowStatus::Error)
                .take(PREVIEW_ROWS)
                .map(|p| ImportRowError {
                    index: p.row.index,
                    line: p.row.line,
                    message: p.row.error.clone().unwrap_or_default(),
                })
                .collect(),
            first_date: acc.rows.iter().filter_map(|r| r.raw.date.clone()).min(),
            rows: rows.into_iter().take(PREVIEW_ROWS).map(|p| p.row).collect(),
            counts: c,
        });
    }
    let transfers = pairs
        .iter()
        .map(|p| {
            let (f, t) = (&accounts[p.from.0], &accounts[p.to.0]);
            let (fr, tr) = (&f.rows[p.from.1], &t.rows[p.to.1]);
            MigrateTransfer {
                index: p.index,
                date: fr.raw.date.clone().unwrap_or_default(),
                amount: fr.raw.amount.unwrap_or(0).abs(),
                from_account: f.target.name(),
                to_account: t.target.name(),
                from_description: fr.raw.description.clone(),
                to_description: tr.raw.description.clone(),
            }
        })
        .collect();
    let token = new_id();
    let result = MigratePreview {
        token: token.clone(),
        filename: src.filename.trim().to_string(),
        accounts_to_create: accounts
            .iter()
            .filter(|a| matches!(a.target, Target::Create { .. }))
            .count() as u32,
        categories_to_create: to_create.len() as u32,
        accounts: out,
        transfers,
        counts: total,
        already_imported: already,
        backup: to_write > BACKUP_THRESHOLD,
        warnings,
    };
    let store = ctx.scratch.get_mut::<MigrateScratch>(SCRATCH_KEY);
    store.stored.push(StoredMigration {
        token,
        filename: src.filename.trim().to_string(),
        sha,
        accounts,
        categories,
        members,
        pairs,
        to_write,
        created: Instant::now(),
    });
    if store.stored.len() > MAX_STORED {
        store.stored.sort_by_key(|s| s.created);
        let excess = store.stored.len() - MAX_STORED;
        store.stored.drain(..excess);
    }
    Ok(result)
}

/// Creates the categories of the file the person asked for: the parent too, when the vault
/// has no top-level category of that name and kind. Folded key → new id.
fn create_categories(
    tx: &Transaction<'_>,
    categories: &HashMap<String, CatTarget>,
) -> Result<HashMap<String, Id>> {
    let mut cats = vault_categories(tx)?;
    let mut keys: Vec<&String> = categories.keys().collect();
    keys.sort();
    let mut out = HashMap::new();
    for key in keys {
        let CatTarget::Create { parent, name, kind } = &categories[key] else {
            continue;
        };
        let parent_id = match parent {
            Some(p) => Some(
                match match_category(&cats, None, p, *kind)
                    .filter(|id| cats.iter().any(|c| &c.0 == id && c.1.is_none()))
                {
                    Some(id) => id,
                    None => {
                        let c = crate::categories::create(
                            tx,
                            &crate::categories::CategoryInput {
                                name: p.clone(),
                                kind: *kind,
                                parent_id: None,
                                icon: None,
                                color: None,
                                is_essential: None,
                                spend_group: None,
                                shared: None,
                            },
                        )?;
                        cats.push((c.id.clone(), None, c.name.clone(), *kind));
                        c.id
                    }
                },
            ),
            None => None,
        };
        let existing = match &parent_id {
            Some(pid) => cats
                .iter()
                .find(|c| c.1.as_ref() == Some(pid) && c.3 == *kind && fold(&c.2) == fold(name))
                .map(|c| c.0.clone()),
            None => match_category(&cats, None, name, *kind)
                .filter(|id| cats.iter().any(|c| &c.0 == id && c.1.is_none())),
        };
        let id = match existing {
            Some(id) => id,
            None => {
                let c = crate::categories::create(
                    tx,
                    &crate::categories::CategoryInput {
                        name: name.clone(),
                        kind: *kind,
                        parent_id: parent_id.clone(),
                        icon: None,
                        color: None,
                        is_essential: None,
                        spend_group: None,
                        shared: None,
                    },
                )?;
                cats.push((c.id.clone(), parent_id, c.name.clone(), *kind));
                c.id
            }
        };
        out.insert(key.clone(), id);
    }
    Ok(out)
}

fn create_account(
    tx: &Transaction<'_>,
    target: &Target,
    first_date: Option<&str>,
    today: chrono::NaiveDate,
) -> Result<Id> {
    let Target::Create {
        name,
        kind,
        currency,
        card,
    } = target
    else {
        unreachable!("only new accounts are created");
    };
    let mut input = serde_json::json!({
        "name": name,
        "kind": kind,
        "currency": currency,
        "opening_date": first_date.map(str::to_string).unwrap_or_else(|| fmt_date(today)),
    });
    if let Some((closing, due)) = card {
        input["card"] = serde_json::json!({
            "credit_limit": null,
            "closing_day": closing,
            "due_day": due,
            "payment_account_id": null,
            "network": null,
            "last4": null,
        });
    }
    let input: crate::accounts::AccountInput = serde_json::from_value(input)?;
    crate::accounts::create(tx, &input, today)
}

/// `import.migrate_commit`: writes the preview in one change set (one undo): the new
/// accounts and categories, each account's rows through the statement import, and the
/// transfer pairs linked. A large migration makes a backup first.
pub fn commit(ctx: &mut Ctx<'_>, a: &MigrateCommitArgs) -> Result<MigrateResult> {
    let stored = ctx
        .scratch
        .get_mut::<MigrateScratch>(SCRATCH_KEY)
        .stored
        .iter()
        .find(|s| s.token == a.token)
        .cloned()
        .ok_or_else(|| Error::not_found(t("nucleo-importacao-migracao-ref-previa")))?;
    let backup_id = if stored.to_write > BACKUP_THRESHOLD {
        Some(crate::backup::create(ctx.db, &ctx.paths.backups_dir, BackupKind::PreImport)?.id)
    } else {
        None
    };
    let include = a.include_possible_duplicates.unwrap_or(false);
    let skip: HashSet<u32> = a.skip_transfers.iter().flatten().copied().collect();
    let author = Author::import(stored.filename.clone());
    let reason = t_args(
        "nucleo-importacao-migracao-historico",
        &args(&[("arquivo", stored.filename.clone().into())]),
    );
    let paired: HashSet<(usize, usize)> = stored
        .pairs
        .iter()
        .filter(|p| !skip.contains(&p.index))
        .flat_map(|p| [p.from, p.to])
        .collect();
    let today = crate::time::today_local();
    let rec = ctx.write_as(&author, &reason, |tx| {
        let created_cats = create_categories(tx, &stored.categories)?;
        let mut result = MigrateResult {
            change_set_id: None,
            backup_id: None,
            inserted: 0,
            skipped: 0,
            manual_matched: 0,
            planned_settled: 0,
            transfers_linked: 0,
            accounts_created: 0,
            categories_created: created_cats.len() as u32,
            accounts: vec![],
        };
        let mut ids: HashMap<(usize, usize), Id> = HashMap::new();
        let mut all_ids: Vec<Id> = vec![];
        for (pos, acc) in stored.accounts.iter().enumerate() {
            let first_date = acc.rows.iter().filter_map(|r| r.raw.date.clone()).min();
            let (id, created) = match &acc.target {
                Target::Skip => continue,
                Target::Existing { id, .. } => (id.clone(), false),
                t @ Target::Create { .. } => {
                    result.accounts_created += 1;
                    (create_account(tx, t, first_date.as_deref(), today)?, true)
                }
            };
            let currency = acc.target.currency().unwrap_or_default().to_string();
            let facts = FileFacts {
                categories: &stored.categories,
                created: &created_cats,
                members: &stored.members,
                paired: &paired,
            };
            let rows = account_rows(tx, &id, acc, pos, &facts)?;
            let sp = stored_preview(&id, &currency, &stored.filename, &stored.sha, rows);
            let plan = engine::plan_commit(
                tx,
                &sp,
                &ImportCommitArgs {
                    token: String::new(),
                    skip_indexes: None,
                    include_possible_duplicates: Some(include),
                    overrides: None,
                    learn: None,
                },
            )?;
            let w = engine::write_commit(tx, &sp, &plan, &new_id(), false)?;
            for (i, tid) in &w.ids_by_index {
                ids.insert((pos, *i as usize), tid.clone());
                all_ids.push(tid.clone());
            }
            result.inserted += w.inserted;
            result.manual_matched += w.adopted;
            result.planned_settled += w.planned_settled;
            result.skipped += sp.rows.len() as u32 - w.inserted - w.adopted;
            let mut written: Vec<&String> = w
                .ids_by_index
                .keys()
                .filter_map(|i| sp.rows.get(*i as usize))
                .filter_map(|p| p.row.date.as_ref())
                .collect();
            written.sort();
            result.accounts.push(MigrateResultAccount {
                name: acc.name.clone(),
                account_id: id,
                account_name: acc.target.name(),
                currency,
                created,
                inserted: w.inserted,
                first_date: written.first().map(|d| (*d).clone()),
            });
        }
        for p in stored.pairs.iter().filter(|p| !skip.contains(&p.index)) {
            let (Some(from), Some(to)) = (ids.get(&p.from), ids.get(&p.to)) else {
                continue;
            };
            match crate::transactions::transfers::link_pair(tx, from, to, today) {
                Ok(()) => result.transfers_linked += 1,
                // Not a pair after all (a card's signs turned around, a split): left loose.
                Err(Error::Invalid(_) | Error::Conflict(_)) => {}
                Err(e) => return Err(e),
            }
        }
        result.transfers_linked += crate::transactions::transfers::auto_link(tx, &all_ids, today)?;
        Ok(result)
    })?;
    ctx.scratch
        .get_mut::<MigrateScratch>(SCRATCH_KEY)
        .stored
        .retain(|s| s.token != a.token);
    let mut result = rec.value;
    result.change_set_id = rec.change_set_id;
    result.backup_id = backup_id;
    Ok(result)
}
