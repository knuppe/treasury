/**
 * Crypto operations (docs/brazil/crypto.md) against the mock: the swap, transfer and received
 * quantity commands write linked rows, the trade list names the operation, and the dialog on
 * the asset page records a received quantity at the day's quote.
 */
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Asset } from '@/api/generated/Asset';
import type { CryptoValue } from '@/api/generated/CryptoValue';
import type { IncomeEvent } from '@/api/generated/IncomeEvent';
import type { Trade } from '@/api/generated/Trade';
import { mockCall } from '@/api/mock';
import { renderApp } from '@/test/renderApp';

import { PORTFOLIO_UI_DEFAULTS, usePortfolioUi } from './state';
import { fixToday, quietCanvas } from './testing';

beforeAll(quietCanvas);
beforeEach(() => {
  fixToday(); // 14/10/2026
  usePortfolioUi.setState({ ...PORTFOLIO_UI_DEFAULTS });
});
afterEach(() => {
  vi.useRealTimers();
});

const trades = async (assetId: string) =>
  (await mockCall('portfolio.list_trades', { asset_id: assetId })) as Trade[];

describe('crypto operations in the mock', () => {
  it('a swap writes a sale and a purchase tied together, and deleting one takes the other', async () => {
    renderApp('unlocked');
    const eth = (await mockCall('assets.create', {
      ticker: 'ETH',
      name: 'Ethereum',
      class: 'crypto',
    })) as Asset;
    const before = (await trades('ast-btc')).length;
    const sell = (await mockCall('portfolio.swap', {
      account_id: 'acc-binance',
      date: '2026-10-01',
      from_asset_id: 'ast-btc',
      from_quantity: '0.01',
      to_asset_id: eth.id,
      to_quantity: '0.2',
      value: 300_000,
    })) as Trade;
    expect(sell).toMatchObject({ side: 'sell', kind: 'swap', counterpart: 'ETH', cash_amount: 0 });
    const [buy] = await trades(eth.id);
    expect(buy).toMatchObject({ side: 'buy', kind: 'swap', counterpart: 'BTC' });
    expect(buy?.link_id).toBe(sell.link_id);
    // A leg is not edited alone.
    await expect(
      mockCall('portfolio.update_trade', { id: sell.id, quantity: '0.02' }),
    ).rejects.toBeTruthy();
    await mockCall('portfolio.delete_trade', { id: buy!.id });
    expect(await trades(eth.id)).toHaveLength(0);
    expect(await trades('ast-btc')).toHaveLength(before);
  });

  it('a transfer moves the quantity between accounts and is not a sale', async () => {
    renderApp('unlocked');
    const out = (await mockCall('portfolio.transfer', {
      asset_id: 'ast-btc',
      from_account_id: 'acc-binance',
      to_account_id: 'acc-avenue',
      date: '2026-10-01',
      quantity: '0.01',
      received_quantity: '0.0099',
    })) as Trade;
    expect(out).toMatchObject({ side: 'sell', kind: 'transfer', counterpart: 'Avenue (EUA)' });
    const rows = (await trades('ast-btc')).filter((t) => t.link_id === out.link_id);
    expect(
      rows.map((t) => `${t.side} ${t.account_id} ${t.quantity}`).sort((a, b) => a.localeCompare(b)),
    ).toEqual(['buy acc-avenue 0.0099', 'sell acc-binance 0.01']);
    await expect(
      mockCall('portfolio.transfer', {
        asset_id: 'ast-btc',
        from_account_id: 'acc-binance',
        to_account_id: 'acc-binance',
        date: '2026-10-01',
        quantity: '0.01',
      }),
    ).rejects.toMatchObject({ message: 'a transferência precisa de duas contas diferentes' });
  });
});

describe('crypto in the sample', () => {
  it('has a transfer from the exchange to the own wallet that carries the cost and is no sale', async () => {
    renderApp('unlocked');
    const legs = (await trades('ast-btc')).filter((t) => t.kind === 'transfer');
    expect(
      legs
        .map((t) => `${t.side} ${t.account_id} ${t.counterpart}`)
        .sort((a, b) => a.localeCompare(b)),
    ).toEqual(['buy acc-wallet Binance', 'sell acc-binance Carteira própria']);
    const [into, out] = [legs.find((t) => t.side === 'buy')!, legs.find((t) => t.side === 'sell')!];
    expect(into.link_id).toBe(out.link_id);
    // The network keeps a little: less arrives, and the cost that left arrives whole.
    expect(Number(into.quantity)).toBeLessThan(Number(out.quantity));
    expect(into.gross).toBe(out.gross);
    expect([into.cash_amount, out.cash_amount]).toEqual([0, 0]);
    // Not a sale: the sales book of the year has only the real sale of April.
    const sales = (await mockCall('portfolio.sales', {
      asset_id: 'ast-btc',
    })) as { rows: { date: string }[] };
    expect(sales.rows.map((r) => r.date)).not.toContain(out.date);
    // The wallet holds what arrived.
    const wallet = (await mockCall('portfolio.summary', { account_ids: ['acc-wallet'] })) as {
      positions: { asset: { ticker: string | null }; quantity: string }[];
    };
    expect(wallet.positions.map((p) => `${p.asset.ticker} ${p.quantity}`)).toEqual(['BTC 0.0099']);
  });
});

