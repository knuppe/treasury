# Settlement between members

When two or more people split the house bills, each one pays some of them from their own
account, and at the end of the month the question is always the same: of what belongs to the
house, how much did each one pay, how much was each one's share, and who owes whom. The
settlement answers it on the **Family** screen, in the **Settlement** tab:

> Ana paid R$ 2,840 of the house expenses, her share was R$ 2,528. Beto owes Ana R$ 312.

It is a report: no other number of the app changes (cash flow, budget, each member's finances
and net worth stay as they are). Core in `crates/treasury-core/src/household/settlement.rs`,
interface in `apps/desktop/src/features/settlement`, mock in `apps/desktop/src/api/mock/settlement.ts`.

## The rules

- **House expense:** an expense (or a split part) in a category marked as the house's
  (`category.shared`, migration V7, off for every category until the family marks it). The
  exceptions go through what already exists ([members.md](members.md)):
  - a member chosen by hand (`member_origin = 'manual'` with a member) on a transaction of a
    house category makes it personal;
  - "Family" chosen by hand (`member_origin = 'manual'`, no member) on a transaction of another
    category makes it a house expense.
  - A split part with a member counts as chosen by hand; a part without one follows the
    transaction.
  - Forecasts (`planned`) and transactions in another currency than the base one stay out. The
    month is the transaction date (a card purchase counts on the purchase date).
- **Who paid:** the sole holder of the account or card it left from. A joint account (two or
  more holders, or none) is the house paying: the expense is listed, but stays out of the split
  (`outside_total`). An account of someone who does not take part is treated the same way.
- **Each one's share** of what the participants paid:
  - **equal parts** (half and half with two people);
  - **by income:** proportional to each one's income of the 12 months ending in the month, the
    same per-member slice as the rest of the app (`reports::month_flow_scoped`). With no income in
    those months the split falls back to equal parts and says so (`income_fallback`);
  - **typed percentages**, whole numbers that add up to 100.

  The shares add up to the total cent by cent (largest remainder).
- **Split chosen by hand:** one expense paid by a participant can carry its own split instead of
  the month's: all of it for one person (Beto's dinner that Ana paid goes entirely to Beto) or
  amounts typed per participant that add up to the expense (`custom_splits` in the setting, by
  transaction and split part). The month's split applies to the rest of the total
  (`custom_total` is the part split by hand), and each one's share is the month split of the rest
  plus their typed amounts. If the expense amount changes later, the typed amounts work as
  proportions of the new amount; if a member with a nonzero part stops taking part, the expense
  goes back to the month's split. An expense from a joint account stays out of the split, so it
  cannot have its own.
- **Already settled:** transfers from one participant's sole-holder account to another's, in the
  month. All count by default; each one can be marked **"not a settlement"** (a gift, a loan)
  and stops counting. Transfers to or from a joint account are not between two people.
- **Balance:** for each participant, `paid − share + sent − received`. Positive, the others owe
  them; negative, they owe. Who owes whom comes from the balances (the largest debtor pays the
  largest creditor first; with two people there is one line).
- **Accumulated balance:** the balances added up from the start month to the month shown
  (`accumulated_debts`): what is left to settle. A month before the start shows the month and no
  accumulated balance.

## Setup

The tab appears only after a guided setup of three questions, opened from the "Split the house
expenses" card on the Family screen (shown with two or more active members):

1. **Who takes part** (two or more active members; all start checked).
2. **How to split** (equal parts, by income or percentages) and the start month.
3. **Which categories are the house's.** The usual categories of the initial set (Housing and its
   subcategories, Groceries, Home insurance, `categories::house_suggestions`) come checked as a
   suggestion, with the others below. Nothing is marked until the person clicks **Finish**.

"Adjust the settlement" reopens the same questions with the current answers; "Turn off the
settlement" removes the setup (the categories stay marked). Once the settlement exists,
Settings › Categories shows a **House** toggle on each expense category; a new subcategory
starts with its parent's.

## The tab

- The month, with the previous and next months.
- The sentence: the participant with the largest balance, what they paid, their share and who
  owes whom in the month; under it, each participant's paid amount, share and percentage.
- **Balance since** the start month and **Record settlement**, which opens the transfer dialog
  filled in: from the debtor's everyday account in their name only to the creditor's, with the
  accumulated amount and the description "House settlement". Recorded, it counts as a settlement
  transfer.
- **What entered:** the month's house expenses, with who paid ("The house" for a joint account)
  and why ("Family, chosen by hand" for the exceptions). Every column sorts. The **Split**
  column shows the month's split as a ratio ("50/50", "60/40"), "All Beto's" or each one's
  amount; its button (or Enter on the row) opens **Split of this expense**, with
  three choices: like the other expenses, all for one person (and whose) or amounts typed per
  participant, saved once they add up to the expense. When some expenses have their own split,
  each participant's line breaks the share down ("50% of R$ 3,726.91 under the usual split +
  R$ 5,138.87 chosen by hand") and a note says how much was split by hand and that the rest follows
  the month's ratio.
- **Transfers between you,** each with "Not a settlement" or "Count as settlement".

**Levels.** Both tabs of the Family screen (Members and income, Settlement) are at the Basic
level: the settlement only exists when someone set it up, so whoever sees the tab chose it. At
"Very simple", the accumulated balance reads "What is left to settle since…" and each member's
line is a full sentence.

## Commands

- `household.settlement_setup` (read): `config` (`null` before the setup), the house categories
  and the suggested ones.
- `household.settlement_configure {participants, mode, weights?, start_month?, category_ids?}`:
  saves the setup in the `household.settlement` setting and marks exactly `category_ids` as the
  house's (in the change history: undoing it unmarks the categories; the setting is not undone).
- `household.settlement {month?}` (read): the report (`Settlement`).
- `household.settlement_transfer {transfer_id, excluded}`: "not a settlement" or counting again.
- `household.settlement_entry {txn_id, split_id?, amounts?}`: the split of one house expense paid
  by a participant, `amounts` in cents by member (they must add up to the expense; `split_id` is
  required for a split transaction); `amounts` `null` or missing goes back to the month's split.
  The report shows it in `entries[].shares` and `custom_total`.
- `household.settlement_off`: removes the setup.
- `categories.update {shared}` and `categories.create {shared?}`: the house flag of one category.
- MCP: `get_household_settlement` reads the report. Recording a settlement is the existing
  transfer proposal (`create_transfer`, from `from_account_id` to `to_account_id` of the debt).

## Out of scope

Roles per member in the vault, and two computers writing the same vault: the settlement is read
from the one vault the family keeps.
