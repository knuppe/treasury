/**
 * Mock of the consórcio × invest × finance simulator (`debt/consortium.rs`): the same month by
 * month account as the core, with the Banco Central's June 2026 averages. The vault's indices
 * are the fixed references of the mock (CDI 14.90% and its ten-year average, INCC and IPCA of
 * twelve months and of ten years), so tests and screenshots do not depend on the day.
 */
import { t } from '@/i18n';

import type { ConsortiumArgs } from '../generated/ConsortiumArgs';
import type { ConsortiumAssumptions } from '../generated/ConsortiumAssumptions';
import type { ConsortiumBreakeven } from '../generated/ConsortiumBreakeven';
import type { ConsortiumEquivalent } from '../generated/ConsortiumEquivalent';
import type { ConsortiumExit } from '../generated/ConsortiumExit';
import type { ConsortiumPath } from '../generated/ConsortiumPath';
import type { ConsortiumReference } from '../generated/ConsortiumReference';
import type { ConsortiumSegment } from '../generated/ConsortiumSegment';
import type { ConsortiumSegmentReference } from '../generated/ConsortiumSegmentReference';
import type { ConsortiumSimulation } from '../generated/ConsortiumSimulation';
import type { RateAssumption } from '../generated/RateAssumption';
import { mockFail, registerMockHandlers } from '../mockRegistry';
import { familyCountry } from './country';
import { guarded } from './ledger/boot';

const REFERENCE_DATE = '2026-06-30';
const FINANCING_DATE = '2026-10-31';
const MAX_MONTHS = 480;
const MAX_HORIZON = 600;
const LONG_TERM_TAX = 0.15;

const SEGMENTS: Record<ConsortiumSegment, Omit<ConsortiumSegmentReference, 'segment'>> = {
  real_estate: {
    admin_fee: 0.2119,
    months: 217,
    avg_credit: 19_295_000,
    bid_share: 0.804,
    exclusion_rate: 0.5432,
    fin_rate: 0.1069,
  },
  car: {
    admin_fee: 0.1516,
    months: 90,
    avg_credit: 7_595_000,
    bid_share: 0.808,
    exclusion_rate: 0.4595,
    fin_rate: 0.2632,
  },
  motorcycle: {
    admin_fee: 0.2107,
    months: 64,
    avg_credit: 2_072_000,
    bid_share: 0.819,
    exclusion_rate: 0.4871,
    fin_rate: 0.2632,
  },
  other: {
    admin_fee: 0.1897,
    months: 167,
    avg_credit: 10_342_000,
    bid_share: 0.798,
    exclusion_rate: 0.488,
    fin_rate: null,
  },
};

/** What the mock vault "collected": CDI, its ten-year average and the index windows. */
const VAULT = {
  cdi: { rate: 0.149, date: '2026-10-30' },
  cdiAverage: 0.0935,
  indexes: [
    { series_id: 'incc', window_months: 12, rate: 0.0674, date: '2026-10-01' },
    { series_id: 'incc', window_months: 120, rate: 0.0664, date: '2026-10-01' },
    { series_id: 'ipca', window_months: 12, rate: 0.0463, date: '2026-10-01' },
    { series_id: 'ipca', window_months: 120, rate: 0.0495, date: '2026-10-01' },
  ],
  familyRent: 280_000,
} as const;

function brazilOnly(): void {
  if (familyCountry() !== 'BR') mockFail('invalid', t('nucleo-consorcio-erro-so-brasil'));
}

function reference(): ConsortiumReference {
  brazilOnly();
  return {
    date: REFERENCE_DATE,
    financing_date: FINANCING_DATE,
    segments: (Object.keys(SEGMENTS) as ConsortiumSegment[]).map((segment) => ({
      segment,
      ...SEGMENTS[segment],
    })),
    indexes: VAULT.indexes.map((i) => ({ ...i })),
    family_rent: VAULT.familyRent,
  };
}

interface Financing {
  rate: number;
  months: number;
  priceSystem: boolean;
  down: number;
}

interface Inputs {
  price: number;
  n: number;
  admin: number;
  reserve: number;
  insurance: number;
  upfront: number;
  index: number;
  gross: number;
  exempt: boolean;
  savings: number;
  freeBid: number;
  embeddedBid: number;
  reduceInstallment: boolean;
  quotas: number;
  draws: number;
  bids: number;
  fin: Financing | null;
  waiting: number;
  horizon: number;
}

const monthly = (annual: number) => (1 + annual) ** (1 / 12) - 1;
const annual = (m: number) => (1 + m) ** 12 - 1;
const user = (value: number): RateAssumption => ({ value, source: 'user', date: null });
const from = (value: number, source: string, date: string | null): RateAssumption => ({
  value,
  source,
  date,
});

