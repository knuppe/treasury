/**
 * Mock of `tax_burden.reform` and `tax_burden.reform_treatment` (Brazil's consumption tax
 * reform, docs/brazil/consumption-tax-reform.md): the same embedded data the core reads
 * (`data/br_reform.json`, as text, like the Rust `include_str!`) and the same lookups as
 * `tax_burden::reform` (by invoice classification, by NCM, by product category and by
 * consumption group). Offered only when the mock family lives in Brazil.
 */
import type { CashbackKind } from '@/api/generated/CashbackKind';
import type { CashbackRules } from '@/api/generated/CashbackRules';
import type { Enrollment } from '@/api/generated/Enrollment';
import type { Receipt } from '@/api/generated/Receipt';
import type { RefundIncomeTest } from '@/api/generated/RefundIncomeTest';
import type { RefundIndicated } from '@/api/generated/RefundIndicated';
import type { TaxRefund } from '@/api/generated/TaxRefund';
import type { BusinessRules } from '@/api/generated/BusinessRules';
import type { ReformOverview } from '@/api/generated/ReformOverview';
import type { ReformPeriod } from '@/api/generated/ReformPeriod';
import type { ReformStatus } from '@/api/generated/ReformStatus';
import type { ReformUpstream } from '@/api/generated/ReformUpstream';
import type { SelectiveScope } from '@/api/generated/SelectiveScope';
import type { TaxClass } from '@/api/generated/TaxClass';
import type { TaxDataset } from '@/api/generated/TaxDataset';
import type { TaxSource } from '@/api/generated/TaxSource';
import type { Treatment } from '@/api/generated/Treatment';
import type { TreatmentInfo } from '@/api/generated/TreatmentInfo';
import type { TreatmentOrigin } from '@/api/generated/TreatmentOrigin';
import { onMockReset } from '@/api/mockRegistry';
import { t } from '@/i18n';
import type { MessageKey } from '@/i18n/keys';

import brJson from '../../../../../crates/treasury-core/src/tax_burden/data/br.json?raw';
import reformJson from '../../../../../crates/treasury-core/src/tax_burden/data/br_reform.json?raw';
import { familyCountry } from './country';
import { mockToday } from './ledger/clock';
import { register } from './ledger/common';
import { invalid, notFound } from './ledger/errors';
import { BASE, CATEGORIES } from './ledger/fixture';
import { rows } from './ledger/store';
import { resolve, type CategoryNode } from './taxBurden/mapping';

interface Milestone {
  date: string;
  key: string;
  factor?: number;
  status: ReformStatus;
  legal: string;
  source_ids: string[];
}
interface Period {
  from: string;
  to?: string;
  key: string;
  cbs_reference?: number;
  cbs?: number;
  ibs_state?: number;
  ibs_city?: number;
  legacy_factor: number;
  status: ReformStatus;
  legal: string;
  source_ids: string[];
}
interface GroupRule {
  group: string;
  low: Treatment;
  high: Treatment;
  selective?: SelectiveScope;
  cashback?: CashbackKind;
  legal: string;
  legacy: number | null;
}
interface CategoryRule {
  category: string;
  low: Treatment;
  high: Treatment;
  selective?: SelectiveScope;
}
interface NcmRule {
  prefix: string;
  class: string;
  annex: string;
  except?: string[];
}
interface Data {
  version: string;
  updated: string;
  sources: TaxSource[];
  upstream: ReformUpstream;
  milestones: Milestone[];
  periods: Period[];
  open_points: { key: string; source_ids: string[] }[];
  cashback: CashbackRules;
  selective: {
    from: string;
    to: string;
    status: ReformStatus;
    legal: string;
    source_ids: string[];
    ncm: string[];
    rates: { key: string; ncm: string[]; rate?: number; base_share?: number; specific?: number }[];
  };
  business: BusinessRules;
  groups: GroupRule[];
  product_categories: CategoryRule[];
  product_categories_legal: string;
  classes: TaxClass[];
  ncm: NcmRule[];
}

