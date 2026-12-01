/**
 * Employer charges on a CLT salary, as `tax_burden::employer` in the core
 * (docs/brazil/employer-charges.md): the same embedded data (`data/br_employer.json` and
 * `data/br_rat_cnae.json`, read as text), the same lines by profile, the same rounding (half
 * up to the cent) and the same three scenarios. The base here comes from the payslips and the
 * registered salary (the FGTS statement is only in the app).
 */
import type { AmountTriple } from '@/api/generated/AmountTriple';
import type { EmployerCharges } from '@/api/generated/EmployerCharges';
import type { EmployerJob } from '@/api/generated/EmployerJob';
import type { EmployerLine } from '@/api/generated/EmployerLine';
import type { EmployerProfile } from '@/api/generated/EmployerProfile';
import type { RateTriple } from '@/api/generated/RateTriple';
import type { TaxSource } from '@/api/generated/TaxSource';

import employerJson from '../../../../../../crates/treasury-core/src/tax_burden/data/br_employer.json?raw';
import cnaeJson from '../../../../../../crates/treasury-core/src/tax_burden/data/br_rat_cnae.json?raw';

interface RateEntry {
  key: string;
  from: string;
  rate: number;
  legal_basis: string;
  source_ids: string[];
  on_thirteenth?: boolean;
}
interface Sector {
  key: string;
  divisions: string[];
  classes: string[];
  classes_exclude: string[];
  fpas: string;
  relief_possible: boolean;
  simples_anexo_iv: boolean;
  financial_surcharge: boolean;
  rat: { low: number; likely: number; high: number };
}
interface ThirdParties {
  fpas: string;
  from: string;
  lines: { key: string; rate: number }[];
  total: number;
}
interface EmployerData {
  version: string;
  updated: string;
  year: number;
  sources: TaxSource[];
  rates: RateEntry[];
  fap: { min: number; max: number };
  rat: { public_cnae: string };
  third_parties: ThirdParties[];
  lines: Record<string, { legal_basis: string; source_ids: string[] }>;
  sectors: Sector[];
  other: { third_parties: RateTriple; rat: { low: number; likely: number; high: number } };
  law_firm_classes: string[];
}

export const DATA = JSON.parse(employerJson) as EmployerData;
const CNAE = JSON.parse(cnaeJson) as Record<string, number>;

/** Line names and destinations in pt-BR (the core takes them from its catalog). */
const LABEL: Record<string, [string, string]> = {
  cpp: [
    'INSS patronal (contribuição do empregador)',
    'Fundo do regime geral da Previdência: aposentadorias, pensões e auxílios.',
  ],
  cpp_surcharge: ['Adicional de instituições financeiras', 'Fundo do regime geral da Previdência.'],
  rat: [
    'Seguro de acidente de trabalho (RAT × FAP)',
    'Benefícios por acidente de trabalho e aposentadoria especial.',
  ],
  education: [
    'Salário-educação',
    'Educação básica pública (FNDE, dividido com estados e municípios).',
  ],
  incra: ['INCRA', 'Reforma agrária.'],
  senai: ['SENAI', 'Formação profissional da indústria, por entidade privada.'],
  sesi: ['SESI', 'Serviço social da indústria, por entidade privada.'],
  senac: ['SENAC', 'Formação profissional do comércio e serviços, por entidade privada.'],
  sesc: ['SESC', 'Serviço social do comércio e serviços, por entidade privada.'],
  sest: ['SEST', 'Serviço social do transporte, por entidade privada.'],
  senat: ['SENAT', 'Formação profissional do transporte, por entidade privada.'],
  sebrae: ['SEBRAE', 'Apoio às micro e pequenas empresas.'],
  system_s: [
    'Sistema S e SEBRAE (setor não informado)',
    'Formação profissional e serviço social do setor, por entidades privadas, e SEBRAE.',
  ],
  fgts: ['FGTS', 'Conta do FGTS do trabalhador: o dinheiro é dele.'],
  fgts_compensation: [
    'FGTS: depósito antecipado da indenização (doméstico)',
    'Conta do FGTS do trabalhador, para a indenização na dispensa.',
  ],
};

