/**
 * Settlement between members in the mock, with the core's rules (household/settlement.rs):
 * house expenses by category or by "Family" chosen by hand, the joint account outside, the
 * three splits, transfers counted or marked, and the accumulated balance.
 */
import { afterAll, beforeEach, describe, expect, it } from 'vitest';

import type { Category } from '@/api/generated/Category';
import type { Settlement } from '@/api/generated/Settlement';
import type { SettlementSetup } from '@/api/generated/SettlementSetup';
import { mockCall, resetMock } from '@/api/mock';

import { setMockToday } from './ledger';

const call = <T>(cmd: string, args: object = {}) => mockCall(cmd, args) as Promise<T>;
const ANA = 'mem-ana';
const BRUNO = 'mem-bruno';

beforeEach(() => {
  setMockToday('2026-10-14');
  resetMock('unlocked');
});
afterAll(() => setMockToday(null));

async function fixture() {
  const account = async (name: string, member_ids: string[]) =>
    (
      await call<{ id: string }>('accounts.create', {
        name,
        kind: 'checking',
        opening_date: '2026-01-01',
        member_ids,
      })
    ).id;
  const ana = await account('Conta Ana Tamarindo', [ANA]);
  const bruno = await account('Conta Bruno Tamarindo', [BRUNO]);
  const joint = await account('Conta Conjunta Tamarindo', [ANA, BRUNO]);
  const cats = await call<Category[]>('categories.list', { kind: 'expense' });
  const cat = (path: string) => cats.find((c) => c.path === path)!.id;
  const rent = cat('Moradia › Aluguel');
  const groceries = cat('Alimentação › Mercado');
  const restaurants = cat('Alimentação › Restaurantes');
  const expense = async (account_id: string, date: string, amount: number, category_id: string) =>
    (
      await call<{ id: string }>('transactions.create', {
        account_id,
        date,
        amount: -amount,
        description: 'Tamarindo',
        category_id,
      })
    ).id;
  await expense(ana, '2026-12-05', 200_000, rent);
  await expense(bruno, '2026-12-10', 40_000, groceries);
  await expense(joint, '2026-12-12', 30_000, groceries);
  await expense(ana, '2026-12-14', 10_000, restaurants);
  const pizza = await expense(bruno, '2026-12-15', 8_000, restaurants);
  await call('transactions.set_member', { ids: [pizza], member_id: null });
  const own = await expense(ana, '2026-12-16', 5_000, groceries);
  await call('transactions.set_member', { ids: [own], member_id: ANA });
  return { ana, bruno, joint, rent, groceries };
}

const of = (s: Settlement, id: string) => s.members.find((m) => m.member_id === id)!;

