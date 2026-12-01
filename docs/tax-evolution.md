# Evolution of the taxes

The **Evolution** section of the **Taxes** screen compares the family's estimated taxes year by
year, up to ten years back, and lists the changes of the rules in force in that period, each with
its legal basis. It is the same estimate as the rest of the screen ([taxes.md](taxes.md)), run
once per year; nothing new is estimated here.

The section works in any country, with the data that country has. What only Brazil has (the
destination of the tax, the city's revenue) stays Brazil-only, because each year is an ordinary
estimate.

## The series

- **Years:** from the first year with transactions, payslips or an income statement inside the
  window (ten years by default), to the current one. A year without data inside the series
  keeps its place, empty, so the chart does not hide the gap.
- **Per year:** the totals in the three scenarios, the parts (consumption, income tax, social
  security, property, investment income, other), the gross income, the share of income that
  went to taxes, the work days and the version of the tax data used.
- **Main measure: share of gross income.** A percentage does not mix inflation or a raise into
  the comparison. Amounts in money are the second reading, nominal or in today's money.
- **Current year:** it is partial (until today) and the axis marks it with `*`. Beside the
  chart, this year is compared with the **same period** of last year (1 January to the same day;
  29 February becomes the 28th): the estimate of last year runs with an end date
  (`EstimateArgs.to`).
- **A period cut short** cannot use an income statement, which covers the whole year: that
  period uses the payslips (up to the month of the end date) or the estimate from the net salary.

### Today's money

With "Today's amounts", each year's amounts are multiplied by 1 + the inflation from the
**middle of the year's period** (taxes are paid along the year) to the reference day, through
`indices::deflator_factor` (IPCA in Brazil, the country's inflation elsewhere). The reference day
is today or, when the index of the current month is not out yet, the first day of the most
recent month it covers (up to three months back). The share of income does not change. A year
whose period has no index data keeps the nominal amounts, and a note says so.

## What changed in the rules

A dated list, generated from the dated data itself: when two consecutive versions of a rule
differ, the app builds one line from a sentence template in the catalog
(`nucleo-evolucao.ftl`), with no adjective. Only what has an official act and is in the app's data
enters the list; there is no news.

- **Income tax** (monthly table): the exempt limit, other bracket limits or rates, the
  simplified discount, the deduction per dependent and the reduction (added, removed, changed).
- **Employee social security:** the ceiling, the first band (it follows the minimum wage), the
  other bands and the rates.
- **Employer rates (Brazil):** the dated rates of the employer charges
  ([brazil/employer-charges.md](brazil/employer-charges.md)); today only the payroll relief
  changes (the part on payroll: 5% in 2025, 10% in 2026, 15% in 2027, 20% from 2028).
- Each line carries the month the new rule starts, the values before and after, the act of its
  area (Brazil's tables keep the income tax act and the social security act apart) and the
  sources of the table.
- The screen shows the last three, with "See all". The sources dialog has the links.

## Notices on the screen

- One discreet line ("Approximate estimate, computed from the public laws and tables") and one
  "How we calculate and sources" link, which opens the screen's sources dialog. The section has
  no notice box of its own: the screen's mandatory notice covers it.
- **Consumption percentages carry no date yet:** every year uses the same percentages (the
  current data version), because the official source has no yearly figure at that detail. The
  section says so once.
- **Before the oldest payroll table** (January 2023 in Brazil), a salary estimated from the net
  pay has no income tax or social security: the estimate of that year carries a note with the
  number of months left out, and the series says from when the tables exist.
- **Basic mode:** one sentence ("In 2026, about 23% of your income went to taxes; in 2025, 22%.
  Estimate.", made-up numbers) and the small chart; the measure selector, the same-period
  comparison, the notes and the rule changes wait under "See details".

## Old payroll rules (Brazil)

The Brazilian data has the monthly income tax and employee contribution tables from January 2023
on, so the three last years compare with 2023 as the baseline. Each table keeps its `from`, legal
basis and sources; the values and their sources are in
[tax-data/br.md](tax-data/br.md#2-personal-income-tax-irpf).

## Time

Measured with a demo vault of three years copied to ten (about 9,800 transactions), debug build:
the whole series (ten estimates plus the same period) takes about 190 ms, one estimate about
17 ms. There is no cache.

## In the code

- `crates/treasury-core/src/tax_burden/history.rs`: `history(conn, TaxHistoryArgs)` →
  `TaxHistory` (`years`, `same_period`, `rule_changes`, `notes`, `real_as_of`). Each
  `TaxHistoryYear` takes new optional blocks as new `Option` fields without changing the
  others; `employer` (Brazil) carries what employers paid because of the CLT jobs
  (`public_total`, `worker_total`), corrected like the other amounts and never in `totals`. The
  yearly table of the screen shows it in its own column.
- `crates/treasury-core/src/tax_burden/changes.rs`: `rule_changes(ds, region, from, to)` →
  `Vec<RuleChange>`. Each source of changes is one collector in `COLLECTORS`: the payroll tables
  and, with Brazil's data, the dated employer rates (`employer::rate_changes`); the dated
  consumption and IPVA rates will be one more line there.
- `EstimateArgs.to` (end date inside the year) in `tax_burden/mod.rs`; the note for salary months
  with no table comes from `history::uncovered_note`.
- Command `tax_burden.history` (read-only) and MCP tool `get_tax_history` (`years`, `real`).
- Interface: `apps/desktop/src/features/taxburden/Evolution.tsx` and `evolutionChart.ts`, hook
  `api/hooks/taxHistory.ts`, mock `api/mock/taxHistory.ts`, texts in `impostos-evolucao.ftl` and
  `nucleo-evolucao.ftl`.
- Tests: `tax_burden/tests_history.rs`, the 2023 and 2024 cases in
  `tests/fixtures/ir-paises/casos-brasil-2023-2024.json` (`tests_countries.rs`), and
  `features/taxburden/evolution.test.tsx`. The time test is
  `cargo test -p treasury-core history_time -- --ignored --nocapture`.

## Limitations

- It is an estimate, year by year: a past year's estimate may change when a piece of data is
  corrected in a new version of the app; each year shows the data version used.
- Consumption and IPVA rates have one value, with no date, so the consumption part changes from
  one year to another only because spending changed.
- The list of changes covers only the rules the app has dated: payroll tables today. A change
  that is not in the data does not show.
- It does not split what changed because of the family's income and spending from what changed
  because of the rules (that needs every rule dated).
- The same period of last year uses the payslips or the net salary, never the income statement.