describe('Assets › crypto operation dialog', () => {
  it('records a staking yield at the quote of the day and lists it by its kind', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ativos?ativo=ast-btc&dialogo=cripto');
    const dialog = await screen.findByRole('dialog', { name: 'Operação de cripto' });
    await user.click(within(dialog).getByRole('radio', { name: 'Recebimento' }));
    await user.type(within(dialog).getByLabelText('Quantidade recebida'), '0,001');
    // The hint shows the value the app will use when the field is left blank.
    const quote = (await mockCall('portfolio.crypto_value', {
      asset_id: 'ast-btc',
      quantity: '0.001',
      date: '2026-10-14',
    })) as CryptoValue;
    expect(quote.value).toBeGreaterThan(0);
    expect(await within(dialog).findByText(/Em branco, vale a cotação de/)).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Registrar recebimento' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Operação de cripto' })).toBeNull(),
    );

    // The dialog starts at the account where this crypto last moved: in the sample, the
    // family's own wallet, which received part of the bitcoin from the exchange.
    const row = (await trades('ast-btc')).find((t) => t.kind === 'staking');
    expect(row).toMatchObject({ side: 'buy', quantity: '0.001', account_id: 'acc-wallet' });
    const incomes = (await mockCall('portfolio.list_income', {
      asset_id: 'ast-btc',
    })) as IncomeEvent[];
    expect(incomes).toHaveLength(1);
    // The record says what the quantity was; the interface names it without asking for trades.
    expect(incomes[0]).toMatchObject({ source: 'reward', id: row?.link_id, reward: 'staking' });

    await user.click(await screen.findByRole('tab', { name: 'Operações' }));
    const grid = await screen.findByRole('grid', { name: 'Operações' });
    expect(await within(grid).findByText('Staking')).toBeTruthy();
  });

  it('names the income of a received quantity by what it was', async () => {
    const user = userEvent.setup();
    // The sample has the yield the exchange pays on the stablecoin, in December and January.
    renderApp('unlocked', {}, '#/carteira?aba=proventos');
    await user.click(await screen.findByRole('radio', { name: 'Lançamentos' }));
    const grid = await screen.findByRole('grid', { name: 'Proventos' });
    await waitFor(() => expect(within(grid).getAllByText('Rendimento de staking')).toHaveLength(2));
    expect(within(grid).queryByText('Outros proventos')).toBeNull();
    // An income typed by hand as "other" keeps its name, and has no kind of received quantity.
    const all = (await mockCall('portfolio.list_income', {})) as IncomeEvent[];
    expect(all.filter((i) => i.reward).map((i) => i.reward)).toEqual(['staking', 'staking']);
    expect(all.some((i) => i.kind !== 'other' && i.reward)).toBe(false);
  });

  it('editing a swap of a dollar-quoted crypto keeps the fee, which is typed in reais', async () => {
    const user = userEvent.setup();
    const swap = async () =>
      (await trades('ast-btc')).find((t) => t.kind === 'swap' && t.date === '2026-10-01')!;
    renderApp('unlocked', {}, '#/ativos?ativo=ast-btc');
    await screen.findByRole('tab', { name: 'Operações' });
    // 0.01 BTC for 600 USDC, worth R$ 3,000, with a fee of R$ 50.
    const first = (await mockCall('portfolio.swap', {
      account_id: 'acc-binance',
      date: '2026-10-01',
      from_asset_id: 'ast-btc',
      from_quantity: '0.01',
      to_asset_id: 'ast-usdc',
      to_quantity: '600',
      value: 300_000,
      fees: 5_000,
    })) as Trade;
    // The row keeps the fee in the asset's currency: dollars, at the day's rate.
    const rate = Number(first.fx_rate);
    expect(rate).toBeGreaterThan(1);
    expect(first.fees).toBe(Math.round(5_000 / rate));

    const save = async () => {
      await user.click(await screen.findByRole('tab', { name: 'Operações' }));
      const grid = await screen.findByRole('grid', { name: 'Operações' });
      await user.click(
        await within(grid).findByRole('button', { name: 'Editar operação de 01/10/2026' }),
      );
      const dialog = await screen.findByRole('dialog', { name: 'Operação de cripto' });
      // The field shows reais again, not the dollars of the row (R$ 50, give or take the cent
      // lost when the fee was stored in dollars).
      const fee = within(dialog).getByLabelText<HTMLInputElement>('Taxa paga em dinheiro');
      const shown = Number(fee.value.replace(/[^0-9,]/g, '').replace(',', '.'));
      expect(Math.abs(shown - 50)).toBeLessThanOrEqual(0.03);
      await user.click(within(dialog).getByRole('button', { name: 'Salvar alterações' }));
      await waitFor(() =>
        expect(screen.queryByRole('dialog', { name: 'Operação de cripto' })).toBeNull(),
      );
    };
    // Two saves in a row: the fee does not shrink by the exchange rate each time.
    await save();
    expect((await swap()).fees).toBe(first.fees);
    await save();
    expect((await swap()).fees).toBe(first.fees);
  });
});