const DATA = JSON.parse(reformJson) as Data;
const BR = JSON.parse(brJson) as TaxDataset;

/** From the lightest to the heaviest, as the core orders `Treatment`. */
const ORDER: readonly Treatment[] = [
  'not_taxed',
  'exempt',
  'zero',
  'reduced_80',
  'reduced_70',
  'reduced_60',
  'reduced_50',
  'reduced_40',
  'reduced_30',
  'fuel',
  'financial',
  'standard',
];
const rank = (x: Treatment) => ORDER.indexOf(x);
const untaxed = (x: Treatment) => x === 'not_taxed' || x === 'exempt' || x === 'zero';

/** The core's text (`nucleo-reforma-…`), in the interface's language. */
const core = (key: string, args?: Record<string, string>) =>
  (t as (k: MessageKey, a?: Record<string, string>) => string)(key as MessageKey, args);

export const treatmentLabel = (x: Treatment) =>
  core(`nucleo-reforma-tratamento-${x.replaceAll('_', '-')}`);

function info(
  low: Treatment,
  high: Treatment,
  origin: TreatmentOrigin,
  selective: SelectiveScope,
  cashback: CashbackKind,
): TreatmentInfo {
  return {
    low,
    high,
    label:
      low === high
        ? treatmentLabel(low)
        : core('nucleo-reforma-tratamento-faixa', {
            de: treatmentLabel(low),
            ate: treatmentLabel(high),
          }),
    origin,
    selective,
    cashback: selective === 'all' || untaxed(high) ? 'none' : cashback,
    class: null,
    annex: null,
    legal: null,
  };
}

const digits = (s: string) => s.replace(/\D/g, '');

export function selectiveNcm(ncm: string): boolean {
  const n = digits(ncm);
  return n !== '' && DATA.selective.ncm.some((p) => n.startsWith(p));
}

export function byClass(code: string, ncm?: string | null): TreatmentInfo | null {
  const c = DATA.classes.find((x) => x.code === digits(code));
  if (!c) return null;
  const i = info(
    c.treatment,
    c.treatment,
    'document',
    ncm && selectiveNcm(ncm) ? 'all' : 'none',
    'other',
  );
  return { ...i, class: c, annex: c.annex ?? null };
}

export function byNcm(ncm: string): TreatmentInfo | null {
  const n = digits(ncm);
  const selective = selectiveNcm(n);
  const hits =
    n.length < 4
      ? []
      : DATA.ncm
          .filter((r) => n.startsWith(r.prefix) && !(r.except ?? []).some((e) => n.startsWith(e)))
          .sort((a, b) => b.prefix.length - a.prefix.length);
  const found: { c: TaxClass; annex: string }[] = [];
  for (const r of hits) {
    if (found.some((f) => f.c.code === r.class)) continue;
    const c = DATA.classes.find((x) => x.code === r.class);
    if (c) found.push({ c, annex: r.annex });
  }
  if (found.length === 0)
    return selective ? info('standard', 'standard', 'ncm', 'all', 'none') : null;
  const sorted = [...found].sort((a, b) => rank(a.c.treatment) - rank(b.c.treatment));
  const best = sorted[0]!;
  const i = info(
    best.c.treatment,
    sorted[sorted.length - 1]!.c.treatment,
    'ncm',
    selective ? 'all' : 'none',
    'other',
  );
  return { ...i, class: best.c, annex: best.annex };
}

/** Likely treatment of a product category, by its seed key; a subcategory follows its parent. */
export function byProductCategory(seedKey: string): TreatmentInfo | null {
  const rule =
    DATA.product_categories.find((c) => c.category === seedKey) ??
    DATA.product_categories.find((c) => c.category === seedKey.split('.')[0]);
  if (!rule) return null;
  return {
    ...info(rule.low, rule.high, 'category', rule.selective ?? 'none', 'other'),
    legal: DATA.product_categories_legal,
  };
}

