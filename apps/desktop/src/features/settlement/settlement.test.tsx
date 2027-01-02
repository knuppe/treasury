/**
 * 02 · Família › Acerto against the mock (docs/household-settlement.md): the three-question
 * setup (the suggested categories are only marked when the person finishes), the tab that
 * appears after it, the sentence of the month, "Registrar acerto" opening the transfer filled
 * in, the "House" toggle in Settings › Categories and the Basic level.
 */
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { Category } from '@/api/generated/Category';
import type { Settlement } from '@/api/generated/Settlement';
import type { SettlementSetup } from '@/api/generated/SettlementSetup';
import { mockCall } from '@/api/mock';
import { formatMoney, todayIso } from '@/lib/format';
import { renderApp } from '@/test/renderApp';

vi.mock('@/charts/EChart', () => ({
  EChart: ({ ariaLabel }: { ariaLabel: string }) => <div role="img" aria-label={ariaLabel} />,
}));

const month = todayIso().slice(0, 7);

async function categoryId(path: string) {
  const cats = (await mockCall('categories.list', { kind: 'expense' })) as Category[];
  return cats.find((c) => c.path === path)!.id;
}

/** Two own accounts and this month's house expenses (invented data). */
async function seedMonth() {
  const account = async (name: string, member_ids: string[]) =>
    (
      (await mockCall('accounts.create', {
        name,
        kind: 'checking',
        opening_date: '2026-01-01',
        member_ids,
      })) as AccountView
    ).id;
  const ana = await account('Conta Ana Quaresma', ['mem-ana']);
  await account('Conta Bruno Quaresma', ['mem-bruno']);
  const rent = await categoryId('Moradia › Aluguel');
  await mockCall('transactions.create', {
    account_id: ana,
    date: `${month}-02`,
    amount: -284_000,
    description: 'Aluguel Quaresma',
    category_id: rent,
  });
  return { rent };
}

async function configure() {
  const rent = await categoryId('Moradia › Aluguel');
  await mockCall('household.settlement_configure', {
    participants: ['mem-ana', 'mem-bruno'],
    mode: 'equal',
    start_month: month,
    category_ids: [rent],
  });
}