type ErrorKey =
  | 'nucleo-consorcio-erro-valor'
  | 'nucleo-consorcio-erro-prazo'
  | 'nucleo-consorcio-erro-taxa'
  | 'nucleo-consorcio-erro-lance'
  | 'nucleo-consorcio-erro-mes';

function check(ok: boolean, key: ErrorKey): void {
  if (!ok) mockFail('invalid', t(key));
}

function credit(i: Inputs, m: number): number {
  const years = m === 0 ? 0 : Math.floor((m - 1) / 12);
  return i.price * (1 + i.index) ** years;
}

const pct = (i: Inputs) => (1 + i.admin - i.upfront + i.reserve) / i.n;
const regular = (i: Inputs, m: number) => (pct(i) + i.insurance) * credit(i, m);
const discountAnnual = (i: Inputs) => (i.exempt ? i.gross : i.gross * (1 - LONG_TERM_TAX));

function tax(i: Inputs, age: number): number {
  if (i.exempt) return 0;
  const days = age * 30;
  return days <= 180 ? 0.225 : days <= 360 ? 0.2 : days <= 720 ? 0.175 : 0.15;
}

function resolve(a: ConsortiumArgs): { i: Inputs; assumptions: ConsortiumAssumptions } {
  const segment = a.segment ?? 'real_estate';
  const r = SEGMENTS[segment];
  check(a.price > 0, 'nucleo-consorcio-erro-valor');
  const months = a.months != null ? user(a.months) : from(r.months, 'reference', REFERENCE_DATE);
  const n = Math.trunc(months.value);
  check(n >= 1 && n <= MAX_MONTHS, 'nucleo-consorcio-erro-prazo');
  const adminFee =
    a.admin_fee != null ? user(a.admin_fee) : from(r.admin_fee, 'reference', REFERENCE_DATE);
  const reserveFund = a.reserve_fund != null ? user(a.reserve_fund) : from(0, 'default', null);
  const insurance = a.insurance_monthly ?? 0;
  const upfront = a.upfront_fee ?? 0;
  const within = (v: number, lo: number, hi: number) => Number.isFinite(v) && v >= lo && v <= hi;
  check(
    within(adminFee.value, 0, 1) &&
      within(reserveFund.value, 0, 0.5) &&
      within(insurance, 0, 0.05) &&
      within(upfront, 0, adminFee.value),
    'nucleo-consorcio-erro-taxa',
  );
  const series = segment === 'real_estate' ? 'incc' : 'ipca';
  const idx = VAULT.indexes.find((x) => x.series_id === series && x.window_months === 12)!;
  const indexRate = a.index_rate != null ? user(a.index_rate) : from(idx.rate, 'vault', idx.date);
  // One rate for the whole term: today's CDI only while it is not above its long average.
  const investRate =
    a.invest_rate != null
      ? user(a.invest_rate)
      : VAULT.cdiAverage < VAULT.cdi.rate
        ? from(VAULT.cdiAverage, 'vault_average', VAULT.cdi.date)
        : from(VAULT.cdi.rate, 'vault', VAULT.cdi.date);
  const finRate =
    a.fin_rate != null
      ? user(a.fin_rate)
      : r.fin_rate != null
        ? from(r.fin_rate, 'reference', FINANCING_DATE)
        : null;
  check(
    within(indexRate.value, -0.5, 3) &&
      within(investRate.value, -0.4999, 3) &&
      (finRate == null || within(finRate.value, 0, 3)),
    'nucleo-consorcio-erro-taxa',
  );
  const freeBid = a.free_bid ?? 0;
  const embeddedBid = a.embedded_bid ?? 0;
  check(
    freeBid >= 0 && embeddedBid >= 0 && freeBid + embeddedBid <= 1,
    'nucleo-consorcio-erro-lance',
  );
  const inTerm = (m: number | undefined) => m == null || (m >= 1 && m <= n);
  check(inTerm(a.contemplation_month) && inTerm(a.exit_month), 'nucleo-consorcio-erro-mes');
  check(within(a.exit_penalty ?? 0, 0, 1), 'nucleo-consorcio-erro-taxa');

  const savings = Math.max(0, a.savings ?? 0);
  const finMonths =
    a.fin_months ?? (segment === 'real_estate' ? 360 : segment === 'motorcycle' ? 36 : 48);
  check(finMonths >= 1 && finMonths <= MAX_HORIZON, 'nucleo-consorcio-erro-prazo');
  const fin: Financing | null = finRate
    ? {
        rate: finRate.value,
        months: finMonths,
        priceSystem: a.fin_system === 'price',
        down: Math.min(a.price, a.fin_down != null ? Math.max(0, a.fin_down) : savings),
      }
    : null;

  const ownGroup = a.active_quotas != null && a.draws_per_month != null;
  const d = Math.max(0, a.draws_per_month ?? 0);
  const b = Math.max(0, a.bids_per_month ?? 0);
  const drawShare = ownGroup
    ? user(d + b > 0 ? d / (d + b) : 0)
    : from(1 - r.bid_share, 'reference', REFERENCE_DATE);
  let horizon = Math.max(a.horizon_months ?? 0, n);
  if (fin) horizon = Math.max(horizon, finMonths);
  check(horizon <= MAX_HORIZON, 'nucleo-consorcio-erro-prazo');

  const tx = a.tax ?? 'regressive';
  const i: Inputs = {
    price: a.price,
    n,
    admin: adminFee.value,
    reserve: reserveFund.value,
    insurance,
    upfront,
    index: indexRate.value,
    gross: investRate.value,
    exempt: tx === 'exempt',
    savings,
    freeBid,
    embeddedBid,
    reduceInstallment: a.bid_mode === 'reduce_installment',
    quotas: ownGroup ? Math.max(1, a.active_quotas ?? 0) : n,
    draws: ownGroup ? d : drawShare.value,
    bids: ownGroup ? b : 1 - drawShare.value,
    fin,
    waiting: Math.max(0, a.waiting_cost_monthly ?? 0),
    horizon,
  };
  return {
    i,
    assumptions: {
      segment,
      months,
      admin_fee: adminFee,
      reserve_fund: reserveFund,
      index_rate: indexRate,
      index_series: a.index_rate != null ? null : series,
      invest_rate: investRate,
      tax: tx,
      discount_rate: discountAnnual(i),
      fin_rate: finRate,
      fin_months: finRate ? finMonths : null,
      draw_share: drawShare,
      horizon_months: horizon,
    },
  };
}

