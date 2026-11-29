/**
 * Mock of `import.migrate_*` (`import/migrate.rs`, docs/migration-from-another-app.md): the
 * columns recognised by their header in Portuguese, English and Spanish, each account and
 * category of the file matched by name, rows split per account through the statement import
 * mock (duplicates, "already noted", rules), transfer pairs and one change set.
 *
 * Only CSV: a spreadsheet is read by the real core.
 */
import type { AccountKind } from '@/api/generated/AccountKind';
import type { AccountView } from '@/api/generated/AccountView';
import type { CategoryKind } from '@/api/generated/CategoryKind';
import type { CsvMapping } from '@/api/generated/CsvMapping';
import type { ImportRowError } from '@/api/generated/ImportRowError';
import type { MigrateAccountAction } from '@/api/generated/MigrateAccountAction';
import type { MigrateChoices } from '@/api/generated/MigrateChoices';
import type { MigrateDetect } from '@/api/generated/MigrateDetect';
import type { MigratePlan } from '@/api/generated/MigratePlan';
import type { MigratePlanAccount } from '@/api/generated/MigratePlanAccount';
import type { MigratePreview } from '@/api/generated/MigratePreview';
import type { MigratePreviewAccount } from '@/api/generated/MigratePreviewAccount';
import type { MigrateResult } from '@/api/generated/MigrateResult';
import type { MigrateSourceArgs } from '@/api/generated/MigrateSourceArgs';
import type { MigrateTransfer } from '@/api/generated/MigrateTransfer';
import type { PreviewCounts } from '@/api/generated/PreviewCounts';
import type { TxnKind } from '@/api/generated/TxnKind';

import { onMockReset, registerMockHandlers } from '../mockRegistry';
import {
  buildRows,
  commit as commitImport,
  counts,
  decodeBase64,
  decodeText,
  detectDelimiter,
  detectLayout,
  parseCsv,
  readRecords,
  skipLines,
  stagePreview,
  type Pending,
  type RawRow,
} from './import';
import { linkPair } from './transfers';
import { guarded } from './ledger/boot';
import { baseCurrency } from './ledger/domain';
import { invalid, notFound, str } from './ledger/errors';
import { invoke } from './ledger/investImport';
import { author, find, newId, rows, write } from './ledger/store';
import { fold, hashHex } from './ledger/text';

// Header words (folded), as in `migrate.rs`.
const DATE = ['data', 'date', 'fecha', 'posted', 'dia', 'day'];
const AMOUNT = ['valor', 'amount', 'importe', 'montante', 'value', 'quantia', 'monto'];
const DEBIT = ['debito', 'debit', 'saida', 'saidas', 'withdrawal', 'cargo', 'debe', 'out'];
const CREDIT = ['credito', 'credit', 'entrada', 'entradas', 'deposit', 'abono', 'haber', 'in'];
const DESCRIPTION = ['descricao', 'description', 'historico', 'concepto', 'descripcion', 'memo', 'details', 'detalhe', 'payee', 'nome', 'name']; // prettier-ignore
const EXTRA = {
  subcategory_column: ['subcategoria', 'subcategory', 'subcategorias'],
  category_column: ['categoria', 'category', 'categorias', 'categories'],
  account_column: ['conta', 'contas', 'account', 'accounts', 'cuenta', 'cuentas', 'carteira', 'wallet', 'billetera', 'banco', 'bank'], // prettier-ignore
  tags_column: ['tags', 'tag', 'etiquetas', 'etiqueta', 'marcadores', 'labels', 'label'],
  notes_column: ['notas', 'nota', 'notes', 'note', 'observacao', 'observacoes', 'obs', 'comentario', 'comentarios', 'comments', 'comment', 'observaciones'], // prettier-ignore
  kind_column: ['tipo', 'type', 'kind', 'natureza', 'naturaleza'],
  member_column: ['membro', 'member', 'miembro', 'pessoa', 'person', 'persona', 'titular', 'responsavel', 'responsable'], // prettier-ignore
} as const;

const INCOME = ['receita', 'receitas', 'entrada', 'entradas', 'credito', 'renda', 'rendimento', 'income', 'credit', 'deposit', 'revenue', 'ingreso', 'ingresos', 'abono']; // prettier-ignore
const EXPENSE = ['despesa', 'despesas', 'gasto', 'gastos', 'saida', 'saidas', 'debito', 'pagamento', 'expense', 'expenses', 'debit', 'withdrawal', 'payment', 'egreso', 'egresos', 'cargo']; // prettier-ignore
const TRANSFER = ['transferencia', 'transferencias', 'transfer', 'transfers', 'traspaso', 'traspasos']; // prettier-ignore

