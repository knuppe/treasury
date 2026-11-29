/**
 * Mock of the DeCripto statement (`tax.decripto`, as `tax/decripto.rs`): the month's crypto
 * operations in the accounts whose crypto is held abroad or in the person's own wallet, the
 * limit that applies (R$ 35,000 from July 2026, R$ 30,000 before), whether the month has to be
 * filed and the mark of a filed month.
 *
 * The rows come from the mock portfolio's trades. A trade's `kind` and `link_id` are read when
 * the portfolio has them (swaps, transfers and quantities received); a trade without a kind is
 * a purchase or a sale. A transfer is valued by what its row says, since the mock keeps no
 * price for the day.
 */
import type { AccountView } from '@/api/generated/AccountView';
import type { Asset } from '@/api/generated/Asset';
import type { CryptoCustody } from '@/api/generated/CryptoCustody';
import type { CryptoPlace } from '@/api/generated/CryptoPlace';
import type { DecriptoKind } from '@/api/generated/DecriptoKind';
import type { DecriptoMonth } from '@/api/generated/DecriptoMonth';
import type { DecriptoOperation } from '@/api/generated/DecriptoOperation';
import type { DecriptoRule } from '@/api/generated/DecriptoRule';
import type { DecriptoSummary } from '@/api/generated/DecriptoSummary';
import type { Trade } from '@/api/generated/Trade';

import { extraMockHandler, onMockReset } from '../mockRegistry';
import { convert } from './ledger/domain';

type Leg = Trade & { kind?: string; link_id?: string | null };

const LABEL: Record<DecriptoKind, string> = {
  purchase: 'Compra',
  sale: 'Venda',
  swap: 'Permuta',
  airdrop: 'Airdrop',
  staking: 'Rendimento de staking',
  mining: 'Mineração',
  other_receipt: 'Outro recebimento',
  transfer_from_provider: 'Transferência recebida de prestadora',
  transfer_received: 'Transferência recebida',
  transfer_to_provider: 'Transferência para prestadora',
  transfer_to_own_wallet: 'Transferência para carteira própria',
  transfer_sent: 'Transferência enviada',
};

const RECEIPT: Record<string, DecriptoKind> = {
  airdrop: 'airdrop',
  staking: 'staking',
  mining: 'mining',
  reward: 'other_receipt',
};

/** Months marked as filed: `"<member or empty>|<YYYY-MM>"` → the day. */
let filed: Record<string, string> = {};

onMockReset(() => {
  filed = {};
});

function call<T>(cmd: string, args: Record<string, unknown>, fallback: T): T {
  const h = extraMockHandler(cmd);
  if (!h) return fallback;
  try {
    return h(args) as T;
  } catch {
    return fallback;
  }
}

function ruleOf(month: string): DecriptoRule | null {
  if (month >= '2026-07') return 'in2291';
  return month >= '2019-08' ? 'in1888' : null;
}

const LIMIT: Record<DecriptoRule, number> = { in1888: 3_000_000, in2291: 3_500_000 };

/** Up to ten decimal places, without trailing zeros. */
function quantityText(q: string): string {
  const n = Number(q);
  if (!Number.isFinite(n)) return q;
  return n.toFixed(10).replace(/\.?0+$/, '');
}

/** Value of the leg in reais (cents), or `null` without an exchange rate for the day. */
function valueOf(t: Leg): number | null {
  if (t.currency === 'BRL') return t.gross;
  const fx = t.fx_rate == null ? NaN : Number(t.fx_rate);
  if (Number.isFinite(fx) && fx > 0) return Math.round(t.gross * fx);
  return convert(t.gross, t.currency, 'BRL', t.date)?.amount ?? null;
}

/** Fees of the leg in reais (cents); `null` with fees and no exchange rate to convert them. */
function feesOf(t: Leg): number | null {
  if (!t.fees) return 0;
  if (t.currency === 'BRL') return t.fees;
  const fx = t.fx_rate == null ? NaN : Number(t.fx_rate);
  if (Number.isFinite(fx) && fx > 0) return Math.round(t.fees * fx);
  return convert(t.fees, t.currency, 'BRL', t.date)?.amount ?? null;
}

function keyOf(memberId: string | null, month: string): string {
  return `${memberId ?? ''}|${month}`;
}

export function setDecriptoFiled(memberId: string | null, month: string, day: string | null) {
  if (day) filed[keyOf(memberId, month)] = day;
  else delete filed[keyOf(memberId, month)];
}

