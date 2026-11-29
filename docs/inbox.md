# File inbox

A folder on the computer that Treasury watches: a file dropped in it enters the vault and waits
for import. It is mainly for external agents (MCP), which cannot send Treasury the attachments of their
own chat: instead of copying the file as base64, they save it in the folder and
import it by id. It lives at Transactions › Inbox.

## How it works

- **Inbox folder**: default `~/Treasury/Inbox` (setting `inbox_folder`; empty = default),
  watched while the vault is open (setting `watch_inbox`, on by default; Settings ›
  Appearance and use). The app shell reads the folder every 3 s (`apps/desktop/src-tauri/src/inbox.rs`) and
  `list_inbox` also reads it before answering, so a file shows up within seconds. Settings ›
  Preferences: the folder can be typed or chosen with the system dialog; empty = the default local
  folder. A folder that looks cloud-synced (under iCloud Drive's `Library/Mobile Documents`,
  `Library/CloudStorage`, or named Dropbox, Google Drive, OneDrive) shows a privacy notice: the note
  and the photo pass through the person's own cloud; the vault never leaves the computer.
- **Reading** (`import/inbox.rs`): only regular files directly in the folder; hidden and partial files
  (`.crdownload`, `.part`, `.tmp`…) are left out; a file changed less than 1 s ago waits for the
  next read (copy in progress). Up to 20 MB; a larger one stays in the folder and a warning is shown.
- **Cloud-synced folders**: the folder may live in iCloud Drive, Dropbox, Google Drive or OneDrive, so
  the phone can drop notes and photos in it. A file not downloaded to the computer yet waits for the
  next read instead of becoming `unrecognized`: iCloud's `.name.icloud` stubs, empty files, files
  macOS marks "dataless" (the File Provider placeholders) and, on Windows, files marked offline or
  "recall on access".
- **Type by content**: the same `import.sniff` as the import (OFX/CSV, brokerage note,
  B3 report, pension statement, receipt, image, quick note). An unknown type becomes an
  `unrecognized` item without breaking the read.
- **Stored in the vault**: the content goes to `inbox_item` (inside the encrypted database) and the file
  leaves the folder. The SHA-256 is unique: the same file again leaves the folder without creating another item.
  `inbox_item` stays out of the change history (like the email queue); what counts for
  undo is what the import writes.
- **States**: `pending`, `imported`, `dismissed`, `unrecognized`.

## Quick notes

The phone as a notepad: a `.txt` saved in the Inbox folder with one expense per line
(`import/quick_note.rs`, kind `quick_note`).

- **Line formats**:
  - `2026-11-29;12,50;padaria`: date, amount and description separated by `;` (or a tab);
  - `12,50 padaria`: amount and description; `padaria 12,50` (amount last) also works;
  - `29/11 12,50 padaria`: a date first also works without `;`.
- **Date**: `YYYY-MM-DD`, `DD/MM/YYYY`, `DD/MM/YY` or `DD/MM` (the year of the file's date). A
  line without a date takes the **file's date**: its modification time (local day) when it
  reached the folder, kept with the item. Nothing in the repo used dates in file names, so the
  name is not read.
- **Amount**: comma or dot decimals (`12,50`, `12.5`); `1.234,56` with thousands; a single dot
  followed by three digits is a thousands separator (`1.234` = 1,234.00). `R$`, `$`, `€` and `£`
  are accepted before the number.
- **Sign**: a line is an **expense** unless it starts with `+` (or the amount does: `+40`), which
  makes it **income**.
- **Extras**: `#tag` words become tags of the transaction; `@account` picks the account by name,
  ignoring case, accents, spaces and punctuation (`@contacorrente`), or the only active account
  whose name starts with it (`@nubank`). An unknown `@account` keeps the line and asks for the
  account.
- **Recognized as a note** when the name ends in `.txt`, the file is text up to 256 KB, and the
  lines read are at least as many as the lines not read (a shopping list without amounts stays
  `unrecognized`).
- **Preview** (`import.note_preview`, with `inbox_id`, or `filename` + `content_base64` + `date`
  from the import window): each line is a draft with the account and category suggested from
  history (`transactions::suggest`: the same description recorded before). Lines that cannot be
  read (no amount, zero, no description, a date that does not exist or is more than 10 years ahead)
  come in `unread` with the reason, shown as written; they are never dropped.
- **Recording** (`import.note_commit`): the chosen lines, one ("Record" on the line) or all
  ("Record all"), with the account and category the person changed. They become **ordinary manual
  transactions** in one change set (undo in the notice and in the history): no import batch and no
  bank id, so the bank statement imported later adopts each one as "Already noted"
  ([import-matching.md](import-matching.md)). A line already recorded is not recorded again; the
  lines recorded are kept with the item (setting `inbox_note:<id>`) and count only while their
  transaction exists, so undoing brings the line back.
- **Closing the item**: the item becomes `imported` once every line read is recorded and there are no
  unread lines, or the person ticks "Remove from the inbox even with unread lines". Until then it
  stays in the Inbox. (The file itself already left the folder when it was stored in the vault.)
- **Noted with the vault locked**: the quick window keeps notes taken with the vault locked in a
  local box outside the vault, never in the Inbox folder; each Inbox read with the vault
  unlocked (also with the folder watch off) turns that box into one quick note item, "Anotado
  com o cofre bloqueado", reviewed and recorded as above
  ([quick-entry.md](quick-entry.md#noting-with-the-vault-locked)).
- Quick notes are not offered from the Downloads folder, and the ingestion e-mail treats a `.txt` as an ordinary piece; dropped
  in the import window, a `.txt` note opens the same review.
- **Basic level**: plain wording in the review. The Inbox tab itself is not in the Basic layout
  (unchanged); the "Review" notice opens it.

## MCP

- `list_inbox` (read; `import.inbox_list`): reads the folder and lists the items with id, name,
  size, `detected_kind`, `label` and `status` (`include_done` brings the imported and
  dismissed ones). A `quick_note` is recorded by the person in Treasury; there is no MCP tool to
  record it.
- The preview and import tools that take `files` (statement, PDF card statement, brokerage
  notes, payslip, receipt, pension statement, FGTS) also accept:
  - `inbox_id`: the inbox id (one or several). The server swaps it for `files` with the stored
    content, before validation (`mcp/inbox_files.rs`); the preview is the same as for a base64 upload.
  - `path`: a local path, only inside the allowed folders (Downloads and the inbox folder,
    resolved without `..` or shortcuts); outside them, refused with a message listing the folders. Up to 20 MB.
- After a successful import (`import_*`) with `inbox_id`, the item becomes `imported`.
  Since agent writes become proposals, "imported" here means "handed to the
  import"; what writes the data is still the approval of the proposal.

## Interface

- Transactions › Inbox: the items with type, size and date; "Import" opens the single
  import window with the file (the right importer for each type) and, once
  imported, the item leaves the list; "Dismiss" removes it without importing.
- A notice when a file arrives (`inbox://new`), with "Review".

## In the code

- `crates/treasury-core/src/import/inbox.rs` (reading and items), `import/quick_note.rs` (quick
  notes), `import/quick_pending.rs` (notes taken with the vault locked),
  `crates/treasury-core/src/mcp/inbox_files.rs`
  (swap of `inbox_id` and `path` for `files`), `apps/desktop/src-tauri/src/inbox.rs` (periodic
  reading); table `inbox_item` (V162).

## Limitations

- The folder is read every 3 s (like the Downloads folder), without file system events.
- The phone shortcut and the step-by-step guide for the phone are published on the site, not here.
