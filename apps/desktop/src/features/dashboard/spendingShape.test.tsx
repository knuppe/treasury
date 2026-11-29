import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { Dashboard } from '@/api/generated/Dashboard';
import type { SpendingShape } from '@/api/generated/SpendingShape';
import { mockCall } from '@/api/mock';
import { formatMoney } from '@/lib/format';
import { renderApp } from '@/test/renderApp';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

const money = (cents: number) => formatMoney(cents, 'BRL').replace(/\s/g, ' ');
const text = (el: HTMLElement) => (el.textContent ?? '').replace(/\s/g, ' ');

describe('Dashboard › Fixed, variable, can be cut', () => {
  it('splits the month flow expense exactly and links to the can-be-cut transactions', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/painel');
    const card = await screen.findByRole(
      'region',
      { name: 'Fixo, variável, dá para cortar' },
      { timeout: 15_000 },
    );
    const shape = (await mockCall('reports.spending_shape', {})) as SpendingShape;
    const dashboard = (await mockCall('reports.dashboard', {})) as Dashboard;
    expect(shape.fixed + shape.variable + shape.can_cut).toBe(dashboard.flow.expense);
    expect(shape.expense).toBe(dashboard.flow.expense);
    expect(shape.fixed).toBeGreaterThan(0);
    await waitFor(() => expect(text(card)).toContain(money(shape.fixed)));
    expect(text(card)).toContain(money(shape.variable));
    expect(text(card)).toContain(money(shape.can_cut));
    expect(text(card)).toContain(money(shape.expense));
    expect(within(card).getByText('Fixo')).toBeTruthy();
    expect(within(card).getByText('Variável')).toBeTruthy();
    if (shape.still_to_come) {
      expect(within(card).getByText('Ainda vem')).toBeTruthy();
      expect(text(card)).toContain(money(shape.still_to_come));
    }
    if (shape.can_cut_category_ids.length > 0) {
      await user.click(within(card).getByRole('button', { name: /Ver esses lançamentos/ }));
      await waitFor(() => expect(window.location.hash).toContain('/lancamentos'));
      expect(window.location.hash).toContain(
        `category=${encodeURIComponent(shape.can_cut_category_ids.join(','))}`,
      );
    }
  });

  it('at the Basic level: after the basic cards, in plain words', async () => {
    const { queryClient } = renderApp('unlocked', {}, '#/painel');
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const card = await screen.findByRole(
      'region',
      { name: 'Seus gastos do mês em três partes' },
      { timeout: 15_000 },
    );
    const where = screen.getByRole('region', { name: 'Para onde foi o dinheiro' });
    // Appended after the basic cards (reserve and where the money went), before the tip.
    expect(where.compareDocumentPosition(card) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const tip = screen.queryByLabelText('Dica do dia');
    if (tip)
      expect(card.compareDocumentPosition(tip) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await waitFor(() => expect(within(card).getByText('Contas fixas')).toBeTruthy());
    expect(within(card).getByText('Dia a dia')).toBeTruthy();
    expect(within(card).queryByText('Variável')).toBeNull();
    const shape = (await mockCall('reports.spending_shape', {})) as SpendingShape;
    expect(text(card)).toContain(money(shape.fixed));
    if (shape.fixed_can_cut > 0)
      expect(within(card).getByText('Assinaturas que você poderia cancelar')).toBeTruthy();
  });
});
