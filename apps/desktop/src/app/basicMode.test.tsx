/**
 * Basic mode (docs/profile.md): the Basic level reaches the screens of the daily routine. Each
 * one shows the essentials and keeps the rest one click away, in everyday words; the full level
 * stays as it always was.
 */
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { ProfileLevel } from '@/api/generated/ProfileLevel';
import { primaryTabs, type LevelTab } from '@/design/components';
import { FAMILY_TABS } from '@/screens/Familia';
import { TXN_TABS } from '@/screens/Lancamentos';
import { renderApp } from '@/test/renderApp';

import { levelChange, LEVELS } from './profile';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

/** Complexity budget of the Basic level: what a screen may put in front of the person. */
const MAX_TABS = 4;
const MAX_FIELDS = 6;

/** Tab lists that follow the level. A screen that adopts `LevelTabsList` joins the list. */
const TAB_LISTS: Record<string, readonly LevelTab[]> = {
  lancamentos: TXN_TABS,
  familia: FAMILY_TABS,
};

const fields = (el: HTMLElement) =>
  el.querySelectorAll('input, select, textarea, [role="combobox"], [role="switch"]').length;

/** Settings › Profile: pick the level the way a person does. */
async function chooseLevel(user: ReturnType<typeof userEvent.setup>, name: RegExp) {
  window.location.hash = '#/ajustes?secao=perfil';
  const levels = await screen.findByRole('radiogroup', { name: 'Nível de experiência' });
  await user.click(within(levels).getByRole('radio', { name }));
  await waitFor(async () =>
    expect(
      within(await screen.findByRole('radiogroup', { name: 'Nível de experiência' }))
        .getByRole('radio', { name })
        .getAttribute('aria-checked'),
    ).toBe('true'),
  );
}

describe('basic mode: declarations', () => {
  it.each(Object.entries(TAB_LISTS))('%s: tabs fit the budget at every level', (_, tabs) => {
    for (const level of LEVELS) {
      expect(primaryTabs(tabs, level).length, level).toBeGreaterThan(0);
    }
    expect(primaryTabs(tabs, 'iniciante').length).toBeLessThanOrEqual(MAX_TABS);
    // The full level sees every tab in the bar.
    expect(primaryTabs(tabs, 'avancado')).toHaveLength(tabs.length);
  });

  it('the wording follows the level until the person picks one by hand', () => {
    const at = (level: ProfileLevel, tone: 'simples' | 'equilibrado' | 'tecnico') => ({
      level,
      tone,
    });
    expect(levelChange(at('avancado', 'tecnico'), 'iniciante')).toEqual({
      level: 'iniciante',
      tone: 'simples',
    });
    expect(levelChange(at('iniciante', 'simples'), 'intermediario')).toEqual({
      level: 'intermediario',
      tone: 'equilibrado',
    });
    // A wording chosen by hand (not the one of the level) stays.
    expect(levelChange(at('avancado', 'simples'), 'intermediario')).toEqual({
      level: 'intermediario',
    });
  });
});