describe('settlement mock', () => {
  it('suggests the usual categories and marks only the chosen ones', async () => {
    const f = await fixture();
    const before = await call<SettlementSetup>('household.settlement_setup');
    expect(before.config).toBeNull();
    expect(before.suggested_category_ids).toEqual(expect.arrayContaining([f.rent, f.groceries]));
    expect(before.shared_category_ids).toEqual([]);
    const after = await call<SettlementSetup>('household.settlement_configure', {
      participants: [ANA, BRUNO],
      mode: 'equal',
      start_month: '2026-12',
      category_ids: [f.rent, f.groceries],
    });
    expect([...after.shared_category_ids].sort()).toEqual([f.rent, f.groceries].sort());
    expect((await call<Category>('categories.get', { id: f.rent })).shared).toBe(true);
  });

  it('splits half and half, by percentages and by income, like the core', async () => {
    const f = await fixture();
    const configure = (extra: object) =>
      call('household.settlement_configure', {
        participants: [ANA, BRUNO],
        mode: 'equal',
        start_month: '2026-12',
        category_ids: [f.rent, f.groceries],
        ...extra,
      });
    await configure({});
    let s = await call<Settlement>('household.settlement', { month: '2026-12' });
    expect(s.total).toBe(248_000);
    expect(s.outside_total).toBe(30_000);
    expect(of(s, ANA).balance).toBe(76_000);
    expect(s.debts[0]).toMatchObject({ from_member_id: BRUNO, to_member_id: ANA, amount: 76_000 });
    expect(s.entries.find((e) => e.amount === 8_000)?.reason).toBe('family');

    await configure({ mode: 'fixed', weights: { [ANA]: 70, [BRUNO]: 30 } });
    s = await call<Settlement>('household.settlement', { month: '2026-12' });
    expect(of(s, ANA).share).toBe(173_600);
    await expect(configure({ mode: 'fixed', weights: { [ANA]: 70 } })).rejects.toThrow(/somam 70/);

    await configure({ mode: 'income' });
    s = await call<Settlement>('household.settlement', { month: '2026-12' });
    expect(of(s, ANA).share + of(s, BRUNO).share).toBe(248_000);
  });

  it('counts transfers between own accounts unless marked, and accumulates', async () => {
    const f = await fixture();
    await call('household.settlement_configure', {
      participants: [ANA, BRUNO],
      mode: 'equal',
      start_month: '2026-12',
      category_ids: [f.rent, f.groceries],
    });
    const t = await call<{ transfer_id: string }>('transactions.create_transfer', {
      from_account_id: f.bruno,
      to_account_id: f.ana,
      date: '2027-01-08',
      amount: 50_000,
    });
    let s = await call<Settlement>('household.settlement', { month: '2027-01' });
    expect(of(s, ANA).balance).toBe(-50_000);
    expect(of(s, ANA).accumulated).toBe(26_000);
    expect(s.accumulated_debts[0]).toMatchObject({ from_member_id: BRUNO, amount: 26_000 });
    await call('household.settlement_transfer', { transfer_id: t.transfer_id, excluded: true });
    s = await call<Settlement>('household.settlement', { month: '2027-01' });
    expect(s.transfers[0]!.counted).toBe(false);
    expect(of(s, ANA).accumulated).toBe(76_000);
  });

  it('applies a split chosen by hand to one expense and the month split to the rest', async () => {
    const f = await fixture();
    await call('household.settlement_configure', {
      participants: [ANA, BRUNO],
      mode: 'equal',
      start_month: '2026-12',
      category_ids: [f.rent, f.groceries],
    });
    let s = await call<Settlement>('household.settlement', { month: '2026-12' });
    const rent = s.entries.find((e) => e.amount === 200_000)!;
    const groceries = s.entries.find((e) => e.amount === 40_000 && e.paid_by === BRUNO)!;
    await call('household.settlement_entry', {
      txn_id: groceries.txn_id,
      amounts: { [BRUNO]: 40_000 },
    });
    s = await call<Settlement>('household.settlement', { month: '2026-12' });
    expect(s.custom_total).toBe(40_000);
    expect(of(s, ANA).share).toBe(104_000);
    expect(of(s, BRUNO).share).toBe(144_000);
    expect(s.entries.find((e) => e.txn_id === groceries.txn_id)!.shares).toEqual({
      [ANA]: 0,
      [BRUNO]: 40_000,
    });

    await expect(
      call('household.settlement_entry', { txn_id: rent.txn_id, amounts: { [ANA]: 100_000 } }),
    ).rejects.toThrow(/os valores somam R\$\s1\.000,00, mas a despesa é de R\$\s2\.000,00/);
    const joint = s.entries.find((e) => e.paid_by === null)!;
    await expect(
      call('household.settlement_entry', { txn_id: joint.txn_id, amounts: { [ANA]: 30_000 } }),
    ).rejects.toThrow(/conta conjunta/);

    await call('household.settlement_entry', {
      txn_id: rent.txn_id,
      amounts: { [ANA]: 50_000, [BRUNO]: 150_000 },
    });
    s = await call<Settlement>('household.settlement', { month: '2026-12' });
    expect(of(s, ANA).share).toBe(54_000);
    expect(of(s, ANA).balance).toBe(146_000);

    await call('household.settlement_entry', { txn_id: groceries.txn_id, amounts: null });
    await call('household.settlement_entry', { txn_id: rent.txn_id });
    s = await call<Settlement>('household.settlement', { month: '2026-12' });
    expect(s.custom_total).toBe(0);
    expect(of(s, ANA).share).toBe(124_000);
  });
});
