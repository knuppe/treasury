# Crypto and stablecoins (Brazil)

How Treasury treats crypto assets for a family in Brazil: where each account's crypto is held,
the monthly capital gain, Bens e Direitos, and the operations that are not a plain purchase or
sale (a swap of one crypto for another, a transfer between accounts and a quantity received by
staking, airdrop or mining). It shows in Assets (the asset page and its "Swap or transfer"
button), in Portfolio (the trade list) and in Reports › Income tax (the month's crypto card and
the yearly report). Quotes and the asset score are in [data-sources.md](../data-sources.md) and
[asset-score.md](../asset-score.md).

The tax rules come from the Receita Federal's Perguntas e Respostas IRPF 2026 (version 1.00 of
2026-04-23), questions 473 and 653. Like every tax number in the app, the result is an aid to
fill the return, not tax advice.

## Where the crypto is held

Each account that holds crypto has one of three places (Reports › Income tax, in the month's
crypto card and under Bens e Direitos):

- **Institution in Brazil**: monthly capital gain.
- **Institution abroad**: a financial investment abroad (Lei 14.754/2023), in the yearly
  summary, at 15%, with no exemption.
- **Own wallet**: the Q&A says that in self-custody "a residência do contribuinte define se o
  ativo virtual está localizado no Brasil ou no exterior". For a resident it counts as Brazil.

Until the person chooses, the app guesses by the account's currency (reais = Brazil, another
currency = abroad) and marks the account as "confirm". The guess is wrong for an own wallet
kept in dollars, which is why it is only a default.

## Monthly capital gain

- The gain of each sale in the Brazil pool (institutions in Brazil and own wallets together),
  against the pool's average cost in reais. The crypto held at institutions abroad is a second
  pool with its own average cost, for the yearly summary of investments abroad.
- Within a day, what enters (purchases, the crypto received in a swap, received quantities)
  comes before what leaves (sales and transfers), each in the order recorded.
- A sale with no exchange rate to the real on its date is left out of the month's total and
  the month is flagged incomplete, with a note that names the sale.
- Exempt when the total sold in crypto in the month, in Brazil and abroad, of every type, is up
  to R$ 35,000. Above it, 15% to 22.5% by band on the month's gains, DARF 4600, due on the last
  business day of the following month.
- Losses do not reduce gains.
- The gains of the exempt months appear in the yearly report as exempt income. The Q&A does not
  name the line of the return, so the code column says "check".

## Bens e Direitos

- One item per crypto and per custodian (account), at the acquisition cost. The cost of each
  item is the pool's average cost shared by the quantity the account holds, so the items add
  up to the cost the gains were computed with.
- Codes of group 08: 01 Bitcoin, 02 altcoins, 03 stablecoins, 10 NFTs, 99 other tokens. Bitcoin,
  stablecoin and altcoin are decided by the ticker; NFT and "other" are chosen on the asset
  (Assets › edit › "Type for the income tax").
- A stablecoin is any of: the Receita's examples (USDT, USDC, BRZ, BUSD, DAI, TUSD, GUSD, USDP,
  PAX, PAXG), the score's list (`methodology/v0.1.0/classes/crypto.json`) or the score registry
  (the stablecoin list collected from DefiLlama).
- The description carries the quantity and where it is held: the institution's name and CNPJ
  (from the account's institution) or "custódia própria". Holdings abroad say so in the country
  field; the country itself is for the person to fill.
- A crypto type whose acquisition cost, all custodians together, is under R$ 5,000 is marked
  optional.

## Operations

Each operation is written as ordinary trade rows marked with the operation (`trade.kind`) and
tied by `trade.link_id`, so position, cost and returns come from the same replay as any trade.
None of them moves cash.

### Swap

One crypto exchanged directly for another in the same account. The Q&A (question 653) treats it
as a disposal of the crypto given, at the market value in reais on the day.

- Writes a sale of the crypto given and a purchase of the one received, both at the same value.
- The value is the one typed or, left blank, the app's quote of the crypto given (or of the one
  received) at the day's exchange rate. With no quote, or when the latest quote is more than 3
  days older than the operation, the value is required: the sale is taxed by it.
- The sale counts in the month's R$ 35,000 total and in the gain, like any sale.

### Transfer between accounts

The position leaves one account and enters another (exchange to wallet, exchange to exchange).

- The cost goes along and nothing is realized. It is never a sale: it is not in the sales
  ledger, not in the month's tax and not in the bought and sold totals.
- The quantity that arrives may be smaller than what left (the network fee taken from the
  crypto). The cost stays whole.
