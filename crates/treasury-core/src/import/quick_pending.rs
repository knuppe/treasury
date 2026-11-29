//! Notes taken with the vault locked (docs/quick-entry.md, "Locked vault"): the quick window
//! writes the amount, the description and the date to a small local box outside the vault, and
//! the notes come into the Inbox as a quick note to confirm once that vault is unlocked.
//!
//! The trade-off, approved for this feature: until it is absorbed, a note is plain text on this
//! computer's disk (owner-only permissions). The vault's encryption and password are untouched.
//!
//! - **Write-only while locked.** [`append`] takes only what the person typed and answers with
//!   how many notes are waiting; it never opens, reads or derives anything from the vault, and
//!   nothing of the vault (no key, no account, no category) is stored here to support it.
//!   Nothing reads the notes back while the vault is locked; [`waiting`] is only a count.
//! - **One box per vault.** The file name carries the vault's id and a hash of its file path
//!   (`config.toml`, docs/vaults.md), so a note taken for one vault never lands in another, even
//!   when an id is reused for a different file.
//! - **Same format as the phone notes** (`quick_note.rs`): one `YYYY-MM-DD;12,50;description`
//!   line per note, checked by reading it back with the quick note parser before it is written.
//! - **Absorbing** ([`absorb`], from the Inbox reads with the vault unlocked): the box is renamed
//!   to a batch file with its own id, the batch is stored in the vault as one Inbox item
//!   (`quick_note`), and only then is the batch file removed. Replaying a batch after a crash
//!   finds the same item (its hash comes from the batch id), so no note is lost or doubled.
//!   From there it is an ordinary quick note: confirmed line by line or all at once, each line
//!   recorded at most once (`inbox_note:<id>` setting, written with the transactions).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use super::inbox::InboxItem;
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::paths::TreasuryPaths;
use crate::time::{fmt_date, today_local};

/// Notes waiting per vault: beyond this, the window asks to unlock and confirm the ones there.
pub const MAX_NOTES: usize = 100;
/// Characters of a description (the transaction dialog takes longer ones; a quick note is short).
pub const MAX_DESCRIPTION_CHARS: usize = 140;
/// The largest amount, in cents (a typo with extra zeros is refused, not kept for later).
pub const MAX_AMOUNT_CENTS: i64 = 10_000_000_000;

/// Folder of the boxes, under the app's own data directory (never the Inbox folder, which may
/// be synced to a cloud).
const DIR: &str = "quick-notes";
const PENDING_EXT: &str = "txt";
const BATCH_EXT: &str = "absorbing";

/// Appending and absorbing never interleave (one app process per data directory: `Api::new`
/// holds `run/treasury.lock`).
static LOCK: Mutex<()> = Mutex::new(());

/// `quick.note`: what the person typed in the quick window with the vault locked.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct LockedNoteArgs {
    /// The expense, in positive cents.
    #[ts(type = "number")]
    pub amount: i64,
    pub description: String,
    /// `YYYY-MM-DD`; default: today.
    #[serde(default)]
    #[ts(optional)]
    pub date: Option<String>,
}

/// The answer of `quick.note` and `quick.waiting`: nothing but the count.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LockedNotesWaiting {
    /// Notes waiting for this vault to be unlocked.
    #[ts(type = "number")]
    pub waiting: u32,
}

fn dir(root: &Path) -> PathBuf {
    root.join(DIR)
}

/// The box's name for a vault: its id (only letters, digits and hyphens) and the first bytes of
/// the hash of its file path.
fn key(vault_id: &str, db_path: &Path) -> String {
    let id: String = vault_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(64)
        .collect();
    let hash = Sha256::digest(db_path.to_string_lossy().as_bytes());
    let short: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
    format!("{id}-{short}")
}

fn pending_file(root: &Path, key: &str) -> PathBuf {
    dir(root).join(format!("{key}.{PENDING_EXT}"))
}

/// Batch files of a vault (left by a crash between storing a batch and removing its file).
fn batch_files(root: &Path, key: &str) -> Result<Vec<(String, PathBuf)>> {
    let d = dir(root);
    if !d.exists() {
        return Ok(vec![]);
    }
    let prefix = format!("{key}.");
    let suffix = format!(".{BATCH_EXT}");
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(&d)?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let batch = name.strip_prefix(&prefix)?.strip_suffix(&suffix)?;
            (!batch.is_empty() && !batch.contains('.')).then(|| (batch.to_string(), e.path()))
        })
        .collect();
    out.sort();
    Ok(out)
}

fn count_lines(bytes: &[u8]) -> usize {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count()
}

