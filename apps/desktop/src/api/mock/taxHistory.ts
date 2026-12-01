/**
 * Mock of `tax_burden.history` (docs/tax-evolution.md), like `tax_burden::history`: one ordinary
 * estimate per year with transactions (up to ten; a year without data inside the series keeps
 * its place with zeros), the same period of last year for the current year, the dated changes
 * of the payroll tables (the same `data/<country>.json` as the core) and, with `real`, the
 * amounts in today's money. The mock has no index series: it uses a made-up inflation of 0.4%
 * a month, from the middle of each year to today.
 */
import type { AmountTriple } from '@/api/generated/AmountTriple';
import type { PayrollRules } from '@/api/generated/PayrollRules';
import type { PeriodFigures } from '@/api/generated/PeriodFigures';
import type { RuleChange } from '@/api/generated/RuleChange';
import type { TaxDataset } from '@/api/generated/TaxDataset';
import type { TaxEstimate } from '@/api/generated/TaxEstimate';
import type { TaxHistory } from '@/api/generated/TaxHistory';
import type { TaxHistoryYear } from '@/api/generated/TaxHistoryYear';
import { t } from '@/i18n';
import { formatMoney } from '@/lib/format';

import brJson from '../../../../../crates/treasury-core/src/tax_burden/data/br.json?raw';
import euJson from '../../../../../crates/treasury-core/src/tax_burden/data/eu.json?raw';
import usJson from '../../../../../crates/treasury-core/src/tax_burden/data/us.json?raw';
import { mockToday } from './ledger/clock';
import { register } from './ledger/common';
import { invalid } from './ledger/errors';
import { getLedger } from './ledger/ledger';
import { estimate } from './taxBurden';

const MAX_YEARS = 10;
/** Made-up monthly inflation of the mock (the real one comes from the index series). */
const MOCK_MONTHLY_INFLATION = 0.004;

const DATASETS: readonly TaxDataset[] = [brJson, usJson, euJson].map(
  (text) => JSON.parse(text) as TaxDataset,
);

const scale = (v: AmountTriple, f: number): AmountTriple => ({
  conservative: Math.round(v.conservative * f),
  probable: Math.round(v.probable * f),
  high: Math.round(v.high * f),
});

const days = (a: string, b: string) => (Date.parse(b) - Date.parse(a)) / 86_400_000;

/** 1 + the made-up inflation from the middle of the period to today. */
/** The employer block of a year (Brazil, CLT jobs), corrected like the other amounts. */
function employerYear(e: TaxEstimate, f: number): TaxHistoryYear['employer'] {
  const x = e.employer;
  if (!x || x.jobs.length === 0) return null;
  const sc = (v: number) => Math.round(v * f);
  return {
    public_total: {
      conservative: sc(x.public_total.conservative),
      probable: sc(x.public_total.probable),
      high: sc(x.public_total.high),
    },
    worker_total: sc(x.worker_total),
  };
}

function factor(from: string, to: string, today: string): number {
  const months = (days(from, to) / 2 + days(to, today)) / 30.44;
  return Math.max(1, (1 + MOCK_MONTHLY_INFLATION) ** months);
}

function corrected(e: TaxEstimate, real: boolean, today: string) {
  const f = real ? factor(e.from, e.to, today) : 1;
  return {
    f,
    totals: scale(e.totals, f),
    parts: e.parts.map((p) => ({ ...p, amount: scale(p.amount, f) })),
    income_base: Math.round(e.income_base * f),
  };
}

function figures(e: TaxEstimate, real: boolean, today: string): PeriodFigures {
  const c = corrected(e, real, today);
  return {
    year: e.year,
    from: e.from,
    to: e.to,
    totals: c.totals,
    parts: c.parts,
    income_base: c.income_base,
    share_of_income: e.share_of_income,
    inflation_factor: c.f,
  };
}

const exempt = (r: PayrollRules) =>
  r.ir_monthly[0]?.rate === 0 ? (r.ir_monthly[0].up_to ?? null) : null;

