/**
 * Mock of `trade_csv.*` (`import/trade_csv.rs`, docs/import-trades-csv.md): a CSV of investment
 * trades with a column mapping.
 *
 * A smaller mirror of the core: it finds the header line, guesses the columns from a shorter
 * table of names, and turns each row into a purchase, a sale, a swap (the pair's quote is
 * another crypto) or a received quantity, through the mock's own portfolio commands. Deposits
 * and withdrawals are left out; a row with no quote to value it waits, as in the core.
 */
import type { AccountView } from '../generated/AccountView';
import type { Asset } from '../generated/Asset';
import type { Trade } from '../generated/Trade';
import type { TradeCsvCounts } from '../generated/TradeCsvCounts';
import type { TradeCsvDetect } from '../generated/TradeCsvDetect';
import type { TradeCsvMapping } from '../generated/TradeCsvMapping';
import type { TradeCsvPreview } from '../generated/TradeCsvPreview';
import type { TradeCsvResult } from '../generated/TradeCsvResult';
import type { TradeCsvRow } from '../generated/TradeCsvRow';
import type { TradeKind } from '../generated/TradeKind';
import { mockFail, onMockReset, registerMockHandlers } from '../mockRegistry';
import { decodeBase64, decodeText } from './import';
import { guarded } from './ledger/boot';
import { fold, invoke, recordImport, type WriteLog } from './ledger/investImport';

type Role = Exclude<
  {
    [K in keyof TradeCsvMapping]: K extends `${infer R}_column` ? R : never;
  }[keyof TradeCsvMapping],
  undefined
>;

/** Header names per role, most specific first (a column is taken once). */
const WORDS: [Role, string[]][] = [
  ['fee_currency', ['fee currency', 'fee coin', 'fee asset', 'moeda da taxa']],
  ['fee', ['fee', 'fees', 'taxa', 'taxas', 'comissao', 'comision', 'commission']],
  ['id', ['id', 'order id', 'trade id', 'txid', 'id da ordem', 'id da operacao', 'referencia']],
  ['date', ['date', 'data', 'fecha', 'date utc', 'datetime', 'timestamp', 'data hora', 'time']],
  ['pair', ['pair', 'par', 'market', 'mercado']],
  ['quote', ['quote', 'quote asset', 'moeda do preco', 'moeda de cotacao']],
  ['asset', ['asset', 'ativo', 'coin', 'moeda', 'currency', 'codigo', 'ticker', 'symbol']],
  ['side', ['side', 'type', 'tipo', 'operacao', 'operation', 'lado', 'c v', 'natureza']],
  ['price', ['price', 'preco', 'precio', 'preco unitario', 'unit price', 'preco medio']],
  ['total', ['total', 'valor total', 'valor', 'value', 'cost', 'custo', 'importe']],
  ['quantity', ['quantity', 'qty', 'quantidade', 'qtd', 'cantidad', 'executed', 'filled']],
];

const FIAT = ['BRL', 'USD', 'EUR', 'GBP', 'ARS', 'CLP', 'MXN'];
const PAIR_QUOTES = ['USDT', 'USDC', 'BRL', 'USD', 'EUR', 'BTC', 'ETH'];
const CRYPTO = ['BTC', 'ETH', 'USDT', 'USDC', 'SOL', 'BNB', 'XRP', 'ADA', 'DAI', 'BRZ'];

/** Mapping confirmed per account (columns by header name), as the core remembers it. */
let remembered = new Map<string, TradeCsvMapping>();
/** Operation ids written by an import (`account|id`). */
let importedIds = new Set<string>();
onMockReset(() => {
  remembered = new Map();
  importedIds = new Set();
});

const key = (h: string) =>
  fold(h)
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();

function guessRoles(headers: string[]): Partial<Record<Role, number>> {
  const folded = headers.map(key);
  const used = new Set<number>();
  const out: Partial<Record<Role, number>> = {};
  const take = (words: string[]) => {
    let i = folded.findIndex((h, n) => !used.has(n) && words.includes(h));
    if (i < 0)
      i = folded.findIndex(
        (h, n) => !used.has(n) && words.some((w) => ` ${h} `.includes(` ${w} `)),
      );
    if (i >= 0) used.add(i);
    return i >= 0 ? i : undefined;
  };
  for (const [role, words] of WORDS) {
    const i = take(words);
    if (i != null) out[role] = i;
  }
  // "Amount" is the quantity in a file without another quantity column, the total otherwise.
  const amount = take(['amount']);
  if (amount != null) {
    if (out.quantity == null) out.quantity = amount;
    else if (out.total == null) out.total = amount;
  }
  return out;
}