export const digits = (s: string) => s.replace(/\D/g, '');
export const ratOfCnae = (cnae: string): number | undefined => CNAE[digits(cnae)];
export const sector = (key: string) => DATA.sectors.find((s) => s.key === key);
export const isSector = (key: string) => key === 'other' || sector(key) != null;

export function sectorOfCnae(cnae: string): string | undefined {
  const c = digits(cnae);
  if (c.length < 4) return undefined;
  const cls = c.slice(0, 4);
  const div = c.slice(0, 2);
  const byClass = DATA.sectors.find((s) => s.classes.includes(cls));
  if (byClass) return byClass.key;
  return DATA.sectors.find((s) => !s.classes_exclude.includes(cls) && s.divisions.includes(div))
    ?.key;
}

const latest = <T extends { from: string }>(list: T[], month: string): T | undefined =>
  list.filter((r) => r.from <= month).sort((a, b) => b.from.localeCompare(a.from))[0];

export const rateAt = (key: string, month: string) =>
  latest(
    DATA.rates.filter((r) => r.key === key),
    month,
  );
const thirdPartiesAt = (fpas: string, month: string) =>
  latest(
    DATA.third_parties.filter((f) => f.fpas === fpas),
    month,
  );

/** `base × rate%` rounded half up to cents, exact (rate kept to millionths of a percent). */
export function amountOf(base: number, rate: number): number {
  const x = BigInt(base) * BigInt(Math.round(rate * 1_000_000));
  const d = 100_000_000n;
  const q = x >= 0n ? (x + d / 2n) / d : -((-x + d / 2n) / d);
  return Number(q);
}

const triple = (r: number): RateTriple => ({ conservative: r, probable: r, high: r });
const same = (v: number): AmountTriple => ({ conservative: v, probable: v, high: v });

function profileSector(p: EmployerProfile): Sector | undefined {
  if (p.sector === 'other') return undefined;
  if (p.sector) return sector(p.sector);
  const fromCnae = p.cnae ? sectorOfCnae(p.cnae) : undefined;
  return fromCnae ? sector(fromCnae) : undefined;
}

export function profileState(p: EmployerProfile): string {
  if (!p.kind || (p.kind === 'company' && !p.regime)) return 'regime_missing';
  if (
    p.kind === 'company' &&
    (p.regime === 'general' || p.regime === 'simples') &&
    !p.sector &&
    !p.cnae
  )
    return 'sector_missing';
  return 'complete';
}

interface Spec {
  key: string;
  rate: RateTriple;
  skip13: [boolean, boolean, boolean];
  legal_basis: string;
  source_ids: string[];
}

function spec(key: string, rate: RateTriple): Spec {
  const info = DATA.lines[key];
  return {
    key,
    rate,
    skip13: [false, false, false],
    legal_basis: info?.legal_basis ?? '',
    source_ids: info?.source_ids ?? [],
  };
}
const dated = (key: string, e: RateEntry): Spec => ({
  ...spec(key, triple(e.rate)),
  legal_basis: e.legal_basis,
  source_ids: e.source_ids,
});

function ratTriple(p: EmployerProfile, cnaeOverride?: string): RateTriple {
  const exactCode = cnaeOverride ?? p.cnae;
  const exact = exactCode ? ratOfCnae(exactCode) : undefined;
  const s = profileSector(p);
  const range =
    exact != null ? { low: exact, likely: exact, high: exact } : (s?.rat ?? DATA.other.rat);
  if (p.fap != null) return triple(range.likely * p.fap);
  return {
    conservative: range.low * DATA.fap.min,
    probable: range.likely,
    high: range.high * DATA.fap.max,
  };
}

