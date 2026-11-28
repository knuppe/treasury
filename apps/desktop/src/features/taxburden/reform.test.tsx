/**
 * Brazil's consumption tax reform against the mock: the calendar card on the Taxes screen, the
 * taxes itemized on the invoices, the treatment of each consumption group and of each item of a
 * purchase. All of it only when the family lives in Brazil.
 */
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { FoodProductHistory } from '@/api/generated/FoodProductHistory';
import type { FoodSummary } from '@/api/generated/FoodSummary';
import type { Receipt } from '@/api/generated/Receipt';
import type { ReformOverview } from '@/api/generated/ReformOverview';
import type { TaxEstimate } from '@/api/generated/TaxEstimate';
import type { TaxRefund } from '@/api/generated/TaxRefund';
import type { TreatmentInfo } from '@/api/generated/TreatmentInfo';
import { mockCall } from '@/api/mock';
import { formatMoney, todayIso } from '@/lib/format';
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

  it('the cashback asks about the CadÚnico and shows what the invoices indicate', async () => {
    const user = userEvent.setup();
    await openTaxes();
    await mockCall('receipts.import', { url: REFORM_LINK });
    const card = await cardOf('Cashback de impostos');
    const question = await within(card).findByRole('radiogroup', {
      name: 'A família está no CadÚnico?',
    });
    const before = (await mockCall('tax_burden.refund', {})) as TaxRefund;
    expect(before.enrollment).toBeNull();
    // "Yes": the amounts show, with the note that the register decides.
    await user.click(within(question).getByRole('radio', { name: 'Sim' }));
    await waitFor(() =>
      expect(
        within(question).getByRole('radio', { name: 'Sim' }).getAttribute('aria-checked'),
      ).toBe('true'),
    );
    const r = (await mockCall('tax_burden.refund', {})) as TaxRefund;
    expect([r.enrollment, r.relevant]).toEqual(['yes', true]);
    // 20% of the CBS of the toothpaste and of the washing powder; nothing for the beer.
    expect(r.indicated).toMatchObject({ cbs: r.started ? 76 : 0, receipts: 1, unidentified: 0 });
    expect(await within(card).findByText('Indicado pelas notas lidas')).toBeTruthy();
    expect(within(card).getByText(/não consulta o CadÚnico/)).toBeTruthy();
    expect(within(card).getByText(/^Base legal: LC 214\/2025, arts\. 112 a 124/)).toBeTruthy();
    // "No": the app sets the subject aside.
    await user.click(within(question).getByRole('radio', { name: 'Não' }));
    expect(await within(card).findByText(/deixa o cashback de lado/)).toBeTruthy();
    expect(within(card).queryByText('Indicado pelas notas lidas')).toBeNull();
    const no = (await mockCall('tax_burden.refund', {})) as TaxRefund;
    expect([no.enrollment, no.may_qualify, no.relevant]).toEqual(['no', false, false]);
  });

  it('the Consumption screen splits the month by treatment and shows the price without tax', async () => {
    const { queryClient } = renderApp('unlocked', {}, '#/consumo');
    await screen.findByRole('heading', { level: 1, name: /Consumo/ });
    // The purchase the invoice pays: its transaction, then the invoice read.
    const [checking] = (await mockCall('accounts.list', {})) as AccountView[];
    const today = todayIso();
    await mockCall('transactions.create', {
      account_id: checking!.id,
      date: today,
      amount: -9293,
      kind: 'expense',
      description: 'MERCADO EXEMPLO',
    });
    const r = (await mockCall('receipts.import', { url: REFORM_LINK })) as Receipt;
    expect(r.txn_id).toBeTruthy();
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const s = (await mockCall('food.summary', {})) as FoodSummary;
    expect(s.reform).toMatchObject({
      zero: 2590,
      reduced: 1045,
      standard: 2319 + 3339,
      uncertain: 0,
      from_invoice: 9293,
      selective_spent: 2319,
      cbs: 614,
      ibs: 5,
      selective: 84,
    });
    const card = await cardOf('As compras do mês na reforma tributária');
    const list = within(card).getByRole('list', {
      name: 'As compras do mês na reforma tributária',
    });
    expect(within(list).getByText('Alíquota zero')).toBeTruthy();
    expect(within(list).getByText(formatMoney(2590))).toBeTruthy();
    expect(within(card).getByText(/100% do valor classificado/)).toBeTruthy();
    expect(within(card).getByText(/não geram cashback/)).toBeTruthy();
    // The price history of the beer: the unit price without what the invoice itemizes.
    const beer = r.items[2]!;
    const products = (await mockCall('food.products', {})) as { id: string; name: string }[];
    const product = products.find((p) => p.name === beer.description)!;
    const h = (await mockCall('food.product_history', { id: product.id })) as FoodProductHistory;
    expect(h.points[0]!.itemized).toBe(319);
    expect(h.points[0]!.net_base_price).toBe(
      Math.round((h.points[0]!.base_price! * (2319 - 319)) / 2319),
    );
    const t = (await mockCall('tax_burden.reform_treatment', {
      product_id: product.id,
    })) as TreatmentInfo;
    expect([t.low, t.selective, t.origin]).toEqual(['standard', 'all', 'document']);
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
    expect(screen.queryByRole('heading', { name: 'Cashback de impostos' })).toBeNull();
    await expect(mockCall('tax_burden.refund', {})).rejects.toThrow();
  });
});
