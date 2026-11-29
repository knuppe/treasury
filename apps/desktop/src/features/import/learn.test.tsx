import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import type { Rule } from '@/api/generated/Rule';
import type { TxnPage } from '@/api/generated/TxnPage';
import { mockCall } from '@/api/mock';
import { renderApp } from '@/test/renderApp';

/** Statement with three purchases at the same invented merchant and one elsewhere. */
function ofx(): File {
  const d = (n: number) => {
    const t = new Date();
    t.setDate(t.getDate() - n);
    return `${t.getFullYear()}${String(t.getMonth() + 1).padStart(2, '0')}${String(t.getDate()).padStart(2, '0')}`;
  };
  const trn = (n: number, id: string, amount: string, memo: string) =>
    `<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>${d(n)}<TRNAMT>${amount}<FITID>${id}<MEMO>${memo}</STMTTRN>`;
  const body = [
    'OFXHEADER:100',
    'DATA:OFXSGML',
    'CHARSET:1252',
    '',
    '<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>BRL',
    '<BANKACCTFROM><BANKID>0077<BRANCHID>0001<ACCTID>55555-1<ACCTTYPE>CHECKING</BANKACCTFROM>',
    `<BANKTRANLIST><DTSTART>${d(6)}<DTEND>${d(1)}`,
    trn(5, 'L-1', '-12.50', 'EMPORIO LUZ AZUL 0101'),
    trn(4, 'L-2', '-9.80', 'EMPORIO LUZ AZUL 0202'),
    trn(3, 'L-3', '-15.00', 'Emporio Luz Azul 0303'),
    trn(2, 'L-4', '-40.00', 'SAPATARIA ORVALHO'),
    `</BANKTRANLIST><LEDGERBAL><BALAMT>100.00<DTASOF>${d(1)}</LEDGERBAL></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>`,
  ].join('\n');
  return new File([body], 'extrato-emporio.ofx', { type: 'application/x-ofx' });
}

async function openPreview() {
  const user = userEvent.setup();
  renderApp('unlocked', {}, '#/lancamentos');
  await screen.findByRole('grid', { name: 'Lançamentos' });
  await user.keyboard('i');
  const dialog = await screen.findByRole('dialog', { name: 'Importar extrato' });
  await user.upload(within(dialog).getByLabelText('Arquivo do banco'), ofx());
  await user.click(await within(dialog).findByRole('button', { name: 'Gerar prévia' }));
  const table = await within(dialog).findByRole('table', { name: 'Prévia da importação' });
  return { user, dialog, table };
}

async function pickPadaria(user: ReturnType<typeof userEvent.setup>, table: HTMLElement) {
  await user.click(within(table).getByRole('button', { name: /^Categoria da linha 1/ }));
  await user.type(await screen.findByRole('combobox', { name: /^Buscar categoria/ }), 'Padaria');
  await user.click(await screen.findByRole('option', { name: /Padaria/ }));
}

const rulesFor = async (text: string) =>
  ((await mockCall('rules.list', {})) as Rule[]).filter((r) => r.conditions[0]?.value === text);

describe('learning categories in the import preview', () => {
  it('applies the category to the same merchant and remembers it as a rule', async () => {
    const { user, dialog, table } = await openPreview();
    await pickPadaria(user, table);

    const strip = await within(dialog).findByRole('list', {
      name: 'Categorias aplicadas a linhas parecidas',
    });
    expect(within(strip).getByText('Aplicado a mais 2 linhas de “emporio luz azul”')).toBeTruthy();
    for (const n of [2, 3])
      expect(
        within(table).getByRole('button', {
          name: new RegExp(`Categoria da linha ${n}: Alimentação › Padaria`),
        }),
      ).toBeTruthy();
    expect(
      within(table).queryByRole('button', { name: /Categoria da linha 4: Alimentação/ }),
    ).toBeNull();
    const remember = within(strip).getByRole('checkbox', { name: 'Lembrar sempre' });
    expect((remember as HTMLInputElement).checked).toBe(true);

    await user.click(within(dialog).getByRole('button', { name: 'Importar 4 lançamentos' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Importar extrato' })).toBeNull(),
    );
    expect(await screen.findByText(/Regra criada: “emporio”/)).toBeTruthy();
    expect(await rulesFor('emporio')).toHaveLength(1);
    const page = (await mockCall('transactions.query', { text: 'emporio luz azul' })) as TxnPage;
    expect(page.items.map((t) => t.category_path)).toEqual(Array(3).fill('Alimentação › Padaria'));
  });

  it('undo takes the category off the similar rows; an unchecked box creates no rule', async () => {
    const { user, dialog, table } = await openPreview();
    await pickPadaria(user, table);
    const strip = await within(dialog).findByRole('list', {
      name: 'Categorias aplicadas a linhas parecidas',
    });
    await user.click(
      within(strip).getByRole('button', { name: 'Desfazer as linhas de “emporio luz azul”' }),
    );
    expect(
      within(dialog).queryByRole('list', { name: 'Categorias aplicadas a linhas parecidas' }),
    ).toBeNull();
    expect(
      within(table).queryByRole('button', { name: /Categoria da linha 2: Alimentação › Padaria/ }),
    ).toBeNull();
    // Picked again, with "remember" unchecked: the rows take it, no rule is created.
    await pickPadaria(user, table);
    await user.click(
      within(
        await within(dialog).findByRole('list', {
          name: 'Categorias aplicadas a linhas parecidas',
        }),
      ).getByRole('checkbox', { name: 'Lembrar sempre' }),
    );
    await user.click(within(dialog).getByRole('button', { name: 'Importar 4 lançamentos' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Importar extrato' })).toBeNull(),
    );
    expect(await rulesFor('emporio')).toHaveLength(0);
    const page = (await mockCall('transactions.query', { text: 'emporio luz azul' })) as TxnPage;
    expect(page.items.map((t) => t.category_path)).toEqual(Array(3).fill('Alimentação › Padaria'));
  });
});