const score = (r: Partial<Record<Role, number>>) =>
  [r.date, r.asset ?? r.pair, r.quantity, r.price ?? r.total, r.side].filter((x) => x != null)
    .length;

interface Table {
  delimiter: string;
  skipRows: number;
  headers: string[];
  rows: { line: number; cells: string[] }[];
}

function splitLine(line: string, d: string): string[] {
  const out: string[] = [];
  let cur = '';
  let quoted = false;
  for (const ch of line) {
    if (ch === '"') quoted = !quoted;
    else if (ch === d && !quoted) {
      out.push(cur.trim());
      cur = '';
    } else cur += ch;
  }
  out.push(cur.trim());
  return out;
}

function table(args: Record<string, unknown>, m?: TradeCsvMapping): Table {
  const f = (args.file ?? {}) as { content_base64?: string };
  const text = decodeText(decodeBase64(f.content_base64 ?? '')).text;
  const lines = text.split(/\r?\n/);
  const first = lines.find((l) => l.trim()) ?? '';
  const delimiter =
    m?.delimiter ??
    [';', ',', '\t', '|'].reduce((best, d) =>
      first.split(d).length > first.split(best).length ? d : best,
    );
  const all = lines
    .map((l, i) => ({ line: i + 1, cells: splitLine(l, delimiter) }))
    .filter((r) => r.cells.some((c) => c));
  const at =
    m?.skip_rows != null
      ? all.findIndex((r) => r.line > m.skip_rows!)
      : Math.max(
          0,
          all.findIndex((r) => score(guessRoles(r.cells)) >= 3),
        );
  const header = all[at];
  return {
    delimiter,
    skipRows: header ? header.line - 1 : 0,
    headers: header?.cells ?? [],
    rows: all.slice(at + 1),
  };
}

function number(
  cell: string | undefined,
  comma: boolean,
): { value: number; unit: string | null } | null {
  const m = /^\(?\s*([A-Za-z$€£]*)\s*(-?[\d.,]+)\s*([A-Za-z]*)\s*\)?$/.exec((cell ?? '').trim());
  if (!m) return null;
  const raw = comma ? m[2]!.replace(/\./g, '').replace(',', '.') : m[2]!.replace(/,/g, '');
  const value = Number(raw);
  if (!Number.isFinite(value)) return null;
  const unit = (m[3] || (m[1] === 'R$' ? 'BRL' : m[1]) || '').toUpperCase();
  return { value, unit: /^[A-Z]{2,10}$/.test(unit) ? unit : null };
}

function isoDate(cell: string | undefined): string | null {
  const c = (cell ?? '').trim();
  let m = /^(\d{4})-(\d{2})-(\d{2})/.exec(c);
  if (m) return `${m[1]}-${m[2]}-${m[3]}`;
  m = /^(\d{2})[/.-](\d{2})[/.-](\d{4})/.exec(c);
  return m ? `${m[3]}-${m[2]}-${m[1]}` : null;
}

function splitPair(cell: string): [string, string] | null {
  const s = cell.replace(/\s/g, '').toUpperCase();
  const sep = /^([A-Z0-9.]+)[/\-_:]([A-Z0-9.]+)$/.exec(s);
  if (sep) return [sep[1]!, sep[2]!];
  const q = PAIR_QUOTES.find((x) => s.endsWith(x) && s.length >= x.length + 2);
  return q ? [s.slice(0, -q.length), q] : null;
}

type Kind = 'buy' | 'sell' | 'move' | 'money' | TradeKind;

function classify(cell: string | undefined): Kind | null {
  const words = key(cell ?? '').split(' ');
  const has = (...w: string[]) => words.some((x) => w.includes(x));
  if (has('airdrop')) return 'airdrop';
  if (has('mining', 'mineracao')) return 'mining';
  if (has('staking', 'earn', 'interest', 'juros', 'rendimento')) return 'staking';
  if (has('reward', 'recompensa', 'bonus')) return 'reward';
  if (has('buy', 'compra', 'c', 'b')) return 'buy';
  if (has('sell', 'venda', 'venta', 'v', 's')) return 'sell';
  if (has('deposit', 'deposito', 'withdraw', 'withdrawal', 'saque', 'retirada', 'transfer'))
    return 'move';
  if (has('fee', 'taxa')) return 'money';
  return null;
}