export function byGroup(group: string): TreatmentInfo | null {
  const g = DATA.groups.find((x) => x.group === group);
  if (!g) return null;
  return {
    ...info(g.low, g.high, 'group', g.selective ?? 'none', g.cashback ?? 'other'),
    legal: g.legal,
  };
}

function periodOn(date: string): Period | undefined {
  return DATA.periods.find((p) => p.from <= date && (p.to == null || date <= p.to));
}

/** % of the consumer price of a group that is still ICMS and import tax on the date. */
export function legacyShare(group: string, date: string): number | null {
  const g = DATA.groups.find((x) => x.group === group);
  if (g?.legacy == null) return null;
  return (g.legacy * (periodOn(date)?.legacy_factor ?? 100)) / 100;
}

/** Cashback percentages on a date: [% of the CBS, % of the IBS]. */
export function cashbackShare(kind: CashbackKind, date: string): [number, number] {
  const c = DATA.cashback;
  const s = kind === 'utilities' ? c.utilities : kind === 'other' ? c.other : c.selective;
  return [date >= c.cbs_from ? s.cbs : 0, date >= c.ibs_from ? s.ibs : 0];
}

export const cashbackRules = (): CashbackRules => DATA.cashback;
export const businessRules = (): BusinessRules => DATA.business;

function ensureBrazil(): void {
  if (familyCountry() !== 'BR') invalid(core('nucleo-reforma-erro-brasil'));
}

function periodView(p: Period): ReformPeriod {
  const all = p.cbs != null && p.ibs_state != null && p.ibs_city != null;
  return {
    from: p.from,
    to: p.to ?? null,
    key: p.key,
    title: core(`nucleo-reforma-periodo-${p.key}`),
    cbs_reference: p.cbs_reference ?? null,
    cbs: p.cbs ?? null,
    ibs_state: p.ibs_state ?? null,
    ibs_city: p.ibs_city ?? null,
    standard_total: all ? Math.round((p.cbs! + p.ibs_state! + p.ibs_city!) * 100) / 100 : null,
    legacy_factor: p.legacy_factor,
    status: p.status,
    legal: p.legal,
    source_ids: p.source_ids,
  };
}

function overview(a: Record<string, unknown>): ReformOverview {
  ensureBrazil();
  const date = typeof a.date === 'string' && a.date ? a.date : mockToday();
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) invalid('data inválida');
  const current = periodOn(date);
  return {
    version: DATA.version,
    updated: DATA.updated,
    date,
    milestones: DATA.milestones.map((m) => {
      const args = { fator: m.factor == null ? '' : String(m.factor) };
      return {
        date: m.date,
        key: m.key,
        title: core(`nucleo-reforma-marco-${m.key}`, args),
        detail: core(`nucleo-reforma-marco-${m.key}-detalhe`, args),
        status: m.status,
        legal: m.legal,
        source_ids: m.source_ids,
        reached: m.date <= date,
      };
    }),
    period: current ? periodView(current) : null,
    periods: DATA.periods.map(periodView),
    open_points: DATA.open_points.map((o) => ({
      key: o.key,
      text: core(`nucleo-reforma-aberto-${o.key}`),
      source_ids: o.source_ids,
    })),
    cashback: DATA.cashback,
    selective: {
      from: DATA.selective.from,
      to: DATA.selective.to,
      status: DATA.selective.status,
      legal: DATA.selective.legal,
      source_ids: DATA.selective.source_ids,
      rates: DATA.selective.rates.map((r) => ({
        key: r.key,
        label: core(`nucleo-reforma-seletivo-${r.key}`),
        ncm: r.ncm,
        rate: r.rate ?? null,
        base_share: r.base_share ?? null,
        specific: r.specific ?? null,
      })),
    },
    business: DATA.business,
    groups: DATA.groups.flatMap((g) => {
      const label = BR.consumption.find((c) => c.key === g.group)?.label;
      const treatment = byGroup(g.group);
      return label && treatment ? [{ group: g.group, group_label: label, treatment }] : [];
    }),
    sources: DATA.sources,
    upstream: DATA.upstream,
    disclaimer: core('nucleo-reforma-aviso'),
  };
}