- In the tax, a transfer is one movement. Between two accounts of the same pool only the
  network fee leaves the quantity and the cost stays whole. Between the pools (Brazil and
  abroad, in either direction) the quantity leaves at the origin pool's average cost of that
  moment and the other pool receives exactly that cost, with no gain: no cost is created or
  lost, and the Bens e Direitos items still add up. The cost written on the rows of the
  transfer (the origin account's average on the day it was recorded) is used only when the
  other side is not in view: the tax of one member whose accounts hold only one of the legs,
  and the position of one account alone.
- For the returns a transfer between two accounts in view is not a flow. Seen from one account
  alone, the position arrives or leaves at the market value of the day.
- A transfer larger than the position on its date (the purchase was deleted or is missing)
  moves only what the position held: nothing arrives out of nothing. The portfolio warns and
  lists the row with the sales without a recorded purchase, marked as a transfer (`transfer`)
  and worded as one in the list, in "To resolve" and in the MCP summary, and the month is
  flagged incomplete when the quantity was leaving a tax pool.

### Received quantity

Staking or "earn" yield, airdrop, mining or another reward.

- The quantity enters at the market value of the day, which becomes its cost, paired with an
  income of the same value. For the returns the two cancel as flows: the quantity is return,
  not a contribution, and it stays out of the contributions and withdrawals of the result
  bridge (the income line carries it).
- Left blank, the value is the app's quote, under the same 3-day limit as the swap.
- The income is stored as "other" with the source `reward`, and the income records carry what
  the quantity was in `reward` (`staking`, `airdrop`, `mining` or `reward`), read from the
  trade row tied to the income. The income lists name it by that ("Staking yield", "Airdrop",
  "Mining", "Crypto received"), and the MCP sees the same field.
- In the income ledger the record is its own source: it matches with nothing to check, and it
  never waits for a cash entry, because it was paid in the crypto itself.
- In an account abroad, the value is income of a financial investment abroad and adds to the
  income of the yearly summary (15%).
- In an account in Brazil or an own wallet, the Q&A does not cover the case. The value is
  listed in the yearly report ("Crypto received in Brazil") and no tax is computed on it.

### Editing and deleting

A row of an operation is not edited alone: the trade list opens the operation, and saving
records it again in place of the old one. Deleting one row deletes the whole operation (the
other leg, or the income of a received quantity). A row recorded again (an edited purchase or
sale, or an edited operation) keeps its place among the rows of its day, so a purchase stays
before the transfer or the sale it feeds.

## DeCripto

DeCripto is the monthly statement of crypto operations the Receita Federal asks from the
person who operates outside a Brazilian service provider. The app builds the list of the
month, compares its total with the limit and reminds the person to file. It appears in
Reports › IR, in the month's detail, as the card "DeCripto: crypto outside a Brazilian
exchange". From July 2026 the month can also be saved as a file in the Receita's layout.
Nothing is sent anywhere: the person types the statement, or uploads the file, in the Coleta
Nacional system in e-CAC.

### The rule

- **From July 2026**: Instrução Normativa RFB 2.291/2025. A person resident in Brazil reports
  the operations made through a provider abroad, through a decentralized platform or with no
  provider at all (art. 5, II), whenever the month's operations are above R$ 35,000 (art. 5,
  §3).
- **From August 2019 to June 2026**: Instrução Normativa RFB 1.888/2019, the same obligation
  with a R$ 30,000 limit. The app picks the rule by the month.
- **Deadline**: the last business day of the month after the operations (art. 12, I). The app
  reuses the DARF due-date calculation.
- **What is reported** (art. 9): the type of each operation, the quantity up to ten decimal
  places, the value in reais without the fees, and the fees.
- **Operations at a Brazilian provider are the provider's to report**, so the app leaves them
  out.

Sources read: the text of IN RFB 2.291/2025 (published in the Diário Oficial on 2025-11-17) and
the Receita's Perguntas e Respostas IRPF 2026, question 473, which describes the obligation
under IN RFB 1.888/2019 and announces the new rule. The file follows the Receita's "Manual de
Orientação do Leiaute da DeCripto", version 1.01 (Ato Declaratório Executivo Copes 02/2025).

### Which operations enter the list

The list has the crypto trades of the month in the accounts whose crypto is held **abroad** or
in the person's **own wallet**. The place of each account is the one chosen for the income tax
(Reports › IR, "Where the crypto is held"); while the person has not chosen, the app guesses by
the account's currency and the card names the accounts still to confirm.

Each trade row becomes one line, typed by art. 6 of the rule:

- A purchase or a sale: purchase, sale (I).
- A swap of one crypto for another: swap (II). The two rows of the swap are one operation, and
  its value counts once. The line shows the crypto given and the crypto received.
- A quantity received without a purchase: airdrop (III, a), staking yield (III, b), mining
  (III, c) or other receipt (III, h), by the kind recorded on the row.
