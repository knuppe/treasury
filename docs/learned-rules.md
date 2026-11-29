# Learned rules and annual expenses in the forecast

Ways to reduce manual work without AI: category rules offered from what the person has already
categorized (in the list, right after a correction and in the import preview), categories
suggested from history, and last year's annual expenses estimated again in the balance forecast.

## Learned category rules

Categorizing is the app's most repetitive task. When the person has given the same category to
the same merchant three times, Treasury offers the ready-made rule. **The rule is only offered;
nothing is created or applied unless the person asks.**

A suggestion appears when, in the last 12 months (`rules::learned`, command `rules.learned`):

- at least 3 income or expense transactions with the same significant part of the description
  (`rules::significant_run`, the same one used by "create rule from transaction") have a
  category, and **all have the same one**. A different category in between removes the
  suggestion: there is no pattern;
- no active rule already sets the category of one of those transactions;
- the person has not dismissed the text (setting `rules.learned_ignored`, with the "Do not
  suggest" button).

Forecast transactions, transfers and split transactions are left out. Suggestions are sorted by
how many uncategorized transactions they resolve now; at most 20.

Where it appears:

- **Transactions › Rules**, in the "Suggested rules" panel: the text, the category, how many
  already have the category and how many do not. "Create rule" saves the rule (the same as
  `suggest_from_txn`, with the shortest text that does not match transactions of another
  category) and applies it to the uncategorized ones, with undo in the history.
- **To solve**, as an informational task ("2 category rules ready to create").
- **MCP**: `list_learned_rules` (read). The agent offers; creating still goes through the
  `create_rule` proposal.

The app does not record "corrections": it looks at the result. Three transactions from the same
merchant with the same category count as three corrections, whether they came from a manual edit,
the agent or a reviewed import.

### Right after a correction

The passive list waits for three transactions. Right after the person changes the category of a
transaction (the transaction dialog, the inline edit in the table or the bulk bar), the bar is
lower (`rules::learned::offer_for_txn`, command `rules.offer_for_txn` with `txn_id`, or
`txn_ids` for a bulk edit):

- the merchant (the same significant run) has no active rule that sets a category;
- at least **one** other transaction of the merchant in the last 12 months has the same
  category or none;
- no transaction of the merchant in the window has another category;
- the same exclusions as above: forecast, transfers, split transactions and the texts in
  `rules.learned_ignored`.

A non-blocking notice then asks "Always use Food › Bakery for 'padaria'? Sorts 6 more
uncategorized", with "Create rule" (the same as the panel: creates the rule and applies it to the
uncategorized ones, with undo in the history) and "Do not suggest" (adds the text to
`rules.learned_ignored`). A bulk edit gets at most one notice: the merchant that resolves the most
uncategorized transactions. The agent has no new tool: it already reads `list_learned_rules` and
proposes `create_rule`.

### A nameless Pix: by amount

Some descriptions name no one: "PIX ENVIADO", "TED ENVIADA 0611", only payment words and digits
(`rules::has_significant_word` is false). Grouping them by text would offer a rule for every
Pix. Instead, right after the correction (`offer_for_txn` only, not the passive list):

- the text is the first run of words without digits of the description (`pix enviado`);
- at least **2** other transactions of the last 12 months in the **same account** with the
  **same amount** (and so the same sign) and that text have the same category, and none has
  another one (uncategorized ones count as what the rule resolves);
- no active rule already sets the category, and the offer was not dismissed.

The rule has three conditions, all required: description contains the text, amount equals the
amount, account equals the account. The offer carries `by_amount` (account, amount, currency,
text and the method, "Pix" or "TED"), and the notice asks "Pix of R$ 180.00 in this account =
Cleaner?" (the category's own name, not the path). At the Basic level: "Is every Pix of R$ 180.00
from this account Cleaner?". "Do not suggest" stores the key `amount:<account>:<amount>:<text>` in
`rules.learned_ignored`, apart from the merchant keys: dismissing one amount does not dismiss the
others, nor the merchants.

## Fix once, apply always in the import preview

Each preview row carries `merchant_key`: the significant run of its description joined with a
space (`rules::merchant_key`, the same text the learned rules group by). The interface groups
rows by it; it never recomputes it.

