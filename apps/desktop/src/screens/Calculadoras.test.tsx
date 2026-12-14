/**
 * 16 · Calculadoras with the mock: the tabs, the official references with a date and the
 * button that fills in the rate, and the calculations on screen (the exact numbers are in
 * features/calculators/math.test.ts and consortium.mock.test.ts).
 */
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeAll, describe, expect, it } from 'vitest';

import { mockCall } from '@/api/mock';
import { quietCanvas } from '@/features/portfolio/testing';
import { renderApp } from '@/test/renderApp';

beforeAll(quietCanvas);

const open = (q = '') => renderApp('unlocked', {}, `#/calculadoras${q}`);
/** The result sentence (with the value in its own element). */
const statusMatching = (re: RegExp) =>
  screen.getAllByRole('status').find((el) => re.test(el.textContent ?? ''));

describe('16 · Calculadoras', () => {
  it('compound interest: references with a date and the button that fills in the rate', async () => {
    const user = userEvent.setup();
    open();
    expect(await screen.findByRole('heading', { level: 1, name: /Calculadoras/ })).toBeTruthy();
    const refs = await screen.findByRole('region', { name: 'Referências oficiais' });
    expect(within(refs).getByText('CDI anualizado')).toBeTruthy();
    expect(within(refs).getByText(/14,90% em 30\/10\/2026/)).toBeTruthy();
    expect(within(refs).getByText('Inflação 12 meses (IPCA)')).toBeTruthy();
    const tabs = screen.getByRole('tablist', { name: 'Calculadoras' });
    expect(within(tabs).getAllByRole('tab')).toHaveLength(5);
    // Default: 10,000 + 500/month at 10% p.a. for 10 years.
    expect(screen.getByText('Saldo no fim')).toBeTruthy();
    const rate = screen.getByLabelText<HTMLInputElement>('Rendimento ao ano (%)');
    await user.click(screen.getByRole('button', { name: 'Usar CDI anualizado' }));
    await waitFor(() => expect(rate.value).toBe('14,9'));
    expect(screen.getByRole('grid', { name: 'Evolução ano a ano' })).toBeTruthy();
  });

  it('cash × installments shows the hidden interest and which costs less today', async () => {
    open('?aba=parcelado');
    expect(await screen.findByText('Juros escondidos na parcela')).toBeTruthy();
    // 2,700 in cash against 10 × 300: monthly and annual interest.
    expect(screen.getByText(/ao mês \(.*ao ano\)/)).toBeTruthy();
    expect(statusMatching(/custa .* a menos em dinheiro de hoje/)).toBeTruthy();
  });

  it('living off income and rent × buy calculate on the spot', async () => {
    const user = userEvent.setup();
    open('?aba=renda');
    expect(await screen.findByText('Patrimônio que paga o gasto só com o rendimento')).toBeTruthy();
    expect(
      screen.getByRole('link', { name: 'Ver o plano de aposentadoria completo' }),
    ).toBeTruthy();
    await user.click(screen.getByRole('tab', { name: 'Alugar × comprar' }));
    expect(await screen.findByRole('region', { name: 'Comprando' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Alugando' })).toBeTruthy();
    expect(statusMatching(/deixa .* a mais de patrimônio no fim/)).toBeTruthy();
  });

  it('consórcio × invest × finance: three fields, the assumptions with their source and the break-even', async () => {
    const user = userEvent.setup();
    open('?aba=consorcio');
    // A quick simulation: the kind of asset, its price and the money saved. The term, the fee,
    // the return and the financing come from the official averages and the vault's indices.
    expect(
      await screen.findByRole('region', { name: 'Consórcio, contemplado no mês 109' }),
    ).toBeTruthy();
    const investing = screen.getByRole('region', { name: 'Investir e comprar à vista' });
    const financing = screen.getByRole('region', { name: 'Financiar hoje' });
    // The answer first: the path that costs least with these numbers, in a sentence and in
    // colour (green and red), always with a label so that colour is not the only sign.
    expect(
      statusMatching(
        /^Com estes números e a contemplação no mês 109, o menor custo é investir e comprar à vista: R\$ [\d.,]+ a menos que o consórcio\.$/,
      ),
    ).toBeTruthy();
    expect(within(investing).getByText('Menor custo').className).toContain('text-positive');
    expect(within(financing).getByText('Maior custo').className).toContain('text-negative');
    const group = screen.getByRole('region', { name: 'Consórcio, contemplado no mês 109' });
    expect(within(group).queryByText(/^(Menor|Maior) custo$/)).toBeNull();
    const assumed = () => screen.getByRole('region', { name: 'O que a conta está supondo' });
    const premises = assumed();
    expect(within(premises).getByText('217 meses')).toBeTruthy();
    expect(within(premises).getByText('21,19% no total')).toBeTruthy();
    expect(within(premises).getAllByText('média do Banco Central em jun/26')).toHaveLength(2);
    // One rate holds for the whole term: the CDI's ten-year average, lower than today's CDI.
    expect(within(premises).getByText('9,35% ao ano')).toBeTruthy();
    expect(within(premises).getByText('média do CDI em 10 anos, até 30/10/2026')).toBeTruthy();
    expect(
      screen.getByText(/O rendimento do seu dinheiro é a média do CDI em dez anos/),
    ).toBeTruthy();
    expect(within(premises).getByText(/^INCC de 12 meses até /)).toBeTruthy();
    expect(within(premises).getByText('média do Banco Central em out/26')).toBeTruthy();
    // Without a cost of waiting the month makes no difference, and the notes say so.
    expect(statusMatching(/custa mais que investir em qualquer mês de contemplação/)).toBeTruthy();
    expect(screen.getByText(/Sem um custo de esperar/)).toBeTruthy();
    // A chart of two level lines would look broken: the sentence says it instead.
    const byMonth = { name: 'Diferença conforme o mês da contemplação' };
    const detail = screen.getByRole('region', byMonth);
    expect(within(detail).getByRole('note').textContent).toMatch(
      /a diferença é a mesma em qualquer mês.*informe quanto custa esperar pelo bem/,
    );
    expect(
      within(detail).getByText(
        /^Contemplado no mês 109, o consórcio custa R\$ [\d.,]+ a mais que investir a mesma parcela\..* E custa R\$ [\d.,]+ a menos que financiar\.$/,
      ),
    ).toBeTruthy();
    expect(screen.queryByRole('img', byMonth)).toBeNull();
    expect(screen.getByText(/Você compra o bem à vista no mês \d+ de 217/)).toBeTruthy();
    expect(screen.getByText(/empréstimo que custa INCC \+ \d,\d\d% ao ano/)).toBeTruthy();

    // The numbers of a proposal wait behind one toggle at every level, the full one included.
    expect(screen.queryByLabelText('Prazo do grupo (meses)')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Ajustar os números' }));
    const term = screen.getByLabelText<HTMLInputElement>('Prazo do grupo (meses)');
    expect(term.value).toBe('217');
    expect(screen.queryByRole('button', { name: 'Usar média do Banco Central' })).toBeNull();
    await user.clear(term);
    await user.type(term, '200');
    expect(
      await screen.findByRole('region', { name: 'Consórcio, contemplado no mês 100' }),
    ).toBeTruthy();
    expect(within(assumed()).getByText('informado por você')).toBeTruthy();
    // The official average comes back with one click, and says its date.
    const average = screen.getByRole('button', { name: 'Usar média do Banco Central' });
    expect(average.title).toBe('Média do Banco Central em jun/26: 217 meses');
    await user.click(average);
    await waitFor(() => expect(term.value).toBe('217'));
    await waitFor(() => expect(within(assumed()).queryByText('informado por você')).toBeNull());
    // Today's CDI is one click away, and so is the way back to the average.
    const longAverage = { name: 'Usar média de 10 anos do CDI' };
    expect(screen.queryByRole('button', longAverage)).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Usar CDI anualizado' }));
    expect(await within(assumed()).findByText('14,90% ao ano')).toBeTruthy();
    expect(within(assumed()).getByText('informado por você')).toBeTruthy();
    expect(screen.queryByText(/O rendimento do seu dinheiro é a média do CDI/)).toBeNull();
    const back = screen.getByRole('button', longAverage);
    expect(back.title).toBe('Média do CDI em 10 anos: 9,35% ao ano (até 30/10/2026)');
    await user.click(back);
    expect(await within(assumed()).findByText('9,35% ao ano')).toBeTruthy();
    expect(screen.queryByRole('button', longAverage)).toBeNull();

    // With the family's rent as the cost of waiting, an early contemplation is worth something.
    await user.click(screen.getByRole('button', { name: 'Usar o aluguel da família' }));
    await waitFor(() =>
      expect(
        statusMatching(/custa menos que investir se a contemplação sair até o mês \d+\./),
      ).toBeTruthy(),
    );
    expect(
      screen.getAllByText(/Quem não dá lance tem cerca de \d+% de chance/).length,
    ).toBeGreaterThan(0);
    expect(screen.queryByText(/Sem um custo de esperar/)).toBeNull();
    expect(screen.getAllByText('Custo de esperar').length).toBeGreaterThan(0);
    expect(within(assumed()).getByText('Enquanto espera')).toBeTruthy();
    // Now the month matters and the chart is drawn. The sentence under it follows the slider
    // at once, before the cards above are recalculated for the month picked.
    expect(screen.getByRole('img', byMonth)).toBeTruthy();
    expect(screen.queryByRole('note')).toBeNull();
    fireEvent.change(screen.getByRole('slider'), { target: { value: '30' } });
    expect(screen.getByText('Mês da contemplação: 30 de 217')).toBeTruthy();
    expect(screen.getByText(/^Contemplado no mês 30, o consórcio custa/)).toBeTruthy();
    expect(
      await screen.findByRole('region', { name: 'Consórcio, contemplado no mês 30' }),
    ).toBeTruthy();
    // Another month, another answer: with rent and an early contemplation investing costs most.
    expect(
      statusMatching(/no mês 30, o menor custo é financiar hoje: .* a menos que o consórcio\./),
    ).toBeTruthy();
    expect(
      within(screen.getByRole('region', { name: 'Investir e comprar à vista' })).getByText(
        'Maior custo',
      ),
    ).toBeTruthy();
    // Bids are a share of the credit, corrected once a year: the steps are explained.
    expect(screen.queryByText(/Os degraus a cada 12 meses/)).toBeNull();
    await user.type(screen.getByLabelText('Lance livre (% da carta)'), '30');
    expect(await screen.findByText(/Os degraus a cada 12 meses/)).toBeTruthy();

    // "If I leave": only the common-fund share comes back.
    await user.type(screen.getByLabelText('Desisto no mês'), '36');
    const exit = await screen.findByRole('region', { name: 'Se eu desistir' });
    expect(within(exit).getByText('Taxas que não voltam')).toBeTruthy();
    expect(within(exit).getByText(/16,59% da carta/)).toBeTruthy();
  });

  it('the consórcio tab only exists in a vault set to Brazil', async () => {
    const { queryClient } = open('?aba=consorcio');
    const tabs = await screen.findByRole('tablist', { name: 'Calculadoras' });
    expect(
      within(tabs).getByRole('tab', { name: 'Consórcio × investir × financiar' }),
    ).toBeTruthy();
    await mockCall('country.set', { country: 'PT' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    await waitFor(() => expect(within(tabs).getAllByRole('tab')).toHaveLength(4));
    expect(within(tabs).queryByRole('tab', { name: /Consórcio/ })).toBeNull();
    // The address of the tab falls back to the first calculator.
    expect(screen.getByText('Saldo no fim')).toBeTruthy();
  });
});