describe('basic mode: Lançamentos', () => {
  it('shows three tabs, two actions and the main filters; the rest waits under "Mais"', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=perfil');
    await chooseLevel(user, /Básico/);
    window.location.hash = '#/lancamentos';

    // Everyday words in the subtitle; the name of the screen is the same at every level.
    expect(await screen.findByText(/Tudo o que entrou e saiu das suas contas/)).toBeTruthy();
    expect(screen.getByRole('heading', { level: 1, name: /Lançamentos/ })).toBeTruthy();

    const tabs = screen.getByRole('tablist', { name: 'Seções de lançamentos' });
    expect(
      within(tabs)
        .getAllByRole('tab')
        .map((el) => el.textContent),
    ).toEqual(['Lançamentos', 'Recorrências', 'Importações']);
    await user.click(within(tabs).getByRole('button', { name: 'Mais' }));
    expect(within(tabs).getAllByRole('tab')).toHaveLength(TXN_TABS.length);
    await user.click(within(tabs).getByRole('button', { name: 'Menos' }));

    // Actions: importing and the new transaction in view; transfer and exchange one click away.
    expect(screen.getByRole('button', { name: /Novo lançamento/ })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Transferência' })).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Mais ações' }));
    expect(screen.getByRole('button', { name: 'Transferência' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Câmbio' })).toBeTruthy();

    // Filters: status, type and the others wait under "Mais filtros".
    const filters = screen.getByRole('search', { name: 'Filtros de lançamentos' });
    expect(within(filters).getByRole('button', { name: /Contas/ })).toBeTruthy();
    expect(within(filters).queryByRole('button', { name: /Status/ })).toBeNull();
    await user.click(within(filters).getByRole('button', { name: 'Mais filtros' }));
    expect(within(filters).getByRole('button', { name: /Status/ })).toBeTruthy();

    // Table: member and status start hidden.
    await screen.findByRole('columnheader', { name: /Descrição/ });
    expect(screen.queryByRole('columnheader', { name: /Status/ })).toBeNull();
    expect(screen.queryByRole('columnheader', { name: /Membro/ })).toBeNull();
  });

  it('a new transaction asks for the essentials; the rest is under "Mais opções"', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=perfil');
    await chooseLevel(user, /Básico/);
    window.location.hash = '#/lancamentos';
    await user.click(await screen.findByRole('button', { name: /Novo lançamento/ }));
    const dialog = await screen.findByRole('dialog', { name: 'Novo lançamento' });
    expect(fields(dialog)).toBeLessThanOrEqual(MAX_FIELDS);
    expect(within(dialog).getByText('Categoria')).toBeTruthy();
    expect(within(dialog).queryByText('Tags')).toBeNull();
    // Fixing a balance is not an everyday entry.
    expect(within(dialog).queryByRole('radio', { name: 'Corrigir o saldo' })).toBeNull();

    await user.click(within(dialog).getByRole('button', { name: 'Mais opções' }));
    expect(within(dialog).getByText('Tags')).toBeTruthy();
    expect(within(dialog).getByText('Quem recebeu ou pagou')).toBeTruthy();
    expect(within(dialog).getByRole('radio', { name: 'Corrigir o saldo' })).toBeTruthy();
  });
});

describe('basic mode: Contas', () => {
  it('opens with the summary in everyday words and the list; the forecast is folded', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=perfil');
    await chooseLevel(user, /Básico/);
    window.location.hash = '#/contas';

    expect(await screen.findByText('Suas contas e cartões, com o saldo de cada um.')).toBeTruthy();
    const summary = await screen.findByRole('region', { name: 'Resumo das contas' });
    expect(within(summary).getByText('A pagar nos cartões')).toBeTruthy();
    // The forecast shows only its title until the person opens it (design/level.test.tsx).
    const forecast = screen.getByRole('button', { name: 'Saldo nos próximos meses' });
    expect(forecast.getAttribute('aria-expanded')).toBe('false');
    // The list of accounts follows, without the projected balance.
    await screen.findByRole('columnheader', { name: /Saldo/ });
    expect(screen.queryByRole('columnheader', { name: /Previsto/ })).toBeNull();
  });

  it('a new account asks for name, type, bank and balance', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=perfil');
    await chooseLevel(user, /Básico/);
    window.location.hash = '#/contas';
    await user.click(await screen.findByRole('button', { name: /Nova conta/ }));
    const dialog = await screen.findByRole('dialog', { name: 'Nova conta' });
    expect(fields(dialog)).toBeLessThanOrEqual(MAX_FIELDS);
    expect(within(dialog).getByText('Banco ou corretora')).toBeTruthy();
    expect(within(dialog).queryByText('Agência')).toBeNull();
    await user.click(within(dialog).getByRole('button', { name: 'Mais opções' }));
    expect(within(dialog).getByText('Agência')).toBeTruthy();
    expect(within(dialog).getByText('Moeda')).toBeTruthy();
  });
});