describe('02 · Família › Acerto', () => {
  it('guided setup: three questions, the suggestion confirmed at the end, then the tab', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/familia');
    const invite = await screen.findByRole(
      'region',
      { name: /Dividir as despesas da casa/ },
      { timeout: 15_000 },
    );
    // No tabs before the setup.
    expect(screen.queryByRole('tablist', { name: 'Seções da família' })).toBeNull();
    await user.click(within(invite).getByRole('button', { name: 'Configurar o acerto' }));

    const dialog = await screen.findByRole('dialog', { name: 'Acerto da casa' });
    within(dialog).getByText('Passo 1 de 3');
    expect(within(dialog).getByRole('checkbox', { name: 'Ana' })).toHaveProperty('checked', true);
    expect(within(dialog).getByRole('checkbox', { name: 'Bruno' })).toHaveProperty('checked', true);
    await user.click(within(dialog).getByRole('button', { name: 'Continuar' }));

    within(dialog).getByText('Passo 2 de 3');
    expect(within(dialog).getByRole('radio', { name: 'Metade para cada' })).toBeTruthy();
    // Typed percentages must add up to 100 before going on.
    await user.click(within(dialog).getByRole('radio', { name: 'Porcentagens que eu escolher' }));
    await user.type(within(dialog).getByLabelText('Parte de Ana (%)'), '60');
    await user.type(within(dialog).getByLabelText('Parte de Bruno (%)'), '30');
    expect(within(dialog).getByRole('button', { name: 'Continuar' })).toHaveProperty(
      'disabled',
      true,
    );
    await user.click(within(dialog).getByRole('radio', { name: 'Metade para cada' }));
    await user.click(within(dialog).getByRole('button', { name: 'Continuar' }));

    within(dialog).getByText('Passo 3 de 3');
    const rent = within(dialog).getByRole('checkbox', { name: 'Moradia › Aluguel' });
    expect(rent).toHaveProperty('checked', true);
    expect(
      within(dialog).getByRole('checkbox', { name: 'Alimentação › Restaurantes' }),
    ).toHaveProperty('checked', false);
    // Suggested, not marked: nothing changes before "Concluir".
    let setup = (await mockCall('household.settlement_setup', {})) as SettlementSetup;
    expect(setup.shared_category_ids).toEqual([]);
    await user.click(within(dialog).getByRole('checkbox', { name: 'Alimentação › Mercado' }));
    await user.click(within(dialog).getByRole('button', { name: 'Concluir' }));

    const tabs = await screen.findByRole('tablist', { name: 'Seções da família' });
    expect(
      within(tabs)
        .getAllByRole('tab')
        .map((el) => el.textContent),
    ).toEqual(['Membros e renda', 'Acerto']);
    setup = (await mockCall('household.settlement_setup', {})) as SettlementSetup;
    expect(setup.config?.mode).toBe('equal');
    expect(setup.shared_category_ids).toContain(await categoryId('Moradia › Aluguel'));
    expect(setup.shared_category_ids).not.toContain(await categoryId('Alimentação › Mercado'));
  });

  it("says who paid, each one's share and who owes whom; records the settlement", async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/familia?aba=acerto');
    await screen.findByRole('heading', { level: 1, name: /Família/ }, { timeout: 15_000 });
    await seedMonth();
    await configure();
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const s = (await mockCall('household.settlement', { month })) as Settlement;
    const ana = s.members.find((m) => m.member_id === 'mem-ana')!;
    const debt = s.debts[0]!;
    expect(debt.to_member_id).toBe('mem-ana');
    const money = (c: number) => formatMoney(c, 'BRL');
    expect(
      await screen.findByText(
        `Ana pagou ${money(ana.paid)} das despesas da casa, a parte dela era ${money(ana.share)}. Bruno deve ${money(debt.amount)} a Ana.`,
      ),
    ).toBeTruthy();
    const entries = screen.getByRole('grid', { name: 'O que entrou no acerto' });
    expect(within(entries).getByText('Aluguel Quaresma')).toBeTruthy();

    // Record: the transfer dialog, from Bruno's account to Ana's, with the amount.
    await user.click(screen.getByRole('button', { name: 'Registrar acerto' }));
    const dialog = await screen.findByRole('dialog', { name: 'Novo lançamento' });
    const accounts = (await mockCall('accounts.list', {})) as AccountView[];
    const open = s.accumulated_debts[0]!;
    const accName = (id: string | null) => accounts.find((a) => a.id === id)!.name;
    await waitFor(() => expect(dialog.textContent).toContain(accName(open.to_account_id)));
    expect(dialog.textContent).toContain(accName(open.from_account_id));
    expect(within(dialog).getByDisplayValue('Acerto da casa')).toBeTruthy();
  });

  it('sorts what entered by a column and shows the month split as a ratio', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/familia?aba=acerto');
    await screen.findByRole('heading', { level: 1, name: /Família/ }, { timeout: 15_000 });
    const { rent } = await seedMonth();
    const bruno = (
      (await mockCall('accounts.create', {
        name: 'Conta Bruno Extra',
        kind: 'checking',
        opening_date: '2026-01-01',
        member_ids: ['mem-bruno'],
      })) as AccountView
    ).id;
    await mockCall('transactions.create', {
      account_id: bruno,
      date: `${month}-05`,
      amount: -12_000,
      description: 'Conserto do chuveiro',
      category_id: rent,
    });
    await configure();
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const entries = await screen.findByRole('grid', { name: 'O que entrou no acerto' });
    expect(within(entries).getAllByText('50/50')).toHaveLength(2);
    const firstRow = () => within(entries).getAllByRole('row')[1]!;
    await user.click(within(entries).getByRole('button', { name: /^Valor/ }));
    await waitFor(() =>
      expect(within(firstRow()).queryByText('Conserto do chuveiro')).toBeTruthy(),
    );
    await user.click(within(entries).getByRole('button', { name: /^Valor/ }));
    await waitFor(() => expect(within(firstRow()).queryByText('Aluguel Quaresma')).toBeTruthy());
  });

  it('chooses by hand whose one expense is: all of one person or typed amounts', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/familia?aba=acerto');
    await screen.findByRole('heading', { level: 1, name: /Família/ }, { timeout: 15_000 });
    await seedMonth();
    await configure();
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const money = (c: number) => formatMoney(c, 'BRL');
    const entries = await screen.findByRole('grid', { name: 'O que entrou no acerto' });
    expect(within(entries).getByText('50/50')).toBeTruthy();

    // All of it is Bruno's: Ana paid it, so Bruno owes her the whole rent.
    await user.click(
      within(entries).getByRole('button', { name: 'Mudar a divisão de Aluguel Quaresma' }),
    );
    let dialog = await screen.findByRole('dialog', { name: 'Divisão desta despesa' });
    await user.click(within(dialog).getByRole('radio', { name: 'Tudo de uma pessoa' }));
    await user.click(within(dialog).getByRole('button', { name: 'Salvar' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(await within(entries).findByText('Tudo de Bruno')).toBeTruthy();
    expect(
      await screen.findByText(
        `Ana pagou ${money(284_000)} das despesas da casa, a parte dela era ${money(0)}. Bruno deve ${money(284_000)} a Ana.`,
      ),
    ).toBeTruthy();
    expect(
      screen.getByText(
        `${money(284_000)} das despesas da casa têm a divisão escolhida à mão (coluna Divisão); os outros ${money(0)} seguem a divisão 50/50.`,
      ),
    ).toBeTruthy();
    expect(
      screen.getByText(
        `Bruno: pagou ${money(0)}, parte de ${money(284_000)} (50% de ${money(0)} na divisão de sempre + ${money(284_000)} escolhidos à mão)`,
      ),
    ).toBeTruthy();
    expect(
      screen.getByText(
        `Ana: pagou ${money(284_000)}, parte de ${money(0)} (50% de ${money(0)} na divisão de sempre)`,
      ),
    ).toBeTruthy();

    // Typed amounts: saving waits until they add up to the expense.
    await user.click(
      within(entries).getByRole('button', { name: 'Mudar a divisão de Aluguel Quaresma' }),
    );
    dialog = await screen.findByRole('dialog', { name: 'Divisão desta despesa' });
    await user.click(within(dialog).getByRole('radio', { name: 'Valores que eu escolher' }));
    const anaPart = within(dialog).getByLabelText('Parte de Ana');
    const brunoPart = within(dialog).getByLabelText('Parte de Bruno');
    await user.clear(anaPart);
    await user.clear(brunoPart);
    await user.type(anaPart, '840');
    await user.type(brunoPart, '200');
    expect(within(dialog).getByRole('button', { name: 'Salvar' })).toHaveProperty('disabled', true);
    await user.type(brunoPart, '0');
    await user.click(within(dialog).getByRole('button', { name: 'Salvar' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const s = (await mockCall('household.settlement', { month })) as Settlement;
    expect(s.members.map((m) => m.share)).toEqual([84_000, 200_000]);
    expect(
      await within(entries).findByText(`Ana ${money(84_000)} · Bruno ${money(200_000)}`),
    ).toBeTruthy();
  });

  it('marks a transfer between them as "not a settlement"', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/familia?aba=acerto');
    await screen.findByRole('heading', { level: 1, name: /Família/ }, { timeout: 15_000 });
    await seedMonth();
    await configure();
    const accounts = (await mockCall('accounts.list', {})) as AccountView[];
    const id = (n: string) => accounts.find((a) => a.name === n)!.id;
    await mockCall('transactions.create_transfer', {
      from_account_id: id('Conta Bruno Quaresma'),
      to_account_id: id('Conta Ana Quaresma'),
      date: `${month}-03`,
      amount: 5_000,
    });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const card = await screen.findByRole('region', { name: 'Transferências entre vocês' });
    await user.click(within(card).getByRole('button', { name: 'Não é acerto' }));
    expect(await within(card).findByText('Não conta')).toBeTruthy();
    const s = (await mockCall('household.settlement', { month })) as Settlement;
    expect(s.transfers[0]!.counted).toBe(false);
  });

  it('at Basic: the tabs stay in the bar and the balance speaks plainly', async () => {
    const { queryClient } = renderApp('unlocked', {}, '#/familia?aba=acerto');
    await screen.findByRole('heading', { level: 1, name: /Família/ }, { timeout: 15_000 });
    await configure();
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const tabs = await screen.findByRole('tablist', { name: 'Seções da família' });
    expect(within(tabs).getAllByRole('tab')).toHaveLength(2);
    expect(within(tabs).queryByRole('button', { name: 'Mais' })).toBeNull();
    expect(await screen.findByText(/^Quanto falta acertar desde/)).toBeTruthy();
  });

  it('Settings › Categories: the "House" toggle once the settlement exists', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/ajustes?secao=categorias');
    await screen.findByRole('tree', undefined, { timeout: 15_000 });
    expect(screen.queryByRole('button', { name: 'Moradia é despesa da casa' })).toBeNull();
    await configure();
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const toggle = await screen.findByRole('button', { name: 'Moradia é despesa da casa' });
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    await user.click(toggle);
    await waitFor(async () =>
      expect(
        ((await mockCall('categories.get', { id: await categoryId('Moradia') })) as Category)
          .shared,
      ).toBe(true),
    );
  });
});