interface Calc {
  acquired: number | null;
  priceAtPurchase: number;
  first: number;
  last: number;
  payments: number;
  paid: number;
  waiting: number;
  cost: number;
  received: number;
  topUp: number;
  bid: number;
}

const blank = (): Calc => ({
  acquired: null,
  priceAtPurchase: 0,
  first: 0,
  last: 0,
  payments: 0,
  paid: 0,
  waiting: 0,
  cost: 0,
  received: 0,
  topUp: 0,
  bid: 0,
});

const path = (c: Calc): ConsortiumPath => ({
  acquired_month: c.acquired,
  price_at_purchase: Math.round(c.priceAtPurchase),
  first_installment: Math.round(c.first),
  last_installment: Math.round(c.last),
  payments: c.payments,
  total_paid: Math.round(c.paid),
  waiting_cost: Math.round(c.waiting),
  cost_today: Math.round(c.cost),
});

interface Timeline {
  disc: number[];
  wait: number[];
  waitPv: number[];
}

function timeline(i: Inputs): Timeline {
  const rd = monthly(discountAnnual(i));
  const tl: Timeline = { disc: [1], wait: [0], waitPv: [0] };
  let d = 1;
  let w = 0;
  let wpv = 0;
  for (let m = 1; m <= i.horizon; m++) {
    d /= 1 + rd;
    const rent = (i.waiting * credit(i, m)) / i.price;
    w += rent;
    wpv += rent * d;
    tl.disc.push(d);
    tl.wait.push(w);
    tl.waitPv.push(wpv);
  }
  return tl;
}

function consortiumAt(i: Inputs, tl: Timeline, k: number): Calc {
  let owed = 1 + i.admin - i.upfront + i.reserve;
  let share = owed / i.n;
  const upfront = i.upfront * i.price;
  const c = {
    ...blank(),
    acquired: k,
    priceAtPurchase: credit(i, k),
    paid: upfront,
    cost: upfront,
  };
  let embeddedUsed = 0;
  let m = 0;
  while (owed > 1e-9 && m < i.n) {
    m += 1;
    const cr = credit(i, m);
    const pay = Math.min(share, owed);
    owed -= pay;
    const installment = (pay + i.insurance) * cr;
    if (m === 1) c.first = installment;
    c.last = installment;
    let out = installment;
    if (m === k) {
      const want = i.freeBid + i.embeddedBid;
      const extra = Math.min(want, owed);
      if (extra > 0) {
        owed -= extra;
        const own = (extra * i.freeBid) / want;
        embeddedUsed = extra - own;
        c.bid = own * cr;
        out += c.bid;
        if (i.reduceInstallment && i.n > k) share = owed / (i.n - k);
      }
    }
    c.paid += out;
    c.cost += out * tl.disc[m]!;
  }
  c.payments = m;
  c.topUp = embeddedUsed * c.priceAtPurchase;
  c.received = c.priceAtPurchase - c.topUp;
  c.paid += c.topUp;
  c.cost += c.topUp * tl.disc[k]!;
  c.waiting = tl.wait[k - 1]!;
  c.cost += tl.waitPv[k - 1]!;
  return c;
}