/** Product lookup for `reform_treatment`; the food mock registers it (it owns the products). */
let productTreatment: (id: string) => TreatmentInfo | null = () => null;
export function setProductTreatment(fn: (id: string) => TreatmentInfo | null): void {
  productTreatment = fn;
}

function lookup(a: Record<string, unknown>): TreatmentInfo | null {
  ensureBrazil();
  const text = (v: unknown) => (typeof v === 'string' && v.trim() ? v.trim() : null);
  const ncm = text(a.ncm);
  const cls = text(a.tax_class);
  if (cls) return byClass(cls, ncm);
  if (ncm) {
    if (digits(ncm).length < 4) invalid(core('nucleo-reforma-erro-ncm'));
    return byNcm(ncm);
  }
  const product = text(a.product_id);
  if (product) return productTreatment(product);
  const category = text(a.category_id);
  if (category) {
    if (!CATEGORIES.some((c) => c.id === category)) notFound(core('nucleo-reforma-erro-categoria'));
    const nodes = new Map<string, CategoryNode>(
      CATEGORIES.map((c) => [c.id, { name: c.name, parent_id: c.parent_id }]),
    );
    const group = resolve(category, nodes, new Map())?.group;
    return group ? byGroup(group) : null;
  }
  const group = text(a.group);
  if (group) return byGroup(group);
  return invalid(core('nucleo-reforma-erro-sem-alvo'));
}

// ── Cashback (`tax_burden::cashback`) ───────────────────────────────

/** Minimum wage of the core's table (`goals::inss::TABLE`), in cents, and its year. */
const MIN_WAGE = 162_100;
const MIN_WAGE_YEAR = 2026;
/** Name of the starter income category for the refund. */
export const REFUND_CATEGORY = 'Cashback de tributos (CBS e IBS)';
/** Income roots that are not income for the test (`cashback::NOT_INCOME`). */
const NOT_INCOME = [
  'Reembolsos',
  'Restituição de IR',
  'Indenizações',
  'Presentes recebidos',
  'Herança',
  'Resgate de investimentos',
  'Venda de bens',
  'Recebimento de dívidas',
  'Empréstimos recebidos',
];

let enrollment: Enrollment | null = null;
onMockReset(() => {
  enrollment = null;
});

const firstOfMonth = (iso: string, back: number) => {
  const d = new Date(Date.UTC(Number(iso.slice(0, 4)), Number(iso.slice(5, 7)) - 1 - back, 1));
  return d.toISOString().slice(0, 10);
};

function incomeTest(today: string): RefundIncomeTest {
  const from = firstOfMonth(today, 3);
  const to = firstOfMonth(today, 0);
  const out = new Set(
    rows('category')
      .filter((c) => {
        let cur: typeof c | undefined = c;
        while (cur) {
          if (NOT_INCOME.includes(cur.name) || cur.name === REFUND_CATEGORY) return true;
          const parent: string | null = cur.parent_id;
          cur = parent ? rows('category').find((x) => x.id === parent) : undefined;
        }
        return false;
      })
      .map((c) => c.id),
  );
  const total = rows('txn')
    .filter(
      (t) =>
        t.kind === 'income' &&
        t.status !== 'planned' &&
        t.currency === BASE &&
        t.date >= from &&
        t.date < to &&
        !(t.category_id && out.has(t.category_id)),
    )
    .reduce((s, t) => s + t.amount, 0);
  const members = Math.max(1, rows('member').filter((m) => !m.archived).length);
  const monthly = Math.trunc(total / 3);
  const perPerson = Math.trunc(monthly / members);
  const limit = Math.round(MIN_WAGE * DATA.cashback.min_wage_fraction);
  return {
    members,
    from_month: from.slice(0, 7),
    to_month: firstOfMonth(today, 1).slice(0, 7),
    monthly_income: monthly,
    per_person: perPerson,
    limit,
    min_wage: MIN_WAGE,
    min_wage_year: MIN_WAGE_YEAR,
    within: total > 0 && perPerson <= limit,
    no_income: total <= 0,
  };
}