const lawFirm = (p: EmployerProfile) =>
  p.cnae != null && DATA.law_firm_classes.some((c) => digits(p.cnae!).startsWith(c));

/** The lines of `tax_burden::employer::charges`. */
export function charges(
  p: EmployerProfile,
  base: number,
  base13: number,
  month: string,
): EmployerLine[] {
  const fgts = rateAt('fgts', month);
  if (!fgts) return [];
  const specs: Spec[] = [];
  const worker: Spec[] = [dated('fgts', fgts)];
  const third = (fpas: string) => {
    for (const l of thirdPartiesAt(fpas, month)?.lines ?? [])
      specs.push(spec(l.key, triple(l.rate)));
  };
  const cpp = rateAt('cpp', month);
  if (p.kind === 'household') {
    const c = rateAt('household_cpp', month);
    const r = rateAt('household_rat', month);
    const f = rateAt('fgts_compensation', month);
    if (c) specs.push(dated('cpp', c));
    if (r) specs.push(dated('rat', r));
    if (f) worker.push(dated('fgts_compensation', f));
  } else if (p.kind === 'public') {
    if (cpp) specs.push(dated('cpp', cpp));
    specs.push(spec('rat', ratTriple(p, p.cnae ?? DATA.rat.public_cnae)));
  } else if (p.kind === 'rural') {
    third('604');
  } else if (p.kind === 'company' && p.regime === 'mei') {
    const m = rateAt('mei_cpp', month);
    if (m) specs.push(dated('cpp', m));
  } else if (p.kind === 'company' && p.regime === 'simples') {
    if (profileSector(p)?.simples_anexo_iv || lawFirm(p)) {
      if (cpp) specs.push(dated('cpp', cpp));
      specs.push(spec('rat', ratTriple(p)));
    }
  } else if (p.kind === 'company' && p.regime === 'general') {
    const s = profileSector(p);
    const relief = s?.relief_possible ? rateAt('relief_cpp', month) : undefined;
    if (relief && p.payroll_relief === true) {
      const x = dated('cpp', relief);
      const skip = relief.on_thirteenth === false;
      x.skip13 = [skip, skip, skip];
      specs.push(x);
    } else if (relief && p.payroll_relief == null && cpp) {
      const x = dated('cpp', cpp);
      x.rate = { ...x.rate, conservative: relief.rate };
      x.skip13 = [relief.on_thirteenth === false, false, false];
      x.legal_basis = `${cpp.legal_basis}; ${relief.legal_basis}`;
      specs.push(x);
    } else if (cpp) specs.push(dated('cpp', cpp));
    const sur = rateAt('cpp_surcharge', month);
    if (s?.financial_surcharge && sur) specs.push(dated('cpp_surcharge', sur));
    specs.push(spec('rat', ratTriple(p)));
    if (s) third(s.fpas);
    else {
      const common = thirdPartiesAt('736', month);
      const fixed = common?.total ?? 0;
      for (const l of common?.lines ?? []) specs.push(spec(l.key, triple(l.rate)));
      const rest = (x: number) => Math.round((x - fixed) * 1e6) / 1e6;
      const o = DATA.other.third_parties;
      specs.push(
        spec('system_s', {
          conservative: rest(o.conservative),
          probable: rest(o.probable),
          high: rest(o.high),
        }),
      );
    }
  }
  const build = (s: Spec, group: string): EmployerLine => {
    const b = (skip: boolean) => (skip ? base - base13 : base);
    const [label, destination] = LABEL[s.key] ?? [s.key, ''];
    return {
      key: s.key,
      label,
      group,
      rate: s.rate,
      amount: {
        conservative: amountOf(b(s.skip13[0]), s.rate.conservative),
        probable: amountOf(b(s.skip13[1]), s.rate.probable),
        high: amountOf(b(s.skip13[2]), s.rate.high),
      },
      estimated: true,
      legal_basis: s.legal_basis,
      destination,
      source_ids: s.source_ids,
    };
  };
  return [...specs.map((s) => build(s, 'public')), ...worker.map((s) => build(s, 'worker'))];
}

