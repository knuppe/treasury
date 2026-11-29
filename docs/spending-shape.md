# Fixed, variable, can be cut

A dashboard card that splits the month's expenses into three parts: what is **fixed** (it comes back every month), what is **variable** (it changes from month to month) and what **can be cut** (spending in non-essential categories). Inside "fixed", a sub-line shows the subscriptions that could be canceled. Beside the total, "still to come" shows the fixed bills that are still due this month.

It only reads existing data: no new field, no setting.

## Rules

- **Same total as the dashboard.** The three parts add up exactly to the month's expenses of the dashboard's month flow (`reports.dashboard` › `flow.expense`): same date basis (accrual or cash, the `budget_basis` setting by default), same member slice, split parts by their own category and member, card purchases by purchase date (accrual) or statement due date (cash), refunds reduce their part, currencies without an exchange rate stay out. Each transaction is converted once, as in the month flow; the parts of a split in another currency share that conversion, and the rounding cent goes to the largest part.
- **Fixed**: expenses of a transaction tied to a recurrence (`txn.recurrence_id`), detected as a subscription or fixed-bill charge ([subscriptions.md](subscriptions.md)), or that paid a contract installment (`loan_installment.txn_id`). Contract installments are included because they are a fixed commitment and because "still to come" already counts them.
  - **Of which can be cut** (`fixed_can_cut`): the part of the fixed in categories of the Non-essential spending group, such as streaming or a club. A contract installment always counts as Debt, never here, whatever its category.
- **Can be cut**: the other expenses (not fixed) in categories of the Non-essential group. The card links to Transactions filtered by these categories, the month and the member (`can_cut_category_ids`; the filter includes subcategories).
- **Variable**: everything else: Essential, Debt and Future categories, and uncategorized expenses. Uncategorized spending is not called "can be cut": the card does not claim what nobody classified (the spending groups report, `reports.spend_groups`, still places it under Non-essential for the 50/30/20 targets).
- **Future group**: it follows the month flow. A Future category used on an expense (a monthly private pension booked as an expense) is in the total, as fixed when it is recurring and variable otherwise, never "can be cut". Investment contributions and transfers to goal accounts are not expenses in the month flow, so they stay out here too; the spending groups report shows them under Future.
- **Still to come** (`still_to_come`): the "fixed bills still due" of [How much can I spend today](forecast.md) (`forecast::daily_allowance` › `fixed_remaining`): planned expenses after today and the month's contract installments without a planned transaction. Only in the current month and in the family view (it is not split by member); `null` otherwise. It is shown beside the total and never added to it.
- **Subscriptions** are detected over the last 2 years from today, so in months older than that only recurrences and contract installments count as fixed.

## Basic level

The card is on the dashboard at every level. On the Basic dashboard it comes right after the basic cards (emergency reserve and where the money went), before the tip of the day. In the full dashboard it is card 09, after "Uncategorized". The plain wording (`.simples`) calls the parts "Fixed bills", "Day to day" and "Can be cut", and the sub-line "Subscriptions you could cancel".

## In the code

- Command: `reports.spending_shape { month?, basis?, member_id? }` (read only). MCP tool: `get_spending_shape`.
- Code: `crates/treasury-core/src/reports/spending_shape.rs`; tests in `reports/tests_spending_shape.rs`.
- Interface: `apps/desktop/src/features/dashboard/SpendingShapeCard.tsx`; mock in `apps/desktop/src/api/mock/ledger/spendingShape.ts`.
