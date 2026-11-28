/**
 * Experience level in the design components: tabs, folds, table columns and cards show what the
 * level asks for and keep the rest one click away, in place.
 */
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { beforeEach, describe, expect, it } from 'vitest';

import type { ProfileLevel } from '@/api/generated/ProfileLevel';

import {
  InstrumentCard,
  LevelTabsList,
  MoreOptions,
  primaryTabs,
  Tabs,
  TabsContent,
  TechTable,
  useFold,
  type LevelTab,
  type TechColumn,
} from './components';
import { atLeast, LevelProvider } from './level';

const TABS: LevelTab<'a' | 'b' | 'c' | 'd'>[] = [
  { id: 'a', level: 'iniciante', label: 'Alfa' },
  { id: 'b', level: 'intermediario', label: 'Beta' },
  { id: 'c', level: 'iniciante', label: 'Gama' },
  { id: 'd', level: 'avancado', label: 'Delta' },
];

function Bar({ level, initial = 'a' }: { level: ProfileLevel; initial?: string }) {
  const [tab, setTab] = useState(initial);
  return (
    <LevelProvider value={level}>
      <Tabs value={tab} onValueChange={setTab}>
        <LevelTabsList aria-label="Seções" tabs={TABS} value={tab} />
        {TABS.map((x) => (
          <TabsContent key={x.id} value={x.id}>{`Conteúdo ${x.id}`}</TabsContent>
        ))}
      </Tabs>
    </LevelProvider>
  );
}

const names = () => screen.getAllByRole('tab').map((el) => el.textContent);

describe('atLeast', () => {
  it('compares levels; no minimum always passes', () => {
    expect(atLeast('iniciante', undefined)).toBe(true);
    expect(atLeast('iniciante', 'intermediario')).toBe(false);
    expect(atLeast('intermediario', 'intermediario')).toBe(true);
    expect(atLeast('avancado', 'intermediario')).toBe(true);
  });
});

describe('LevelTabsList', () => {
  it('basic level: the tabs of the level, then "Mais" opens the others in their usual order', async () => {
    const user = userEvent.setup();
    render(<Bar level="iniciante" />);
    expect(names()).toEqual(['Alfa', 'Gama']);
    const more = screen.getByRole('button', { name: 'Mais' });
    expect(more.getAttribute('aria-expanded')).toBe('false');
    await user.click(more);
    expect(names()).toEqual(['Alfa', 'Beta', 'Gama', 'Delta']);
    await user.click(screen.getByRole('tab', { name: 'Delta' }));
    expect(screen.getByText('Conteúdo d')).toBeTruthy();
    // Folding again keeps the active tab in the bar.
    await user.click(screen.getByRole('button', { name: 'Menos' }));
    expect(names()).toEqual(['Alfa', 'Gama', 'Delta']);
  });

  it('a tab opened from outside shows as active even when it belongs under "Mais"', () => {
    render(<Bar level="iniciante" initial="b" />);
    expect(names()).toEqual(['Alfa', 'Beta', 'Gama']);
    expect(screen.getByRole('tab', { name: 'Beta' }).getAttribute('data-state')).toBe('active');
  });

  it('intermediate level folds only what is above it; the full level has no "Mais"', () => {
    const { unmount } = render(<Bar level="intermediario" />);
    expect(names()).toEqual(['Alfa', 'Beta', 'Gama']);
    expect(screen.getByRole('button', { name: 'Mais' })).toBeTruthy();
    unmount();
    render(<Bar level="avancado" />);
    expect(names()).toEqual(['Alfa', 'Beta', 'Gama', 'Delta']);
    expect(screen.queryByRole('button', { name: 'Mais' })).toBeNull();
  });

  it('a bar is never empty: with no tab at the level, all of them show', () => {
    const only: LevelTab[] = [{ id: 'x', level: 'avancado', label: 'Xis' }];
    expect(primaryTabs(only, 'iniciante')).toEqual(only);
    expect(primaryTabs(TABS, 'iniciante').map((x) => x.id)).toEqual(['a', 'c']);
  });
});

function Form({ level, filled = false }: { level: ProfileLevel; filled?: boolean }) {
  return (
    <LevelProvider value={level}>
      <label>
        Nome
        <input />
      </label>
      <MoreOptions defaultOpen={filled}>
        <label>
          Agência
          <input />
        </label>
      </MoreOptions>
    </LevelProvider>
  );
}