/** The changes between consecutive payroll tables, as `tax_burden::changes`. */
export function ruleChanges(ds: TaxDataset, from: string, to: string): RuleChange[] {
  const tables = ds.payroll
    .filter((r) => r.region == null)
    .sort((a, b) => (a.from < b.from ? -1 : 1));
  const out: RuleChange[] = [];
  const money = (v: number | null) => (v == null ? '' : formatMoney(v, ds.currency));
  for (let i = 1; i < tables.length; i++) {
    const [old, neu] = [tables[i - 1]!, tables[i]!];
    if (neu.from < from || neu.from > to) continue;
    const [ir, ss] = neu.legal_basis.includes(' · INSS: ')
      ? neu.legal_basis.split(' · INSS: ')
      : [neu.legal_basis, neu.legal_basis];
    const push = (area: string, key: string, a: number | null, b: number | null) =>
      out.push({
        date: neu.from,
        area,
        key,
        unit: a == null && b == null ? 'none' : 'money',
        from: a,
        to: b,
        legal_basis: (area === 'income_tax' ? ir : ss)!.trim(),
        source_ids: neu.source_ids,
        // Every change template takes the same three arguments; the type names one of them.
        text: t(
          `nucleo-evolucao-mudanca-${area.replace('_', '-')}-${key.replaceAll('_', '-')}` as 'nucleo-evolucao-mudanca-income-tax-simplified-discount',
          { de: money(a), para: money(b), tem_de: a ? 'sim' : 'nao' },
        ),
      });
    if (exempt(old) !== exempt(neu)) push('income_tax', 'exempt_up_to', exempt(old), exempt(neu));
    if (old.simplified_discount !== neu.simplified_discount)
      push('income_tax', 'simplified_discount', old.simplified_discount, neu.simplified_discount);
    if (!old.reducer && neu.reducer)
      push('income_tax', 'reduction_added', neu.reducer.exempt_up_to, neu.reducer.phase_out_up_to);
    const ceiling = (r: PayrollRules) => r.inss_bands.at(-1)?.up_to ?? null;
    if (ceiling(old) !== ceiling(neu))
      push('social_security', 'ceiling', ceiling(old), ceiling(neu));
    const first = (r: PayrollRules) => r.inss_bands[0]?.up_to ?? null;
    if (first(old) !== first(neu)) push('social_security', 'first_band', first(old), first(neu));
  }
  return out;
}

function history(args: Record<string, unknown>): TaxHistory {
  const n = typeof args.years === 'number' ? args.years : MAX_YEARS;
  if (n < 1 || n > MAX_YEARS) invalid('O número de anos vai de 1 a 10.');
  const real = args.real === true;
  const today = mockToday();
  const current = Number(today.slice(0, 4));
  const first = current - n + 1;
  const withData = new Set(
    getLedger()
      .txns.filter((x) => x.status !== 'planned' && x.date <= today)
      .map((x) => Number(x.date.slice(0, 4)))
      .filter((y) => y >= first && y <= current),
  );
  const start = Math.min(...withData);
  const years: TaxHistoryYear[] = [];
  let currentEstimate: TaxEstimate | null = null;
  let ds: TaxDataset | undefined;
  for (let y = start; withData.size > 0 && y <= current; y++) {
    if (!withData.has(y)) {
      years.push({
        year: y,
        from: `${y}-01-01`,
        to: `${y}-12-31`,
        partial: false,
        has_data: false,
        totals: { conservative: 0, probable: 0, high: 0 },
        parts: [],
        income_base: 0,
        share_of_income: { conservative: 0, probable: 0, high: 0 },
        work_days: null,
        data_version: '',
        inflation_factor: 1,
        inflation_estimated: false,
        undated_consumption_rates: false,
        before_payroll_rules: false,
        employer: null,
      });
      continue;
    }
    const e = estimate({ year: y });
    ds ??= DATASETS.find((d) => d.country === e.dataset.country);
    const c = corrected(e, real, today);
    const oldest = ds?.payroll.map((r) => r.from).sort()[0];
    years.push({
      year: y,
      from: e.from,
      to: e.to,
      partial: y === current,
      has_data: true,
      totals: c.totals,
      parts: c.parts,
      income_base: c.income_base,
      share_of_income: e.share_of_income,
      work_days: e.work_days,
      data_version: e.dataset.version,
      inflation_factor: c.f,
      inflation_estimated: real,
      undated_consumption_rates: e.consumption_spent > 0,
      before_payroll_rules: oldest != null && `${y}-01` < oldest,
      employer: employerYear(e, c.f),
    });
    if (y === current) currentEstimate = e;
  }
  const sameDay = `${current - 1}${today.slice(4)}`.replace(/-02-29$/, '-02-28');
  const same_period =
    currentEstimate && withData.has(current - 1)
      ? {
          current: figures(currentEstimate, real, today),
          previous: figures(estimate({ year: current - 1, to: sameDay }), real, today),
        }
      : null;
  ds ??= DATASETS[0]!;
  const notes: string[] = [];
  if (years.filter((y) => y.undated_consumption_rates).length > 1)
    notes.push(t('nucleo-evolucao-nota-consumo', { versao: ds.version }));
  return {
    currency: ds.currency,
    country: ds.country,
    data_version: ds.version,
    real,
    deflator: ds.country === 'BR' ? 'ipca' : 'country',
    real_as_of: real ? today : null,
    years,
    same_period,
    rule_changes: years.length > 0 ? ruleChanges(ds, `${start}-01`, `${current}-12`) : [],
    payroll_rules_from: ds.payroll.map((r) => r.from).sort()[0] ?? null,
    notes,
  };
}

register({
  'tax_burden.history': (a) => history(a),
});
