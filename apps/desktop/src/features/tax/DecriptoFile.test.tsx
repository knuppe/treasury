/**
 * The DeCripto file in the Receita's layout against the mock: the records of a month at an
 * exchange abroad and in an own wallet, what stays out until the account data is recorded, and
 * the dialog of the month's card (account data, the file and saving it).
 */
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { DecriptoFileSaved } from '@/api/generated/DecriptoFileSaved';
import type { DecriptoFiles } from '@/api/generated/DecriptoFiles';
import type { DecriptoProvider } from '@/api/generated/DecriptoProvider';
import { mockCall } from '@/api/mock';
import { quantityField } from '@/api/mock/decriptoFile';
import { fixToday } from '@/features/portfolio/testing';
import { renderApp } from '@/test/renderApp';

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

const files = async (month: string) =>
  (await mockCall('tax.decripto_file', { month })) as DecriptoFiles;

describe('DeCripto file with the mock', () => {
  it('writes the records of each layout once the account data is recorded', async () => {
    renderApp('unlocked', {}, '#/relatorios?v=ir');
    await screen.findByRole('grid', { name: 'Apuração mensal' });
    await buyAbroad('2026-08-10');

    // Without the exchange's address and country the operation stays out, with the reason.
    const before = await files('2026-08');
    expect(before.layout_version).toBe('1.01');
    expect(before.files).toEqual([]);
    expect(before.skipped).toMatchObject([
      { date: '2026-08-10', account: 'Binance', asset: 'BTC', reason: 'provider_data' },
    ]);
    expect(before.skipped[0]!.reason_label).toMatch(/país da corretora no exterior/);

    // The name comes from the account; the address and the country are recorded.
    const providers = (await mockCall('tax.set_decripto_provider', {
      account_id: 'acc-binance',
      url: 'https://exchange.example',
      country: 'ky',
    })) as DecriptoProvider[];
    expect(providers.find((p) => p.account_id === 'acc-binance')).toMatchObject({
      place: 'abroad',
      name: 'Binance',
      url: 'https://exchange.example',
      country: 'KY',
      ready: true,
    });
    await expect(
      mockCall('tax.set_decripto_provider', { account_id: 'acc-binance', country: 'Cayman' }),
    ).rejects.toThrow(/duas letras/);

    // Section 5 of the manual: record 0110, fields separated by "|", line ended by CR LF.
    const abroad = await files('2026-08');
    expect(abroad.skipped).toEqual([]);
    expect(abroad.files).toEqual([
      {
        layout: 'provider_abroad',
        file_name: 'decripto-2026-08-prestadora-exterior.txt',
        content: '0110|10082026|I|50000,00||BTC|0,10|Binance|https://exchange.example|KY\r\n',
        lines: 1,
      },
    ]);

    // In an own wallet the record needs the other party: a decentralized platform.
    await mockCall('tax.set_crypto_custody', { account_id: 'acc-binance', place: 'self_custody' });
    expect((await files('2026-08')).skipped).toMatchObject([{ reason: 'counterparty' }]);
    await mockCall('tax.set_decripto_provider', {
      account_id: 'acc-binance',
      platform: 'Troca Livre DEX',
    });
    expect((await files('2026-08')).files).toEqual([
      {
        layout: 'no_provider',
        file_name: 'decripto-2026-08-sem-prestadora.txt',
        content: '0110|10082026|I|50000,00||BTC|0,10|8|BR||||Troca Livre DEX\r\n',
        lines: 1,
      },
    ]);

    // Saving answers with the path and the size; the layout only exists from July 2026.
    const saved = (await mockCall('tax.save_decripto_file', {
      month: '2026-08',
      layout: 'no_provider',
      path: '/tmp/decripto.txt',
    })) as DecriptoFileSaved;
    expect(saved).toEqual({ path: '/tmp/decripto.txt', bytes: 60, lines: 1 });
    await expect(
      mockCall('tax.save_decripto_file', {
        month: '2026-08',
        layout: 'provider_abroad',
        path: '/tmp/decripto.txt',
      }),
    ).rejects.toThrow(/não há operações/);
    await expect(files('2026-04')).rejects.toThrow(/julho de 2026/);
  });

  it('formats quantities with a comma and two to ten decimals', () => {
    expect(quantityField('0.1')).toBe('0,10');
    expect(quantityField('7000')).toBe('7000,00');
    expect(quantityField('90503.5498632')).toBe('90503,5498632');
    expect(() => quantityField('0')).toThrow();
  });

  it('opens from the card, keeps the account data and saves the file', async () => {
    const user = userEvent.setup();
    const app = renderApp('unlocked', {}, '#/relatorios?v=ir&ano=2026&mes=2026-08');
    await screen.findByRole('grid', { name: 'Apuração mensal' });
    await buyAbroad('2026-08-10');
    await app.queryClient.invalidateQueries({ queryKey: ['tax'] });
    const detail = await screen.findByRole('region', { name: 'Apuração de agosto de 2026' });
    await user.click(await within(detail).findByRole('button', { name: 'Arquivo da Receita' }));

    const dialog = await screen.findByRole('dialog', {
      name: 'Arquivo da DeCripto de agosto de 2026',
    });
    // The layout version, that the app does not validate it, and that it is plain text.
    expect(within(dialog).getByText(/segue o leiaute 1\.01 do manual da Receita/)).toBeTruthy();
    expect(
      within(dialog).getByText(/não valida o arquivo no sistema Coleta Nacional/),
    ).toBeTruthy();
    expect(within(dialog).getByText(/sem criptografia/)).toBeTruthy();
    // Nothing can be written yet: the operation is listed with the reason.
    expect(
      await within(dialog).findByText(/Nenhuma operação do mês pôde ser escrita/),
    ).toBeTruthy();
    const out = within(dialog).getByRole('grid', { name: 'Operações fora do arquivo' });
    expect(within(out).getByText(/faltam o nome, o endereço na internet ou o país/)).toBeTruthy();

    // The account data: name from the account, address and country typed.
    const form = within(dialog).getByRole('form', { name: 'Dados de Binance para a DeCripto' });
    expect(within(form).getByText('faltam dados')).toBeTruthy();
    expect(within(form).getByLabelText<HTMLInputElement>('Nome da corretora').value).toBe(
      'Binance',
    );
    await user.type(
      within(form).getByLabelText('Endereço na internet'),
      'https://exchange.example',
    );
    await user.type(within(form).getByLabelText('País'), 'ky');
    await user.click(within(form).getByRole('button', { name: 'Salvar dados' }));

    // The file is ready: one record, and saving it says where it went.
    expect(await within(dialog).findByText('Operações em corretora no exterior')).toBeTruthy();
    expect(
      within(dialog).getByText('decripto-2026-08-prestadora-exterior.txt · 1 registro'),
    ).toBeTruthy();
    await waitFor(() =>
      expect(within(dialog).queryByRole('grid', { name: 'Operações fora do arquivo' })).toBeNull(),
    );
    await user.click(
      within(dialog).getByRole('button', {
        name: 'Salvar decripto-2026-08-prestadora-exterior.txt',
      }),
    );
    expect(await screen.findByText('Arquivo salvo sem criptografia')).toBeTruthy();
    expect(screen.getByText('~/Documents/decripto-2026-08-prestadora-exterior.txt')).toBeTruthy();
  });

  it('hides the file for a month before the DeCripto layout', async () => {
    const app = renderApp('unlocked', {}, '#/relatorios?v=ir&ano=2026&mes=2026-04');
    await screen.findByRole('grid', { name: 'Apuração mensal' });
    await app.queryClient.invalidateQueries({ queryKey: ['tax'] });
    const detail = await screen.findByRole('region', { name: 'Apuração de abril de 2026' });
    expect(
      await within(detail).findByText('DeCripto: cripto fora de corretora brasileira'),
    ).toBeTruthy();
    expect(within(detail).queryByRole('button', { name: 'Arquivo da Receita' })).toBeNull();
  });
});
