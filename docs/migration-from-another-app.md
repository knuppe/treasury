# Bringing the history from another app

Someone who kept their money in another app, or in a spreadsheet of their own, can bring that
history in one go: the accounts, the categories and every transaction, from a CSV or a
spreadsheet (.xlsx, .xls, .ods). It opens from the import window ("Bring from another app"),
from the next step of a vault with little history and, at the Basic level, as the second
shortcut of the dashboard on first use, right after "Record an expense". Everything is written
in one change set, so one undo takes it all back.

## The steps

1. **File and columns.** The columns are recognised by their header, in Portuguese, English and
   Spanish, and the person adjusts them:
   - date (and its format), amount with sign, or in and out in two columns, description;
   - account, category, subcategory;
   - under "More options": tags, notes, kind (income, expense, transfer) and family member.

   A spreadsheet is read from its sheet with the most rows; dates and numbers typed in cells
   come in as such.
2. **Accounts.** Each distinct account name of the file (or a single "no account in the file"
   when there is no account column) shows its row count and total. It goes to an account of the
   vault with the same name (ignoring case and accents), to a new account (name, kind and
   currency; a credit card also asks for the closing and due days) or is left out. A new account
   opens on the first day of its history.
3. **Categories.** Each distinct category shows its row count and total. One with the same name,
   parent and kind as a category of the vault is matched by itself; otherwise the person creates
   it, picks one of theirs ("use this one") or leaves the rows uncategorised. `Parent > Child`
   in the category cell, or a subcategory column, becomes a parent and a child (the parent is
   reused when the vault already has it). Whether a category is income or expense comes from
   the sign of most of its rows.
4. **Preview, per account.** New, already noted by hand, already in the vault, errors. Two rows
   of two accounts of the file on the same day with opposite amounts (and kind "transfer", when
   the file has the kind column) are shown as a transfer pair to link; the person unticks the
   ones that are not.
5. **Confirm.** A large migration makes a backup first (the same threshold as the statement
   import). The accounts, categories, transactions and links go in one change set.
6. **Check the balance of each account.** The person types today's balance of each account. The
   difference goes in through the balance check (`accounts.sync_balance`), with the adjustment
   dated on the first day of the account's history (`adjust_from`) instead of today, so the
   balance is right from the start; the mark itself records today's balance.

## Rules

- **Sign.** The amount is relative to the account (negative = out). A file that writes every
  amount as positive and says the kind in a column is fixed: an expense with a positive amount
  becomes negative, an income with a negative one becomes positive.
- **The file's category wins** over rules and history; rules and the merchant's history only
  fill the rows that came without a category. "Leave uncategorised" leaves the row empty.
- **Tags, notes and member** come from the file. A member is matched by name; names that are not
  in the family are listed, and those rows keep the member of the account.
- **Duplicates.** Each account's rows go through the statement import
  ([import-matching.md](import-matching.md)): duplicate by bank id, already noted by hand,
  planned, possible duplicate. Bringing the same file a second time finds the accounts and
  categories created the first time and shows the rows as already in the vault; nothing is
  written twice unless the person includes the possible duplicates.
- **Transfers.** A row of kind "transfer" without a pair stays a single transfer leg (out of
  income and expenses). Accounts marked "always link" are linked as in any import.
- Recognition is by the format of the columns only: there is no list of other apps.

## In the code

- `crates/treasury-core/src/import/migrate.rs`: `import.migrate_detect`,
  `import.migrate_plan`, `import.migrate_preview`, `import.migrate_commit`.
- `CsvMapping` has the optional `account_column`, `category_column`, `subcategory_column`,
  `tags_column`, `notes_column`, `kind_column` and `member_column`; `csv_file::parse` reads them
  into `CsvRow.extra`.
- The rows are split per account and go through `build_rows`; the statement commit is split in
  `plan_commit` and `write_commit`, so every account is written inside one `ctx.write`.
- `accounts::sync::SyncBalanceArgs.adjust_from` dates the adjustment of the balance check.
- `attention::ladder::NextStep.alt_action` and `alt_route` offer the migration while the first
  rung lacks history.
- Interface: `apps/desktop/src/features/import/MigrationWizard.tsx` (`?migrar=1` opens it);
  mock: `apps/desktop/src/api/mock/migrate.ts`.
- No migration. No MCP tool.

## Limitations

- Only the transactions: budgets, goals, recurrences, investments and attachments of the other
  app are not brought.
- Rows are not edited one by one in the preview; after the migration they are edited as any
  transaction.
- Amounts are read with the decimals of each account's currency; the totals of the account and
  category steps are in the family's currency.
- A spreadsheet is read from one sheet only. The interface mock reads CSV only.
- Transfer pairs are found inside the file only; a transfer to an account that is not in the
  file stays a single leg.

## Performance

Measured with 10,000 invented rows in four accounts (development build, a laptop): preview
about 0.8 s, commit about 1 s, undo about 0.8 s, about 230 MB peak memory for the whole test
process (`migrate_ten_thousand_rows`, an ignored test in `import/tests_migrate.rs`).