fn read_or_empty(path: &Path) -> Result<Vec<u8>> {
    match std::fs::read(path) {
        Ok(b) => Ok(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

fn count_for(root: &Path, key: &str) -> Result<usize> {
    let mut n = count_lines(&read_or_empty(&pending_file(root, key))?);
    for (_, p) in batch_files(root, key)? {
        n += count_lines(&read_or_empty(&p)?);
    }
    Ok(n)
}

/// The description as one safe line: control characters and the field separators of the note
/// format (`;`, tab) become spaces or commas, runs of spaces collapse.
fn clean_description(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            ';' => ',',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn amount_text(cents: i64) -> String {
    format!("{},{:02}", cents / 100, cents % 100)
}

/// Checks the note and writes its line in the quick note format, read back with the quick note
/// parser (the same reader the Inbox uses) so the line comes back as the same expense.
pub fn note_line(a: &LockedNoteArgs) -> Result<String> {
    if a.amount <= 0 {
        return Err(Error::invalid(t("nucleo-caixa-bloqueado-erro-valor")));
    }
    if a.amount > MAX_AMOUNT_CENTS {
        return Err(Error::invalid(t("nucleo-caixa-bloqueado-erro-valor-alto")));
    }
    let description = clean_description(&a.description);
    if description.is_empty() {
        return Err(Error::invalid(t("nucleo-caixa-bloqueado-erro-descricao")));
    }
    if description.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(Error::invalid(t_args(
            "nucleo-caixa-bloqueado-erro-descricao-longa",
            &args(&[("maximo", MAX_DESCRIPTION_CHARS.to_string().into())]),
        )));
    }
    let today = today_local();
    let date = match a.date.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => crate::time::parse_record_date(d)?,
        None => today,
    };
    let line = format!(
        "{};{};{}",
        fmt_date(date),
        amount_text(a.amount),
        description
    );
    let back = super::quick_note::parse(&line, date, today);
    match back.lines.as_slice() {
        [l] if back.unread.is_empty() && l.amount == -a.amount && l.date == date => Ok(line),
        _ => Err(Error::invalid(t("nucleo-caixa-bloqueado-erro-descricao"))),
    }
}

fn write_box(path: &Path, bytes: &[u8]) -> Result<()> {
    crate::export::write_private(path, |w| {
        w.write_all(bytes)?;
        Ok(())
    })?;
    // The rename itself survives a power cut once the folder is flushed.
    #[cfg(unix)]
    if let Some(parent) = path.parent()
        && let Ok(d) = std::fs::File::open(parent)
    {
        let _ = d.sync_all();
    }
    Ok(())
}

/// `quick.note`: keeps the note in the vault's box. Works locked or unlocked and touches only the
/// box; refuses beyond [`MAX_NOTES`].
pub fn append(paths: &TreasuryPaths, a: &LockedNoteArgs) -> Result<LockedNotesWaiting> {
    if !paths.db_path.exists() {
        return Err(Error::NoVault);
    }
    let line = note_line(a)?;
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let k = key(&paths.vault_id, &paths.db_path);
    let n = count_for(&paths.root, &k)?;
    if n >= MAX_NOTES {
        return Err(Error::invalid(t_args(
            "nucleo-caixa-bloqueado-erro-cheia",
            &args(&[("maximo", MAX_NOTES.to_string().into())]),
        )));
    }
    crate::paths::create_private_dir(&dir(&paths.root))?;
    let file = pending_file(&paths.root, &k);
    let mut bytes = read_or_empty(&file)?;
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    write_box(&file, &bytes)?;
    Ok(LockedNotesWaiting {
        waiting: (n + 1) as u32,
    })
}

/// `quick.waiting`: how many notes wait for the active vault (only the count, never the notes).
pub fn waiting(paths: &TreasuryPaths) -> Result<LockedNotesWaiting> {
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let n = count_for(&paths.root, &key(&paths.vault_id, &paths.db_path))?;
    Ok(LockedNotesWaiting { waiting: n as u32 })
}

/// With the vault unlocked: the waiting notes become one Inbox item per batch (a quick note to
/// confirm). Read-only sessions leave them waiting.
pub fn absorb(conn: &Connection, paths: &TreasuryPaths) -> Result<Vec<InboxItem>> {
    if conn.is_readonly(rusqlite::MAIN_DB).unwrap_or(true) {
        return Ok(vec![]);
    }
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let k = key(&paths.vault_id, &paths.db_path);
    let file = pending_file(&paths.root, &k);
    if file.exists() {
        // From here on the batch never changes: new notes go to a new box.
        let batch = dir(&paths.root).join(format!("{k}.{}.{BATCH_EXT}", crate::ids::new_id()));
        std::fs::rename(&file, &batch)?;
    }
    let mut out = vec![];
    for (batch, path) in batch_files(&paths.root, &k)? {
        let bytes = read_or_empty(&path)?;
        if count_lines(&bytes) > 0
            && let Some(item) =
                super::inbox::add_batch(conn, &t("nucleo-caixa-bloqueado-arquivo"), &bytes, &batch)?
        {
            out.push(item);
        }
        // Stored (now or by an earlier run): the plain copy goes away.
        std::fs::remove_file(&path)?;
    }
    Ok(out)
}

/// A vault left the list (`vaults.remove`): its waiting notes go with it, so no plain copy stays
/// behind for a vault that can no longer be unlocked here.
pub fn forget(root: &Path, vault_id: &str, db_path: &Path) -> Result<()> {
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let k = key(vault_id, db_path);
    let file = pending_file(root, &k);
    if file.exists() {
        std::fs::remove_file(&file)?;
    }
    for (_, p) in batch_files(root, &k)? {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "quick_pending_tests.rs"]
mod tests;
