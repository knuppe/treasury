import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Trade } from '@/api/generated/Trade';
import type { TradeCsvDetect } from '@/api/generated/TradeCsvDetect';
import type { TradeCsvPreview } from '@/api/generated/TradeCsvPreview';
import { mockCall, resetMock } from '@/api/mock';
import { useImportHub } from '@/features/import/importHub';
import { renderApp } from '@/test/renderApp';

import { PORTFOLIO_UI_DEFAULTS, usePortfolioUi } from '../state';
import { fixToday, quietCanvas } from '../testing';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

beforeAll(quietCanvas);
beforeEach(() => {
  fixToday();
  usePortfolioUi.setState({ ...PORTFOLIO_UI_DEFAULTS });
});
afterEach(() => {
  vi.useRealTimers();
});

/** A made-up order history: a pair column, the unit beside the numbers, a deposit row. */
const ORDERS = [
  'Date(UTC),Pair,Side,Price,Executed,Amount,Fee',
  '2026-09-01 10:00:00,ADABRL,BUY,4.00,100ADA,400BRL,0.1ADA',
  '2026-09-02 11:00:00,ADABRL,SELL,5.00,40ADA,200BRL,0.20BRL',
  '2026-09-03 09:00:00,ADA,DEPOSIT,,10ADA,,',
].join('\n');

const b64 = (text: string) => btoa(unescape(encodeURIComponent(text)));

const trades = async () => (await mockCall('portfolio.list_trades', { limit: 5000 })) as Trade[];

async function openFromHub(user: ReturnType<typeof userEvent.setup>) {
  act(() => useImportHub.getState().setOpen(false));
  renderApp('unlocked', {}, '#/lancamentos');
  await screen.findByRole('heading', { level: 1, name: /Lançamentos/ });
  act(() => useImportHub.getState().setOpen(true));
  const hub = await screen.findByRole('dialog', { name: 'Importar arquivos' });
  await user.upload(within(hub).getByTestId<HTMLInputElement>('universal-import-input'), [
    new File([ORDERS], 'historico-de-ordens.csv', { type: 'text/csv' }),
  ]);
  const group = await within(hub).findByRole('region', {
    name: 'Operações de investimento (CSV)',
  });
  await user.click(within(group).getByRole('button', { name: 'Importar operações' }));
  return screen.findByRole('dialog', { name: 'Importar operações de um CSV' });
}