export function unattributed(p: EmployerProfile, month: string): string[] {
  if (p.kind === 'rural') return ['rural_production'];
  if (p.kind === 'company' && p.regime === 'simples')
    return profileSector(p)?.simples_anexo_iv || lawFirm(p) ? [] : ['simples_revenue'];
  if (
    p.kind === 'company' &&
    p.regime === 'general' &&
    profileSector(p)?.relief_possible &&
    p.payroll_relief === true &&
    (rateAt('relief_cpp', month)?.rate ?? 20) < 20
  )
    return ['relief_revenue'];
  return [];
}

const sum = (lines: EmployerLine[], group: string): AmountTriple =>
  lines
    .filter((l) => l.group === group)
    .reduce(
      (t, l) => ({
        conservative: t.conservative + l.amount.conservative,
        probable: t.probable + l.amount.probable,
        high: t.high + l.amount.high,
      }),
      same(0),
    );

export const publicTotal = (lines: EmployerLine[]) => sum(lines, 'public');
export const workerTotal = (lines: EmployerLine[]) => sum(lines, 'worker').probable;

/** A CLT job for the mock: the registered salary and the payslips' bases by month. */
export interface MockJob {
  source_id: string;
  member_id: string;
  member_name: string;
  name: string;
  employer: string | null;
  employer_cnpj: string | null;
  gross: number | null;
  variable: boolean;
  has_thirteenth: boolean;
  vacation_month: number | null;
  start: string | null;
  end: string | null;
  /** Month → [base, of which the 13th]. */
  slips: Map<string, [number, number]>;
  profile: EmployerProfile;
}

const lastDay = (month: string) => {
  const [y, m] = month.split('-').map(Number);
  const d = new Date(Date.UTC(y!, m, 0));
  return d.toISOString().slice(0, 10);
};
const active = (j: MockJob, month: string) =>
  (j.start == null || j.start <= lastDay(month)) && (j.end == null || j.end >= `${month}-01`);
const divRound = (a: number, b: number) => Math.floor((2 * a + b) / (2 * b));