type FileKind = 'income' | 'expense' | 'transfer';

function fileKind(cell: string | null): FileKind | null {
  if (!cell) return null;
  const first = fold(cell).split(' ')[0] ?? '';
  if (TRANSFER.includes(first)) return 'transfer';
  if (INCOME.includes(first)) return 'income';
  if (EXPENSE.includes(first)) return 'expense';
  return null;
}

function findHeader(headers: string[], words: readonly string[], taken: Set<number>) {
  const i = headers.findIndex((h, idx) => {
    const f = fold(h);
    return !taken.has(idx) && words.some((w) => f === w || f.split(' ').includes(w));
  });
  return i < 0 ? null : i;
}

const isDate = (v: string) =>
  /^\d{1,2}[/.-]\d{1,2}[/.-]\d{2,4}/.test(v.trim()) || /^\d{4}-\d{2}-\d{2}/.test(v.trim());
const isAmount = (v: string) => /^[-+(]?\s*[R$€£]*\s*[\d.,]+\)?$/.test(v.trim()) && /\d/.test(v);

function load(src: { content_base64: string; filename: string }, encoding?: string | null) {
  const bytes = decodeBase64(src.content_base64);
  if (bytes[0] === 0x50 && bytes[1] === 0x4b)
    invalid('o mock lê só CSV; planilhas são lidas pelo núcleo');
  return decodeText(bytes, encoding ?? null, null);
}

function detect(args: Record<string, unknown>): MigrateDetect {
  const dec = load({
    content_base64: str(args, 'content_base64'),
    filename: str(args, 'filename'),
  });
  const delim = detectDelimiter(dec.text);
  const layout = detectLayout(dec.text, delim);
  const recs = readRecords(skipLines(dec.text, layout.skip_rows), delim);
  const data = layout.has_header ? recs.slice(1) : recs;
  const headers = layout.has_header ? layout.headers : [];
  const n = Math.max(headers.length, ...data.map((r) => r.cells.length));
  const col = (i: number) =>
    data
      .slice(0, 200)
      .map((r) => r.cells[i] ?? '')
      .filter(Boolean);
  const taken = new Set<number>();
  const pick = (words: readonly string[], ok: (i: number) => boolean = () => true) => {
    const i = findHeader(headers, words, taken);
    if (i == null || !ok(i)) return null;
    taken.add(i);
    return i;
  };
  const dateCol =
    pick(DATE, (i) => col(i).every(isDate)) ??
    [...Array(n).keys()].find((i) => col(i).length > 0 && col(i).every(isDate)) ??
    null;
  if (dateCol != null) taken.add(dateCol);
  const numeric = (i: number) => col(i).length > 0 && col(i).every(isAmount);
  const amount = pick(AMOUNT, numeric);
  const debit = amount == null ? pick(DEBIT) : null;
  const credit = amount == null ? pick(CREDIT) : null;
  const description = pick(DESCRIPTION);
  const samples = [amount, debit, credit].flatMap((i) => (i == null ? [] : col(i)));
  const comma = samples.filter((v) => /,\d{1,2}$/.test(v)).length;
  const dot = samples.filter((v) => /\.\d{1,2}$/.test(v)).length;
  const iso = dateCol != null && col(dateCol).every((v) => /^\d{4}-\d{2}-\d{2}/.test(v));
  const mapping: CsvMapping = {
    delimiter: delim === '\t' ? '\\t' : delim,
    has_header: layout.has_header,
    skip_rows: layout.skip_rows,
    date_column: String(dateCol ?? 0),
    date_format: iso ? '%Y-%m-%d' : '%d/%m/%Y|%Y-%m-%d',
    description_column: String(description ?? 1),
    decimal_comma: comma === dot ? true : comma > dot,
    invert_sign: false,
    encoding: dec.encoding,
  };
  if (amount != null) mapping.amount_column = String(amount);
  else if (debit != null && credit != null) {
    mapping.debit_column = String(debit);
    mapping.credit_column = String(credit);
  } else mapping.amount_column = '2';
  for (const [key, words] of Object.entries(EXTRA)) {
    const i = pick(words);
    if (i != null) mapping[key as keyof typeof EXTRA] = String(i);
  }
  return {
    format: 'csv',
    encoding: dec.encoding,
    sheet: null,
    headers: layout.headers,
    sample_rows: data.slice(0, 10).map((r) => r.cells),
    row_count: data.length,
    mapping,
    recognized: dateCol != null && description != null && (amount != null || debit != null),
  };
}

