/**
 * DeCripto in Reports › IR against the mock: the month with crypto operations outside a
 * Brazilian exchange shows the card, the total against the limit, the table and the filed
 * mark; the reminder in "To resolve" follows the mark.
 */
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Attention } from '@/api/generated/Attention';
import type { DecriptoMonth } from '@/api/generated/DecriptoMonth';
import type { TaxMonth } from '@/api/generated/TaxMonth';
import type { TaxYear } from '@/api/generated/TaxYear';
import { mockCall } from '@/api/mock';
import { fixToday } from '@/features/portfolio/testing';
import { renderApp } from '@/test/renderApp';

import { decriptoTable } from './DecriptoCard';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

beforeEach(() => fixToday()); // 14/10/2026
afterEach(() => {
  vi.useRealTimers();
});

/** A purchase of 0.1 BTC at US$ 100,000 at the exchange abroad, at R$ 5.00 a dollar. */
async function buyAbroad(date: string) {
  await mockCall('portfolio.create_trade', {
    asset_id: 'ast-btc',
    account_id: 'acc-binance',
    date,
    side: 'buy',
    quantity: '0.1',
    price: '100000',
    fx_rate: '5',
    cash_movement: false,
  });
}

const month = async (m: string, member?: string) =>
  (await mockCall('tax.decripto', {
    month: m,
    ...(member ? { member_id: member } : {}),
  })) as DecriptoMonth;

