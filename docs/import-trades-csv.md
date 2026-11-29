# Importing investment trades from a CSV

The export of an exchange or of a broker, with one operation per line, comes in through a
generic reader with a column mapping: the app recognizes the columns by their header, shows what
each row becomes and writes everything in one step that can be undone. It opens from the import
window (a file recognized as a list of trades goes to the group "Investment trades (CSV)"; a CSV
taken for a bank statement or not recognized has the button "These are investment trades").

Nothing in it is specific to an exchange and nothing is crypto-only: the same reader takes a
crypto exchange's order history and a broker's list of stock trades. There are no ready-made
layouts per exchange, because none was checked against a real file.

## The steps

1. **File**: the account of the exchange or broker and the CSV.
2. **Columns**: the mapping the app guessed, to confirm or fix, with the first rows of the file
   beside it. A mapping confirmed before for the same account comes back in place of the guess.
3. **Preview**: one line per row of the file, with its status (New, Already recorded, Left out)
   and, for a row left out, the reason. Rows can be unchecked. The preview runs the import for
   real in a transaction that is rolled back, so what it shows is what the write does.
4. **Result**: how many operations were written, the assets registered and the undo.

## Recognizing the columns

The header line is the first line that names at least three of the five things a trade has
(date, asset or pair, quantity, price or total, side); a title or the account above it is
skipped. Each column is then matched by its name, without accents or case, in Portuguese,
English and Spanish:

- **Date**: `date`, `datetime`, `date(utc)`, `timestamp`, `created at`, `trade date`, `data`,
  `data/hora`, `data da operação`, `fecha`, `time`.
- **Side**: `side`, `type`, `operation`, `direction`, `action`, `lado`, `tipo`, `operação`,
  `natureza`, `C/V`, `compra/venda`, `operación`, `categoria`.
- **Asset**: `asset`, `coin`, `currency`, `base`, `ativo`, `moeda`, `cripto`, `código`, `papel`,
  `ticker`, `symbol`, `activo`, `moneda`.
- **Pair**: `pair`, `market`, `symbol`, `instrument`, `product`, `par`, `mercado`. A column is a
  pair when its values split in two (`BTC/USDT`, `BTC-USD`, `BTC_BRL`, `BTCBRL`).
- **Quantity**: `quantity`, `qty`, `executed`, `filled`, `size`, `units`, `volume`,
  `quantidade`, `qtd`, `cantidad`. `amount` is the quantity when no other column is, and the
  total otherwise.
- **Unit price**: `price`, `unit price`, `avg price`, `rate`, `preço`, `preço unitário`,
  `preço médio`, `cotação`, `precio`.
- **Total**: `total`, `value`, `cost`, `gross`, `proceeds`, `quote quantity`, `valor`,
  `valor total`, `custo`, `financeiro`, `importe`, `monto`.
- **Fee** and **fee currency**: `fee`, `commission`, `taxa`, `comissão`, `corretagem`,
  `comisión`; `fee currency`, `fee coin`, `fee asset`, `moeda da taxa`.
- **Price currency**: `quote`, `quote asset`, `price currency`, `moeda do preço`.
- **Operation id**: `id`, `order id`, `trade id`, `txid`, `reference`, `id da ordem`,
  `referência`.
- **Time** in a column of its own: `time`, `hora`.

The guess comes with a confidence: **high** when every needed column was found and the sample
reads, **medium** when the columns were found but the date or the quantity of part of the sample
does not read, **low** when a needed column is missing (the screen says which). The date format
and the decimal separator come from the values, with the family's country deciding when the
sample does not tell.

A number may carry its unit beside it (`0.5BTC`, `30000 USDT`, `R$ 1.234,56`): the unit of the
quantity is the asset when no column names it, and the unit of the total or of the price is the
currency of the row. Dates may be Unix timestamps.

## What each row becomes

- **Purchase or sale**: the row is traded for money (the pair's quote is a currency, or the file
  names no quote). When the row is priced in a currency other than the asset's, the price is
  converted by the exchange rate of the day; priced in the family's currency, the trade keeps
  the row's own value in that currency.