/** As `tax::decripto::month`. `dueDate` is the DARF due date of the month (`tax.ts`). */
export function decriptoMonth(
  memberId: string | null,
  month: string,
  dueDate: (month: string) => string,
): DecriptoMonth {
  const custody = call<CryptoCustody[]>('tax.crypto_custody', {}, []);
  const placeOf = (account: string): CryptoPlace =>
    custody.find((c) => c.account_id === account)?.place ?? 'brazil';
  const accounts = call<AccountView[]>('accounts.list', { include_archived: true }, []);
  const mine = (account: string) =>
    !memberId || (accounts.find((a) => a.id === account)?.member_ids ?? []).includes(memberId);
  const listed = (account: string) => mine(account) && placeOf(account) !== 'brazil';
  const crypto = new Set(
    call<Asset[]>('assets.list', { classes: ['crypto'], include_archived: true }, []).map(
      (a) => a.id,
    ),
  );
  const all = call<Leg[]>('portfolio.list_trades', { limit: 5000 }, [])
    .filter((t) => crypto.has(t.asset_id) && !t.adjustment)
    .sort((x, y) => x.date.localeCompare(y.date));

  const operations: DecriptoOperation[] = [];
  const guessed = new Set<string>();
  for (const t of all) {
    if (!t.date.startsWith(month) || !listed(t.account_id)) continue;
    const other = t.link_id
      ? all.find((o) => o.link_id === t.link_id && o.id !== t.id && o.side !== t.side)
      : undefined;
    const sell = t.side === 'sell';
    let kind: DecriptoKind = sell ? 'sale' : 'purchase';
    let value = valueOf(t);
    const ownFees = feesOf(t);
    // Fees that could not be converted leave the line incomplete, like a missing value.
    let feesMissing = ownFees == null;
    let fees = ownFees ?? 0;
    let received: Leg | undefined;
    if (t.kind === 'swap') {
      // One operation: the line comes from the leg given.
      if (!sell && other && listed(other.account_id)) continue;
      kind = 'swap';
      if (sell && other) {
        received = other;
        const receivedFees = feesOf(other);
        feesMissing ||= receivedFees == null;
        fees += receivedFees ?? 0;
      }
      value ??= other ? valueOf(other) : null;
    } else if (t.kind === 'transfer') {
      const otherPlace = other ? placeOf(other.account_id) : null;
      if (sell) {
        kind =
          otherPlace === 'self_custody'
            ? 'transfer_to_own_wallet'
            : otherPlace
              ? 'transfer_to_provider'
              : 'transfer_sent';
      } else {
        // One movement, one line: it is already listed from the leg sent.
        if (other && listed(other.account_id)) continue;
        kind =
          otherPlace && otherPlace !== 'self_custody'
            ? 'transfer_from_provider'
            : 'transfer_received';
      }
    } else if (!sell && t.kind && RECEIPT[t.kind]) {
      kind = RECEIPT[t.kind]!;
    }
    const c = custody.find((x) => x.account_id === t.account_id);
    if (c && !c.chosen) guessed.add(c.name);
    operations.push({
      trade_id: t.id,
      date: t.date,
      kind,
      kind_label: LABEL[kind],
      account_id: t.account_id,
      account: t.account_name,
      place: placeOf(t.account_id),
      asset_id: t.asset_id,
      ticker: t.ticker,
      asset_name: t.asset_name,
      quantity: quantityText(t.quantity),
      received_ticker: received?.ticker ?? null,
      received_asset_name: received?.asset_name ?? null,
      received_quantity: received ? quantityText(received.quantity) : null,
      counterpart: t.kind === 'transfer' ? (other?.account_name ?? null) : null,
      value: value ?? 0,
      fees,
      missing_value: value == null || feesMissing,
    });
  }
  const rule = ruleOf(month);
  const limit = rule ? LIMIT[rule] : 0;
  const total = operations.reduce((s, o) => s + o.value, 0);
  return {
    month,
    member_id: memberId,
    rule,
    limit,
    total,
    required: rule != null && total > limit,
    due_date: dueDate(month),
    filed_at: filed[keyOf(memberId, month)] ?? null,
    operations,
    unconfirmed_accounts: [...guessed].sort(),
    incomplete: operations.some((o) => o.missing_value),
  };
}

/** As `tax::decripto::summary`: `null` when the month has nothing to list. */
export function decriptoSummary(
  memberId: string | null,
  month: string,
  dueDate: (month: string) => string,
): DecriptoSummary | null {
  const m = decriptoMonth(memberId, month, dueDate);
  if (m.operations.length === 0) return null;
  return {
    rule: m.rule,
    limit: m.limit,
    total: m.total,
    required: m.required,
    due_date: m.due_date,
    filed_at: m.filed_at,
    operations: m.operations.length,
  };
}

/** Months of the year with a crypto trade (the only ones worth computing). */
export function decriptoMonthsOf(year: number): string[] {
  const crypto = new Set(
    call<Asset[]>('assets.list', { classes: ['crypto'], include_archived: true }, []).map(
      (a) => a.id,
    ),
  );
  const months = new Set(
    call<Trade[]>('portfolio.list_trades', { limit: 5000 }, [])
      .filter((t) => crypto.has(t.asset_id) && t.date.startsWith(`${year}-`))
      .map((t) => t.date.slice(0, 7)),
  );
  return [...months].sort();
}
