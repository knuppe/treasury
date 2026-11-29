import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { TxnPage } from '@/api/generated/TxnPage';
import { mockCall } from '@/api/mock';
import { renderApp } from '@/test/renderApp';

const iso = (n: number) => {
  const t = new Date();
  t.setDate(t.getDate() - n);
  return `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, '0')}-${String(t.getDate()).padStart(2, '0')}`;
};
const br = (n: number) => iso(n).split('-').reverse().join('/');

/** Statement: the bakery the person noted, a pharmacy noted with another amount, and a shop. */
function ofx(): File {
  const d = (n: number) => iso(n).replaceAll('-', '');
  const trn = (n: number, id: string, amount: string, memo: string) =>
    `<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>${d(n)}<TRNAMT>${amount}<FITID>${id}<MEMO>${memo}</STMTTRN>`;
  const body = [
    'OFXHEADER:100',
    'DATA:OFXSGML',
    'CHARSET:1252',
    '',
    '<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>BRL',
    '<BANKACCTFROM><BANKID>0077<BRANCHID>0001<ACCTID>77777-3<ACCTTYPE>CHECKING</BANKACCTFROM>',
    `<BANKTRANLIST><DTSTART>${d(8)}<DTEND>${d(1)}`,
    trn(4, 'N-1', '-12.50', 'PAG*PADARIA LUMEN'),
    trn(4, 'N-2', '-103.00', 'FARMACIA ORQUIDEA'),
    trn(3, 'N-3', '-40.00', 'SAPATARIA ORVALHO'),
    `</BANKTRANLIST><LEDGERBAL><BALAMT>100.00<DTASOF>${d(1)}</LEDGERBAL></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>`,
  ].join('\n');
  return new File([body], 'extrato-anotado.ofx', { type: 'application/x-ofx' });
}

async function openPreview(before?: () => Promise<void>) {
  const user = userEvent.setup();
  renderApp('unlocked', {}, '#/lancamentos');
  await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
  const accounts = (await mockCall('accounts.list', {})) as AccountView[];
  const account = accounts.find((a) => a.name === 'Itaú Conta Corrente')!;
  // Noted by hand the day before the bank posted them (invented data).
  for (const [description, amount] of [
    ['Padaria Lumen', -1_250],
    ['Farmacia Orquidea', -10_000],
  ] as const)
    await mockCall('transactions.create', {
      account_id: account.id,
      date: iso(5),
      amount,
      description,
    });
  await before?.();
  await user.keyboard('i');
  const dialog = await screen.findByRole('dialog', { name: 'Importar extrato' });
  await user.upload(within(dialog).getByLabelText('Arquivo do banco'), ofx());
  await user.click(await within(dialog).findByRole('button', { name: 'Gerar prévia' }));
  const table = await within(dialog).findByRole('table', { name: 'Prévia da importação' });
  return { user, dialog, table };
}

const items = async (text: string) =>
  ((await mockCall('transactions.query', { text })) as TxnPage).items;

const closed = () =>
  waitFor(() => expect(screen.queryByRole('dialog', { name: 'Importar extrato' })).toBeNull());

describe('a hand-noted transaction when the statement arrives', () => {
  it('shows "already noted", adopts it on commit and says so', async () => {
    const { user, dialog, table } = await openPreview();
    expect(within(dialog).getByRole('button', { name: /Já anotado 1/ })).toBeTruthy();
    expect(within(dialog).getByText('2 novas · 1 já anotada')).toBeTruthy();
    expect(within(table).getByText(`é o “Padaria Lumen” que você anotou em ${br(5)}`)).toBeTruthy();
    expect(within(table).getByText('como você anotou')).toBeTruthy();
    const notSame = within(table).getByRole('checkbox', { name: 'Não é o mesmo' });
    expect((notSame as HTMLInputElement).checked).toBe(false);
    // A close amount is only a possible match, off.
    expect(
      within(table).getByText(`pode ser o “Farmacia Orquidea” de ${br(5)} (R$ 100,00)`),
    ).toBeTruthy();
    const same = within(table).getByRole('checkbox', { name: 'É o mesmo' });
    expect((same as HTMLInputElement).checked).toBe(false);

    await user.click(within(dialog).getByRole('button', { name: 'Importar 3 lançamentos' }));
    await closed();
    expect(
      await screen.findByText(/1 já estava anotado e virou o lançamento do extrato\./),
    ).toBeTruthy();
    const bakery = await items('lumen');
    expect(bakery).toHaveLength(1);
    expect(bakery[0]!.description).toBe('Padaria Lumen');
    expect(bakery[0]!.date).toBe(iso(4));
    expect(bakery[0]!.import_id).toBeTruthy();
    // The pharmacy was left off: the bank row came in as new.
    expect(await items('orquidea')).toHaveLength(2);
  });

  it('"not the same" imports as new; "it is the same" adopts a possible match', async () => {
    const { user, dialog, table } = await openPreview();
    await user.click(within(table).getByRole('checkbox', { name: 'Não é o mesmo' }));
    await user.click(within(table).getByRole('checkbox', { name: 'É o mesmo' }));
    await user.click(within(dialog).getByRole('button', { name: 'Importar 3 lançamentos' }));
    await closed();
    expect(await items('lumen')).toHaveLength(2);
    const pharmacy = await items('orquidea');
    expect(pharmacy).toHaveLength(1);
    expect(pharmacy[0]!.amount).toBe(-10_300);
  });

  it('at the Basic level: plain wording, and only the status chip it already has', async () => {
    const toBasic = async () => {
      const user = userEvent.setup();
      window.location.hash = '#/ajustes?secao=perfil';
      const levels = await screen.findByRole(
        'radiogroup',
        { name: 'Nível de experiência' },
        { timeout: 15_000 },
      );
      await user.click(within(levels).getByRole('radio', { name: /Básico/ }));
      await waitFor(
        () =>
          expect(
            within(screen.getByRole('radiogroup', { name: 'Nível de experiência' }))
              .getByRole('radio', { name: /Básico/ })
              .getAttribute('aria-checked'),
          ).toBe('true'),
        { timeout: 15_000 },
      );
      window.location.hash = '#/lancamentos';
      await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
    };
    const { user, dialog, table } = await openPreview(toBasic);
    expect(within(dialog).getByRole('button', { name: /Você já anotou 1/ })).toBeTruthy();
    expect(within(table).getByRole('checkbox', { name: 'Não é esse' })).toBeTruthy();
    expect(within(table).getByRole('checkbox', { name: 'É esse' })).toBeTruthy();
    expect(
      within(within(dialog).getByRole('group', { name: 'Filtrar linhas da prévia' }))
        .getAllByRole('button')
        .map((b) => b.textContent?.replace(/\s*\d+$/, '').trim()),
    ).toEqual(['Todas', 'Nova', 'Você já anotou']);
    await user.click(within(dialog).getByRole('button', { name: 'Importar 3 lançamentos' }));
    await closed();
    expect(await screen.findByText(/Você já tinha anotado 1: não ficou repetido\./)).toBeTruthy();
  });
});
