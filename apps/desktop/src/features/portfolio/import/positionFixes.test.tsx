import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { mockCall } from '@/api/mock';
import { renderApp } from '@/test/renderApp';

import { PORTFOLIO_UI_DEFAULTS, usePortfolioUi } from '../state';
import { fixToday, quietCanvas } from '../testing';

beforeAll(quietCanvas);
beforeEach(() => {
  fixToday();
  usePortfolioUi.setState({ ...PORTFOLIO_UI_DEFAULTS });
});
afterEach(() => {
  vi.useRealTimers();
});

/** Imports trades plus the B3 position; the mock has 100 PETR4 more at the B3 than computed. */
async function importWithPosition(basic = false) {
  const user = userEvent.setup();
  const { queryClient } = renderApp('unlocked', {}, '#/carteira?aba=operacoes');
  if (basic) {
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
  }
  await user.click(
    await screen.findByRole('button', { name: 'Importar da B3' }, { timeout: 15_000 }),
  );
  const dialog = await screen.findByRole('dialog', { name: 'Importar da B3' });
  await user.upload(within(dialog).getByLabelText('Relatórios da Área do Investidor'), [
    new File(['x'], 'negociacao-2026-10.xlsx'),
    new File(['x'], 'posicao-2026-10.xlsx'),
  ]);
  await within(dialog).findByRole('list', { name: 'Relatórios escolhidos' });
  await user.click(within(dialog).getByRole('button', { name: 'Continuar' }));
  await user.click(await within(dialog).findByRole('button', { name: 'Gerar prévia' }));
  await within(dialog).findByRole('table', { name: 'Operações da importação' });
  await user.click(within(dialog).getByRole('button', { name: /^Importar \d+ lançamento/ }));
  const fixes = await within(dialog).findByRole('region', {
    name: 'Posição que ainda não confere com a B3',
  });
  return { user, dialog, fixes };
}

describe('B3 import: from the mismatch to the fix', () => {
  it('after saving, a mismatch links to the trades and opens the filled trade dialog', async () => {
    const { user, fixes } = await importWithPosition();
    const line = within(fixes).getByText('PETR4').closest('li')!;
    const link = within(line).getByRole('link', { name: 'Ver operações deste ativo' });
    expect(link.getAttribute('href')).toMatch(/\/ativo\/[^?]+\?secao=operacoes$/);
    await user.click(within(line).getByRole('button', { name: 'Registrar o que falta' }));
    const trade = await screen.findByRole('dialog', { name: 'Registrar operação' });
    // The missing purchase, with the B3's quantity difference.
    expect(within(trade).getByDisplayValue('100')).toBeTruthy();
  });

  it('at the Basic level, in plain words', async () => {
    const { fixes } = await importWithPosition(true);
    expect(within(fixes).getAllByRole('button', { name: 'Anotar o que falta' }).length).toBe(1);
  });
});
