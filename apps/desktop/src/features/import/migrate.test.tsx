import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { MigrateDetect } from '@/api/generated/MigrateDetect';
import type { NextStep } from '@/api/generated/NextStep';
import type { TxnPage } from '@/api/generated/TxnPage';
import { mockCall } from '@/api/mock';
import { extraMockHandler, registerMockHandlers } from '@/api/mockRegistry';
import { renderApp } from '@/test/renderApp';

import { useImportHub } from './importHub';

/** History from another app: two accounts, a parent and child category, a transfer. */
const CSV = [
  'Data;Conta;Categoria;Descrição;Valor;Tags;Tipo',
  '05/09/2026;Conta Zinabre;Lazer Quartzo > Pintura;Loja Ocre;-82,40;casa;Despesa',
  '06/09/2026;Conta Zinabre;Lazer Quartzo;Clube Ocre;-120,00;;Despesa',
  '07/09/2026;Conta Zinabre;Renda Zinabre;Firma Altaneira;5.000,00;;Receita',
  '08/09/2026;Conta Zinabre;;Para a reserva;-300,00;;Transferência',
  '08/09/2026;Reserva Nimbo;;Da conta;300,00;;Transferência',
].join('\n');

const file = () => new File([CSV], 'historico.csv', { type: 'text/csv' });
const b64 = (s: string) => btoa(String.fromCharCode(...new TextEncoder().encode(s)));

const TITLE = 'Trazer o histórico de outro app';

async function openWizard(before?: () => Promise<void>) {
  const user = userEvent.setup();
  const { queryClient } = renderApp('unlocked', {}, '#/lancamentos?migrar=1');
  await before?.();
  await act(async () => {
    await queryClient.invalidateQueries();
  });
  return { user, queryClient };
}

describe('bringing the history from another app', () => {
  const original = extraMockHandler('attention.next_step')!;
  afterEach(() => {
    registerMockHandlers({ 'attention.next_step': original });
    useImportHub.setState({ open: false, migrateOpen: false });
  });

  it('the mock recognises the columns by header, as the core does', async () => {
    renderApp('unlocked');
    const d = (await mockCall('import.migrate_detect', {
      filename: 'h.csv',
      content_base64: b64(CSV),
    })) as MigrateDetect;
    expect(d.mapping.account_column).toBe('1');
    expect(d.mapping.category_column).toBe('2');
    expect(d.mapping.description_column).toBe('3');
    expect(d.mapping.amount_column).toBe('4');
    expect(d.mapping.tags_column).toBe('5');
    expect(d.mapping.kind_column).toBe('6');
  });

  it('goes through columns, accounts, categories and preview, in one change set', async () => {
    const { user } = await openWizard();
    const dialog = await screen.findByRole('dialog', { name: TITLE }, { timeout: 15_000 });
    await user.upload(within(dialog).getByLabelText('Arquivo do outro app'), file());
    expect(
      await within(dialog).findByText(/5 linhas\. As colunas foram reconhecidas/),
    ).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Continuar' }));

    // Accounts: both are new (the vault has none with these names).
    const zinabre = await within(dialog).findByRole('group', { name: 'Conta Zinabre' });
    expect(within(zinabre).getByText(/4 lançamentos/)).toBeTruthy();
    expect(within(dialog).getByRole('group', { name: 'Reserva Nimbo' })).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Continuar' }));

    // Categories: parent and child, and the income one.
    expect(await within(dialog).findByText('Lazer Quartzo > Pintura')).toBeTruthy();
    expect(within(dialog).getByText('Renda Zinabre')).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Gerar prévia' }));

    // Preview: per account, and the transfer pair to link.
    expect(await within(dialog).findByText(/5 novos · 0 já anotados à mão/)).toBeTruthy();
    const pairs = within(dialog).getByRole('region', { name: 'Transferências entre as contas' });
    expect(within(pairs).getByRole('checkbox', { name: /de Conta Zinabre para Reserva Nimbo/ }));
    await user.click(within(dialog).getByRole('button', { name: 'Trazer 5 lançamentos' }));

    // Balance check: the difference goes on the first day of the history.
    expect(await within(dialog).findByText('Confira o saldo de cada conta')).toBeTruthy();
    const accounts = (await mockCall('accounts.list', {})) as AccountView[];
    const created = accounts.find((a) => a.name === 'Conta Zinabre')!;
    expect(accounts.some((a) => a.name === 'Reserva Nimbo')).toBe(true);
    const row = within(dialog).getByRole('group', { name: 'Conta Zinabre' });
    await user.type(within(row).getByLabelText('Saldo hoje'), '5000');
    await user.click(within(row).getByRole('button', { name: 'Conferir' }));
    expect(await within(row).findByText('Saldo ajustado desde o primeiro dia.')).toBeTruthy();
    const page = (await mockCall('transactions.query', { account_ids: [created.id] })) as TxnPage;
    const adjustment = page.items.find((t) => t.kind === 'adjustment')!;
    expect(adjustment.date).toBe('2026-09-05');
    const linked = page.items.filter((t) => t.transfer_id);
    expect(linked).toHaveLength(1);
    await user.click(within(dialog).getByRole('button', { name: 'Concluir' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: TITLE })).toBeNull());
  });

  it('opens from the import window', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/lancamentos');
    await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
    act(() => useImportHub.getState().setOpen(true));
    const hub = await screen.findByRole('dialog', { name: /Importar arquivos/ });
    await user.click(within(hub).getByRole('button', { name: 'Trazer de outro app' }));
    expect(await screen.findByRole('dialog', { name: TITLE })).toBeTruthy();
  });

  it('at the Basic level: plain wording, the optional columns folded, and on first use', async () => {
    const step = original({}) as NextStep;
    registerMockHandlers({
      'attention.next_step': () => ({
        ...step,
        alt_action: 'Se você já usava outro app ou uma planilha…',
        alt_route: '/lancamentos?migrar=1',
      }),
    });
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/');
    await screen.findByRole('region', { name: 'Seu próximo passo' }, { timeout: 15_000 });
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    // First use: the second option, right after noting an expense.
    const note = await screen.findByRole('button', { name: 'Anotar um gasto' });
    // (the next step card offers it too)
    const all = await screen.findAllByRole('button', { name: 'Trazer de outro app' });
    expect(all).toHaveLength(2);
    const bring = note.nextElementSibling as HTMLElement;
    expect(all).toContain(bring);
    await user.click(bring);
    const dialog = await screen.findByRole('dialog', {
      name: 'Trazer o que você anotava em outro lugar',
    });
    await user.upload(within(dialog).getByLabelText('Arquivo do outro app'), file());
    await within(dialog).findByText(/5 linhas/);
    // Account and category are in view; tags, notes, kind and member wait under "More options".
    expect(within(dialog).getByLabelText('Conta')).toBeTruthy();
    expect(within(dialog).getByLabelText('Categoria')).toBeTruthy();
    expect(within(dialog).queryByLabelText('Tags')).toBeNull();
    await user.click(within(dialog).getByRole('button', { name: 'Mais opções' }));
    expect(within(dialog).getByLabelText('Tags')).toBeTruthy();
  });
});
