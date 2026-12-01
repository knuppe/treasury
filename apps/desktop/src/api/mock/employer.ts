/**
 * Mock of the employer profile (`income.employer`, `income.set_employer`), of the CNPJ lookup
 * (`cnpj.lookup`) and of the `employer` block of the tax estimate
 * (docs/brazil/employer-charges.md). The calculation is in `taxBurden/employer.ts`; the
 * lookup answers with a made-up registration for any valid CNPJ (no network in the mock).
 */
import type { CnpjInfo } from '../generated/CnpjInfo';
import type { CnpjLookup } from '../generated/CnpjLookup';
import type { EmployerCharges } from '../generated/EmployerCharges';
import type { EmployerProfile } from '../generated/EmployerProfile';
import type { EmployerSuggestion } from '../generated/EmployerSuggestion';
import type { EmployerView } from '../generated/EmployerView';
import type { IncomeSource } from '../generated/IncomeSource';
import type { Payslip } from '../generated/Payslip';
import { onMockReset } from '../mockRegistry';
import { familyCountry } from './country';
import { register } from './ledger/common';
import { invalid, notFound } from './ledger/errors';
import { invoke } from './ledger/investImport';
import {
  DATA,
  digits,
  employerCharges,
  isSector,
  profileState,
  ratOfCnae,
  sectorOfCnae,
  type MockJob,
} from './taxBurden/employer';

/** Profiles by income source; the demo's CLT job starts answered. */
let profiles = new Map<string, EmployerProfile>();
let seeded = false;
const cnpjs = new Map<string, CnpjInfo>();

function sources(): IncomeSource[] {
  return invoke<IncomeSource[]>('income.list_sources', { include_archived: true });
}

function seed() {
  if (seeded) return;
  seeded = true;
  const first = sources().find((s) => s.kind === 'clt');
  if (first && !profiles.has(first.id))
    profiles.set(first.id, {
      kind: 'company',
      regime: 'general',
      sector: 'services',
    });
}

onMockReset(() => {
  profiles = new Map();
  seeded = false;
  cnpjs.clear();
});

function ensure(sourceId: string): IncomeSource {
  if (familyCountry() !== 'BR')
    invalid('o perfil do empregador e a consulta do CNPJ só existem num cofre do Brasil');
  const s = sources().find((x) => x.id === sourceId);
  if (!s) notFound(`renda ${sourceId}`);
  if (s.kind !== 'clt') invalid('o perfil do empregador vale só para emprego CLT');
  return s;
}

function clean(p: EmployerProfile): EmployerProfile {
  const out: EmployerProfile = { ...p };
  if (out.kind !== 'company') {
    delete out.regime;
    delete out.sector;
    delete out.payroll_relief;
  }
  if (out.sector != null && !isSector(out.sector)) invalid(`setor desconhecido: ${out.sector}`);
  if (out.cnae != null && out.cnae.trim() !== '') {
    const d = digits(out.cnae);
    if (d.length !== 7 || ratOfCnae(d) == null)
      invalid(
        `o CNAE ${out.cnae} não está no Anexo V do Decreto 3.048/1999: confira os 7 dígitos no cartão do CNPJ`,
      );
    out.cnae = d;
  } else delete out.cnae;
  if (out.fap != null) {
    if (out.fap < DATA.fap.min || out.fap > DATA.fap.max) invalid('o FAP vai de 0,5 a 2,0');
    out.fap = Math.round(out.fap * 10_000) / 10_000;
  }
  for (const k of Object.keys(out) as (keyof EmployerProfile)[]) if (out[k] == null) delete out[k];
  return out;
}

/** As `cnpj::suggest` in the core. */
function suggest(i: CnpjInfo): EmployerSuggestion {
  const code = i.legal_nature_code ?? '';
  const farming = i.cnae != null && ['01', '02', '03'].includes(i.cnae.slice(0, 2));
  const confirm: string[] = [];
  let kind: EmployerProfile['kind'];
  if (code === '4120') kind = 'rural';
  else if (code === '3085' || code === '3034') kind = 'company';
  else if (code.startsWith('1')) kind = 'public';
  else if (code.startsWith('3')) {
    confirm.push('kind_charity');
    kind = 'charity';
  } else if (code.startsWith('2') && farming) {
    confirm.push('kind_rural');
    kind = 'rural';
  } else if (code.startsWith('2')) kind = 'company';
  const profile: EmployerProfile = {};
  if (kind) profile.kind = kind;
  if (kind === 'company') {
    if (i.mei === true) profile.regime = 'mei';
    else if (i.simples === true) profile.regime = 'simples';
    else if (i.simples === false) profile.regime = 'general';
  }
  const cnae = i.cnae != null && ratOfCnae(i.cnae) != null ? i.cnae : null;
  if (cnae) profile.cnae = cnae;
  if (kind === 'company' && cnae) profile.sector = sectorOfCnae(cnae) ?? 'other';
  if (i.head_office === false) confirm.push('branch');
  if (i.status != null && i.status.toLowerCase() !== 'ativa') confirm.push('inactive');
  return { profile, confirm };
}