describe('basic mode: Impostos, the employer card', () => {
  it('shows the sentence, two numbers and the notice; lines and details are one click away', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=perfil');
    await chooseLevel(user, /Básico/);
    window.location.hash = '#/impostos';
    const card = await screen.findByRole('region', {
      name: /O que a empresa pagou além do seu salário/,
    });
    expect(within(card).getByText(/A cada/)).toBeTruthy();
    expect(within(card).getByText('À Previdência e a outras entidades')).toBeTruthy();
    expect(within(card).getByText('Depositado no seu FGTS')).toBeTruthy();
    expect(within(card).getByRole('button', { name: 'Como calculamos e fontes' })).toBeTruthy();
    // At most three buttons in view; the lines per contribution wait behind "Ver detalhes".
    expect(within(card).getAllByRole('button').length).toBeLessThanOrEqual(3);
    expect(within(card).queryByRole('list', { name: /Linhas de/ })).toBeNull();
    await user.click(within(card).getByRole('button', { name: 'Ver detalhes' }));
    expect(within(card).getByRole('list', { name: /Linhas de/ })).toBeTruthy();

    // The questions: few fields, the CNAE, the relief and the FAP under "Mais opções".
    await user.click(within(card).getByRole('button', { name: 'Perfil do empregador' }));
    const dialog = await screen.findByRole('dialog', { name: /Empregador de/ });
    expect(fields(dialog)).toBeLessThanOrEqual(MAX_FIELDS);
    expect(within(dialog).queryByText('Código CNAE da empresa')).toBeNull();
    await user.click(within(dialog).getByRole('button', { name: 'Mais opções' }));
    expect(within(dialog).getByText('Código CNAE da empresa')).toBeTruthy();
  });
});

describe('basic mode: Calculadoras, the consórcio simulator', () => {
  it('asks for the price and the savings; the chart and the proposal numbers are one click away', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=perfil');
    await chooseLevel(user, /Básico/);
    window.location.hash = '#/calculadoras?aba=consorcio';

    await screen.findByRole('region', { name: /Consórcio, contemplado no mês/ });
    const form = screen.getByLabelText('Valor do bem').closest('section')!;
    expect(fields(form)).toBeLessThanOrEqual(MAX_FIELDS);
    expect(within(form).getByLabelText('Quanto tenho guardado hoje')).toBeTruthy();
    expect(within(form).getByRole('region', { name: 'O que a conta está supondo' })).toBeTruthy();
    expect(within(form).queryByLabelText('Taxa de administração total (%)')).toBeNull();
    // The answer in words; the chart waits.
    expect(screen.getByRole('region', { name: 'Ponto de virada' })).toBeTruthy();
    const byMonth = { name: 'Diferença conforme o mês da contemplação' };
    expect(screen.queryByRole('region', byMonth)).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Ver a conta em detalhe' }));
    // No bid and no cost of waiting: the month changes nothing, so a sentence stands in for
    // the chart (two level lines look like a broken chart).
    const detail = screen.getByRole('region', byMonth);
    expect(within(detail).getByRole('slider')).toBeTruthy();
    expect(within(detail).getByRole('note').textContent).toMatch(
      /o mês da contemplação não muda esta conta/,
    );
    expect(screen.queryByRole('img', byMonth)).toBeNull();
    await user.click(within(form).getByRole('button', { name: 'Ajustar os números' }));
    expect(within(form).getByLabelText('Taxa de administração total (%)')).toBeTruthy();
  });
});

describe('full mode stays as it was', () => {
  it('Lançamentos shows every tab, action, filter and field, with no "Mais"', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/lancamentos');
    const tabs = await screen.findByRole('tablist', { name: 'Seções de lançamentos' });
    expect(within(tabs).getAllByRole('tab')).toHaveLength(TXN_TABS.length);
    expect(within(tabs).queryByRole('button', { name: 'Mais' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Transferência' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Mais ações' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Mais filtros' })).toBeNull();
    expect(screen.getByText(/Receitas, despesas e transferências\. Filtre/)).toBeTruthy();

    await user.click(screen.getByRole('button', { name: /Novo lançamento/ }));
    const dialog = await screen.findByRole('dialog', { name: 'Novo lançamento' });
    expect(within(dialog).getByText('Tags')).toBeTruthy();
    expect(within(dialog).getByText('Favorecido')).toBeTruthy();
    expect(within(dialog).queryByRole('button', { name: 'Mais opções' })).toBeNull();
  });
});