const col = (i: number | undefined) => (i == null ? undefined : String(i));

function detect(args: Record<string, unknown>): TradeCsvDetect {
  const tb = table(args);
  const r = guessRoles(tb.headers);
  const values = (i: number | undefined) =>
    i == null ? [] : tb.rows.map((x) => x.cells[i] ?? '').filter(Boolean);
  // A "symbol" or "market" column is a pair when its values split in two.
  if (r.pair != null && !values(r.pair).some((v) => splitPair(v))) {
    r.asset ??= r.pair;
    delete r.pair;
  }
  const numbers = [r.quantity, r.price, r.total].flatMap(values);
  const comma = numbers.filter((v) => /,\d{1,2}$|,\d{4,}/.test(v.replace(/[A-Za-z\s]/g, '')));
  const dot = numbers.filter((v) => /\.\d{1,2}$|\.\d{4,}/.test(v.replace(/[A-Za-z\s]/g, '')));
  const guessed: TradeCsvMapping = {
    delimiter: tb.delimiter,
    skip_rows: tb.skipRows,
    has_header: true,
    decimal_comma: comma.length === dot.length ? true : comma.length > dot.length,
    assume_crypto: r.pair != null,
    ...Object.fromEntries(
      (Object.entries(r) as [Role, number][]).map(([role, i]) => [`${role}_column`, col(i)]),
    ),
  };
  const unitInQuantity = values(r.quantity).some((v) => number(v, guessed.decimal_comma)?.unit);
  const missing = [
    r.date == null && 'date',
    r.side == null && 'side',
    r.asset == null && r.pair == null && !unitInQuantity && 'asset',
    r.quantity == null && 'quantity',
    r.price == null && r.total == null && 'price',
  ].filter((x): x is string => Boolean(x));
  // The mapping confirmed before for the account, when its columns are all in this file.
  const saved = typeof args.account_id === 'string' ? remembered.get(args.account_id) : undefined;
  const fromSaved = saved && byPosition(saved, tb.headers);
  const mapping = fromSaved
    ? { ...fromSaved, delimiter: tb.delimiter, skip_rows: tb.skipRows }
    : guessed;
  return {
    encoding: 'utf-8',
    headers: tb.headers,
    sample_rows: tb.rows.slice(0, 10).map((x) => x.cells),
    row_count: tb.rows.length,
    mapping,
    confidence: fromSaved ? 'high' : missing.length ? 'low' : 'high',
    remembered: Boolean(fromSaved),
    missing: fromSaved ? [] : missing,
    looks_like_trades: missing.every((m) => m === 'side'),
  };
}

const COLUMNS = WORDS.map(([role]) => `${role}_column` as const);

/** The mapping by header name (what is remembered) back to positions; null when one is gone. */
function byPosition(m: TradeCsvMapping, headers: string[]): TradeCsvMapping | null {
  const out: TradeCsvMapping = { ...m };
  for (const c of COLUMNS) {
    const name = m[c];
    if (name == null) continue;
    const i = headers.findIndex((h) => key(h) === key(name));
    if (i < 0) return null;
    out[c] = String(i);
  }
  return out;
}

function byName(m: TradeCsvMapping, headers: string[]): TradeCsvMapping {
  const out: TradeCsvMapping = { ...m };
  for (const c of COLUMNS) if (m[c] != null) out[c] = headers[Number(m[c])] ?? m[c];
  return out;
}

const blank = (index: number, line: number): TradeCsvRow => ({
  index,
  line,
  date: null,
  action: null,
  status: 'left_out',
  asset: null,
  creates_asset: false,
  quantity: null,
  price: null,
  total: null,
  currency: null,
  fees: 0,
  counter_asset: null,
  counter_quantity: null,
  counter_creates_asset: false,
  reward_kind: null,
  external_id: null,
  reason: null,
});

const dec = (n: number) => String(Number(n.toFixed(10)));

