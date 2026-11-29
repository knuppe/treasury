# Duplicate detection in the import

When a statement, card file or list of transactions is imported, each row is compared with what
the vault already has, so the same money is never counted twice. The import preview shows the
result as the row status (New, Already noted, Possible duplicate, Duplicate, Error, Ignored) with
a note saying why. It applies to every way in: the import wizard, the Inbox, the e-mail
ingestion and the agent's `import_transactions`.

## The order of the checks

Each row goes through the checks in this order; the first one that matches decides
(`build_rows` in `import/engine.rs`):

1. **Duplicate, by bank id.** The same `FITID` (OFX) or bank id repeated in the file with the
   same content, or already recorded in the account: the row is not written. The same id with
   different content becomes `FITID#2`, `FITID#3`… The same id recorded in another account (the
   card file imported in the checking account) is also a duplicate, with a warning.
2. **Already noted.** The row is a transaction the person noted by hand (below). On commit the
   noted transaction is adopted; nothing new is written.
3. **Planned.** The row settles a forecast transaction (recurrence, bill to pay): same account
   and sign, amount up to 5% away (minimum 1.00), date up to 7 days away. The real transaction
   takes the forecast's category, member and recurrence, and the forecast goes away.
4. **Possible duplicate.** Same fingerprint (date, amount and normalized description), or same
   date and amount with a very similar description, or the cash entry the app created for a
   portfolio operation on that date and amount. Not written by default; the preview has a
   switch to include them.

## Already noted

The person noted "Padaria" by hand on the 5th; the bank shows "PAG*PADARIA SAO JOAO" on the 6th.
Without this check they became two expenses. Now the row comes as **Already noted**, with the
note "it is the 'Padaria' you noted on 05/10/2026".

**Which transactions count as noted by hand** (`manual_match`): same account and sign; income
or expense, or a transfer with a single leg; no import batch and no bank id; not forecast; not
an installment of a card purchase; not the cash entry of a portfolio operation (trade or income
distribution), which keeps its own check in step 4.

**The match:**

- the bank date from 3 days before to 5 days after the noted date;
- the **same amount**: matched, and adopted on commit unless the person turns on "Not the same";
- an amount up to 5% away (minimum 1.00): only a **possible** match, shown as "it may be the
  'Padaria' of 05/10/2026 (R$ 12.50)" with "It is the same" off. The row is imported as new unless
  the person turns it on; then the noted transaction takes the bank's amount;
- a noted transaction that is **split** and has another amount is never adopted (its parts
  would stop adding up); the note says so and the row comes in as new;
- several candidates: the same amount first, then the nearest date, then the most similar
  description. Each noted transaction matches one row only: with two identical bank rows and
  one noted transaction, only the first row matches.

**On commit** (`adopt_manual`) the noted transaction stays the same transaction: id, category,
splits, attachments, tags, member (and a "Family" answer), project, links and the description
the person wrote. It takes the bank's date and amount, the bank id and the import batch; on a
card, the statement of the new date. The bank's description goes into the notes ("Description
on the statement: …"). Rules do not count the row and do not rename it; if the noted transaction
has no category, the category suggested for the bank row (by a rule or by history) fills it.
Everything happens in the import's change set: undoing the import puts the noted transaction back
exactly as it was. An adopted row does not settle a forecast and is not offered as a duplicate.
If the noted transaction changed between the preview and the commit (deleted, or imported by
something else), the row is written as new.

**Importing the same file again.** With bank ids, the id now on the adopted transaction makes
the row a duplicate (step 1). Without them (a plain CSV), the adopted transaction keeps the
bank's fingerprint in its external id (`noted:<account>:<fingerprint>`, the same idea as the
`boleto:` and `pix:` ids of the payments module). The `fingerprint` column follows the visible
description after any edit, but the external id does not change, so the row is still a possible
duplicate of it and does not come back as new.

**The agent** (`import_transactions`, preview and commit in one call): rows with the same amount
are adopted and listed in `report.already_noted`; possible matches are imported as new and
listed in `report.possible_noted`, for the agent to tell the person.

## In the screen

The preview has the "Already noted" status chip, a summary ("12 new · 5 already noted · 2
duplicates"), the note on each row and the switch ("Not the same", or "It is the same" for a
possible match). The category of an adopted row shows "as you noted it". After the import, the
notice says how many were matched to what was already noted. At the Basic level the wording is
plain ("You noted it", "Not this one"), with no extra filter.

## In the code

- `import/engine.rs`: `dedupe` (step 1), `manual_match` and `mark_manual` (step 2),
  `planned_match` and `mark_planned` (step 3), `dedupe_possible` (step 4), `adopt_manual` and
  `adopted_external_id`.
- `RowStatus::AlreadyNoted`, `PreviewRow.manual_id` and `manual_possible`,
  `PreviewCounts.already_noted`, `RowOverride.same_as_noted`, `ImportResult.manual_matched`.
- The UI mock repeats the rules (`apps/desktop/src/api/mock/import.ts`).
- No migration.

## Limitations

- A transaction the app recorded from another document without an import batch (a payslip, a
  receipt, a loan payment or a tax payment registered by hand) counts as noted by hand: the
  statement adopts it and its link to the document stays.
- Only the cash entries of portfolio operations have their own check; a renamed imported
  transaction that is edited afterwards loses its bank fingerprint (the `fingerprint` column
  follows the new description), as before.
- A noted transaction that matches a bank row of another account (noted in the wrong account)
  is not found.
