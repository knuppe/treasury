/**
 * Mock of the DeCripto file in the Receita's layout (`tax.decripto_file`, as
 * `tax/decripto_file.rs`): the records of sections 5 (provider abroad) and 6 (no provider) of
 * the layout manual 1.01, what each account tells the file (`tax.decripto_providers`) and the
 * operations left out with the reason. Saving only answers with the path: the mock writes no
 * file.
 */
import type { CryptoCustody } from '@/api/generated/CryptoCustody';
import type { CryptoPlace } from '@/api/generated/CryptoPlace';
import type { DecriptoFile } from '@/api/generated/DecriptoFile';
import type { DecriptoFileSaved } from '@/api/generated/DecriptoFileSaved';
import type { DecriptoFiles } from '@/api/generated/DecriptoFiles';
import type { DecriptoLayout } from '@/api/generated/DecriptoLayout';
import type { DecriptoMonth } from '@/api/generated/DecriptoMonth';
import type { DecriptoOperation } from '@/api/generated/DecriptoOperation';
import type { DecriptoProvider } from '@/api/generated/DecriptoProvider';
import type { DecriptoSkipReason } from '@/api/generated/DecriptoSkipReason';
import type { Trade } from '@/api/generated/Trade';

import { extraMockHandler, onMockReset } from '../mockRegistry';
import { invalid } from './ledger/errors';

export const LAYOUT_VERSION = '1.01';

interface Stored {
  name?: string;
  url?: string;
  country?: string;
  platform?: string;
}

/** What the person recorded for each account. */
let stored: Record<string, Stored> = {};

onMockReset(() => {
  stored = {};
});

const REASON: Record<DecriptoSkipReason, string> = {
  no_value: 'sem valor em reais (falta câmbio ou cotação na data) ou sem quantidade',
  no_symbol: 'o criptoativo não tem ticker para servir de símbolo',
  provider_data: 'faltam o nome, o endereço na internet ou o país da corretora no exterior',
  counterparty:
    'o registro pede a identificação da outra parte, que o app não guarda; se a conta opera por uma plataforma descentralizada, registre o nome dela',
  institution_cnpj: 'a instituição brasileira da outra conta está sem CNPJ',
  unknown_party: 'o app não sabe a origem ou o destino da transferência',
  own_wallets:
    'transferência entre carteiras próprias: o registro identifica o titular pelo CPF, que o app não guarda',
  too_long: 'um valor não cabe no tamanho do campo',
  swap_incomplete: 'permuta sem o criptoativo recebido registrado',
};

function call<T>(cmd: string, args: Record<string, unknown>, fallback: T): T {
  const h = extraMockHandler(cmd);
  if (!h) return fallback;
  try {
    return h(args) as T;
  } catch {
    return fallback;
  }
}

/** No "|" (the separator), no control characters, single spaces. */
function clean(text: string | null | undefined): string {
  return (text ?? '')
    .replace(/[|\p{Cc}]/gu, ' ')
    .split(/\s+/)
    .filter(Boolean)
    .join(' ');
}

function cut(text: string, max: number): string {
  return [...text].slice(0, max).join('').trim();
}

function countryCode(text: string | undefined): string | null {
  const c = (text ?? '').trim().toUpperCase();
  return /^[A-Z]{2}$/.test(c) ? c : null;
}

function custody(): CryptoCustody[] {
  return call<CryptoCustody[]>('tax.crypto_custody', {}, []);
}

function viewOf(c: CryptoCustody): DecriptoProvider {
  const s = stored[c.account_id];
  const name = clean(s?.name) || clean(c.institution) || clean(c.name);
  const url = clean(s?.url) || null;
  const country = countryCode(s?.country);
  const platform = clean(s?.platform) || null;
  return {
    account_id: c.account_id,
    account: c.name,
    place: c.place,
    name,
    url,
    country,
    platform,
    ready:
      c.place === 'abroad'
        ? Boolean(name && url && country)
        : c.place === 'self_custody' && Boolean(platform),
  };
}