interface MRow {
  index: number;
  account: string;
  raw: RawRow;
  category: string | null;
  tags: string[];
  member: string | null;
  kind: FileKind | null;
}

const clean = (s: string) => s.split(/\s+/).filter(Boolean).join(' ');

function categoryPath(cat: string | null, sub: string | null): [string | null, string] | null {
  const parts = (cat ?? '').split(/[>›]/).map(clean).filter(Boolean);
  if (sub && clean(sub)) parts.push(clean(sub));
  if (parts.length === 0) return null;
  if (parts.length === 1) return [null, parts[0]!];
  return [parts[0]!, parts.slice(1).join(' - ')];
}

const foldedKey = (parent: string | null, name: string) =>
  parent ? `${fold(parent)}>${fold(name)}` : fold(name);
const pathKey = (parent: string | null, name: string) => (parent ? `${parent} > ${name}` : name);

function readRows(src: MigrateSourceArgs) {
  const dec = load(src, src.mapping.encoding);
  const parsed = parseCsv(dec.text, src.mapping);
  const headers = src.mapping.has_header ? parsed.headers : null;
  const cell = (cells: string[], spec: string | null | undefined) => {
    if (!spec?.trim()) return null;
    const i = /^\d+$/.test(spec)
      ? Number(spec)
      : (headers ?? []).findIndex((h) => fold(h) === fold(spec));
    const v = i >= 0 ? (cells[i] ?? '').trim() : '';
    return v || null;
  };
  const m = src.mapping;
  const out: (MRow & { path: [string | null, string] | null })[] = parsed.rows.map((r, i) => {
    const cells = parsed.cells[i] ?? [];
    const kind = fileKind(cell(cells, m.kind_column));
    const raw = { ...r, notes: cell(cells, m.notes_column) };
    if (raw.amount != null && kind === 'expense' && raw.amount > 0) raw.amount = -raw.amount;
    if (raw.amount != null && kind === 'income' && raw.amount < 0) raw.amount = -raw.amount;
    const path = categoryPath(cell(cells, m.category_column), cell(cells, m.subcategory_column));
    return {
      index: i,
      account: clean(cell(cells, m.account_column) ?? ''),
      raw,
      category: path ? foldedKey(path[0], path[1]) : null,
      path,
      tags: (cell(cells, m.tags_column) ?? '')
        .split(/[,;|]/)
        .map((s) => s.trim())
        .filter(Boolean),
      member: cell(cells, m.member_column),
      kind,
    };
  });
  return { rows: out, sha: hashHex(dec.text) };
}

function guessKind(name: string): AccountKind {
  const words = fold(name).split(' ');
  const has = (l: string[]) => words.some((w) => l.includes(w));
  if (has(['cartao', 'card', 'tarjeta', 'credito', 'credit', 'visa', 'mastercard']))
    return 'credit_card';
  if (has(['poupanca', 'savings', 'ahorro', 'ahorros'])) return 'savings';
  if (has(['dinheiro', 'cash', 'efectivo', 'carteira', 'wallet', 'billetera'])) return 'cash';
  return 'checking';
}

const activeAccounts = () => rows('account').filter((a) => !a.archived);
const activeCategories = () => rows('category').filter((c) => !c.archived);
const members = () =>
  new Map(
    rows('member')
      .filter((m) => !m.archived)
      .map((m) => [fold(m.name), m.id]),
  );

function matchCategory(parent: string | null, name: string, kind: CategoryKind): string | null {
  const cats = activeCategories();
  const same = (c: (typeof cats)[number], n: string) => c.kind === kind && fold(c.name) === fold(n);
  if (parent) {
    const parents = cats.filter((c) => same(c, parent) && !c.parent_id).map((c) => c.id);
    return (
      cats.find((c) => same(c, name) && c.parent_id && parents.includes(c.parent_id))?.id ?? null
    );
  }
  const found = cats
    .filter((c) => same(c, name))
    .sort((a, b) => Number(Boolean(a.parent_id)) - Number(Boolean(b.parent_id)));
  return found[0]?.id ?? null;
}