describe('DeCripto with the mock', () => {
  it('lists the operations abroad and applies the limit of the month', async () => {
    renderApp('unlocked', {}, '#/relatorios?v=ir');
    await screen.findByRole('grid', { name: 'Apuração mensal' });
    // April 2026 in the mock: a small sale at the exchange abroad, under the older limit.
    const april = await month('2026-04');
    expect(april.rule).toBe('in1888');
    expect(april.limit).toBe(3_000_000);
    expect(april.operations.map((o) => o.kind)).toEqual(['sale']);
    expect(april.operations[0]).toMatchObject({
      account: 'Binance',
      place: 'abroad',
      ticker: 'BTC',
      quantity: '0.007',
      kind_label: 'Venda',
    });
    expect(april.required).toBe(false);
    // The places of the sample are chosen. A place that is only the app's guess (by the
    // account's currency) is reported, so the person confirms it.
    expect(april.unconfirmed_accounts).toEqual([]);
    await mockCall('tax.set_crypto_custody', { account_id: 'acc-binance', place: null });
    expect((await month('2026-04')).unconfirmed_accounts).toEqual(['Binance']);

    // R$ 50,000 in August: above the R$ 35,000 limit of the newer rule.
    await buyAbroad('2026-08-10');
    const august = await month('2026-08');
    expect(august).toMatchObject({
      rule: 'in2291',
      limit: 3_500_000,
      total: 5_000_000,
      required: true,
      due_date: '2026-09-30',
      filed_at: null,
    });
    // The same total at an account in Brazil is the exchange's to report.
    await mockCall('tax.set_crypto_custody', { account_id: 'acc-binance', place: 'brazil' });
    expect((await month('2026-08')).operations).toEqual([]);
    await mockCall('tax.set_crypto_custody', { account_id: 'acc-binance', place: 'self_custody' });
    expect((await month('2026-08')).operations[0]).toMatchObject({ place: 'self_custody' });

    // The month's tax data carries the summary, and the year lists the month.
    const tax = (await mockCall('tax.month', { month: '2026-08' })) as TaxMonth;
    expect(tax.decripto).toMatchObject({ total: 5_000_000, required: true, operations: 1 });
    const year = (await mockCall('tax.year', { year: 2026 })) as TaxYear;
    expect(year.months.find((m) => m.month === '2026-08')?.decripto?.required).toBe(true);
    expect(((await mockCall('tax.month', { month: '2026-07' })) as TaxMonth).decripto).toBeNull();
  });

  it('the sample moved bitcoin to the own wallet: one line, under the limit', async () => {
    renderApp('unlocked', {}, '#/relatorios?v=ir&ano=2026&mes=2026-09');
    await screen.findByRole('grid', { name: 'Apuração mensal' });
    // Both accounts are listed (the exchange abroad and the own wallet), so the transfer
    // between them is one line, at the account it left, and its value counts once.
    const september = await month('2026-09');
    expect(september).toMatchObject({ rule: 'in2291', required: false, unconfirmed_accounts: [] });
    expect(september.operations).toMatchObject([
      {
        kind: 'transfer_to_own_wallet',
        account: 'Binance',
        counterpart: 'Carteira própria',
        ticker: 'BTC',
        quantity: '0.01',
      },
    ]);
    expect(september.total).toBe(september.operations[0]!.value);
    expect(september.total).toBeLessThan(september.limit);
    // The card of the month shows it, with nothing to confirm about the accounts.
    const detail = await screen.findByRole('region', { name: 'Apuração de setembro de 2026' });
    const table = await within(detail).findByRole('grid', {
      name: 'Operações da DeCripto de setembro de 2026',
    });
    expect(within(table).getByText('Transferência para carteira própria')).toBeTruthy();
    expect(within(detail).queryByText(/ainda é uma suposição do app/)).toBeNull();
  });

  it('shows the card, copies the table and marks the month as filed', async () => {
    const user = userEvent.setup();
    // The exchange's place goes back to the app's guess, to see the card ask about it.
    await renderAppWith(() =>
      mockCall('tax.set_crypto_custody', { account_id: 'acc-binance', place: null }),
    );
    const detail = await screen.findByRole('region', { name: 'Apuração de agosto de 2026' });
    expect(
      await within(detail).findByText('DeCripto: cripto fora de corretora brasileira'),
    ).toBeTruthy();
    expect(within(detail).getByText('A entregar')).toBeTruthy();
    expect(within(detail).getByText('Entrega obrigatória: a soma passou do limite')).toBeTruthy();
    expect(within(detail).getByText('IN RFB 2.291/2025')).toBeTruthy();
    // The stock DARF and the statement are due on the same day.
    expect(within(detail).getAllByText('30/09/2026')).toHaveLength(2);
    const table = await within(detail).findByRole('grid', {
      name: 'Operações da DeCripto de agosto de 2026',
    });
    expect(within(table).getByText('Compra')).toBeTruthy();
    expect(within(table).getByText('Binance')).toBeTruthy();
    expect(within(table).getByText('R$ 50.000,00')).toBeTruthy();
    // The place of the account is still the app's guess.
    expect(within(detail).getByText(/ainda é uma suposição do app: Binance/)).toBeTruthy();

    // The reminder is in "To resolve" until the month is marked as filed.
    const pending = async () =>
      ((await mockCall('attention.list', {})) as Attention).items.filter(
        (i) => i.kind === 'decripto',
      );
    expect(await pending()).toMatchObject([
      {
        id: 'todo:decripto:2026-08',
        title: 'DeCripto de agosto de 2026 a entregar',
        route: '/relatorios?v=ir&ano=2026&mes=2026-08',
      },
    ]);
    await user.click(within(detail).getByRole('button', { name: 'Marcar como entregue' }));
    expect(await within(detail).findByText('Entregue')).toBeTruthy();
    expect(within(detail).getByText('Marcada como entregue em')).toBeTruthy();
    expect((await month('2026-08')).filed_at).toBe('2026-10-14');
    expect(await pending()).toEqual([]);
    await user.click(within(detail).getByRole('button', { name: 'Desfazer a entrega' }));
    await waitFor(() => expect(within(detail).getByText('A entregar')).toBeTruthy());
    expect((await month('2026-08')).filed_at).toBeNull();
  });

  it('builds the table to paste, with a header and one row per operation', async () => {
    renderApp('unlocked', {}, '#/relatorios?v=ir');
    await screen.findByRole('grid', { name: 'Apuração mensal' });
    await buyAbroad('2026-08-10');
    const rows = decriptoTable(await month('2026-08')).split('\n');
    expect(rows).toHaveLength(2);
    expect(rows[0]!.split('\t')).toEqual([
      'Data',
      'Tipo',
      'Conta',
      'Criptoativo',
      'Quantidade',
      'Recebido na permuta',
      'Valor (R$)',
      'Taxas (R$)',
    ]);
    expect(rows[1]!.split('\t')).toEqual([
      '10/08/2026',
      'Compra',
      'Binance',
      'BTC',
      '0,1',
      '',
      '50.000,00',
      '0,00',
    ]);
  });
});

/** Opens Reports › IR on August 2026 with a purchase abroad above the limit. */
async function renderAppWith(setup?: () => Promise<unknown>) {
  const app = renderApp('unlocked', {}, '#/relatorios?v=ir&ano=2026&mes=2026-08');
  await screen.findByRole('grid', { name: 'Apuração mensal' });
  await buyAbroad('2026-08-10');
  await setup?.();
  // The purchase was written behind the screen's back: read the year again.
  await app.queryClient.invalidateQueries({ queryKey: ['tax'] });
}
