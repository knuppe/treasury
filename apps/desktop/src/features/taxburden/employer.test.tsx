/**
 * What the employer paid because of the CLT job (docs/brazil/employer-charges.md): the mock
 * mirrors the core's worked examples to the cent; the card shows only in a Brazilian vault with a
 * CLT job, closed by default, outside the total; the three questions change it.
 */
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { EmployerProfile } from '@/api/generated/EmployerProfile';
import type { IncomeSource } from '@/api/generated/IncomeSource';
import type { TaxEstimate } from '@/api/generated/TaxEstimate';
import { mockCall } from '@/api/mock';
import { charges, publicTotal, workerTotal } from '@/api/mock/taxBurden/employer';
import { formatMoney } from '@/lib/format';
import { renderApp } from '@/test/renderApp';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

const BASE = 6_666_667;
const TH = 500_000;
const company = (
  regime: EmployerProfile['regime'],
  sector: string,
  extra: EmployerProfile = {},
): EmployerProfile => ({ kind: 'company', regime, sector, ...extra });

describe('employer charges in the mock (same as the core)', () => {
  it('A: supermarket, medium or large', () => {
    const l = charges(company('general', 'commerce'), BASE, TH, '2026-06');
    expect(publicTotal(l)).toEqual({
      conservative: 1_753_333,
      probable: 1_853_333,
      high: 2_120_000,
    });
    expect(workerTotal(l)).toBe(533_333);
  });

  it('B: shop in Simples Nacional; C: software with payroll relief; D: domestic worker', () => {
    const b = charges(company('simples', 'commerce'), BASE, TH, '2026-06');
    expect(publicTotal(b).probable).toBe(0);
    expect(workerTotal(b)).toBe(533_333);
    const c = charges(
      company('general', 'technology', { payroll_relief: true }),
      BASE,
      TH,
      '2026-06',
    );
    expect(c.find((x) => x.key === 'cpp')!.amount.probable).toBe(616_667);
    expect(publicTotal(c).probable).toBe(1_136_667);
    const d = charges({ kind: 'household' }, 2_666_667, 200_000, '2026-06');
    expect(publicTotal(d).probable + workerTotal(d)).toBe(533_332);
    expect(workerTotal(d)).toBe(298_666);
  });
});

async function open() {
  renderApp('unlocked', {}, '#/impostos');
  await screen.findByRole('heading', { name: /Estimativa de \d{4}/ });
}

const card = () =>
  screen.findByRole('region', { name: /Pago pelo empregador por causa do emprego/ });

describe('Impostos: the employer card', () => {
  it('shows the sentence, the two numbers and the notice; the lines wait under "Ver detalhes"', async () => {
    const user = userEvent.setup();
    await open();
    const e = (await mockCall('tax_burden.estimate', {})) as TaxEstimate;
    const emp = e.employer!;
    expect(emp.public_total.probable).toBeGreaterThan(0);
    const c = await card();
    expect(within(c).getByText(/Para cada/)).toBeTruthy();
    expect(within(c).getByText(formatMoney(emp.public_total.probable))).toBeTruthy();
    expect(within(c).getByText(formatMoney(emp.worker_total))).toBeTruthy();
    expect(within(c).getByText(/não estão no total acima/)).toBeTruthy();
    // Closed by default.
    expect(within(c).queryByRole('list', { name: /Linhas de/ })).toBeNull();
    await user.click(within(c).getByRole('button', { name: 'Ver detalhes' }));
    const lines = within(c).getByRole('list', { name: /Linhas de/ });
    expect(within(lines).getByText(/INSS patronal/)).toBeTruthy();
    expect(within(lines).getByText('FGTS')).toBeTruthy();
    // The sources in one dialog, with the laws.
    await user.click(within(c).getByRole('button', { name: 'Como calculamos e fontes' }));
    const dialog = await screen.findByRole('dialog', { name: 'Como calculamos e fontes' });
    expect(within(dialog).getByText(/Lei nº 8.212/)).toBeTruthy();
    // The top summary has the second number, and the screen's notice gains its sentence.
    expect(screen.getAllByText('Pago pelo empregador por causa do seu emprego').length).toBe(1);
    expect(
      screen.getByText(/^É uma estimativa aproximada, calculada a partir das leis/),
    ).toBeTruthy();
  });

  it('never changes the total, the parts or the work days', async () => {
    await open();
    const e = (await mockCall('tax_burden.estimate', {})) as TaxEstimate;
    const sum = e.parts.reduce((a, p) => a + p.amount.probable, 0);
    expect(e.totals.probable).toBe(sum);
    expect(e.parts.map((p) => p.kind)).not.toContain('employer');
    // Answering the questions changes the employer block only.
    const job = ((await mockCall('income.list_sources', {})) as IncomeSource[]).find(
      (s) => s.kind === 'clt',
    )!;
    await mockCall('income.set_employer', { source_id: job.id, kind: 'charity' });
    const after = (await mockCall('tax_burden.estimate', {})) as TaxEstimate;
    expect(after.totals).toEqual(e.totals);
    expect(after.work_days).toEqual(e.work_days);
    expect(after.destination).toEqual(e.destination);
    expect(after.employer!.public_total.probable).toBe(0);
  });

  it('asks the three questions while the employer is unknown, and saving updates the card', async () => {
    const user = userEvent.setup();
    await open();
    let c = await card();
    // Back to "I don't know" through the dialog.
    await user.click(within(c).getByRole('button', { name: 'Ver detalhes' }));
    await user.click(within(c).getByRole('button', { name: 'Perfil do empregador' }));
    let dialog = await screen.findByRole('dialog', { name: /Empregador de/ });
    const who = within(dialog).getByRole('radiogroup', { name: 'Quem é o empregador?' });
    await user.click(within(who).getByRole('radio', { name: 'Não sei' }));
    await user.click(within(dialog).getByRole('button', { name: 'Salvar' }));
    c = await card();
    const ask = await within(c).findByRole('button', { name: /Responder 3 perguntas/ });
    expect(within(c).getByText('Falta saber o tipo de empregador.')).toBeTruthy();
    expect(within(c).getByText(/Conforme o tipo de empresa/)).toBeTruthy();
    // Answer: a company, medium or large.
    await user.click(ask);
    dialog = await screen.findByRole('dialog', { name: /Empregador de/ });
    await user.click(within(dialog).getByRole('radio', { name: 'Uma empresa' }));
    await user.click(
      within(dialog).getByRole('radio', { name: 'Média ou grande (fora do Simples)' }),
    );
    await user.click(within(dialog).getByRole('button', { name: 'Salvar' }));
    // With the size known, the estimate comes in; the activity is still missing, so the
    // questions stay one click away.
    await waitFor(() =>
      expect(within(c).queryByText('Falta saber o tipo de empregador.')).toBeNull(),
    );
    expect(within(c).getByText(/Para cada/)).toBeTruthy();
    expect(within(c).getByRole('button', { name: /Responder 3 perguntas/ })).toBeTruthy();
  });

  it('does not exist outside Brazil', async () => {
    renderApp('unlocked', {}, '#/impostos');
    await mockCall('country.set', { country: 'PT' });
    const e = (await mockCall('tax_burden.estimate', {})) as TaxEstimate;
    expect(e.employer).toBeNull();
    await expect(mockCall('cnpj.lookup', { cnpj: '12ABC34501DE35' })).rejects.toBeTruthy();
  });
});
