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
  against the pool's average cost in reais.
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
  received) at the day's exchange rate. With no quote, the value is required.
- The sale counts in the month's R$ 35,000 total and in the gain, like any sale.

### Transfer between accounts

The position leaves one account and enters another (exchange to wallet, exchange to exchange).

- The cost goes along and nothing is realized. It is never a sale: it is not in the sales
  ledger, not in the month's tax and not in the bought and sold totals.
- The quantity that arrives may be smaller than what left (the network fee taken from the
  crypto). The cost stays whole.
- In the tax pool: between two accounts of the Brazil pool only the quantity moves; leaving the
  pool for an institution abroad, the quantity goes out at the average cost with no gain;
  entering it, the quantity comes in at the cost it left with.

### Received quantity

Staking or "earn" yield, airdrop, mining or another reward.

- The quantity enters at the market value of the day, which becomes its cost, paired with an
  income of the same value. For the returns the two cancel as flows: the quantity is return,
  not a contribution.
- In an account abroad, the value is income of a financial investment abroad and adds to the
  income of the yearly summary (15%).
- In an account in Brazil or an own wallet, the Q&A does not cover the case. The value is
  listed in the yearly report ("Crypto received in Brazil") and no tax is computed on it.

### Editing and deleting

A row of an operation is not edited alone: the trade list opens the operation, and saving
records it again in place of the old one. Deleting one row deletes the whole operation (the
other leg, or the income of a received quantity).

## In the code

- `tax/engine.rs`: `crypto_custody`, `set_crypto_custody` (settings `tax.crypto_custody`, and
  the older boolean `tax.crypto_abroad_accounts`, still read), `crypto_by_month`,
  `crypto_holdings`, `is_stablecoin_for_tax`, `crypto_kind_of`.
- `portfolio/crypto_ops.rs`: `swap`, `transfer`, `reward`, `market_value`; the transfer legs in
  `portfolio/engine.rs` (`replay_observed`); the cascade on delete in `portfolio/records.rs`.
- Commands: `tax.crypto_custody`, `tax.set_crypto_custody`, `portfolio.swap`,
  `portfolio.transfer`, `portfolio.reward`, `portfolio.crypto_value`.
- MCP: `get_crypto_custody`, `list_trades` (with `kind`, `link_id`, `counterpart`), and the
  write proposals `record_crypto_swap`, `record_crypto_transfer`, `record_crypto_reward`.
- Migration `V8__crypto_operations.sql`: `trade.kind`, `trade.link_id`, `asset.crypto_kind`.
- Interface: `features/tax/CryptoCustodyPicker.tsx`, `features/tax/CryptoMonthCard.tsx`,
  `features/portfolio/CryptoOpDialog.tsx`.

## Limitations

- The operations apply to crypto assets only. A custody transfer of shares between brokers is
  still not an operation of its own.
- A fee paid in crypto outside a transfer (a network fee on a purchase, for example) has no
  entry; it is in the quantities.
- Lending, liquidity pools and derivatives are not modelled.
- The country of an institution abroad is not known: Bens e Direitos asks the person to fill it.
- IOF on stablecoins: no rule in force was confirmed in an official text, so nothing is
  computed.
- Outside Brazil the operations work the same way, but there is no crypto tax computation.
