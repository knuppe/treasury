import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { Member } from '@/api/generated/Member';
import { mockCall } from '@/api/mock';
import { find } from '@/api/mock/ledger/store';
import { renderApp } from '@/test/renderApp';

/** Statement with three invented purchases. */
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
    '<BANKACCTFROM><BANKID>0077<BRANCHID>0001<ACCTID>66666-2<ACCTTYPE>CHECKING</BANKACCTFROM>',
    `<BANKTRANLIST><DTSTART>${d(6)}<DTEND>${d(1)}`,
    trn(5, 'M-1', '-12.50', 'QUIOSQUE BRISA'),
    trn(4, 'M-2', '-9.80', 'BANCA DO LARGO'),
    trn(3, 'M-3', '-15.00', 'FLORICULTURA LIS'),
    `</BANKTRANLIST><LEDGERBAL><BALAMT>100.00<DTASOF>${d(1)}</LEDGERBAL></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>`,
  ].join('\n');
  return new File([body], 'extrato-membros.ofx', { type: 'application/x-ofx' });
}

/** Opens the preview on the default checking account, with `holders` (how many) as holders. */
async function openPreview(holders: number) {
  const user = userEvent.setup();
  const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
  await screen.findByRole('grid', { name: 'Lançamentos' });
  const accounts = (await mockCall('accounts.list', {})) as AccountView[];
  const account = accounts.find((a) => a.name === 'Itaú Conta Corrente')!;
  const members = (await mockCall('household.list_members', {})) as Member[];
  expect(members.length).toBeGreaterThanOrEqual(2);
  await mockCall('accounts.update', {
    id: account.id,
    member_ids: members.slice(0, holders).map((m) => m.id),
  });
  await act(async () => {
    await queryClient.invalidateQueries();
  });
  await user.keyboard('i');
  const dialog = await screen.findByRole('dialog', { name: 'Importar extrato' });
  await user.upload(within(dialog).getByLabelText('Arquivo do banco'), ofx());
  await user.click(await within(dialog).findByRole('button', { name: 'Gerar prévia' }));
  const table = await within(dialog).findByRole('table', { name: 'Prévia da importação' });
  return { user, dialog, table, members };
}

const headers = (table: HTMLElement) =>
  within(table)
    .getAllByRole('columnheader')
    .map((h) => h.textContent?.trim())
    .filter(Boolean);

async function imported(description: string) {
  const page = (await mockCall('transactions.query', { text: description })) as {
    items: { id: string }[];
  };
  const row = find('txn', page.items[0]!.id)!;
  return { member_id: row.member_id, member_origin: row.member_origin };
}

describe('"whose was it?" in the import preview', () => {
  it('single holder: the column waits in the picker and the holder is inherited', async () => {
    const { user, dialog, table, members } = await openPreview(1);
    expect(headers(table)).not.toContain('Membro');
    expect(within(dialog).queryByText('Membro das linhas marcadas')).toBeNull();
    await user.click(within(dialog).getByRole('button', { name: 'Importar 3 lançamentos' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Importar extrato' })).toBeNull(),
    );
    expect(await imported('quiosque brisa')).toEqual({
      member_id: members[0]!.id,
      member_origin: 'auto',
    });
  });

  it('joint account: the column shows, per row and for the checked rows', async () => {
    const { user, dialog, table, members } = await openPreview(2);
    expect(headers(table)).toContain('Membro');
    const row1 = within(table).getByRole('combobox', { name: 'Membro da linha 1' });
    expect((row1 as HTMLSelectElement).selectedOptions[0]!.textContent).toBe(
      'Automático (Família)',
    );
    // All checked rows to the second member, then row 2 explicitly to the family.
    await user.selectOptions(
      within(dialog).getByRole('combobox', { name: 'Membro das linhas marcadas' }),
      members[1]!.name,
    );
    for (const n of [1, 2, 3])
      expect(
        within(table).getByRole<HTMLSelectElement>('combobox', { name: `Membro da linha ${n}` })
          .value,
      ).toBe(members[1]!.id);
    await user.selectOptions(
      within(table).getByRole('combobox', { name: 'Membro da linha 2' }),
      'Família',
    );
    // Row 3 back to automatic: stays with the joint account's family, not chosen by hand.
    await user.selectOptions(
      within(table).getByRole('combobox', { name: 'Membro da linha 3' }),
      'Automático (Família)',
    );
    await user.click(within(dialog).getByRole('button', { name: 'Importar 3 lançamentos' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Importar extrato' })).toBeNull(),
    );
    expect(await imported('quiosque brisa')).toEqual({
      member_id: members[1]!.id,
      member_origin: 'manual',
    });
    expect(await imported('banca do largo')).toEqual({ member_id: null, member_origin: 'manual' });
    expect(await imported('floricultura lis')).toEqual({ member_id: null, member_origin: null });
  });
});