function Resettable({ record, filled }: { record: string; filled: boolean }) {
  const fold = useFold({ resetKey: record, defaultOpen: filled });
  return (
    <>
      {fold.toggle}
      {fold.hidden ? null : <span>Detalhes</span>}
    </>
  );
}

describe('MoreOptions', () => {
  it('full level: the content is simply there', () => {
    render(<Form level="avancado" />);
    expect(screen.getByLabelText('Agência')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Mais opções' })).toBeNull();
  });

  it('below it: the content waits behind "Mais opções"', async () => {
    const user = userEvent.setup();
    render(<Form level="iniciante" />);
    expect(screen.queryByLabelText('Agência')).toBeNull();
    const toggle = screen.getByRole('button', { name: 'Mais opções' });
    await user.click(toggle);
    expect(screen.getByLabelText('Agência')).toBeTruthy();
    expect(toggle.getAttribute('aria-expanded')).toBe('true');
    await user.click(toggle);
    expect(screen.queryByLabelText('Agência')).toBeNull();
  });

  it('starts open when something inside is already filled in', () => {
    render(<Form level="intermediario" filled />);
    expect(screen.getByLabelText('Agência')).toBeTruthy();
  });

  it('a new record starts folded again, or open on its own merits', async () => {
    const user = userEvent.setup();
    const view = (record: string, filled: boolean) => (
      <LevelProvider value="iniciante">
        <Resettable record={record} filled={filled} />
      </LevelProvider>
    );
    const { rerender } = render(view('one', false));
    await user.click(screen.getByRole('button', { name: 'Mais opções' }));
    expect(screen.getByText('Detalhes')).toBeTruthy();
    rerender(view('two', false));
    expect(screen.queryByText('Detalhes')).toBeNull();
    rerender(view('three', true));
    expect(screen.getByText('Detalhes')).toBeTruthy();
  });
});

interface Row {
  id: string;
  name: string;
  status: string;
}
const ROWS: Row[] = [{ id: '1', name: 'Mercado', status: 'Feito' }];
const COLUMNS: TechColumn<Row>[] = [
  { key: 'name', header: 'Descrição', hideable: false },
  { key: 'status', header: 'Status', minLevel: 'intermediario' },
];

describe('table columns', () => {
  beforeEach(() => window.localStorage.clear());

  it('a column above the level starts hidden and stays in the column picker', async () => {
    const user = userEvent.setup();
    render(
      <LevelProvider value="iniciante">
        <TechTable label="Teste de nível" columns={COLUMNS} rows={ROWS} getRowId={(r) => r.id} />
      </LevelProvider>,
    );
    expect(screen.queryByRole('columnheader', { name: /Status/ })).toBeNull();
    await user.click(screen.getByRole('button', { name: /Colunas/ }));
    await user.click(await screen.findByRole('checkbox', { name: 'Status' }));
    expect(screen.getByRole('columnheader', { name: /Status/ })).toBeTruthy();
  });

  it('at the level of the column, it shows', () => {
    render(
      <LevelProvider value="intermediario">
        <TechTable label="Teste de nível" columns={COLUMNS} rows={ROWS} getRowId={(r) => r.id} />
      </LevelProvider>,
    );
    expect(screen.getByRole('columnheader', { name: /Status/ })).toBeTruthy();
  });
});

describe('InstrumentCard', () => {
  it('below its level the card shows only the title, which opens it', async () => {
    const user = userEvent.setup();
    render(
      <LevelProvider value="iniciante">
        <InstrumentCard index="03.F" title="Previsão de saldo" minLevel="intermediario">
          <p>Gráfico</p>
        </InstrumentCard>
      </LevelProvider>,
    );
    const card = screen.getByRole('region', { name: 'Previsão de saldo' });
    expect(within(card).queryByText('Gráfico')).toBeNull();
    const toggle = within(card).getByRole('button', { name: 'Previsão de saldo' });
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    await user.click(toggle);
    expect(within(card).getByText('Gráfico')).toBeTruthy();
  });

  it('at its level, and with no level declared, the card is open as always', () => {
    render(
      <LevelProvider value="intermediario">
        <InstrumentCard title="Previsão de saldo" minLevel="intermediario">
          <p>Gráfico</p>
        </InstrumentCard>
        <InstrumentCard title="Resumo">
          <p>Números</p>
        </InstrumentCard>
      </LevelProvider>,
    );
    expect(screen.getByText('Gráfico')).toBeTruthy();
    expect(screen.getByText('Números')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Previsão de saldo' })).toBeNull();
  });
});