/** As `tax::decripto_file::providers`. */
export function decriptoProviders(): DecriptoProvider[] {
  return custody()
    .filter((c) => c.has_crypto && c.place !== 'brazil')
    .map(viewOf);
}

/** As `tax::decripto_file::set_provider`. */
export function setDecriptoProvider(a: Record<string, unknown>): DecriptoProvider[] {
  const id = typeof a.account_id === 'string' ? a.account_id : '';
  if (!custody().some((c) => c.account_id === id)) invalid('conta não encontrada');
  const text = (k: string) => (typeof a[k] === 'string' ? clean(a[k]) : '');
  const url = text('url');
  if (url && ([...url].length > 80 || url.includes(' ')))
    invalid('o endereço na internet deve ter até 80 caracteres, sem espaços');
  const rawCountry = typeof a.country === 'string' ? a.country.trim() : '';
  const country = rawCountry ? countryCode(rawCountry) : null;
  if (rawCountry && !country) invalid('o país deve ser o código de duas letras (US, PT, KY…)');
  const entry: Stored = {
    ...(text('name') ? { name: text('name') } : {}),
    ...(url ? { url } : {}),
    ...(country ? { country } : {}),
    ...(text('platform') ? { platform: text('platform') } : {}),
  };
  if (Object.keys(entry).length === 0) delete stored[id];
  else stored[id] = entry;
  return decriptoProviders();
}

// ── Fields ───────────────────────────────────────────────────────

class Skip extends Error {
  readonly reason: DecriptoSkipReason;
  constructor(reason: DecriptoSkipReason) {
    super(reason);
    this.reason = reason;
  }
}

function dateField(date: string): string {
  const [y, m, d] = date.split('-');
  return `${d}${m}${y}`;
}

function moneyField(cents: number, max: number): string {
  const text = `${Math.trunc(cents / 100)},${String(cents % 100).padStart(2, '0')}`;
  if (text.length > max) throw new Skip('too_long');
  return text;
}

function valueField(op: DecriptoOperation): string {
  if (op.missing_value || op.value <= 0) throw new Skip('no_value');
  return moneyField(op.value, 15);
}

function feesField(op: DecriptoOperation): string {
  return op.fees > 0 ? moneyField(op.fees, 10) : '';
}

/** A comma, at least two and at most ten decimals. */
export function quantityField(text: string): string {
  const n = Number(text);
  if (!Number.isFinite(n) || n <= 0) throw new Skip('no_value');
  const [whole = '0', fraction = ''] = n
    .toFixed(10)
    .replace(/0+$/, '')
    .replace(/\.$/, '')
    .split('.');
  const out = `${whole},${fraction.padEnd(2, '0')}`;
  if (out.length > 26) throw new Skip('too_long');
  return out;
}

function symbolField(ticker: string | null): string {
  const symbol = clean((ticker ?? '').split(/[-/]/)[0]).toUpperCase();
  if (!symbol) throw new Skip('no_symbol');
  if ([...symbol].length > 10) throw new Skip('too_long');
  return symbol;
}

function providerFields(p: DecriptoProvider | undefined): string[] {
  if (!p || p.place !== 'abroad' || !p.ready || !p.url || !p.country)
    throw new Skip('provider_data');
  return [cut(p.name, 60), p.url, p.country];
}

/** TipoNI, Pais, CPFCNPJ, NI, Nome, Plataforma of a decentralized platform. */
function platformFields(p: DecriptoProvider | undefined): string[] {
  if (!p || p.place !== 'self_custody' || !p.platform) throw new Skip('counterparty');
  return ['8', 'BR', '', '', '', cut(p.platform, 80)];
}

/** The same six fields for a Brazilian institution, by CNPJ. */
function companyFields(c: CryptoCustody): string[] {
  const cnpj = (c.institution_cnpj ?? '').replace(/\D/g, '');
  if (cnpj.length !== 14) throw new Skip('institution_cnpj');
  return ['2', 'BR', cnpj, '', cut(clean(c.institution) || clean(c.name), 80), ''];
}