function plan(args: Record<string, unknown>): MigratePlan {
  const src = args.source as MigrateSourceArgs;
  const { rows: list } = readRows(src);
  if (!list.length) invalid('nenhum lançamento encontrado no arquivo');
  const accounts: MigratePlanAccount[] = [];
  const errors: ImportRowError[] = [];
  const unknown: string[] = [];
  const known = members();
  const cats = new Map<string, { parent: string | null; name: string; rows: number; total: number; neg: number; pos: number }>(); // prettier-ignore
  let first: string | null = null;
  let last: string | null = null;
  let errorCount = 0;
  for (const r of list) {
    if (r.raw.error) {
      errorCount++;
      if (errors.length < 50)
        errors.push({ index: r.index, line: r.raw.line, message: r.raw.error });
    }
    let a = accounts.find((x) => fold(x.name) === fold(r.account));
    if (!a) {
      a = {
        name: r.account,
        rows: 0,
        total: 0,
        first_date: null,
        last_date: null,
        account_id: r.account
          ? (activeAccounts().find((x) => fold(x.name) === fold(r.account))?.id ?? null)
          : null,
        kind: guessKind(r.account),
      };
      accounts.push(a);
    }
    a.rows++;
    a.total += r.raw.amount ?? 0;
    const d = r.raw.date;
    if (d) {
      if (!a.first_date || d < a.first_date) a.first_date = d;
      if (!a.last_date || d > a.last_date) a.last_date = d;
      if (!first || d < first) first = d;
      if (!last || d > last) last = d;
    }
    if (r.member && !known.has(fold(r.member)) && !unknown.some((u) => fold(u) === fold(r.member!)))
      unknown.push(r.member);
    if (r.path && r.category) {
      const c = cats.get(r.category) ?? { parent: r.path[0], name: r.path[1], rows: 0, total: 0, neg: 0, pos: 0 }; // prettier-ignore
      c.rows++;
      c.total += r.raw.amount ?? 0;
      if (r.kind !== 'transfer') {
        if ((r.raw.amount ?? 0) < 0) c.neg++;
        else if ((r.raw.amount ?? 0) > 0) c.pos++;
      }
      cats.set(r.category, c);
    }
  }
  return {
    row_count: list.length,
    first_date: first,
    last_date: last,
    currency: baseCurrency(),
    accounts,
    categories: [...cats.values()].map((c) => {
      const kind: CategoryKind = c.pos > c.neg ? 'income' : 'expense';
      return {
        key: pathKey(c.parent, c.name),
        parent: c.parent,
        name: c.name,
        kind,
        rows: c.rows,
        total: c.total,
        category_id: matchCategory(c.parent, c.name, kind),
      };
    }),
    unknown_members: unknown,
    errors,
    error_count: errorCount,
  };
}

type Target =
  | { kind: 'existing'; id: string; name: string; accountKind: AccountKind; currency: string }
  | {
      kind: 'create';
      action: Extract<MigrateAccountAction, { action: 'create' }>;
      currency: string;
    }
  | { kind: 'skip' };
type CatTarget =
  | { kind: 'existing'; id: string }
  | { kind: 'create'; parent: string | null; name: string; catKind: CategoryKind }
  | { kind: 'none' };

interface Stored {
  token: string;
  filename: string;
  sha: string;
  accounts: { name: string; target: Target; rows: MRow[] }[];
  categories: Map<string, CatTarget>;
  pairs: { index: number; from: [number, number]; to: [number, number] }[];
}

let stored: Stored[] = [];
onMockReset(() => {
  stored = [];
});

