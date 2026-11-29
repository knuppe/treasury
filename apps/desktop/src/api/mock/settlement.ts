/**
 * Mock of the monthly settlement between members (`household.settlement*`), with the rules of
 * the core `household/settlement.rs` (docs/household-settlement.md): house expense by the
 * category marked "da casa" or by "Family" chosen by hand; paid by the account's sole holder;
 * equal, income or typed split; transfers between participants' own accounts settle, unless
 * marked "not a settlement"; balance accumulated since the start month.
 */
import type { Settlement } from '@/api/generated/Settlement';
import type { SettlementConfig } from '@/api/generated/SettlementConfig';
import type { SettlementDebt } from '@/api/generated/SettlementDebt';
import type { SettlementEntry } from '@/api/generated/SettlementEntry';
import type { SettlementSetup } from '@/api/generated/SettlementSetup';
import type { SettlementTransfer } from '@/api/generated/SettlementTransfer';
import type { SplitMode } from '@/api/generated/SplitMode';

import { onMockReset, registerMockHandlers } from '../mockRegistry';
import { guarded } from './ledger/boot';
import { today } from './ledger/dates';
import { baseCurrency, categoryPaths } from './ledger/domain';
import { invalid, notFound } from './ledger/errors';
import { find, patch, rows, write } from './ledger/store';

let config: SettlementConfig | null = null;
onMockReset(() => {
  config = null;
});

const MODES: SplitMode[] = ['equal', 'income', 'fixed'];

function requireConfig(): SettlementConfig {
  return config ?? invalid('o acerto da casa ainda não foi configurado (Família › Acerto)');
}

function monthOf(d: string) {
  return d.slice(0, 7);
}

function shift(month: string, delta: number): string {
  const [y, m] = month.split('-').map(Number) as [number, number];
  const d = new Date(Date.UTC(y, m - 1 + delta, 1));
  return `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}`;
}

function between(from: string, to: string): string[] {
  const out: string[] = [];
  for (let m = from; m <= to; m = shift(m, 1)) out.push(m);
  return out;
}

function sharedIds(): string[] {
  return rows('category')
    .filter((c) => c.kind === 'expense' && c.shared)
    .sort((a, b) => a.sort_order - b.sort_order || a.name.localeCompare(b.name))
    .map((c) => c.id);
}

/** Housing and its children, groceries and home insurance, like the core's seed keys. */
function suggestions(): string[] {
  const paths = categoryPaths();
  const housing = rows('category').find(
    (c) => c.kind === 'expense' && !c.parent_id && c.name === 'Moradia',
  );
  return rows('category')
    .filter(
      (c) =>
        c.kind === 'expense' &&
        !c.archived &&
        (c.id === housing?.id ||
          (housing && c.parent_id === housing.id) ||
          ['Alimentação › Mercado', 'Seguros › Seguro residencial'].includes(
            paths.get(c.id) ?? '',
          )),
    )
    .map((c) => c.id);
}

function setup(): SettlementSetup {
  return {
    config,
    shared_category_ids: sharedIds(),
    suggested_category_ids: suggestions(),
  };
}

/** Account → its sole holder. */
function soleHolders(): Map<string, string> {
  const by = new Map<string, string[]>();
  for (const m of rows('account_member')) {
    const list = by.get(m.account_id) ?? [];
    list.push(m.member_id);
    by.set(m.account_id, list);
  }
  const out = new Map<string, string>();
  for (const [a, ms] of by) if (ms.length === 1) out.set(a, ms[0]!);
  return out;
}

/** Largest remainder: the parts add up to the total. */
function allocate(total: number, weights: number[]): number[] {
  const sum = weights.reduce((a, b) => a + b, 0);
  if (sum <= 0) return weights.map(() => 0);
  const sign = Math.sign(total);
  const abs = Math.abs(total);
  const parts = weights.map((w) => Math.floor((abs * w) / sum));
  let left = abs - parts.reduce((a, b) => a + b, 0);
  const order = weights
    .map((w, i) => ({ i, r: (abs * w) % sum, w }))
    .sort((a, b) => b.r - a.r || b.w - a.w || a.i - b.i);
  for (let k = 0; left > 0; k = (k + 1) % order.length, left--) parts[order[k]!.i]! += 1;
  return parts.map((p) => p * sign);
}

