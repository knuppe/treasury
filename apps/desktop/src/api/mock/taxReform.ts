/**
 * Mock of `tax_burden.reform` and `tax_burden.reform_treatment` (Brazil's consumption tax
 * reform, docs/brazil/consumption-tax-reform.md): the same embedded data the core reads
 * (`data/br_reform.json`, as text, like the Rust `include_str!`) and the same lookups as
 * `tax_burden::reform` (by invoice classification, by NCM, by product category and by
 * consumption group). Offered only when the mock family lives in Brazil.
 */
import type { CashbackKind } from '@/api/generated/CashbackKind';
import type { CashbackRules } from '@/api/generated/CashbackRules';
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
import { t } from '@/i18n';
import type { MessageKey } from '@/i18n/keys';

import brJson from '../../../../../crates/treasury-core/src/tax_burden/data/br.json?raw';
import reformJson from '../../../../../crates/treasury-core/src/tax_burden/data/br_reform.json?raw';
import { familyCountry } from './country';
import { mockToday } from './ledger/clock';
import { register } from './ledger/common';
import { invalid, notFound } from './ledger/errors';
import { CATEGORIES } from './ledger/fixture';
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

register({
  'tax_burden.reform': (a) => overview(a),
  'tax_burden.reform_treatment': (a) => lookup(a),
});