function resolve(src: MigrateSourceArgs, choices: MigrateChoices) {
  const p = plan({ source: src });
  const targets = p.accounts.map((a) => {
    const c = choices.accounts?.find((x) => fold(x.name) === fold(a.name))?.action;
    const existing = (id: string): Target => {
      const acc = find('account', id) ?? notFound(`conta ${id}`);
      return {
        kind: 'existing',
        id,
        name: acc.name,
        accountKind: acc.kind,
        currency: acc.currency,
      };
    };
    let t: Target;
    if (c?.action === 'existing') t = existing(c.account_id);
    else if (c?.action === 'create') {
      if (!c.name.trim()) invalid('Dê um nome para a conta nova.');
      if (c.kind === 'credit_card' && (c.closing_day == null || c.due_day == null))
        invalid(`Para criar o cartão “${c.name}”, informe o dia do fechamento e o do vencimento.`);
      t = { kind: 'create', action: c, currency: c.currency?.trim().toUpperCase() || p.currency };
    } else if (c?.action === 'skip') t = { kind: 'skip' };
    else if (a.account_id) t = existing(a.account_id);
    else invalid(`Escolha uma conta para os lançamentos de “${a.name}”.`);
    return { name: a.name, target: t };
  });
  const categories = new Map<string, CatTarget>();
  for (const c of p.categories) {
    const choice = choices.categories?.find((x) => x.key === c.key)?.action;
    const create: CatTarget = { kind: 'create', parent: c.parent, name: c.name, catKind: c.kind };
    categories.set(
      foldedKey(c.parent, c.name),
      choice?.action === 'existing'
        ? { kind: 'existing', id: choice.category_id }
        : choice?.action === 'create'
          ? create
          : choice?.action === 'none'
            ? { kind: 'none' }
            : c.category_id
              ? { kind: 'existing', id: c.category_id }
              : create,
    );
  }
  return { plan: p, targets, categories };
}

function pairTransfers(accounts: Stored['accounts'], kindColumn: boolean): Stored['pairs'] {
  const groups = new Map<string, { a: number; r: number; amount: number; index: number }[]>();
  accounts.forEach((acc, a) => {
    if (acc.target.kind === 'skip') return;
    acc.rows.forEach((row, r) => {
      const amount = row.raw.amount;
      if (!row.raw.date || amount == null || amount === 0 || row.raw.error) return;
      if (kindColumn && row.kind !== 'transfer') return;
      const key = `${row.raw.date}|${Math.abs(amount)}`;
      groups.set(key, [...(groups.get(key) ?? []), { a, r, amount, index: row.index }]);
    });
  });
  const pairs: { first: number; from: [number, number]; to: [number, number] }[] = [];
  for (const legs of groups.values()) {
    legs.sort((x, y) => x.index - y.index);
    const used = new Set<number>();
    legs.forEach((l, i) => {
      if (used.has(i) || l.amount >= 0) return;
      const j = legs.findIndex((o, k) => !used.has(k) && o.amount > 0 && o.a !== l.a);
      if (j < 0) return;
      used.add(i).add(j);
      pairs.push({ first: l.index, from: [l.a, l.r], to: [legs[j]!.a, legs[j]!.r] });
    });
  }
  return pairs
    .sort((x, y) => x.first - y.first)
    .map((p, index) => ({ index, from: p.from, to: p.to }));
}

/** The import mock's rows for one account with what the file says on top. */
function accountRows(
  accountId: string,
  acc: Stored['accounts'][number],
  categories: Map<string, CatTarget>,
  created: Map<string, string>,
  paired: Set<string>,
  pos: number,
): Pending[] {
  const card =
    acc.target.kind === 'existing'
      ? acc.target.accountKind === 'credit_card'
      : acc.target.kind === 'create' && acc.target.action.kind === 'credit_card';
  const list = buildRows(
    accountId,
    acc.rows.map((r) => ({ ...r.raw })),
    card,
    [],
  );
  const known = members();
  list.forEach((p, i) => {
    const r = acc.rows[i]!;
    const row = p.row;
    if (!['new', 'possible_duplicate', 'already_noted'].includes(row.status)) return;
    if (
      (r.kind === 'transfer' || paired.has(`${pos}:${i}`)) &&
      (row.kind === 'income' || row.kind === 'expense')
    )
      row.kind = 'transfer' as TxnKind;
    const target = r.category ? categories.get(r.category) : undefined;
    if (target?.kind === 'existing') row.suggested_category_id = target.id;
    else if (target?.kind === 'create')
      row.suggested_category_id = created.get(r.category!) ?? null;
    else if (target?.kind === 'none') row.suggested_category_id = null;
    if (target) row.category_source = null;
    if (r.tags.length) row.suggested_tags = r.tags;
    const m = r.member ? known.get(fold(r.member)) : undefined;
    if (m) row.suggested_member_id = m;
  });
  return list;
}

const targetName = (t: Target) =>
  t.kind === 'existing' ? t.name : t.kind === 'create' ? t.action.name.trim() : '';

