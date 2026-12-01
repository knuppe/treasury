/**
 * The employer of a CLT job from 02 · Família (docs/brazil/employer-charges.md): the three
 * questions, and "Consultar a empresa" (made-up registration in the mock) suggesting answers the
 * person confirms before saving.
 */
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { EmployerView } from '@/api/generated/EmployerView';
import type { IncomeSource } from '@/api/generated/IncomeSource';
import { mockCall } from '@/api/mock';
import { renderApp } from '@/test/renderApp';

vi.mock('@/charts/EChart', () => ({
  EChart: ({ ariaLabel }: { ariaLabel: string }) => <div role="img" aria-label={ariaLabel} />,
}));

describe('02 · Família: the employer of a CLT job', () => {
  it('looks up the company by the CNPJ, suggests the answers and saves them', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes');
    await mockCall('income.create_source', {
      member_id: 'mem-bruno',
      name: 'Salário · Mercado Exemplo',
      kind: 'clt',
      employer: 'Mercado Exemplo',
      employer_cnpj: '11.222.333/0001-81',
      gross_monthly: 400_000,
    });
    window.location.hash = '#/familia';
    const row = (await screen.findAllByText('Salário · Mercado Exemplo'))[0]!.closest('tr')!;
    await user.click(within(row).getByRole('button', { name: 'Empregador' }));
    const dialog = await screen.findByRole('dialog', { name: /Empregador de/ });
    expect(within(dialog).getByText(/Só o CNPJ vai para o OpenCNPJ/)).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Consultar a empresa' }));
    expect(await within(dialog).findByText('Pelo cadastro: EMPRESA EXEMPLO LTDA')).toBeTruthy();
    expect(within(dialog).getByText(/via OpenCNPJ, publicados em 17\/11\/2026/)).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Usar as respostas sugeridas' }));
    expect(
      within(dialog).getByRole('radio', { name: 'Uma empresa' }).getAttribute('aria-checked'),
    ).toBe('true');
    await user.click(within(dialog).getByRole('button', { name: 'Salvar' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: /Empregador de/ })).toBeNull());
    const list = (await mockCall('income.list_sources', {})) as IncomeSource[];
    const saved = list.filter((s) => s.name === 'Salário · Mercado Exemplo').at(-1)!;
    const v = (await mockCall('income.employer', { source_id: saved.id })) as EmployerView;
    expect(v.profile).toMatchObject({
      kind: 'company',
      regime: 'general',
      sector: 'commerce',
      cnae: '4711302',
    });
  });

  it('only CLT jobs have the button', async () => {
    renderApp('unlocked', {}, '#/familia');
    const row = (await screen.findAllByText('Studio Norte (PJ)'))[0]!.closest('tr')!;
    expect(within(row).queryByRole('button', { name: 'Empregador' })).toBeNull();
  });
});