/** Refund of CBS and IBS indicated by one invoice item (`cashback::item_refund`). */
function itemRefund(
  date: string,
  it: { ncm: string | null; cbs: number | null; ibs: number | null; selective: number | null },
): [number, number] {
  const kind: CashbackKind =
    (it.selective ?? 0) > 0 || (it.ncm != null && selectiveNcm(it.ncm))
      ? 'none'
      : it.ncm?.startsWith('271119')
        ? 'utilities'
        : 'other';
  const [pc, pi] = cashbackShare(kind, date);
  return [Math.round(((it.cbs ?? 0) * pc) / 100), Math.round(((it.ibs ?? 0) * pi) / 100)];
}

function refund(a: Record<string, unknown>): TaxRefund {
  ensureBrazil();
  const today = mockToday();
  const year = typeof a.year === 'number' ? a.year : Number(today.slice(0, 4));
  const from = `${year}-01-01`;
  const to = `${year}-12-31`;
  const income = incomeTest(today);
  const indicated: RefundIndicated = {
    cbs: 0,
    ibs: 0,
    receipts: 0,
    unidentified: 0,
    unidentified_amount: 0,
    on_invoices: 0,
  };
  for (const r of receiptsOf()) {
    if (r.date < from || r.date > to || (r.cbs == null && r.ibs == null)) continue;
    if (r.buyer_identified == null) continue;
    const sum = r.items.reduce(
      (s, it) => {
        const [c, i] = itemRefund(r.date, it);
        return [s[0] + c, s[1] + i] as [number, number];
      },
      [0, 0] as [number, number],
    );
    if (r.buyer_identified) {
      indicated.cbs += sum[0];
      indicated.ibs += sum[1];
      indicated.receipts += 1;
      indicated.on_invoices += r.tax_refund ?? 0;
    } else {
      indicated.unidentified += 1;
      indicated.unidentified_amount += sum[0] + sum[1];
    }
  }
  const category = rows('category').find((c) => c.name === REFUND_CATEGORY);
  const got = rows('txn').filter(
    (t) =>
      category != null &&
      t.category_id === category.id &&
      t.kind === 'income' &&
      t.status !== 'planned' &&
      t.date >= from &&
      t.date <= to,
  );
  const started = to >= DATA.cashback.cbs_from;
  const notes = [core('nucleo-reforma-cashback-nota-cadunico')];
  if (!started) notes.push(core('nucleo-reforma-cashback-nota-inicio'));
  notes.push(core('nucleo-reforma-cashback-nota-limite'));
  notes.push(core('nucleo-reforma-cashback-nota-contas'));
  if (indicated.unidentified > 0) notes.push(core('nucleo-reforma-cashback-nota-sem-cpf'));
  return {
    year,
    currency: BASE,
    enrollment,
    income,
    may_qualify: income.within && enrollment !== 'no',
    relevant: enrollment === 'yes' ? true : enrollment === 'no' ? false : income.within,
    received: {
      total: got.reduce((s, t) => s + t.amount, 0),
      count: got.length,
      last_date:
        got
          .map((t) => t.date)
          .sort()
          .at(-1) ?? null,
      has_category: category != null,
    },
    indicated,
    rules: DATA.cashback,
    started,
    notes,
  };
}

/** The receipts mock registers its store here (it imports this file, so not the other way). */
let receiptsOf: () => readonly Receipt[] = () => [];
export function setReceiptsSource(fn: () => readonly Receipt[]): void {
  receiptsOf = fn;
}

register({
  'tax_burden.reform': (a) => overview(a),
  'tax_burden.reform_treatment': (a) => lookup(a),
  'tax_burden.refund': (a) => refund(a),
  'tax_burden.set_refund_enrollment': (a) => {
    ensureBrazil();
    const v = a.enrollment;
    if (v != null && v !== 'yes' && v !== 'no' && v !== 'unknown') invalid('resposta inválida');
    enrollment = (v as Enrollment | null | undefined) ?? null;
    return refund({});
  },
});