/** Income of each participant per month (`member` like the core's `MEMBER_EXPR`). */
function incomeBy(
  participants: string[],
  sole: Map<string, string>,
): Map<string, Map<string, number>> {
  const base = baseCurrency();
  const splits = rows('txn_split');
  const out = new Map(participants.map((p) => [p, new Map<string, number>()]));
  for (const t of rows('txn')) {
    if (t.kind !== 'income' || t.status === 'planned' || t.currency !== base) continue;
    const parts = splits.filter((s) => s.txn_id === t.id);
    const pieces = parts.length
      ? parts.map((s) => ({ amount: s.amount, member: s.member_id ?? t.member_id }))
      : [{ amount: t.amount, member: t.member_id }];
    for (const p of pieces) {
      const who = p.member ?? sole.get(t.account_id);
      const by = who ? out.get(who) : undefined;
      if (by) by.set(monthOf(t.date), (by.get(monthOf(t.date)) ?? 0) + p.amount);
    }
  }
  return out;
}

interface Part {
  weights: number[];
  fallback: boolean;
  paid: number[];
  share: number[];
  sent: number[];
  received: number[];
  total: number;
  outside: number;
  entries: SettlementEntry[];
  transfers: SettlementTransfer[];
}

function monthPart(
  cfg: SettlementConfig,
  month: string,
  sole: Map<string, string>,
  income: Map<string, Map<string, number>>,
): Part {
  const ps = cfg.participants;
  const base = baseCurrency();
  const shared = new Set(sharedIds());
  const paths = categoryPaths();
  let weights: number[];
  let fallback = false;
  if (cfg.mode === 'equal') weights = ps.map(() => 1);
  else if (cfg.mode === 'fixed') weights = ps.map((p) => cfg.weights[p] ?? 0);
  else {
    const first = shift(month, -11);
    weights = ps.map((p) => {
      let sum = 0;
      for (const [m, v] of income.get(p) ?? []) if (m >= first && m <= month) sum += Math.max(v, 0);
      return sum;
    });
    if (weights.reduce((a, b) => a + b, 0) <= 0) {
      weights = ps.map(() => 1);
      fallback = true;
    }
  }
  const paid = ps.map(() => 0);
  let total = 0;
  let outside = 0;
  const entries: SettlementEntry[] = [];
  const splits = rows('txn_split');
  for (const t of rows('txn')) {
    if (t.kind !== 'expense' || t.status === 'planned' || t.currency !== base) continue;
    if (monthOf(t.date) !== month) continue;
    const parts = splits.filter((s) => s.txn_id === t.id);
    const pieces = parts.length
      ? parts.map((s) => ({
          split: s.id,
          category: s.category_id,
          member: s.member_id ?? t.member_id ?? null,
          origin: s.member_id ? 'manual' : (t.member_origin ?? null),
          amount: s.amount,
        }))
      : [
          {
            split: null,
            category: t.category_id,
            member: t.member_id ?? null,
            origin: t.member_origin ?? null,
            amount: t.amount,
          },
        ];
    for (const p of pieces) {
      const isShared = Boolean(p.category && shared.has(p.category));
      const manual = p.origin === 'manual';
      const reason = isShared
        ? manual && p.member
          ? null
          : 'category'
        : manual && !p.member
          ? 'family'
          : null;
      if (!reason) continue;
      const cost = -p.amount;
      const holder = sole.get(t.account_id);
      const i = holder ? ps.indexOf(holder) : -1;
      if (i >= 0) {
        paid[i]! += cost;
        total += cost;
      } else outside += cost;
      entries.push({
        txn_id: t.id,
        split_id: p.split,
        date: t.date,
        description: t.description,
        category: p.category ? (paths.get(p.category) ?? null) : null,
        account_id: t.account_id,
        account_name: find('account', t.account_id)?.name ?? '',
        amount: cost,
        paid_by: i >= 0 ? holder! : null,
        reason,
      });
    }
  }
  entries.sort((a, b) => b.date.localeCompare(a.date) || a.txn_id.localeCompare(b.txn_id));
  const sent = ps.map(() => 0);
  const received = ps.map(() => 0);
  const transfers: SettlementTransfer[] = [];
  const excluded = new Set(cfg.excluded_transfers);
  const txns = rows('txn');
  for (const o of txns) {
    if (!o.transfer_id || o.amount >= 0 || o.status === 'planned' || o.currency !== base) continue;
    if (monthOf(o.date) !== month) continue;
    const i = txns.find((x) => x.transfer_id === o.transfer_id && x.id !== o.id && x.amount > 0);
    if (!i) continue;
    const a = sole.get(o.account_id);
    const b = sole.get(i.account_id);
    const ia = a ? ps.indexOf(a) : -1;
    const ib = b ? ps.indexOf(b) : -1;
    if (ia < 0 || ib < 0 || ia === ib) continue;
    const counted = !excluded.has(o.transfer_id);
    if (counted) {
      sent[ia]! += -o.amount;
      received[ib]! += -o.amount;
    }
    transfers.push({
      transfer_id: o.transfer_id,
      date: o.date,
      description: o.description,
      from_member_id: a!,
      to_member_id: b!,
      amount: -o.amount,
      counted,
    });
  }
  transfers.sort((x, y) => y.date.localeCompare(x.date));
  return {
    weights,
    fallback,
    paid,
    share: allocate(total, weights),
    sent,
    received,
    total,
    outside,
    entries,
    transfers,
  };
}