describe('trades CSV import', () => {
  it('recognizes the file in the import window, shows the columns and the preview, writes and undoes', async () => {
    const user = userEvent.setup();
    const dialog = await openFromHub(user);
    const before = (await trades()).length;

    // The file chosen in the window is already here.
    expect(within(dialog).getByText('historico-de-ordens.csv')).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Ler arquivo' }));

    // Columns recognized by the header, to confirm.
    expect(
      await within(dialog).findByText(/3 linhas\. As colunas foram reconhecidas/),
    ).toBeTruthy();
    expect(within(dialog).getByRole('combobox', { name: 'Data' }).textContent).toContain(
      'Date(UTC)',
    );
    expect(
      within(dialog).getByRole('combobox', { name: 'Par (ativo e moeda juntos)' }).textContent,
    ).toContain('Pair');
    expect(within(dialog).getByRole('combobox', { name: 'Quantidade' }).textContent).toContain(
      'Executed',
    );
    expect(within(dialog).getByRole('combobox', { name: 'Valor total' }).textContent).toContain(
      'Amount',
    );
    const crypto = within(dialog).getByRole('switch', { name: /corretora de cripto/ });
    expect(crypto.getAttribute('aria-checked')).toBe('true');
    await user.click(within(dialog).getByRole('button', { name: 'Ver prévia' }));

    // Preview: two rows to write, the deposit left out with the reason.
    const table = await within(dialog).findByRole('table', { name: 'Operações do arquivo' });
    expect(within(table).getAllByText('Nova')).toHaveLength(2);
    expect(within(table).getByText('De fora')).toBeTruthy();
    expect(within(table).getByText(/operação de transferência/)).toBeTruthy();
    expect(within(table).getAllByText('cadastra o ativo')).toHaveLength(1);
    expect(within(dialog).getByText('2 para gravar, 0 já registradas, 1 de fora')).toBeTruthy();
    // The row left out cannot be checked.
    const deposit = within(table).getByRole('checkbox', { name: 'Gravar a linha 4' });
    expect(deposit.hasAttribute('disabled')).toBe(true);
    const filters = within(dialog).getByRole('group', { name: 'Filtrar as linhas' });
    await user.click(within(filters).getByRole('button', { name: /De fora 1/ }));
    expect(within(table).getAllByRole('row')).toHaveLength(2);
    await user.click(within(filters).getByRole('button', { name: /Todas/ }));

    await user.click(within(dialog).getByRole('button', { name: 'Gravar 2 operações' }));
    expect(await within(dialog).findByText(/2 operações gravadas em /)).toBeTruthy();
    const after = await trades();
    expect(after.length).toBe(before + 2);
    const ada = after.filter((t) => t.ticker === 'ADA');
    // The fee charged in the coin came out of the quantity bought.
    expect(Object.fromEntries(ada.map((t) => [t.side, Number(t.quantity)] as const))).toEqual({
      buy: 99.9,
      sell: 40,
    });

    await user.click(within(dialog).getByRole('button', { name: 'Desfazer importação' }));
    await waitFor(async () => expect((await trades()).length).toBe(before));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Importar operações de um CSV' })).toBeNull(),
    );
  });
});

describe('trades CSV mock', () => {
  beforeEach(() => resetMock('unlocked'));

  it('remembers the mapping of the account and sees a second import as recorded', async () => {
    const accounts = (await mockCall('accounts.list', {})) as { id: string; kind: string }[];
    const account_id = accounts.find((a) => a.kind === 'brokerage')!.id;
    const file = { filename: 'historico-de-ordens.csv', content_base64: b64(ORDERS) };
    const first = (await mockCall('trade_csv.detect', { file, account_id })) as TradeCsvDetect;
    expect([first.confidence, first.remembered, first.looks_like_trades]).toEqual([
      'high',
      false,
      true,
    ]);
    await mockCall('trade_csv.commit', { file, account_id, mapping: first.mapping });
    const again = (await mockCall('trade_csv.detect', { file, account_id })) as TradeCsvDetect;
    expect(again.remembered).toBe(true);
    expect(again.mapping.pair_column).toBe(first.mapping.pair_column);
    const preview = (await mockCall('trade_csv.preview', {
      file,
      account_id,
      mapping: again.mapping,
    })) as TradeCsvPreview;
    expect(preview.counts).toMatchObject({ new: 0, duplicate: 2, left_out: 1 });
  });

  it('a pair quoted in another crypto is a swap that waits for a quote', async () => {
    const accounts = (await mockCall('accounts.list', {})) as { id: string; kind: string }[];
    const account_id = accounts.find((a) => a.kind === 'brokerage')!.id;
    const file = {
      filename: 'pares.csv',
      content_base64: b64(
        'Date,Pair,Side,Executed,Amount\n2026-09-05,ADA/XLM,buy,10,50\n2026-09-06,PETR4,buy,10,385\n',
      ),
    };
    const d = (await mockCall('trade_csv.detect', { file, account_id })) as TradeCsvDetect;
    const p = (await mockCall('trade_csv.preview', {
      file,
      account_id,
      mapping: d.mapping,
    })) as TradeCsvPreview;
    expect(p.rows[0]).toMatchObject({ action: 'swap', status: 'left_out', asset: 'XLM' });
    expect(p.rows[0]!.reason).toMatch(/sem cotação recente/);
    expect(p.warnings).toHaveLength(1);
  });
});