function deposit(i: Inputs, m: number): number {
  if (m === 0) return i.savings + i.upfront * i.price;
  return m <= i.n ? regular(i, m) : 0;
}

function investBalances(i: Inputs): number[] {
  const rm = monthly(i.gross);
  const deps: { v: number; f: number; at: number }[] = [];
  const out: number[] = [];
  for (let m = 0; m <= i.horizon; m++) {
    for (const d of deps) d.f *= 1 + rm;
    const v = deposit(i, m);
    if (v > 0) deps.push({ v, f: 1, at: m });
    let net = 0;
    for (const d of deps) {
      const gain = d.v * (d.f - 1);
      net += d.v + (gain > 0 ? gain * (1 - tax(i, m - d.at)) : gain);
    }
    out.push(net);
  }
  return out;
}

function invest(i: Inputs, tl: Timeline, balances: number[]): Calc {
  let hit: number | null = null;
  for (let m = 0; m <= i.horizon; m++) {
    if (balances[m]! >= credit(i, m)) {
      hit = m;
      break;
    }
  }
  const at = hit ?? i.horizon;
  const price = credit(i, at);
  const c = { ...blank(), acquired: hit, priceAtPurchase: price, first: deposit(i, 1) };
  for (let m = 0; m <= at; m++) {
    const v = deposit(i, m);
    c.paid += v;
    c.cost += v * tl.disc[m]!;
    if (m >= 1 && v > 0) {
      c.payments = m;
      c.last = v;
    }
  }
  const left = balances[at]! - price;
  c.paid -= left;
  c.cost -= left * tl.disc[at]!;
  const waited = hit != null ? Math.max(0, at - 1) : at;
  c.waiting = tl.wait[waited]!;
  c.cost += tl.waitPv[waited]!;
  return c;
}

function finance(i: Inputs, tl: Timeline, f: Financing): Calc {
  const loan = Math.max(0, i.price - f.down);
  const c = {
    ...blank(),
    acquired: 0,
    priceAtPurchase: i.price,
    paid: i.price - loan,
    cost: i.price - loan,
  };
  if (loan <= 0) return c;
  const rate = monthly(f.rate);
  const pmt =
    Math.abs(rate) < 1e-12 ? loan / f.months : (loan * rate) / (1 - (1 + rate) ** -f.months);
  let balance = loan;
  for (let m = 1; m <= f.months; m++) {
    const interest = balance * rate;
    const amortization = f.priceSystem ? pmt - interest : loan / f.months;
    const v = amortization + interest;
    balance -= amortization;
    if (m === 1) c.first = v;
    c.last = v;
    c.paid += v;
    c.cost += v * tl.disc[m]!;
  }
  c.payments = f.months;
  return c;
}

function drawOdds(i: Inputs): number[] {
  let waiting = 1;
  const out: number[] = [];
  for (let m = 1; m <= i.n; m++) {
    const remaining = i.quotas - (i.draws + i.bids) * (m - 1);
    const hazard = remaining <= i.draws + i.bids ? 1 : i.draws / remaining;
    waiting *= 1 - Math.min(1, Math.max(0, hazard));
    out.push(1 - waiting);
  }
  return out;
}

function bisect(lo: number, hi: number, grows: (x: number) => boolean): number {
  for (let n = 0; n < 200; n++) {
    const mid = (lo + hi) / 2;
    if (grows(mid)) lo = mid;
    else hi = mid;
  }
  return (lo + hi) / 2;
}

function equivalent(i: Inputs): ConsortiumEquivalent | null {
  if (i.n < 2 || i.freeBid > 0 || i.embeddedBid > 0) return null;
  const p = pct(i) + i.insurance;
  const received = 1 - p - i.upfront;
  if (received <= 0) return null;
  const borrow = bisect(-0.02, 0.5, (x) => {
    let s = 0;
    for (let m = 1; m < i.n; m++) s += p / (1 + x) ** m;
    return s > received;
  });
  const save = bisect(-0.2, 0.2, (x) => {
    let s = i.upfront * (1 + x) ** i.n;
    for (let m = 1; m <= i.n; m++) s += p * (1 + x) ** (i.n - m);
    return s < 1;
  });
  return { borrow_first_month: annual(borrow), save_last_month: annual(save) };
}