- **Swap**: the pair's quote is another crypto or a stablecoin (buying BTC with USDT). It is
  written with the swap operation ([brazil/crypto.md](brazil/crypto.md)), valued by the app's
  quote of the day. With no quote from the last few days the row is left out, never valued by
  guess; the assets of the row are registered all the same, so their quotes can be collected,
  and importing the file again writes the swap.
- **Received quantity**: a row whose kind says staking, earn, interest, airdrop, mining, reward
  or bonus. It enters at the value the file gives in money or, without one, at the app's quote
  of the day (the same rule of the swap).
- **Left out**: deposits and withdrawals of the asset (a transfer between the person's own
  accounts is recorded with the transfer operation, on the asset page), cash movements, a row
  whose kind is not recognized, a row with no asset, no quantity or no price, an asset that is
  not registered and cannot be presumed, a row with no exchange rate for the day.

**Fees.** A fee charged in the asset bought or sold changes the quantity (less received in a
purchase, more given in a sale) and the cost stays what was paid. A fee in money goes to the
trade's fees. In a swap, a fee in one of the two assets is in the quantities. A fee in a third
asset is not recorded, and the row says so. Without a fee currency, the fee is taken as money
(in a swap, as the pair's quote).

**New assets.** An asset that is not registered is created as crypto when the row has a pair,
when the symbol is one the app knows as crypto, or when the person marks "The file is from a
crypto exchange" (on by default for a file with a pair column). A B3 code (`PETR4`, `HGLG11`) in
reais is created with the class presumed from the code, with a note to check it. Anything else
is left out.

**Duplicates.** With an operation id column, a row whose id the account already has is a
duplicate. Without one, a row is a duplicate when the account already has the same operation
(asset, date, side, quantity and kind) as many times as the file has shown it so far: two equal
fills of a day are two operations the first time, and two duplicates the second.

**Order.** The rows are written in the order things happened: by the time, when every row has
one; otherwise in the file's order (turned around when it lists the newest first), with what
enters before what leaves within a day.

**Sales larger than the position** are written, as in the brokerage notes (the purchase may be
in another file); the portfolio warns and lists them under sales without a recorded purchase.
A swap needs the quantity given to be in the account.

By default the import does not move the account's cash; a switch in the preview turns it on.

## In the code

- `crates/treasury-core/src/import/trade_csv.rs`: `detect` (header line, guess, confidence, the
  mapping remembered in the setting `import.trade_csv.mappings`), `preview` (`Ctx::dry_run`),
  `commit` (one change set, author "import", an `import_batch` row with `trade.import_id`
  pointing to it), and `apply`, the code both run.
- The rows are written by `portfolio::records::create_trade_with`,
  `portfolio::crypto_ops::swap` and `portfolio::crypto_ops::reward`.
- Commands: `trade_csv.detect` (read), `trade_csv.preview`, `trade_csv.commit`. The commit is
  not open to MCP clients; an agent records trades with `portfolio.bulk`, through the approval
  queue.
- `import::sniff` recognizes the file as `trades_csv` before the bank statements.
- Interface: `features/portfolio/import/TradesCsvDialog.tsx`, opened by
  `features/import/UniversalImport.tsx`; mock in `api/mock/tradeCsv.ts`.

## Limitations

- The reader was written from the shapes exchanges and brokers usually export and tested with
  made-up files only; it was not checked against a real exchange file.
- No ready-made layout per exchange. A file whose header names are not in the tables above
  needs the columns chosen by hand, once per account.
- "Convert" exports with two asset columns (from and to) are not read as swaps: only a pair
  with a side is.
- Deposits and withdrawals do not become transfers: the file does not say which of the
  person's accounts is on the other side.
- A swap or a received quantity older than the app's quotes waits for the quotes to be
  collected, which takes a second import.
- The day of an operation is the one written in the file; an export in UTC may put a late-night
  operation on the neighbouring day.
- A file of trades with the B3 Investor Area's own headers is taken by that importer.
- One file per import, up to 20,000 rows.