const balance = (p: Part, i: number) => p.paid[i]! - p.share[i]! + p.sent[i]! - p.received[i]!;

function ownAccount(member: string): string | null {
  const base = baseCurrency();
  const sole = soleHolders();
  const rank = (k: string) => (k === 'checking' ? 0 : 1);
  return (
    rows('account')
      .filter(
        (a) =>
          !a.archived &&
          a.currency === base &&
          ['checking', 'savings', 'cash'].includes(a.kind) &&
          sole.get(a.id) === member,
      )
      .sort((a, b) => rank(a.kind) - rank(b.kind) || a.sort_order - b.sort_order)[0]?.id ?? null
  );
}

function debts(ps: string[], balances: number[]): SettlementDebt[] {
  const cred = balances
    .map((b, i) => ({ i, b }))
    .filter((x) => x.b > 0)
    .sort((a, b) => b.b - a.b || a.i - b.i);
  const debt = balances
    .map((b, i) => ({ i, b: -b }))
    .filter((x) => x.b > 0)
    .sort((a, b) => b.b - a.b || a.i - b.i);
  const out: SettlementDebt[] = [];
  let c = 0;
  let d = 0;
  while (c < cred.length && d < debt.length) {
    const amount = Math.min(cred[c]!.b, debt[d]!.b);
    out.push({
      from_member_id: ps[debt[d]!.i]!,
      to_member_id: ps[cred[c]!.i]!,
      amount,
      from_account_id: ownAccount(ps[debt[d]!.i]!),
      to_account_id: ownAccount(ps[cred[c]!.i]!),
    });
    cred[c]!.b -= amount;
    debt[d]!.b -= amount;
    if (cred[c]!.b === 0) c++;
    if (debt[d]!.b === 0) d++;
  }
  return out;
}

