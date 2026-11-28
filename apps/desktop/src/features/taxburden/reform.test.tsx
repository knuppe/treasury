/**
 * Brazil's consumption tax reform against the mock: the calendar card on the Taxes screen, the
 * taxes itemized on the invoices, the treatment of each consumption group and of each item of a
 * purchase. All of it only when the family lives in Brazil.
 */
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Receipt } from '@/api/generated/Receipt';
import type { ReformOverview } from '@/api/generated/ReformOverview';
import type { TaxEstimate } from '@/api/generated/TaxEstimate';
import type { TreatmentInfo } from '@/api/generated/TreatmentInfo';
import { mockCall } from '@/api/mock';
import { formatMoney } from '@/lib/format';
import { renderApp } from '@/test/renderApp';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

const REFORM_LINK =
  'https://www.fazenda.sp.gov.br/nfce/reforma?p=35270312345678000199650010000012341000012342|2|1|1|X';

async function openTaxes() {
  const app = renderApp('unlocked', {}, '#/impostos');
  await screen.findByRole('heading', { name: /Estimativa de \d{4}/ });
  return app;
}

const cardOf = async (title: string) =>
  (await screen.findByRole('heading', { name: title })).closest('section')!;

afterEach(async () => {
  await mockCall('country.set', { country: 'BR' });
});

describe('Tax reform (Brazil)', () => {
  it('the Taxes screen shows the calendar, the rates in force and what is still undefined', async () => {
    await openTaxes();
    const o = (await mockCall('tax_burden.reform', {})) as ReformOverview;
    const card = await cardOf('Reforma tributária: o que muda e quando');
    const steps = await within(card).findByRole('list', { name: 'Calendário' });
    expect(within(steps).getAllByRole('listitem')).toHaveLength(o.milestones.length);
    expect(within(steps).getByText('A CBS passa a valer')).toBeTruthy();
    expect(within(steps).getByText('ICMS e ISS caem para 90%')).toBeTruthy();
    // Every step says the law it comes from.
    expect(within(steps).getAllByText(/^Base legal:/)).toHaveLength(o.milestones.length);
    // A rate nobody fixed yet is never a number.
    const later = (await mockCall('tax_burden.reform', { date: '2030-06-01' })) as ReformOverview;
    expect(later.period?.cbs).toBeNull();
    expect(later.period?.standard_total).toBeNull();
    // Open points, each with its source.
    const open = within(card).getByRole('region', { name: 'O que ainda não foi definido' });
    expect(within(open).getAllByRole('listitem')).toHaveLength(o.open_points.length);
    expect(within(open).getAllByRole('link').length).toBeGreaterThanOrEqual(o.open_points.length);
    // The notice and where the tables came from.
    expect(within(card).getByText(/não orientação fiscal/)).toBeTruthy();
    expect(within(card).getByText(/licença MIT/)).toBeTruthy();
  });

  it('each consumption group says how the reform treats it', async () => {
    await openTaxes();
    const e = (await mockCall('tax_burden.estimate', {})) as TaxEstimate;
    const line = e.consumption.find((c) => c.treatment != null)!;
    expect(line).toBeTruthy();
    const table = await screen.findByRole('grid', { name: 'Consumo por categoria' });
    expect(within(table).getByRole('columnheader', { name: /Na reforma/ })).toBeTruthy();
    expect(within(table).getAllByText(line.treatment!.label).length).toBeGreaterThan(0);
    const market = (await mockCall('tax_burden.reform_treatment', {
      group: 'mercado',
    })) as TreatmentInfo;
    expect(market.label).toBe('de alíquota zero a alíquota cheia');
    const rice = (await mockCall('tax_burden.reform_treatment', {
      ncm: '1006.30.21',
    })) as TreatmentInfo;
    expect([rice.low, rice.annex, rice.origin]).toEqual(['zero', 'I', 'ncm']);
  });

  it('an invoice that itemizes the taxes shows them on the review, per item, and on the Taxes screen', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/consumo?aba=compras');
    await user.click(await screen.findByRole('button', { name: 'Adicionar compra' }));
    await user.type(await screen.findByLabelText('Link do QR do cupom'), REFORM_LINK);
    await user.click(screen.getByRole('button', { name: 'Ler cupom' }));
    const result = await screen.findByRole('region', { name: 'Resultado da leitura' });
    await user.click(within(result).getByRole('button', { name: 'Revisar e gravar' }));
    const dialog = await screen.findByRole('dialog', { name: /Cupom de MERCADO EXEMPLO/ });
    expect(
      within(dialog).getByText(
        new RegExp(
          `Destacado na nota: CBS ${formatMoney(614)}, IBS ${formatMoney(5)}`.replace(
            /[$.]/g,
            '\\$&',
          ),
        ),
      ),
    ).toBeTruthy();
    // Each item: the treatment by the invoice's classification and what it itemizes.
    expect(within(dialog).getByText('alíquota zero')).toBeTruthy();
    expect(within(dialog).getByText('alíquota reduzida em 60%')).toBeTruthy();
    expect(within(dialog).getAllByText('alíquota cheia')).toHaveLength(2);
    expect(within(dialog).getByText(`Imposto Seletivo ${formatMoney(84)}`)).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Gravar compra' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const saved = (await mockCall('receipts.list', {})) as Receipt[];
    expect([saved[0]!.cbs, saved[0]!.ibs, saved[0]!.selective]).toEqual([614, 5, 84]);
    // The estimate brings them as part of the receipts' tax, not on top of it.
    const e = (await mockCall('tax_burden.estimate', {})) as TaxEstimate;
    expect(e.itemized).toEqual({
      receipts: 1,
      cbs: 614,
      ibs: 5,
      selective: 84,
      refund: 0,
      paid: 9293,
    });
  });

  it('the Taxes screen shows what the invoices itemize', async () => {
    const { queryClient } = await openTaxes();
    // No invoice read yet: the card says where the amounts come from.
    const empty = await cardOf('Destacado nas notas');
    expect(within(empty).getByText(/arquivo XML da nota/)).toBeTruthy();
    await mockCall('receipts.import', { url: REFORM_LINK });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const card = await cardOf('Destacado nas notas');
    await within(card).findByText(/não se somam à estimativa/);
    expect(within(card).getByText(formatMoney(614))).toBeTruthy();
    expect(within(card).getByText(formatMoney(703))).toBeTruthy();
    expect(within(card).getByText(/não se somam à estimativa/)).toBeTruthy();
  });

  it('outside Brazil nothing about the reform exists', async () => {
    const { queryClient } = await openTaxes();
    await cardOf('Reforma tributária: o que muda e quando');
    await mockCall('country.set', { country: 'US' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    await expect(mockCall('tax_burden.reform', {})).rejects.toThrow(/moram no Brasil/);
    await expect(mockCall('tax_burden.reform_treatment', { group: 'mercado' })).rejects.toThrow();
    const e = (await mockCall('tax_burden.estimate', {})) as TaxEstimate;
    expect(e.itemized).toBeNull();
    expect(e.consumption.every((c) => c.treatment == null)).toBe(true);
    await waitFor(() =>
      expect(
        screen.queryByRole('heading', { name: 'Reforma tributária: o que muda e quando' }),
      ).toBeNull(),
    );
    expect(screen.queryByRole('heading', { name: 'Destacado nas notas' })).toBeNull();
    expect(screen.queryByRole('columnheader', { name: /Na reforma/ })).toBeNull();
  });
});