- A transfer between two accounts, typed by where the other side is held:
  - sent to an account at an institution: transfer to a provider (IV, a);
  - sent to the person's own wallet: transfer to own wallet (VI);
  - received from an account at an institution that is not on the list (a Brazilian exchange):
    transfer received from a provider (III, e);
  - with no other side recorded: transfer sent (IV, e) or transfer received (III, h).

  When both accounts of a transfer are on the list, the movement is one line, from the side
  that sent.
- A position adjustment (a quantity aligned with a reported position, with no money moved) is
  not an operation and stays out.

### Values

- A purchase, a sale, a swap or a receipt is worth quantity × price of the row, converted to
  reais by the exchange rate recorded on the trade or, without one, by the rate of the day (the
  PTAX sell rate when the app has it), the same conversion the monthly crypto tax uses.
- A transfer is worth the market value of the day: the asset's closing price on the date (or
  the last one before it) × the day's exchange rate. The rows of a transfer carry the cost, not
  the price. Without a quote, the row's own value is used. With a quote and no exchange rate
  for it, the line has no value: the row's cost would pass for the market value.
- Fees are converted the same way and shown apart. They do not count in the total.
- An operation with no exchange rate for its date is listed with no value, and one whose fees
  cannot be converted is marked the same way; the card warns that the numbers may be short.

### The total and the limit

The total is the sum of the value of every line. The rule only says "valor mensal das
operações, isolado ou conjuntamente" (art. 5, §3), without saying which operations count, so
adding up everything listed is the app's conservative reading: it may ask for a statement the
Receita would not require, never the other way around.

The limit is per person. With the member filter of Reports › IR, the list has only the
accounts of that member, and the mark of a filed month is kept per member (or for the whole
family, without the filter).

### Reminder

A closed month that is above the limit and not marked as filed appears in "To resolve", with
the total, the limit and the deadline, for the last twelve months. When every account with
operations says whose it is, each member is checked alone. When some account has no owner,
its operations are in nobody's total, so the family's total is checked instead: the reminder
may come up for a family whose members are each under the limit, but a month is never missed.
Marking the month as filed in the card removes the reminder; a mark for the whole family
covers every member. The month still open is not reminded: it can only be filed after it ends.

### The file in the Receita's layout

For a month from July 2026 on, the card's "Receita file" button builds the statement as text
in the layout of the Receita's manual (version 1.01) and saves it where the person chooses.
The file is plain text outside the vault, like every export, and the dialog says so. **The app
does not validate the file against the Coleta Nacional system**: the person should run the
system's own validation before transmitting, and check the records.

The format (manual, sections 2.2 and 2.3): UTF-8, one record per line, fields separated by
"|", lines ended by CR LF, dates as DDMMAAAA, decimals with a comma and no thousands
separator, quantities with two to ten decimals. A person's file has no opening or closing
record: it is only the operation records, ordered by record type and then by date.

A person files one of two layouts, and a month with both kinds of account gets two files:

- **Operations at a provider abroad** (manual, section 5), for the accounts held abroad. Every
  record ends with the provider's name, internet address and two-letter country code. These
  are recorded per account, where the place of the crypto is chosen and in the file's dialog;
  the name defaults to the account's institution (or the account's name) and the address to
  the institution's.
- **Operations with no provider** (manual, section 6), for the person's own wallets. Every
  record ends with the identification of the other party. The app can write two cases: a
  decentralized platform (type 8, country BR and the platform's name, recorded per account)
  and a Brazilian institution identified by its CNPJ (a transfer to or from an account in
  Brazil).

How each line of the list becomes a record:

- Purchase: record 0110. Sale: 0120. Both with operation code I.
- Swap: 0210, code II, with the crypto received and then the crypto given.
- Airdrop, staking yield, mining, other receipt and transfers received: 0350, code III, with
  the manual's inbound transfer type (1 airdrop, 2 staking, 3 mining, 5 from a provider,
  8 other, 9 unknown).
- Transfers sent: 0450, code IV, with the outbound type (1 to a provider, 6 unknown).
- Transfer from a provider abroad to the person's own wallet: 0650, code VI.
- A transfer from the own wallet to a provider abroad is written in the provider's file, as
  its arrival there: 0350 with the type 8 (it did not come from another provider).
- Transfers and quantities received carry the valuation criterion 2 (value from a company or
  site that publishes quotes), since the app values them by the day's quote. Purchases, sales
  and swaps leave it empty.

What the app does not hold is never invented. An operation is left out of the file, and
listed in the dialog with the reason, when:

- it has no value in reais or no quantity (no exchange rate or quote on the date);
- the crypto asset has no ticker to use as its symbol, or a value does not fit its field;
- the provider abroad has no name, address or country recorded;
- it happened in an own wallet with no decentralized platform recorded: the other party would
  be a person, whose identification the app does not keep;