const INBOUND: Partial<Record<DecriptoOperation['kind'], string>> = {
  airdrop: '1',
  staking: '2',
  mining: '3',
  transfer_from_provider: '5',
  other_receipt: '8',
};

function inboundCode(op: DecriptoOperation): string | null {
  if (op.kind === 'transfer_received') return op.counterpart ? '8' : '9';
  return INBOUND[op.kind] ?? null;
}

function outboundCode(op: DecriptoOperation): string | null {
  if (op.kind === 'transfer_to_provider') return '1';
  return op.kind === 'transfer_sent' ? '6' : null;
}

function head(code: string, op: DecriptoOperation, operation: string, transfer?: string) {
  return [
    code,
    dateField(op.date),
    operation,
    ...(transfer ? [transfer] : []),
    valueField(op),
    feesField(op),
  ];
}

function swapFields(op: DecriptoOperation): string[] {
  if (!op.received_quantity) throw new Skip('swap_incomplete');
  return [
    symbolField(op.received_ticker),
    quantityField(op.received_quantity),
    symbolField(op.ticker),
    quantityField(op.quantity),
    '',
  ];
}

/** Symbol, quantity and the valuation criterion 2 (value from a quote). */
function movedFields(op: DecriptoOperation): string[] {
  return [symbolField(op.ticker), quantityField(op.quantity), '2'];
}

interface Rec {
  layout: DecriptoLayout;
  code: string;
  date: string;
  fields: string[];
}

function tradeFields(code: string, op: DecriptoOperation): string[] {
  return [...head(code, op, 'I'), symbolField(op.ticker), quantityField(op.quantity)];
}

function providerRecord(op: DecriptoOperation, own: DecriptoProvider | undefined): Rec {
  const tail = providerFields(own);
  const rec = (code: string, fields: string[]): Rec => ({
    layout: 'provider_abroad',
    code,
    date: op.date,
    fields: [...fields, ...tail],
  });
  if (op.kind === 'purchase') return rec('0110', tradeFields('0110', op));
  if (op.kind === 'sale') return rec('0120', tradeFields('0120', op));
  if (op.kind === 'swap') return rec('0210', [...head('0210', op, 'II'), ...swapFields(op)]);
  if (op.kind === 'transfer_to_own_wallet')
    return rec('0650', [...head('0650', op, 'VI'), ...movedFields(op)]);
  const inbound = inboundCode(op);
  if (inbound) return rec('0350', [...head('0350', op, 'III', inbound), ...movedFields(op)]);
  const outbound = outboundCode(op);
  if (!outbound) throw new Skip('unknown_party');
  return rec('0450', [...head('0450', op, 'IV', outbound), ...movedFields(op)]);
}

function walletRecord(
  op: DecriptoOperation,
  own: DecriptoProvider | undefined,
  other: CryptoCustody | undefined,
  providerOf: (account: string) => DecriptoProvider | undefined,
): Rec {
  const rec = (code: string, fields: string[], party: string[]): Rec => ({
    layout: 'no_provider',
    code,
    date: op.date,
    fields: [...fields, ...party],
  });
  switch (op.kind) {
    case 'purchase':
    case 'sale': {
      const party = platformFields(own);
      const code = op.kind === 'purchase' ? '0110' : '0120';
      return rec(code, tradeFields(code, op), party);
    }
    case 'swap': {
      const party = platformFields(own);
      return rec('0210', [...head('0210', op, 'II'), ...swapFields(op)], party);
    }
    case 'airdrop':
    case 'staking':
    case 'mining':
    case 'other_receipt': {
      const party = platformFields(own);
      return rec('0350', [...head('0350', op, 'III', inboundCode(op)!), ...movedFields(op)], party);
    }
    case 'transfer_from_provider':
    case 'transfer_to_provider': {
      if (!other) throw new Skip('unknown_party');
      const sent = op.kind === 'transfer_to_provider';
      if (other.place === 'abroad') {
        if (!sent) throw new Skip('counterparty');
        // What left the wallet arrived at the provider abroad (section 5, type "other").
        const tail = providerFields(providerOf(other.account_id));
        return {
          layout: 'provider_abroad',
          code: '0350',
          date: op.date,
          fields: [...head('0350', op, 'III', '8'), ...movedFields(op), ...tail],
        };
      }
      const party = companyFields(other);
      return sent
        ? rec('0450', [...head('0450', op, 'IV', '1'), ...movedFields(op)], party)
        : rec('0350', [...head('0350', op, 'III', '5'), ...movedFields(op)], party);
    }
    case 'transfer_to_own_wallet':
      throw new Skip('own_wallets');
    default:
      throw new Skip('unknown_party');
  }
}