- **Similar rows.** When the person picks a category on a row, the other rows of the same
  `merchant_key` and direction (income or expense) that still have no category (no rule, no pick
  of their own) take the same one. A strip above the table says "Applied to 4 more rows of
  'padaria' · Undo"; Undo takes the category off those rows again. A later pick for the same
  merchant replaces the earlier one on the rows it had filled.
- **Remember always.** The strip has a "Always remember" box, checked when the merchant has two
  or more rows in the preview. Checked, the commit sends a `learn` entry (`{index,
  category_id}`, one per merchant, from a row being written).
- **On commit** (`import.commit`, `plan_learning` in `import/engine.rs`), each entry becomes the
  rule `rules::suggest_for` builds from that row (the same as "create rule from transaction":
  the shortest text that does not match transactions of another category), created **in the
  import's change set**: undoing the import removes the rule too. The row itself and the rows of
  the file the new rule matches that the person did not touch take the category.
- **No second rule.** If an active rule already sets a category for that row, nothing is created
  and the rule comes back in `rule_conflicts`. Rows that are not written (skipped, duplicates)
  and kinds without a category (bill payments, transfers, contributions) learn nothing.
- **Summary.** The import notice lists the rules created ("Rule created: 'padaria' → Food ›
  Bakery") and the ones that already existed.
- **MCP.** `import_transactions` takes the same `learn` (index = position in `rows`); the rule
  goes in the import's proposal and the result lists `rules_created` and `rule_conflicts`.
  `import_statement_file` does not: the agent does not see the file's rows by position.

## Category from history, without a rule

When no rule gives a preview row a category, the preview looks at the merchant's history
(`suggest_from_history` in `import/engine.rs`): the income and expense transactions of the last
12 months with the same `merchant_key` and the same kind (not forecast, not transfers, not
split; the index is built once per preview).

- **Two or more, all with the same category:** the row comes with that category
  (`suggested_category_id`, `category_source = history`, `history_count`) and a small "from
  history" mark next to it. It is written like a rule's category, and the person can change it
  (a pick on another row of the merchant replaces it too).
- **Exactly one:** the row is not prefilled. The category comes as `history_hint_category_id`
  and shows greyed under the picker; a button above the table, "Accept N suggestions from
  history", turns all the hints into the person's picks.
- **Different categories in history:** nothing.
- **A rule always wins:** history is only looked at when no rule set the category
  (`category_source = rule` otherwise). Only income and expense rows, with a merchant key of 4
  characters or more, as in the learned rules.

At the Basic level the mark and the button use plain wording ("like the other times", "Use last
time's category on N rows"); nothing adds a column or a filter. The wizard's status chips filter by
row status only, so there is no "from history" chip.

Cost: a preview of 500 rows against the demo vault (793 transactions, debug build) went from
40.3 ms to 45.2 ms (median of 5).

## Annual expenses in the balance forecast

With only what is registered (forecast transactions, recurrences, card statements,
installments), vehicle tax (IPVA), IPTU, insurance and school supplies would show up as a
surprise in the forecast. So last year's **essential annual expenses** come back as an estimate
(`forecast::seasonal`, origin `seasonal`, label "annual expense (estimate)").

Rule:

1. The categories come from `goals::living::annual_expenses`, the same detection used for the
   emergency fund: spending in up to 3 of the last 12 complete months. Without 12 months of
   history, nothing is estimated.
2. Only **essential** categories (the "Essentials" and "Debts" spending groups). A one-off,
   non-essential purchase from last year, such as a trip, is not an annual obligation.
3. Each transaction in the category comes back **twelve months later**, in the same account and
   for the **same amount**, with the description "… (estimate based on the YYYY amount)". There
   is no inflation adjustment.
4. No duplicates. The estimate is not added if the category has an active recurrence, if there
   is a forecast transaction in the category within 45 days of the date, or if this year's
   payment has already been recorded in that window.

### Limitations

- **Credit card**: annual expenses paid by card are left out, because the forecast does not yet
  estimate future card statements by category.
- **Annual income** (13th salary, IR refund) is not estimated. The forecast errs on the
  conservative side.
- "How much can I spend today" does not change: it already subtracts the month's forecast
  bills, and the annual estimate is not a forecast bill.