function jobCharges(j: MockJob, from: string, to: string): EmployerJob | null {
  const y = Number(to.slice(0, 4));
  const months: string[] = [];
  for (let m = Number(from.slice(5, 7)); m <= Number(to.slice(5, 7)); m++)
    months.push(`${y}-${String(m).padStart(2, '0')}`);
  const registered = j.gross != null && j.gross > 0 && !j.variable ? j.gross : null;
  const base = new Map<string, { base: number; th: number; origin: string }>();
  for (const m of months) {
    const s = j.slips.get(m);
    if (s) base.set(m, { base: s[0], th: s[1], origin: 'payslips' });
    else if (registered != null && lastDay(m) <= to && active(j, m))
      base.set(m, { base: registered, th: 0, origin: 'registered' });
  }
  const anyActive = months.some((m) => active(j, m));
  if (!anyActive && ![...base.values()].some((b) => b.origin !== 'registered')) return null;
  let extra = false;
  if (registered != null) {
    const reached = Math.max(
      0,
      ...months.filter((m) => lastDay(m) <= to).map((m) => Number(m.slice(5, 7))),
    );
    const has13 = [...j.slips.values()].some((s) => s[1] > 0);
    if (j.has_thirteenth && !has13 && reached >= 11) {
      const worked = Array.from({ length: 12 }, (_, k) =>
        active(j, `${y}-${String(k + 1).padStart(2, '0')}`),
      ).filter(Boolean).length;
      const whole = divRound(registered * worked, 12);
      const value = reached >= 12 ? whole : divRound(whole, 2);
      const mb = base.get(`${y}-${reached >= 12 ? '12' : '11'}`);
      if (value > 0 && mb) {
        mb.th += value;
        mb.base += value;
        extra = true;
      }
    }
    const vm = j.vacation_month;
    const mb = vm != null ? base.get(`${y}-${String(vm).padStart(2, '0')}`) : undefined;
    if (vm != null && reached >= vm && mb?.origin === 'registered')
      mb.base += divRound(registered, 3);
  }
  const total = [...base.values()].reduce((a, b) => a + b.base, 0);
  const th = [...base.values()].reduce((a, b) => a + Math.min(b.th, b.base), 0);
  const month = months[months.length - 1] ?? `${y}-12`;
  const lines = base.size ? charges(j.profile, total, th, month) : charges(j.profile, 0, 0, month);
  const state = profileState(j.profile);
  const origins = [...base.values()].map((b) => b.origin);
  const origin =
    origins.length === 0 ? 'none' : origins.includes('payslips') ? 'payslips' : 'registered';
  const general: EmployerProfile = {
    ...j.profile,
    kind: 'company',
    regime: 'general',
    payroll_relief: false,
  };
  const s = profileSector(j.profile);
  return {
    source_id: j.source_id,
    member_id: j.member_id,
    member_name: j.member_name,
    name: j.name,
    employer: j.employer,
    employer_cnpj: j.employer_cnpj,
    profile: j.profile,
    profile_state: state,
    relief_possible: s?.relief_possible ?? false,
    base: total,
    base_thirteenth: th,
    base_origin: origin,
    partly_estimated: origin === 'payslips' && (origins.includes('registered') || extra),
    months: base.size,
    lines,
    unattributed: unattributed(j.profile, month),
    range:
      state === 'regime_missing'
        ? [0, publicTotal(charges(general, total, th, month)).probable]
        : null,
    public_total: publicTotal(lines),
    worker_total: workerTotal(lines),
  };
}

const per100 = (amount: number, base: number) =>
  base > 0 ? Math.round((amount / base) * 10_000) / 100 : 0;

/** The `employer` block of the estimate, as `tax_burden::employer::estimate`. */
export function employerCharges(jobs: MockJob[], from: string, to: string): EmployerCharges | null {
  const out = jobs.map((j) => jobCharges(j, from, to)).filter((j): j is EmployerJob => j != null);
  if (out.length === 0) return null;
  const pub = same(0);
  let worker = 0;
  let publicBase = 0;
  let base = 0;
  let pending = 0;
  let range: [number, number] | null = null;
  for (const j of out) {
    pub.conservative += j.public_total.conservative;
    pub.probable += j.public_total.probable;
    pub.high += j.public_total.high;
    worker += j.worker_total;
    base += j.base;
    if (j.profile_state === 'regime_missing') pending += 1;
    else publicBase += j.base;
    if (j.range) range = range ? [range[0] + j.range[0], range[1] + j.range[1]] : j.range;
  }
  const notes: string[] = [];
  if (
    out.some(
      (j) =>
        j.relief_possible && j.profile.payroll_relief == null && j.profile.regime === 'general',
    )
  )
    notes.push(
      'Num setor que pode usar a desoneração da folha, sem resposta sobre ela: o cenário conservador usa a desoneração, o provável e o elevado usam a regra geral.',
    );
  if (out.some((j) => j.base_origin === 'none'))
    notes.push(
      'Há emprego CLT sem salário cadastrado nem holerite: cadastre o salário ou importe um holerite para estimar os encargos do empregador.',
    );
  return {
    jobs: out,
    public_total: pub,
    worker_total: worker,
    public_base: publicBase,
    base,
    public_per_100: {
      conservative: per100(pub.conservative, publicBase),
      probable: per100(pub.probable, publicBase),
      high: per100(pub.high, publicBase),
    },
    worker_per_100: per100(worker, base),
    pending,
    range,
    notes,
    data_version: DATA.version,
    data_updated: DATA.updated,
    sources: DATA.sources,
  };
}
