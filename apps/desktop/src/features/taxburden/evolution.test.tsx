/**
 * Taxes › Evolution against the mock (docs/tax-evolution.md): the year-by-year series, the same
 * period of last year, today's money and the rule changes; the card in full mode and in basic
 * mode (the sentence and the small chart, the rest under "Ver detalhes").
 */
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { TaxEstimate } from '@/api/generated/TaxEstimate';
import type { TaxHistory } from '@/api/generated/TaxHistory';
import { mockCall, resetMock } from '@/api/mock';
import { mockToday } from '@/api/mock/ledger/clock';
import { chartOption } from '@/test/echartsMock';
import { renderApp } from '@/test/renderApp';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

const history = (args: Record<string, unknown> = {}) =>
  mockCall('tax_burden.history', args) as Promise<TaxHistory>;

async function card() {
  return screen.findByRole('region', { name: /Evolução/ });
}

describe('tax history mock', () => {
  beforeEach(() => resetMock('unlocked'));

  it('has one ordinary estimate per year, the current one partial', async () => {
    const h = await history();
    const today = mockToday();
    const current = Number(today.slice(0, 4));
    expect(h.years.length).toBeGreaterThan(1);
    expect(h.years.at(-1)).toMatchObject({ year: current, partial: true, to: today });
    for (const y of h.years.filter((x) => x.has_data)) {
      const e = (await mockCall('tax_burden.estimate', { year: y.year })) as TaxEstimate;
      expect(y.totals).toEqual(e.totals);
      expect(y.share_of_income).toEqual(e.share_of_income);
    }
  });

  it('compares this year with the same days of last year', async () => {
    const h = await history();
    const today = mockToday();
    const sameDay = `${Number(today.slice(0, 4)) - 1}${today.slice(4)}`;
    expect(h.same_period?.previous.to).toBe(sameDay);
    const cut = (await mockCall('tax_burden.estimate', {
      year: Number(today.slice(0, 4)) - 1,
      to: sameDay,
    })) as TaxEstimate;
    expect(h.same_period?.previous.totals).toEqual(cut.totals);
    await expect(
      mockCall('tax_burden.estimate', { year: 2025, to: '2026-01-01' }),
    ).rejects.toThrow();
  });

  it("today's money raises the amounts and keeps the share of income", async () => {
    const [n, r] = await Promise.all([history(), history({ real: true })]);
    const i = n.years.findIndex((y) => y.has_data && !y.partial);
    expect(r.years[i]!.totals.probable).toBeGreaterThan(n.years[i]!.totals.probable);
    expect(r.years[i]!.share_of_income).toEqual(n.years[i]!.share_of_income);
    expect(r.real_as_of).toBe(mockToday());
  });

  it('lists the rule changes of the dated payroll tables, with the act', async () => {
    const h = await history();
    const ceiling = h.rule_changes.find((c) => c.date === '2026-01' && c.key === 'ceiling');
    if (h.years[0]!.year <= 2026) {
      expect(ceiling?.text).toContain('R$ 8.475,55');
      expect(ceiling?.legal_basis).toContain('13/2026');
    }
    expect(h.rule_changes.every((c) => c.text.length > 0)).toBe(true);
  });
});

describe('Impostos › Evolução', () => {
  it('shows the sentence, the chart by year, the same period and the last three changes', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/impostos');
    const evo = await card();
    expect(await within(evo).findByText(/da sua renda foi para impostos/)).toBeTruthy();
    const option = chartOption(/Evolução dos impostos estimados/) as { series: { type: string }[] };
    expect(option.series.filter((s) => s.type === 'line')).toHaveLength(2);
    expect(within(evo).getByRole('radiogroup', { name: 'Medida da evolução' })).toBeTruthy();
    expect(within(evo).getByRole('region', { name: /mesmo período/ })).toBeTruthy();
    const changes = within(evo).getByRole('region', { name: 'O que mudou nas regras' });
    const h = await history();
    expect(within(changes).getAllByRole('listitem')).toHaveLength(
      Math.min(3, h.rule_changes.length),
    );
    if (h.rule_changes.length > 3) {
      await user.click(within(changes).getByRole('button', { name: /Ver todas/ }));
      expect(within(changes).getAllByRole('listitem')).toHaveLength(h.rule_changes.length);
    }
    // One discreet line and one link to the sources dialog, no notice box of its own.
    expect(within(evo).getByText(/Estimativa aproximada/)).toBeTruthy();
    await user.click(within(evo).getByRole('button', { name: 'Como calculamos e fontes' }));
    expect(await screen.findByRole('dialog', { name: 'Fontes e metodologia' })).toBeTruthy();
  });

  it("switches to today's money", async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/impostos');
    const evo = await card();
    await user.click(await within(evo).findByRole('radio', { name: 'Valores de hoje' }));
    await waitFor(() => expect(within(evo).getByText(/corrigida pelo IPCA/)).toBeTruthy());
  });
});

describe('basic mode: Impostos › Evolução', () => {
  it('shows the sentence and the small chart; the rest waits under "Ver detalhes"', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=perfil');
    const levels = await screen.findByRole('radiogroup', { name: 'Nível de experiência' });
    await user.click(within(levels).getByRole('radio', { name: /Básico/ }));
    await waitFor(async () =>
      expect(
        within(await screen.findByRole('radiogroup', { name: 'Nível de experiência' }))
          .getByRole('radio', { name: /Básico/ })
          .getAttribute('aria-checked'),
      ).toBe('true'),
    );
    window.location.hash = '#/impostos';
    const evo = await card();
    expect(await within(evo).findByText(/da sua renda foi para impostos/)).toBeTruthy();
    expect(chartOption(/Evolução dos impostos estimados/)).toBeTruthy();
    // Budget: one sentence, the chart, the estimate line and the sources link.
    expect(within(evo).queryByRole('radiogroup')).toBeNull();
    expect(within(evo).queryByRole('region', { name: 'O que mudou nas regras' })).toBeNull();
    expect(within(evo).queryByRole('region', { name: /mesmo período/ })).toBeNull();
    expect(within(evo).getByText(/Estimativa aproximada/)).toBeTruthy();
    await user.click(within(evo).getByRole('button', { name: 'Ver detalhes' }));
    expect(within(evo).getByRole('region', { name: 'O que mudou nas regras' })).toBeTruthy();
    expect(within(evo).getByRole('radiogroup', { name: 'Medida da evolução' })).toBeTruthy();
  });
});
