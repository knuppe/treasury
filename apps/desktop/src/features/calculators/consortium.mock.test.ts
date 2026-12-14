/**
 * The mock of the consórcio simulator gives the same numbers as the core
 * (`debt/consortium_tests.rs`): the reference values come from the study behind the simulator,
 * run with the Banco Central's June 2026 averages.
 */
import { beforeEach, describe, expect, it } from 'vitest';

import type { ConsortiumArgs } from '@/api/generated/ConsortiumArgs';
import type { ConsortiumReference } from '@/api/generated/ConsortiumReference';
import type { ConsortiumSimulation } from '@/api/generated/ConsortiumSimulation';
import { mockCall, resetMock } from '@/api/mock';

import { standings } from './Consortium';

/** Average real-estate group: 217 months, 21.19% of fee plus 2% of reserve fund. */
const REAL_ESTATE: ConsortiumArgs = {
  segment: 'real_estate',
  price: 20_000_000,
  months: 217,
  admin_fee: 0.2119,
  reserve_fund: 0.02,
  index_rate: 0.0664,
  invest_rate: 0.0935 * 0.85,
  tax: 'exempt',
  bid_mode: 'reduce_term',
  fin_system: 'sac',
};

const sim = (a: Partial<ConsortiumArgs> = {}) =>
  mockCall('debt.consortium_simulate', { ...REAL_ESTATE, ...a }) as Promise<ConsortiumSimulation>;

beforeEach(() => resetMock('unlocked'));

describe('consórcio simulator (mock)', () => {
  it('is a loan above the index at the start and savings below it at the end', async () => {
    const cases = [
      [{}, 0.0243, -0.0238],
      [{ segment: 'car', months: 90, admin_fee: 0.1516 }, 0.0449, -0.043],
      [{ segment: 'motorcycle', months: 64, admin_fee: 0.2107 }, 0.0856, -0.0788],
    ] as const;
    for (const [args, borrow, save] of cases) {
      const e = (await sim(args)).equivalent!;
      expect(e.borrow_first_month).toBeCloseTo(borrow, 4);
      expect(e.save_last_month).toBeCloseTo(save, 4);
    }
  });

  it('investing the same installment buys in cash before the group ends', async () => {
    for (const [savings, month] of [
      [0, 163],
      [4_000_000, 127],
      [6_000_000, 107],
    ] as const) {
      const s = await sim({ savings });
      expect(s.race.purchase_month).toBe(month);
      expect(s.invest.acquired_month).toBe(month);
    }
  });

  it('with rent, the consórcio only costs less when the contemplation comes early', async () => {
    const rent = {
      savings: 4_000_000,
      waiting_cost_monthly: 70_000,
      fin_months: 360,
      horizon_months: 360,
    };
    const average = await sim({ ...rent, fin_rate: 0.0903 });
    expect(average.vs_invest).toMatchObject({ first_month: 1, last_month: 55 });
    expect(average.vs_finance).toMatchObject({ first_month: null, last_month: null, months: 0 });
    const today = await sim({
      ...rent,
      index_rate: 0.0674,
      invest_rate: 0.1365 * 0.85,
      fin_rate: 0.1069,
    });
    expect(today.vs_invest.last_month).toBe(43);
    expect(today.vs_finance?.last_month).toBe(46);
    expect(today.curve).toHaveLength(217);
    expect(today.curve[216]!.draw_odds).toBeCloseTo(1, 9);
  });

  it('bids, the exit and the first installment follow the contract', async () => {
    const plain = await sim({ contemplation_month: 217 });
    expect(plain.consortium.first_installment).toBe(113_539);
    const embedded = await sim({ contemplation_month: 6, embedded_bid: 0.25 });
    expect(embedded.credit_received).toBe(15_000_000);
    expect(embedded.own_top_up).toBe(5_000_000);
    const free = await sim({ contemplation_month: 6, free_bid: 0.3 });
    expect(free.bid_paid).toBe(6_000_000);
    expect(free.consortium.payments).toBe(217 - 52);
    const exit = (await sim({ exit_month: 36, exit_penalty: 0.1 })).exit!;
    expect(exit.fund_pct).toBeCloseTo(0.1659, 4);
    expect(exit.refund_pct).toBeCloseTo(0.1493, 4);
  });

  it('the regressive table taxes each deposit at the purchase', async () => {
    const flat = await sim({ savings: 4_000_000 });
    const taxed = await sim({ savings: 4_000_000, invest_rate: 0.0935, tax: 'regressive' });
    expect(taxed.assumptions.discount_rate).toBeCloseTo(flat.assumptions.discount_rate, 12);
    expect(taxed.race.purchase_month!).toBeLessThan(flat.race.purchase_month!);
  });

  it('answers only in a vault set to Brazil, with the official averages', async () => {
    const ref = (await mockCall('debt.consortium_reference', {})) as ConsortiumReference;
    expect(ref.segments.map((s) => s.months)).toEqual([217, 90, 64, 167]);
    expect(ref.segments[3]!.fin_rate).toBeNull();
    const defaults = (await mockCall('debt.consortium_simulate', {
      segment: 'car',
      price: 7_500_000,
    })) as ConsortiumSimulation;
    expect(defaults.assumptions.months).toMatchObject({ value: 90, source: 'reference' });
    expect(defaults.assumptions.fin_rate).toMatchObject({ value: 0.2632, date: '2026-10-31' });
    // Today's CDI (14.90%) is above its ten-year average, so the average is the default.
    expect(defaults.assumptions.invest_rate).toMatchObject({
      value: 0.0935,
      source: 'vault_average',
      date: '2026-10-30',
    });
    expect(defaults.notes.some((n) => n.includes('média do CDI em dez anos'))).toBe(true);
    await mockCall('country.set', { country: 'PT' });
    await expect(mockCall('debt.consortium_reference', {})).rejects.toMatchObject({
      message: 'o simulador de consórcio só existe para cofres do Brasil',
    });
  });

  it('the lowest cost is the best path, the highest the worst, and a tie marks nobody', () => {
    expect(standings([300_000, 100_000, 200_000])).toEqual(['worst', 'best', 'neutral']);
    expect(standings([100_000, 200_000])).toEqual(['best', 'worst']);
    // Less than one real apart is the same cost.
    expect(standings([100_000, 100_050, 100_099])).toEqual(['neutral', 'neutral', 'neutral']);
    expect(standings([100_000, 100_040, 900_000])).toEqual(['neutral', 'neutral', 'worst']);
    expect(standings([100_000])).toEqual(['neutral']);
  });
});