/** Runs the import; with `log`, writes through the mock's portfolio commands. */
function run(args: Record<string, unknown>, log: WriteLog | null): TradeCsvRow[] {
  const m = (args.mapping ?? {}) as TradeCsvMapping;
  if (m.date_column == null) mockFail('invalid', 'escolha a coluna da data');
  if (m.quantity_column == null) mockFail('invalid', 'escolha a coluna da quantidade');
  if (m.price_column == null && m.total_column == null)
    mockFail('invalid', 'escolha a coluna do preço ou a do valor total');
  const accountId = typeof args.account_id === 'string' ? args.account_id : '';
  const account = invoke<AccountView>('accounts.get', { id: accountId });
  const tb = table(args, m);
  if (!tb.rows.length) mockFail('invalid', 'o arquivo não tem linhas de operações');
  const skip = new Set((Array.isArray(args.skip) ? args.skip : []) as number[]);
  const cash = args.cash_movement === true;
  const assets = () => invoke<Asset[]>('assets.list', {});
  // Assets the preview would create (nothing is written): symbol → currency.
  const pending = new Map<string, string>();
  const existing = invoke<Trade[]>('portfolio.list_trades', { account_id: accountId });
  const seen = new Map<string, number>();
  const cell = (r: { cells: string[] }, c: string | undefined) =>
    c == null ? undefined : r.cells[Number(c)];

  const find = (sym: string) =>
    assets().find((a) => (a.ticker ?? '').toUpperCase().split(/[-/]/)[0] === sym);

  /** The asset of a symbol: registered, created (commit) or to be created (preview). */
  const asset = (
    sym: string,
    crypto: boolean,
    money: string | null,
  ): { id: string | null; currency: string; created: boolean } | string => {
    const a = find(sym);
    if (a) return { id: a.id, currency: a.currency, created: false };
    if (FIAT.includes(sym))
      return 'movimentação de dinheiro (depósito, saque ou taxa), não é operação de investimento';
    const asCrypto = crypto || m.assume_crypto || CRYPTO.includes(sym);
    const b3 = /^[A-Z]{4}\d{1,2}$/.test(sym) && (money ?? account.currency) === 'BRL';
    if (!asCrypto && !b3)
      return `${sym} não está cadastrado: cadastre o ativo ou marque que o arquivo é de uma corretora de cripto`;
    const currency = asCrypto ? (money ?? account.currency) : 'BRL';
    if (!log) {
      const known = pending.has(sym);
      pending.set(sym, currency);
      return { id: null, currency, created: !known };
    }
    const made = invoke<Asset>('assets.create', {
      ticker: sym,
      name: sym,
      class: asCrypto ? 'crypto' : 'stock_br',
      currency,
      notes: 'Cadastrado pela importação de operações em CSV',
    });
    log.assets.push(made.id);
    return { id: made.id, currency, created: true };
  };

  const duplicate = (
    ext: string | null,
    assetId: string | null,
    date: string,
    side: 'buy' | 'sell',
    qty: number,
  ) => {
    // The mock's trades keep no operation id: its own list of ids already imported stands in.
    if (ext) return importedIds.has(`${accountId}|${ext}`);
    if (!assetId) return false;
    const k = `${assetId}|${date}|${side}|${qty}`;
    const before = existing.filter(
      (t) =>
        t.asset_id === assetId && t.date === date && t.side === side && Number(t.quantity) === qty,
    ).length;
    const n = seen.get(k) ?? 0;
    seen.set(k, n + 1);
    return n < before;
  };

  /** A recent quote of one of the assets to value the row. */
  const quoted = (list: [string | null, number][], date: string) =>
    list.some(([id, qty]) => {
      if (!id) return false;
      const v = invoke<{ value: number | null; price_date: string | null }>(
        'portfolio.crypto_value',
        { asset_id: id, quantity: String(qty), date },
      );
      const age = v.price_date ? (Date.parse(date) - Date.parse(v.price_date)) / 86_400_000 : 99;
      return Boolean(v.value && v.value > 0 && age <= 3);
    });

  return tb.rows.map((r, index) => {
    const out = blank(index, r.line);
    const stop = (reason: string) => ({ ...out, reason });
    const date = isoDate(cell(r, m.date_column));
    if (!date) return stop(`data não reconhecida: ${cell(r, m.date_column) ?? ''}`);
    out.date = date;
    const q = number(cell(r, m.quantity_column), m.decimal_comma);
    if (!q || !q.value)
      return stop(`quantidade não reconhecida: ${cell(r, m.quantity_column) ?? ''}`);
    const price = number(cell(r, m.price_column), m.decimal_comma);
    const total = number(cell(r, m.total_column), m.decimal_comma);
    const pair = cell(r, m.pair_column);
    const split = pair ? splitPair(pair) : null;
    const named = split?.[0] ?? (pair ?? cell(r, m.asset_column) ?? '').trim().toUpperCase();
    const sym = named || q.unit || '';
    const quote =
      split?.[1] ??
      (cell(r, m.quote_column)?.trim().toUpperCase() || null) ??
      total?.unit ??
      price?.unit ??
      null;
    out.asset = sym || null;
    out.external_id = cell(r, m.id_column)?.trim() || null;
    const kind =
      classify(cell(r, m.kind_column)) ??
      classify(cell(r, m.side_column)) ??
      (m.side_column == null && m.kind_column == null ? (q.value < 0 ? 'sell' : 'buy') : null);
    const qty = Math.abs(q.value);
    out.quantity = dec(qty);
    if (!kind)
      return stop(
        `tipo de operação não reconhecido: ${cell(r, m.side_column) ?? cell(r, m.kind_column) ?? ''}`,
      );
    if (!sym) return stop('a linha não diz qual é o ativo');
    if (kind === 'money' || (kind === 'move' && FIAT.includes(sym)))
      return stop(
        'movimentação de dinheiro (depósito, saque ou taxa), não é operação de investimento',
      );
    if (kind === 'move')
      return stop(
        'depósito ou retirada do ativo: uma transferência entre contas suas é registrada pela operação de transferência, na página do ativo',
      );
    const money = quote && FIAT.includes(quote) ? quote : null;
    const fee = number(cell(r, m.fee_column), m.decimal_comma);
    const feeUnit = cell(r, m.fee_currency_column)?.trim().toUpperCase() || fee?.unit || null;
    const skipped = skip.has(index);
    const noQuote = (name: string) =>
      `sem cotação recente de ${name} em ${date} para dar o valor da operação; depois da coleta das cotações, importe o arquivo de novo`;

    if (kind !== 'buy' && kind !== 'sell') {
      // A quantity received without a purchase.
      const a = asset(sym, true, null);
      if (typeof a === 'string') return stop(a);
      out.action = 'reward';
      out.reward_kind = kind;
      out.creates_asset = a.created;
      out.currency = 'BRL';
      if (duplicate(out.external_id, a.id, date, 'buy', qty))
        return { ...out, status: 'duplicate' };
      const given = total && money === 'BRL' ? Math.round(total.value * 100) : null;
      if (given == null && !quoted([[a.id, qty]], date)) return stop(noQuote(sym));
      if (skipped) return stop('linha desmarcada');
      if (log && a.id) {
        const t = invoke<Trade>('portfolio.reward', {
          asset_id: a.id,
          account_id: accountId,
          date,
          quantity: dec(qty),
          kind,
          ...(given != null ? { value: given } : {}),
        });
        log.trades.push(t.id);
      }
      out.total = given;
      return { ...out, status: 'new' };
    }

    if (quote && !money && quote !== sym) {
      // The pair's quote is another crypto: a swap.
      const amount = total?.value || (price ? price.value * qty : 0);
      if (!amount) return stop('a linha não tem preço nem valor total');
      const b = asset(sym, true, null);
      if (typeof b === 'string') return stop(b);
      const c = asset(quote, true, null);
      if (typeof c === 'string') return stop(c);
      const buying = kind === 'buy';
      const [from, to] = buying ? [c, b] : [b, c];
      const [fromSym, toSym] = buying ? [quote, sym] : [sym, quote];
      let [qFrom, qTo] = buying ? [amount, qty] : [qty, amount];
      if (fee) {
        const unit = feeUnit ?? quote;
        if (unit === fromSym) qFrom += Math.abs(fee.value);
        else if (unit === toSym) qTo -= Math.abs(fee.value);
        else out.reason = `taxa em ${unit} não lançada`;
      }
      out.action = 'swap';
      out.asset = fromSym;
      out.quantity = dec(qFrom);
      out.creates_asset = from.created;
      out.counter_asset = toSym;
      out.counter_quantity = dec(qTo);
      out.counter_creates_asset = to.created;
      out.currency = 'BRL';
      if (duplicate(out.external_id, from.id, date, 'sell', Number(dec(qFrom))))
        return { ...out, status: 'duplicate' };
      if (
        !quoted(
          [
            [from.id, qFrom],
            [to.id, qTo],
          ],
          date,
        )
      )
        return stop(noQuote(fromSym));
      if (skipped) return stop('linha desmarcada');
      if (log) {
        const t = invoke<Trade>('portfolio.swap', {
          account_id: accountId,
          date,
          from_asset_id: from.id,
          from_quantity: dec(qFrom),
          to_asset_id: to.id,
          to_quantity: dec(qTo),
        });
        log.trades.push(t.id);
      }
      return { ...out, status: 'new' };
    }

    // A purchase or a sale for money.
    const a = asset(sym, split != null, money);
    if (typeof a === 'string') return stop(a);
    const priced = money ?? a.currency;
    if (priced !== a.currency) return stop(`sem câmbio de ${priced} para ${a.currency} em ${date}`);
    const gross = total?.value || (price ? price.value * qty : 0);
    if (!gross) return stop('a linha não tem preço nem valor total');
    let amount = qty;
    let fees = 0;
    if (fee) {
      if (feeUnit === sym) amount += kind === 'buy' ? -Math.abs(fee.value) : Math.abs(fee.value);
      else if (feeUnit && feeUnit !== priced && !FIAT.includes(feeUnit))
        out.reason = `taxa em ${feeUnit} não lançada`;
      else fees = Math.round(Math.abs(fee.value) * 100);
    }
    const unit = gross / amount;
    out.action = kind;
    out.creates_asset = a.created;
    out.quantity = dec(amount);
    out.price = dec(unit);
    out.total = Math.round(gross * 100);
    out.currency = a.currency;
    out.fees = fees;
    if (duplicate(out.external_id, a.id, date, kind, Number(dec(amount))))
      return { ...out, status: 'duplicate' };
    if (skipped) return stop('linha desmarcada');
    if (log && a.id) {
      const t = invoke<Trade>('portfolio.create_trade', {
        asset_id: a.id,
        account_id: accountId,
        date,
        side: kind,
        quantity: dec(amount),
        price: dec(unit),
        fees,
        cash_movement: cash,
      });
      log.trades.push(t.id);
    }
    return { ...out, status: 'new' };
  });
}