const FILE_NAME: Record<DecriptoLayout, (month: string) => string> = {
  provider_abroad: (m) => `decripto-${m}-prestadora-exterior.txt`,
  no_provider: (m) => `decripto-${m}-sem-prestadora.txt`,
};

/** As `tax::decripto_file::build`, from the month's list. */
export function decriptoFiles(list: DecriptoMonth): DecriptoFiles {
  if (list.rule !== 'in2291')
    invalid('o arquivo da DeCripto só existe para meses a partir de julho de 2026');
  const places = custody();
  const providers = new Map(
    places.filter((c) => c.place !== 'brazil').map((c) => [c.account_id, viewOf(c)]),
  );
  const trades = call<(Trade & { link_id?: string | null })[]>(
    'portfolio.list_trades',
    { limit: 5000 },
    [],
  );
  const otherOf = (tradeId: string): CryptoCustody | undefined => {
    const t = trades.find((x) => x.id === tradeId);
    if (!t?.link_id) return undefined;
    const o = trades.find((x) => x.link_id === t.link_id && x.id !== t.id && x.side !== t.side);
    return o ? places.find((c) => c.account_id === o.account_id) : undefined;
  };
  const records: Rec[] = [];
  const skipped: DecriptoFiles['skipped'] = [];
  for (const op of list.operations) {
    try {
      const own = providers.get(op.account_id);
      const place: CryptoPlace = op.place;
      records.push(
        place === 'abroad'
          ? providerRecord(op, own)
          : walletRecord(op, own, otherOf(op.trade_id), (id) => providers.get(id)),
      );
    } catch (e) {
      if (!(e instanceof Skip)) throw e;
      skipped.push({
        trade_id: op.trade_id,
        date: op.date,
        kind: op.kind,
        kind_label: op.kind_label,
        account: op.account,
        asset: op.ticker ?? op.asset_name,
        reason: e.reason,
        reason_label: REASON[e.reason],
      });
    }
  }
  // Records by type, each type by date (the sort is stable).
  records.sort((a, b) => a.code.localeCompare(b.code) || a.date.localeCompare(b.date));
  const files: DecriptoFile[] = (['provider_abroad', 'no_provider'] as const).flatMap((layout) => {
    const lines = records
      .filter((r) => r.layout === layout)
      .map((r) => `${r.fields.join('|')}\r\n`);
    return lines.length === 0
      ? []
      : [
          {
            layout,
            file_name: FILE_NAME[layout](list.month),
            content: lines.join(''),
            lines: lines.length,
          },
        ];
  });
  return {
    month: list.month,
    member_id: list.member_id,
    layout_version: LAYOUT_VERSION,
    files,
    skipped,
  };
}

/** As `tax::decripto_file::save`: the mock only answers where the file would be. */
export function saveDecriptoFile(
  list: DecriptoMonth,
  layout: unknown,
  path: unknown,
): DecriptoFileSaved {
  const file = decriptoFiles(list).files.find((f) => f.layout === layout);
  if (!file) return invalid(`não há operações de ${list.month} para gravar neste arquivo`);
  if (typeof path !== 'string' || !path.trim()) return invalid('informe onde salvar o arquivo');
  return {
    path,
    bytes: new TextEncoder().encode(file.content).length,
    lines: file.lines,
  };
}