function breakeven(costs: number[], other: number, odds: number[]): ConsortiumBreakeven {
  const wins: number[] = [];
  costs.forEach((c, k) => {
    if (c < other - 0.5) wins.push(k + 1);
  });
  const first = wins[0] ?? null;
  const last = wins[wins.length - 1] ?? null;
  return {
    first_month: first,
    last_month: last,
    months: wins.length,
    draw_odds: first === 1 && last != null ? (odds[last - 1] ?? null) : null,
  };
}

function exitAt(i: Inputs, month: number, penalty: number): ConsortiumExit {
  let paid = i.upfront * i.price;
  for (let m = 1; m <= month; m++) paid += regular(i, m);
  const paidPct = i.upfront + (pct(i) + i.insurance) * month;
  const fundPct = month / i.n;
  const refundPct = fundPct * (1 - penalty);
  return {
    month,
    paid: Math.round(paid),
    paid_pct: paidPct,
    fund_pct: fundPct,
    fees_pct: paidPct - fundPct,
    penalty,
    refund_pct: refundPct,
    refund_now: Math.round(refundPct * credit(i, month)),
    refund_at_end: Math.round(refundPct * credit(i, i.n)),
    latest_month: i.n,
  };
}

export function simulateConsortium(a: ConsortiumArgs): ConsortiumSimulation {
  brazilOnly();
  const { i, assumptions } = resolve(a);
  const tl = timeline(i);
  const balances = investBalances(i);
  const inv = invest(i, tl, balances);
  const fin = i.fin ? finance(i, tl, i.fin) : null;
  const odds = drawOdds(i);
  const all: Calc[] = [];
  for (let k = 1; k <= i.n; k++) all.push(consortiumAt(i, tl, k));
  const costs = all.map((c) => c.cost);
  const chosen = a.contemplation_month ?? Math.ceil(i.n / 2);
  const step = Math.max(1, a.curve_step ?? 1);
  const cons = all[chosen - 1]!;
  const purchase = inv.acquired;
  const notes = [
    t('nucleo-consorcio-nota-parcela'),
    t('nucleo-consorcio-nota-desistencia'),
    t('nucleo-consorcio-nota-garantia'),
  ];
  if (i.embeddedBid > 0) notes.push(t('nucleo-consorcio-nota-embutido'));
  if (i.waiting <= 0) notes.push(t('nucleo-consorcio-nota-sem-espera'));
  if (purchase == null) notes.push(t('nucleo-consorcio-nota-nao-alcanca'));
  if (!i.exempt) notes.push(t('nucleo-consorcio-nota-imposto'));
  if (assumptions.invest_rate.source === 'vault_average') {
    notes.push(t('nucleo-consorcio-nota-rendimento-medio'));
  }
  notes.push(t('nucleo-consorcio-nota-sorteio'), t('nucleo-consorcio-nota-estimativa'));
  return {
    assumptions,
    contemplation_month: chosen,
    credit_received: Math.round(cons.received),
    own_top_up: Math.round(cons.topUp),
    bid_paid: Math.round(cons.bid),
    consortium: path(cons),
    invest: path(inv),
    finance: fin ? path(fin) : null,
    vs_invest: breakeven(costs, inv.cost, odds),
    vs_finance: fin ? breakeven(costs, fin.cost, odds) : null,
    curve: all
      .map((c, idx) => ({ k: idx + 1, c }))
      .filter(({ k }) => k === 1 || k === i.n || k === chosen || k % step === 0)
      .map(({ k, c }) => ({
        month: k,
        cost_today: Math.round(c.cost),
        vs_invest: Math.round(inv.cost - c.cost),
        vs_finance: fin ? Math.round(fin.cost - c.cost) : null,
        draw_odds: odds[k - 1]!,
      })),
    equivalent: equivalent(i),
    race: {
      purchase_month: purchase,
      draw_odds_before:
        purchase == null
          ? odds[i.n - 1]!
          : purchase >= 2
            ? odds[Math.min(purchase, i.n + 1) - 2]!
            : 0,
      balance_at_term: Math.round(balances[i.n]!),
      credit_at_term: Math.round(credit(i, i.n)),
    },
    exit: a.exit_month != null ? exitAt(i, a.exit_month, a.exit_penalty ?? 0) : null,
    notes,
  };
}

registerMockHandlers(
  guarded({
    'debt.consortium_simulate': (a) => simulateConsortium(a as unknown as ConsortiumArgs),
    'debt.consortium_reference': () => reference(),
  }),
);