const origin = (i: CnpjInfo) =>
  i.published_at
    ? `Dados do CNPJ: Receita Federal (dados abertos), via OpenCNPJ, publicados em ${i.published_at
        .split('-')
        .reverse()
        .join('/')}.`
    : 'Dados do CNPJ: Receita Federal (dados abertos), via OpenCNPJ.';

function view(sourceId: string): EmployerView {
  seed();
  const s = ensure(sourceId);
  const profile = profiles.get(sourceId) ?? {};
  const info = s.employer_cnpj ? (cnpjs.get(digits(s.employer_cnpj)) ?? null) : null;
  return {
    source_id: s.id,
    source_name: s.name,
    employer: s.employer,
    employer_cnpj: s.employer_cnpj,
    profile,
    profile_state: profileState(profile),
    updated_at: profiles.has(sourceId) ? new Date().toISOString() : null,
    cnpj_info: info,
    suggestion: info ? suggest(info) : null,
    cnpj_origin: info ? origin(info) : null,
    sectors: [
      ...DATA.sectors.map((x) => ({ key: x.key, relief_possible: x.relief_possible })),
      { key: 'other', relief_possible: false },
    ],
  };
}

/** The `employer` block of `tax_burden.estimate` (Brazil only). */
export function employerBlock(from: string, to: string): EmployerCharges | null {
  if (familyCountry() !== 'BR') return null;
  seed();
  const slips = invoke<Payslip[]>('income.list_payslips', {});
  const jobs: MockJob[] = sources()
    .filter((s) => s.kind === 'clt')
    .map((s) => {
      const byMonth = new Map<string, [number, number]>();
      for (const p of slips.filter((x) => x.source_id === s.id)) {
        if (p.kind === 'plr' || p.kind === 'advance') continue;
        const thirteenth = p.kind === 'thirteenth_1' || p.kind === 'thirteenth_2';
        const base =
          !thirteenth && p.fgts != null && p.fgts > 0 ? Math.round(p.fgts * 12.5) : p.gross;
        const cur = byMonth.get(p.reference_month) ?? [0, 0];
        byMonth.set(p.reference_month, [cur[0] + base, cur[1] + (thirteenth ? base : 0)]);
      }
      return {
        source_id: s.id,
        member_id: s.member_id,
        member_name: s.member_name,
        name: s.name,
        employer: s.employer,
        employer_cnpj: s.employer_cnpj,
        gross: s.gross_monthly,
        variable: s.variable,
        has_thirteenth: s.has_thirteenth,
        vacation_month: s.vacation_month,
        start: s.start_date,
        end: s.end_date,
        slips: byMonth,
        profile: profiles.get(s.id) ?? {},
      };
    })
    .filter((j) => !sources().find((s) => s.id === j.source_id)?.archived);
  return employerCharges(jobs, from, to);
}

/** Check digits of a CNPJ (numeric or alphanumeric), as `cnpj::normalize`. */
function normalize(cnpj: string): string {
  const c = cnpj.replace(/[^0-9a-zA-Z]/g, '').toUpperCase();
  const dv = (body: string) => {
    const w = [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2].slice(13 - body.length);
    const sum = [...body].reduce((a, ch, k) => a + (ch.charCodeAt(0) - 48) * w[k]!, 0);
    const r = sum % 11;
    return r < 2 ? 0 : 11 - r;
  };
  const ok =
    /^[A-Z0-9]{12}\d{2}$/.test(c) &&
    !/^(.)\1+$/.test(c) &&
    dv(c.slice(0, 12)) === Number(c[12]) &&
    dv(c.slice(0, 13)) === Number(c[13]);
  if (!ok) invalid('CNPJ inválido: confira os 14 caracteres e os dígitos verificadores');
  return c;
}

register({
  'income.employer': (a) => view(String(a.source_id)),
  'income.set_employer': (a) => {
    seed();
    const id = String(a.source_id);
    ensure(id);
    const { source_id: _, ...rest } = a;
    const p = clean(rest);
    if (Object.keys(p).length === 0) profiles.delete(id);
    else profiles.set(id, p);
    return view(id);
  },
  'cnpj.lookup': (a): CnpjLookup => {
    if (familyCountry() !== 'BR')
      invalid('o perfil do empregador e a consulta do CNPJ só existem num cofre do Brasil');
    const c = normalize(typeof a.cnpj === 'string' ? a.cnpj : '');
    const cached = cnpjs.get(c);
    if (cached && a.refresh !== true)
      return { info: cached, suggestion: suggest(cached), cached: true, origin: origin(cached) };
    const info: CnpjInfo = {
      cnpj: c,
      legal_name: 'EMPRESA EXEMPLO LTDA',
      trade_name: 'EXEMPLO',
      status: 'Ativa',
      head_office: true,
      cnae: '4711302',
      legal_nature_code: '2062',
      legal_nature: 'Sociedade Empresária Limitada',
      size: 'Demais',
      simples: false,
      simples_since: null,
      mei: false,
      mei_since: null,
      municipality: 'VILA EXEMPLO',
      uf: 'SP',
      published_at: '2026-11-17',
      fetched_at: new Date().toISOString().slice(0, 10),
    };
    cnpjs.set(c, info);
    return { info, suggestion: suggest(info), cached: false, origin: origin(info) };
  },
});