function addCounts(total: PreviewCounts, c: PreviewCounts) {
  for (const k of Object.keys(total) as (keyof PreviewCounts)[]) total[k] += c[k];
}

function preview(args: Record<string, unknown>): MigratePreview {
  const src = args.source as MigrateSourceArgs;
  const choices = (args.choices ?? {}) as MigrateChoices;
  const { plan: p, targets, categories } = resolve(src, choices);
  const { rows: list, sha } = readRows(src);
  const accounts = targets.map((t) => ({
    ...t,
    rows: t.target.kind === 'skip' ? [] : list.filter((r) => fold(r.account) === fold(t.name)),
  }));
  const pairs = pairTransfers(accounts, Boolean(src.mapping.kind_column?.trim()));
  const paired = new Set(pairs.flatMap((x) => [x.from.join(':'), x.to.join(':')]));
  const toCreate = new Map(
    [...categories].filter(([, c]) => c.kind === 'create').map(([k]) => [k, `new:${k}`]),
  );
  const already = rows('import_batch').some((b) => b.file_sha256 === sha);
  const warnings: string[] = [];
  if (already)
    warnings.push(
      'Este arquivo já foi trazido antes: o que já está no cofre aparece como duplicado e não é gravado de novo.',
    );
  if (p.unknown_members.length)
    warnings.push(
      `Pessoas do arquivo que não estão na família: ${p.unknown_members.join(', ')}. Esses lançamentos ficam com o titular da conta.`,
    );
  const total: PreviewCounts = { new: 0, duplicate: 0, possible_duplicate: 0, error: 0, ignored: 0, already_noted: 0 }; // prettier-ignore
  let toWrite = 0;
  const out: MigratePreviewAccount[] = [];
  accounts.forEach((acc, pos) => {
    if (acc.target.kind === 'skip') return;
    const id = acc.target.kind === 'existing' ? acc.target.id : `new:${pos}`;
    const pend = accountRows(id, acc, categories, toCreate, paired, pos);
    const c = counts(pend);
    addCounts(total, c);
    toWrite += c.new + c.already_noted;
    out.push({
      name: acc.name,
      account_id: acc.target.kind === 'existing' ? acc.target.id : null,
      account_name: targetName(acc.target),
      currency: acc.target.currency,
      counts: c,
      rows: pend.slice(0, 100).map((x) => x.row),
      errors: pend
        .filter((x) => x.row.status === 'error')
        .slice(0, 100)
        .map((x) => ({ index: x.row.index, line: x.row.line, message: x.row.error ?? '' })),
      first_date: acc.rows.map((r) => r.raw.date).filter((d): d is string => Boolean(d)).sort()[0] ?? null, // prettier-ignore
    });
  });
  const transfers: MigrateTransfer[] = pairs.map((x) => {
    const f = accounts[x.from[0]]!;
    const t = accounts[x.to[0]]!;
    const fr = f.rows[x.from[1]]!;
    const tr = t.rows[x.to[1]]!;
    return {
      index: x.index,
      date: fr.raw.date ?? '',
      amount: Math.abs(fr.raw.amount ?? 0),
      from_account: targetName(f.target),
      to_account: targetName(t.target),
      from_description: fr.raw.description,
      to_description: tr.raw.description,
    };
  });
  const token = newId();
  stored = [
    ...stored.slice(-1),
    { token, filename: src.filename.trim(), sha, accounts, categories, pairs },
  ];
  return {
    token,
    filename: src.filename.trim(),
    accounts: out,
    transfers,
    counts: total,
    accounts_to_create: accounts.filter((a) => a.target.kind === 'create').length,
    categories_to_create: toCreate.size,
    already_imported: already,
    backup: toWrite > 200,
    warnings,
  };
}

