import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import { call } from '@/api/client';
import type { Attention } from '@/api/generated/Attention';
import type { MonthClose } from '@/api/generated/MonthClose';
import type { TxnPage } from '@/api/generated/TxnPage';
import { mockCall } from '@/api/mock';
import { renderApp } from '@/test/renderApp';

import { attentionExcerpt, attentionHref } from './AttentionCard';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

describe('To resolve', () => {
  it('gathers everything in a single list on the Dashboard, from most to least severe', async () => {
    renderApp('unlocked', {}, '#/painel');
    const card = await screen.findByRole('region', { name: 'Para resolver' }, { timeout: 15_000 });
    const data = await call<Attention>('attention.list', {});
    expect(data.items.length).toBeGreaterThan(0);
    // The list order is the severity order.
    const rank = { critical: 0, warning: 1, info: 2 } as const;
    const order = data.items.map((i) => rank[i.severity]);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    expect(data.counts.total).toBe(data.items.length);
    // No fact twice.
    expect(new Set(data.items.map((i) => i.id)).size).toBe(data.items.length);
    await within(card).findByText(data.items[0]!.title);
    // The top bar bell shows the same count.
    const bell = screen.getByRole('button', { name: /para resolver$/ });
    expect(bell.textContent).toContain(String(Math.min(data.counts.total, 99)));
  });

  it('dismissing removes the item from the list and the bell', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/painel?resolver=1');
    const card = await screen.findByRole('region', { name: 'Para resolver' }, { timeout: 15_000 });
    const before = await call<Attention>('attention.list', {});
    const target = before.items.find((i) => !i.alert_id)!;
    // Coming from the bell, the whole list shows.
    const title = await within(card).findByText(target.title);
    const row = title.closest('li')!;
    await user.click(within(row).getByRole('button', { name: 'Dispensar' }));
    await waitFor(() => expect(within(card).queryByText(target.title)).toBeNull());
    const after = await call<Attention>('attention.list', {});
    expect(after.counts.total).toBe(before.counts.total - 1);
    expect(after.items.some((i) => i.id === target.id)).toBe(false);
  });

  it('shows the next step with the rung, the why and the action', async () => {
    renderApp('unlocked', {}, '#/painel');
    const card = await screen.findByRole(
      'region',
      { name: 'Seu próximo passo' },
      { timeout: 15_000 },
    );
    expect(within(card).getAllByText('Degrau 4 de 6').length).toBeGreaterThan(0);
    expect(within(card).getByText('Montar a reserva de emergência')).toBeTruthy();
    expect(within(card).getByText(/O próximo marco é 3 meses/)).toBeTruthy();
    // The six rungs: three done, the current one and two after.
    const rungs = within(card).getAllByRole('listitem');
    expect(rungs.length).toBe(6);
    expect(within(card).getByLabelText('1. Saber para onde o dinheiro vai (feito)')).toBeTruthy();
    expect(within(card).getByLabelText('4. Montar a reserva de emergência (agora)')).toBeTruthy();
    expect(within(card).getByLabelText('6. Investir e proteger o que tem (depois)')).toBeTruthy();
    expect(within(card).getByRole('button', { name: 'Abrir' })).toBeTruthy();
  });

  it('close the month: the person checks the manual steps and can only close with everything done', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/painel');
    const close = await call<MonthClose>('attention.month_close', {});
    expect(close.steps.map((s) => s.key)).toEqual([
      'statements',
      'categories',
      'balances',
      'review',
      'summary',
    ]);
    const card = await screen.findByRole('region', { name: /^Fechar / }, { timeout: 15_000 });
    expect(within(card).getByText(`${close.done} de 5`)).toBeTruthy();
    const finish = within(card).getByRole('button', { name: 'Marcar o mês como fechado' });
    expect((finish as HTMLButtonElement).disabled).toBe(true);
    const balances = within(card).getByText('Conferir os saldos').closest('li')!;
    await user.click(within(balances).getByRole('button', { name: 'Marcar como feito' }));
    await within(card).findByText(`${close.done + 1} de 5`);
    expect(within(balances).getByRole('button', { name: 'Desmarcar' })).toBeTruthy();
    const after = await call<MonthClose>('attention.month_close', {});
    expect(after.steps.find((s) => s.key === 'balances')!.done).toBe(true);
    // A closed month disappears from the Dashboard.
    await call('attention.month_close_set', { month: close.month, step: 'closed', done: true });
    expect((await call<MonthClose>('attention.month_close', {})).closed_at).toBeTruthy();
  });

  it('summarizes the alert body and finds where to resolve', () => {
    expect(attentionExcerpt('## Fechamento\n\n**Sobrou** R$ 10 | ok')).toBe(
      'Fechamento Sobrou R$ 10 ok',
    );
    const long = attentionExcerpt('palavra '.repeat(80), 60);
    expect(long.length).toBeLessThanOrEqual(61);
    expect(long.endsWith('…')).toBe(true);
    const base = {
      id: 'todo:x',
      source: 'todo',
      kind: 'x',
      severity: 'info',
      title: '',
      body: '',
      action: null,
      alert_id: null,
      count: 1,
      date: null,
    } as const;
    expect(attentionHref({ ...base, route: '/orcamento', target: null })).toBe('/orcamento');
    expect(
      attentionHref({
        ...base,
        route: null,
        target: { screen: 'import', id: null, account_id: 'c1', month: null, date: null },
      }),
    ).toBe('/lancamentos?importar=1&conta=c1');
    expect(attentionHref({ ...base, route: null, target: null })).toBeNull();
  });
});

describe('To resolve: joint-account transactions with no owner', () => {
  it('at Basic, opens the list of those transactions, where the bulk member answers them', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/painel?resolver=1');
    await screen.findByRole('region', { name: 'Para resolver' }, { timeout: 15_000 });
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    // The basic dashboard draws its own card.
    await screen.findByText('Quanto entrou', undefined, { timeout: 15_000 });
    const card = await screen.findByRole('region', { name: 'Para resolver' });
    const ownerless = async () =>
      (await call<Attention>('attention.list', {})).items.find((i) => i.kind === 'ownerless');
    const item = (await ownerless())!;
    expect(item.title).toBe(`${item.count} lançamentos da conta conjunta sem dono definido`);
    const title = await within(card).findByText(item.title);
    await user.click(within(title.closest('li')!).getByRole('button', { name: 'Abrir' }));

    await waitFor(() => expect(window.location.hash).toContain('ownerless'));
    // Transactions filtered to them: a chip, no new control in the basic filter bar.
    const filters = await screen.findByRole(
      'search',
      { name: 'Filtros de lançamentos' },
      { timeout: 15_000 },
    );
    expect(within(filters).getByText('Sem dono definido')).toBeTruthy();
    expect(within(filters).queryByRole('checkbox', { name: 'Sem dono definido' })).toBeNull();
    const page = await call<TxnPage>('transactions.query', { ownerless: true, limit: 500 });
    expect(page.total).toBe(item.count);

    await screen.findByRole('grid', { name: 'Lançamentos' });
    await user.click(screen.getByRole('checkbox', { name: 'Selecionar todos desta página' }));
    const bar = screen.getByRole('toolbar', { name: 'Ações nos lançamentos marcados' });
    await user.click(within(bar).getByRole('button', { name: /Membro/ }));
    const menu = await screen.findByRole('dialog', { name: 'Membro dos marcados' });
    await user.click(within(menu).getByRole('button', { name: 'Ana' }));
    await waitFor(async () => expect((await ownerless())?.count ?? 0).toBeLessThan(item.count));
  });
});
