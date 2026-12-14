# Calculators

The Calculators screen is for testing an idea without touching the vault: nothing is saved, and the
calculations run instantly, in the interface (`apps/desktop/src/features/calculators/math.ts`, with tests
in `math.test.ts`). It is useful for people who are just starting and have no data in the app yet.

## The calculators

| Tab | Inputs | What it shows |
| --- | --- | --- |
| Compound interest | initial amount, monthly contribution, yearly return, term, inflation, management fee | final balance, the same in today's money, total contributed, return, cost of the management fee and the year-by-year evolution |
| Living off income | monthly spending (in today's money), return above inflation, current net worth | the net worth that pays the spending from the return alone, how much of the spending the current net worth already covers and how long it lasts while withdrawing the spending |
| Cash × installments | cash price, installment amount and number, first installment today or not, return on the money | hidden interest in the installments (per month and per year), installment total, installments in today's money and which option costs less today |
| Rent × buy | price, down payment, purchase costs, financing interest and term, Price or SAC, rent and adjustment, appreciation, maintenance and property tax, investment return, inflation, horizon | net worth of the buyer and of the renter at the end (and in today's money), property value, outstanding balance, first installment and interest paid |

In a vault set to Brazil there is a fifth tab, **Consórcio × invest × finance**, described in
[its own section](#consórcio--invest--finance-brazil): unlike the others, its account lives in the core.

## Calculation rules

- An annual rate becomes monthly through the equivalent rate, (1 + a)^(1/12) − 1, never by dividing by 12.
- Contributions at the end of each month. The management fee comes out of the return:
  (1 + return) × (1 − fee) − 1.
- "In today's money" divides by the inflation accumulated over the term.
- Living off income is the simple version (a perpetuity with the real return). It does not consider INSS,
  taxes or spending that changes with age; the screen leads to the full retirement plan.
- The hidden interest in the installments is the rate that equates the present value of the installments to the cash
  price (bisection). No interest, when the installments add up to at most the cash price.
- Rent × buy: both paths spend the same money each month. The buyer pays the installment
  and the property costs. The renter pays the rent and invests the down payment, the purchase costs and the
  difference of each month; if the rent goes above the buyer's cost, it is the buyer who invests
  the difference. The rent is adjusted once a year.

## Official references

The `indices.references` command (core, `indices/references.rs`) returns, only from what has already been
collected and each with its date:

- the reference country's basic interest rate (the Selic target in Brazil), from the catalog's interest series;
- the CDI of the last business day, annualized over 252 days (Brazil only);
- inflation over the last 12 official months (IPCA in Brazil, the country's inflation series in
  the others); projections are not included;
- savings under the Central Bank rule: 0.5% per month with the Selic above 8.5% a.a., otherwise 70% of the
  Selic, without the TR (Brazil only).

The rates never change on their own: they appear at the top of the screen and in "Use …" buttons next to each
field, which only fill in when the person clicks. With no indices collected, the screen asks for the rates by hand.

## Consórcio × invest × finance (Brazil)

A consórcio is a group that pays monthly installments into a common fund; each month some members
receive the credit, by draw or by bid. The tab compares the numbers of a proposal with two other ways
to get the same asset: investing the same installments and buying in cash, and financing today.

Where it runs:

- the account is in the core (`crates/treasury-core/src/debt/consortium.rs`, command
  `debt.consortium_simulate`, read-only, nothing saved), so the screen and the agent's tool
  `simulate_consortium` give the same answer. This is the exception to D41;
- `debt.consortium_reference` returns the official averages, the index windows the vault has and the
  rent the family already pays;
- the interface mock has the same account (`apps/desktop/src/api/mock/consortium.ts`), checked against
  the core's reference values in `consortium.mock.test.ts`;
- outside Brazil the tab is not shown, the commands refuse and the tool is hidden.

Inputs. A quick simulation asks for three things, at every level: the kind of asset, its price and
the money already saved. For a home it also asks the rent paid today, which is what gives an early
contemplation its value. Everything else starts from the official numbers, filled in by the core:

- group term and total administration fee: the Banco Central average for that kind of asset;
- return of the person's money: the vault's CDI of today, or the CDI's ten-year average when that is
  lower. The account holds one rate for the whole term, which can be decades, so today's CDI only
  stands while it is not above its own long average; a note in the result says when the average was
  used, and "Use the ten-year CDI average" brings it back after the person types another rate;
- correction of the credit and of the price: twelve months of the INCC (homes) or the IPCA (the rest);
- financing: the Banco Central average rate, over 360, 48 or 36 months.

The block "What the account assumes" lists these numbers with their source and date, so a short form
never hides what it took for granted. A number the person types replaces the official one and is
marked as theirs; the "Use Banco Central average" button brings the official one back.

"Adjust the numbers" opens the rest, for whoever has a proposal in hand. It stays folded at every
level, the full one included (`always` in `MoreOptions`), because nobody needs some thirty fields in
view to get an answer:

- contract: term, administration fee, reserve fund, monthly insurance, fee charged up front, yearly
  correction of the credit;
- my money: yearly return, tax on the return (regressive table or exempt), horizon;
- bid: free bid, embedded bid and whether the bid shortens the term or lowers the installment;
- the group's own numbers (quotas waiting, contemplations by draw and by bid per month);
- financing: total yearly cost (CET), term, SAC or Price, down payment;
- cost of waiting, for assets other than a home;
- "if I leave in month X" and the contract penalty.

What it shows:

- the three paths side by side: when the asset arrives, first and last installment, total paid and
  the **cost in today's money**. All three end with the same asset, so the cost is what is compared:
  every payment plus the cost of waiting, brought to today at the net return of the person's money;
- the **break-even**: until which contemplation month the consórcio costs less than investing and
  than financing, with the approximate odds of a draw until then for someone who never bids;
- "the race": the month in which investing the same installment buys the asset in cash;
- a chart of the difference by contemplation month, with a slider to pick the month. At the Basic
  level the chart and the next item wait behind "See the account in detail". The slider sits under
  the month axis and the mark and the sentence below follow it at once (the chart is redrawn
  without animation). Without a bid and without a cost of waiting the month changes nothing, so a
  sentence stands in for the chart instead of two level lines. With a bid the curve has a step
  every 12 months (the bid is a share of the credit, corrected once a year), and a line says so;
- the plan at its two ends, as a yearly rate over the contract's index: contemplated in the first
  month it is a loan, in the last month it is a savings plan that yields less than the index. The
  months in between only get the difference in money, because the cash flow changes sign more than
  once and has no single rate;
- what comes back when leaving the group, and the fixed warnings.

Rules of the account:

- the installment is (1 + administration fee + reserve fund) ÷ term of the **current** credit, and
  the credit is corrected once a year by the contract's index. The asset's price follows the same
  index, and the credit equals the price;
- a free bid pays installments ahead; an embedded bid comes out of the credit, and the person tops
  up the price;
- the invest path deposits the savings and then the same installment the consórcio asks. Each
  deposit pays income tax on its own gain by the regressive table (22.5% to 15%) when the asset is
  bought. The discount rate is the gross return with 15% tax (or the gross return, when exempt);
- the financing has no monetary correction: the CET is the whole cost;
- without a cost of waiting, an early contemplation has no value in the comparison, and the result
  says so. With rent, the earlier the credit comes, the less rent is paid;
- draw odds: each month the group contemplates some quotas by draw and some by bid, and whoever never
  bids waits for the draw. Without the group's numbers, the split is the official share of
  contemplations by draw. It is an approximation and is always shown as one;
- leaving the group returns only the common-fund share (Law 11,795/2008, art. 30), when the quota is
  drawn among the excluded members or at the end of the group.

Official numbers. The table of averages is embedded and dated (base date June 2026): administration
fee, term, average credit, share of contemplations by bid and share of excluded quotas per segment,
from the Banco Central's open data (`PANORAMA_DE_CONSORCIOS`), and the average financing rates from
SGS series 20774 (real estate) and 20749 (vehicles), October 2026. What the person does
not give comes from them, on the screen and in the agent's tool alike, and `assumptions` says where
each number came from (`user`, `reference`, `vault` or `default`) and its date. A new base date needs
a new version of the app.

The result says which path costs least in today's money with the numbers given, and by how much:
one sentence above the cards, the lowest cost in green and the highest in red, each with a label
("Lowest cost", "Highest cost") so that colour is never the only sign. A tie marks nobody. It is a
reading of those numbers, not a recommendation: the text never names a product or an administrator.

## Cautions

- The fields' initial values are just examples so the calculation does not start empty. In the
  consórcio tab only the price and the savings are examples; the rest starts from official numbers,
  listed with their source.
- Nothing is investment advice (CVM Resolution 20/2021): the rates are the ones the person enters and
  the text compares numbers, without pointing to a product or issuer.
- The four free calculators work in any country, in the family's base currency. The consórcio tab
  is for Brazil only.