- the Brazilian institution on the other side of a transfer has no CNPJ;
- the origin or the destination of a transfer is not recorded;
- it is a transfer between two own wallets: the record identifies the holder by CPF, which
  the app does not keep.

Those operations are typed by the person into e-CAC.

## In the code

- `tax/engine.rs`: `crypto_custody`, `set_crypto_custody` (settings `tax.crypto_custody`, and
  the older boolean `tax.crypto_abroad_accounts`, still read), `crypto_replay` (the one
  replay of an asset for the tax, with the two pools: `crypto_by_month`, `crypto_holdings` and
  the crypto part of `foreign_realized_in` come from it), `is_stablecoin_for_tax`,
  `crypto_kind_of`.
- `portfolio/crypto_ops.rs`: `swap`, `transfer`, `reward`, `market_value`; the transfer legs in
  `portfolio/engine.rs` (`replay_observed`, and `trade_flow` for the returns); the cascade on
  delete and the place of a re-recorded row in `portfolio/records.rs`.
- Commands: `tax.crypto_custody`, `tax.set_crypto_custody`, `portfolio.swap`,
  `portfolio.transfer`, `portfolio.reward`, `portfolio.crypto_value`.
- MCP: `get_crypto_custody`, `list_trades` (with `kind`, `link_id`, `counterpart`), and the
  write proposals `record_crypto_swap`, `record_crypto_transfer`, `record_crypto_reward`.
- Migration `V8__crypto_operations.sql`: `trade.kind`, `trade.link_id`, `asset.crypto_kind`.
- Interface: `features/tax/CryptoCustodyPicker.tsx`, `features/tax/CryptoMonthCard.tsx`,
  `features/portfolio/CryptoOpDialog.tsx`.
- `crates/treasury-core/src/tax/decripto.rs`: the list, the rule by month, the filed mark
  (setting `tax.decripto_filed`) and the months to remind. The trade rows are read with SQL
  (`trade.kind`, `trade.link_id`).
- Commands: `tax.decripto` (read) and `tax.set_decripto_filed`. `tax.month` and the months of
  `tax.year` carry a summary (`TaxMonth.decripto`); the year lists the months that only have
  operations to report.
- `attention`: the `decripto` item.
- MCP: `get_decripto_month` (read).
- Interface: `features/tax/DecriptoCard.tsx`, with the table, the "Copy table" action
  (tab-separated, with a header) and the filed mark.
- `crates/treasury-core/src/tax/decripto_file.rs`: the records, the account data (setting
  `tax.decripto_providers`) and the operations left out. Commands: `tax.decripto_providers` and
  `tax.decripto_file` (read), `tax.set_decripto_provider`, and `tax.save_decripto_file`, which
  writes the text to the chosen path with the export's checks (`export::check_destination`,
  `export::write_private`). Interface: `features/tax/DecriptoFileDialog.tsx` and
  `features/tax/DecriptoProviderFields.tsx`.

## Limitations

- The operations apply to crypto assets only. A custody transfer of shares between brokers is
  still not an operation of its own.
- A fee paid in crypto outside a transfer (a network fee on a purchase, for example) has no
  entry; it is in the quantities.
- An exchange's history comes in through the generic CSV reader
  ([import-trades-csv.md](../import-trades-csv.md)): purchases, sales, swaps and received
  quantities, by a column mapping. There is no layout per exchange, the reader was not tested
  with real exchange files, and deposits and withdrawals do not become transfers.
- Lending, liquidity pools and derivatives are not modelled.
- The country of an institution abroad is not known: Bens e Direitos asks the person to fill it.
- IOF on stablecoins: no rule in force was confirmed in an official text, so nothing is
  computed.
- Outside Brazil the operations work the same way, but there is no crypto tax computation.
- The DeCripto file follows the manual's field tables and examples, but it was never sent
  through the Coleta Nacional system: its validation there is the person's step. The app does
  not transmit anything nor fills the form in e-CAC.
- The file leaves out what needs an identification the app does not keep: operations with a
  person as the other party, transfers between own wallets (the holder's CPF) and transfers
  with an unknown side. Records 0550 (goods or services above US$ 50,000), 0750 (involuntary
  loss) and 0980 (atomic contract composition) are not written.
- The file exists only for months under IN RFB 2.291/2025 (from July 2026); the earlier rule
  had another layout.
- Loans taken or paid, collateral, purchases of goods and services with crypto and involuntary
  losses (art. 6, III, d and g; IV, b to d; V and VII) have no operation of their own in the
  app; when recorded as a purchase, a sale or a transfer, they are listed as such.
- The identification of the provider abroad or of the decentralized platform (art. 9) is
  recorded per account, for the file; the list on the card shows the account's name.
- A decentralized platform is not a place of its own: operations there belong in an account
  marked as own wallet.
- Outside Brazil the list is still available through the command, but nothing is reminded.