function commit(args: Record<string, unknown>): MigrateResult {
  const token = str(args, 'token');
  const s =
    stored.find((x) => x.token === token) ??
    notFound('prévia da migração (expirada ou já gravada); gere a prévia de novo');
  const include = args.include_possible_duplicates === true;
  const skip = new Set((Array.isArray(args.skip_transfers) ? args.skip_transfers : []).map(Number));
  const paired = new Set(
    s.pairs.filter((x) => !skip.has(x.index)).flatMap((x) => [x.from.join(':'), x.to.join(':')]),
  );
  const rec = write(
    `Histórico trazido de ${s.filename}`,
    () => {
      const created = new Map<string, string>();
      for (const [key, c] of [...s.categories].sort(([a], [b]) => a.localeCompare(b))) {
        if (c.kind !== 'create') continue;
        let parentId: string | null = null;
        if (c.parent) {
          parentId =
            activeCategories().find(
              (x) => !x.parent_id && x.kind === c.catKind && fold(x.name) === fold(c.parent!),
            )?.id ??
            invoke<{ id: string }>('categories.create', { name: c.parent, kind: c.catKind }).id;
        }
        const existing = activeCategories().find(
          (x) =>
            (x.parent_id ?? null) === parentId &&
            x.kind === c.catKind &&
            fold(x.name) === fold(c.name),
        );
        created.set(
          key,
          existing?.id ??
            invoke<{ id: string }>('categories.create', {
              name: c.name,
              kind: c.catKind,
              ...(parentId ? { parent_id: parentId } : {}),
            }).id,
        );
      }
      const result: MigrateResult = {
        change_set_id: null,
        backup_id: null,
        inserted: 0,
        skipped: 0,
        manual_matched: 0,
        planned_settled: 0,
        transfers_linked: 0,
        accounts_created: 0,
        categories_created: [...s.categories.values()].filter((c) => c.kind === 'create').length,
        accounts: [],
      };
      const ids = new Map<string, string>();
      s.accounts.forEach((acc, pos) => {
        const t = acc.target;
        if (t.kind === 'skip') return;
        const firstDate = acc.rows.map((r) => r.raw.date).filter((d): d is string => Boolean(d)).sort()[0] ?? null; // prettier-ignore
        let id: string;
        if (t.kind === 'existing') id = t.id;
        else {
          result.accounts_created++;
          const a = t.action;
          id = invoke<AccountView>('accounts.create', {
            name: a.name.trim(),
            kind: a.kind,
            currency: t.currency,
            opening_date: firstDate ?? undefined,
            ...(a.kind === 'credit_card'
              ? { card: { credit_limit: null, closing_day: a.closing_day, due_day: a.due_day, payment_account_id: null, network: null, last4: null } } // prettier-ignore
              : {}),
          }).id;
        }
        const pend = accountRows(id, acc, s.categories, created, paired, pos);
        const before = new Set(rows('txn').map((x) => x.id));
        const r = commitImport({
          token: stagePreview({ account_id: id, currency: t.currency, filename: s.filename, sha: s.sha, rows: pend }), // prettier-ignore
          include_possible_duplicates: include,
        });
        const fresh = rows('txn').filter((x) => !before.has(x.id) && x.import_id === r.batch_id);
        // Each paired leg: the inserted transaction with its date, amount and description.
        acc.rows.forEach((row, i) => {
          const hit = fresh.find(
            (x) =>
              x.date === row.raw.date &&
              x.amount === row.raw.amount &&
              x.description === row.raw.description &&
              ![...ids.values()].includes(x.id),
          );
          if (hit) ids.set(`${pos}:${i}`, hit.id);
        });
        result.inserted += r.inserted;
        result.manual_matched += r.manual_matched;
        result.planned_settled += r.planned_settled;
        result.skipped += pend.length - r.inserted - r.manual_matched;
        result.accounts.push({
          name: acc.name,
          account_id: id,
          account_name: targetName(t),
          currency: t.currency,
          created: t.kind === 'create',
          inserted: r.inserted,
          first_date: fresh.map((x) => x.date).sort()[0] ?? null,
        });
      });
      for (const x of s.pairs) {
        if (skip.has(x.index)) continue;
        const from = ids.get(x.from.join(':'));
        const to = ids.get(x.to.join(':'));
        if (!from || !to) continue;
        try {
          linkPair(from, to);
          result.transfers_linked++;
        } catch {
          // Not a pair after all: left loose, as in the core.
        }
      }
      return result;
    },
    author('import', s.filename),
  );
  stored = stored.filter((x) => x.token !== token);
  const written = s.accounts.reduce((n, a) => n + a.rows.length, 0);
  return {
    ...rec.value,
    change_set_id: rec.changeSetId,
    backup_id: written > 200 ? newId() : null,
  };
}

registerMockHandlers(
  guarded({
    'import.migrate_detect': detect,
    'import.migrate_plan': plan,
    'import.migrate_preview': preview,
    'import.migrate_commit': commit,
  }),
);