function counts(rows: TradeCsvRow[]): TradeCsvCounts {
  const n = (s: TradeCsvRow['status']) => rows.filter((r) => r.status === s).length;
  return {
    rows: rows.length,
    new: n('new'),
    duplicate: n('duplicate'),
    left_out: n('left_out'),
    assets_created:
      rows.filter((r) => r.creates_asset).length +
      rows.filter((r) => r.counter_creates_asset).length,
  };
}

function preview(args: Record<string, unknown>): TradeCsvPreview {
  const rows = run(args, null);
  const waiting = rows.filter((r) => r.reason?.startsWith('sem cotação')).length;
  return {
    rows,
    counts: counts(rows),
    warnings: waiting
      ? [
          `${waiting} operação(ões) ficaram de fora por falta de cotação. Os ativos delas são cadastrados; depois da coleta das cotações, importe o arquivo de novo.`,
        ]
      : [],
    already_imported: false,
    encoding: 'utf-8',
    base_currency: 'BRL',
  };
}

function commit(args: Record<string, unknown>): TradeCsvResult {
  const name = String(((args.file ?? {}) as { filename?: string }).filename ?? '');
  let rows: TradeCsvRow[] = [];
  const { changeSetId } = recordImport(
    `Importação de operações em CSV: ${name}`,
    `Operações em CSV: ${name}`,
    (log) => {
      rows = run(args, log);
    },
  );
  const m = (args.mapping ?? {}) as TradeCsvMapping;
  if (typeof args.account_id === 'string') {
    remembered.set(args.account_id, byName(m, table(args, m).headers));
    for (const r of rows)
      if (r.status === 'new' && r.external_id)
        importedIds.add(`${args.account_id}|${r.external_id}`);
  }
  return {
    counts: counts(rows),
    change_set_id: changeSetId,
    batch_id: changeSetId ? `lote-${changeSetId}` : null,
  };
}

/** The header of a CSV reads like a table of trades (the import window's sniff). */
export function looksLikeTrades(text: string): boolean {
  const first = text.split(/\r?\n/).filter((l) => l.trim());
  const d = [';', ',', '\t'].reduce((best, x) =>
    (first[0] ?? '').split(x).length > (first[0] ?? '').split(best).length ? x : best,
  );
  return first.slice(0, 20).some((l) => {
    const r = guessRoles(splitLine(l, d));
    return (
      r.date != null &&
      (r.asset ?? r.pair) != null &&
      r.quantity != null &&
      (r.price ?? r.total) != null
    );
  });
}

registerMockHandlers(
  guarded({
    'trade_csv.detect': detect,
    'trade_csv.preview': preview,
    'trade_csv.commit': commit,
  }),
);