function settlement(args: Record<string, unknown>): Settlement {
  const cfg = requireConfig();
  const month = typeof args.month === 'string' && args.month ? args.month : monthOf(today());
  if (!/^\d{4}-\d{2}$/.test(month)) invalid(`mês inválido: ${month}`);
  const sole = soleHolders();
  const income = incomeBy(cfg.participants, sole);
  const months = month >= cfg.start_month ? between(cfg.start_month, month) : [];
  const n = cfg.participants.length;
  const acc = new Array<number>(n).fill(0);
  for (const m of months) {
    const p = monthPart(cfg, m, sole, income);
    for (let i = 0; i < n; i++) acc[i]! += balance(p, i);
  }
  const part = monthPart(cfg, month, sole, income);
  const sumW = part.weights.reduce((a, b) => a + b, 0);
  return {
    month,
    start_month: cfg.start_month,
    currency: baseCurrency(),
    mode: cfg.mode,
    income_fallback: part.fallback,
    members: cfg.participants.map((p, i) => ({
      member_id: p,
      name: find('member', p)?.name ?? '',
      weight: sumW > 0 ? Math.round((part.weights[i]! / sumW) * 10_000) / 10_000 : 0,
      paid: part.paid[i]!,
      share: part.share[i]!,
      sent: part.sent[i]!,
      received: part.received[i]!,
      balance: balance(part, i),
      accumulated: acc[i]!,
    })),
    total: part.total,
    outside_total: part.outside,
    entries: part.entries,
    transfers: part.transfers,
    debts: debts(
      cfg.participants,
      cfg.participants.map((_, i) => balance(part, i)),
    ),
    accumulated_debts: debts(cfg.participants, acc),
  };
}

function configure(args: Record<string, unknown>): SettlementSetup {
  const mode = args.mode as SplitMode;
  if (!MODES.includes(mode)) invalid(`argumentos inválidos: unknown variant \`${String(mode)}\``);
  const participants: string[] = [];
  for (const id of Array.isArray(args.participants) ? args.participants.map(String) : []) {
    if (participants.includes(id)) continue;
    const m = find('member', id) ?? notFound(`membro ${id}`);
    if (m.archived) invalid(`${m.name} está arquivado(a) e não pode entrar no acerto`);
    participants.push(id);
  }
  if (participants.length < 2) invalid('escolha pelo menos duas pessoas da família para o acerto');
  let weights: Record<string, number> = {};
  if (mode === 'fixed') {
    const given = (args.weights ?? {}) as Record<string, number>;
    weights = Object.fromEntries(participants.map((p) => [p, Number(given[p] ?? 0)]));
    const sum = Object.values(weights).reduce((a, b) => a + b, 0);
    if (sum !== 100) invalid(`as porcentagens do acerto precisam somar 100 (somam ${sum})`);
  }
  const start =
    typeof args.start_month === 'string' && args.start_month
      ? args.start_month
      : (config?.start_month ?? monthOf(today()));
  const ids = Array.isArray(args.category_ids) ? args.category_ids.map(String) : null;
  write('Acerto da casa configurado', () => {
    if (!ids) return;
    for (const id of ids) {
      const c = find('category', id) ?? notFound(`categoria ${id}`);
      if (c.kind === 'income') invalid('só categorias de despesa podem ser da casa');
    }
    for (const c of rows('category')) {
      if (c.kind !== 'expense') continue;
      const on = ids.includes(c.id);
      if (Boolean(c.shared) !== on) patch('category', c.id, { shared: on });
    }
  });
  config = {
    participants,
    mode,
    weights,
    start_month: start,
    excluded_transfers: config?.excluded_transfers ?? [],
  };
  return setup();
}

registerMockHandlers(
  guarded({
    'household.settlement': settlement,
    'household.settlement_setup': setup,
    'household.settlement_configure': configure,
    'household.settlement_transfer': (args) => {
      const cfg = requireConfig();
      const id = typeof args.transfer_id === 'string' ? args.transfer_id : '';
      if (!rows('txn').some((t) => t.transfer_id === id)) notFound(`transferência ${id}`);
      const rest = cfg.excluded_transfers.filter((x) => x !== id);
      config = { ...cfg, excluded_transfers: args.excluded === true ? [...rest, id] : rest };
      return config;
    },
    'household.settlement_off': () => {
      config = null;
      return setup();
    },
  }),
);
