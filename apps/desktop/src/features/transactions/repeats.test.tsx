/**
 * Old repeats: the same expense noted by hand and imported in the same account (from before the
 * import adopted noted transactions). Notice above the transactions, review pair by pair with
 * what stays, what moves over or would be lost, and nothing leaves without confirmation.
 */
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { QueryClient } from '@tanstack/react-query';
import { describe, expect, it } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { Category } from '@/api/generated/Category';
import type { NotedRepeat } from '@/api/generated/NotedRepeat';
import type { TxnView } from '@/api/generated/TxnView';
import { mockCall } from '@/api/mock';
import { patch } from '@/api/mock/ledger/store';
import { renderApp } from '@/test/renderApp';

const mk = async (account: string, date: string, description: string, amount = -3_175) =>
  (
    (await mockCall('transactions.create', {
      account_id: account,
      date,
      amount,
      description,
    })) as { id: string }
  ).id;

async function seed(queryClient: QueryClient, importedCategory: 'none' | 'other' = 'none') {
  // The mock seed has a coincidence of its own (same amount a day apart): set it aside.
  for (const r of (await mockCall('transactions.noted_repeats', {})) as NotedRepeat[])
    await mockCall('transactions.ignore_repeat', {
      noted_id: r.noted.id,
      imported_id: r.imported.id,
    });
  const accounts = (await mockCall('accounts.list', {})) as AccountView[];
  const checking = accounts.find((a) => a.kind === 'checking')!;
  const cats = (await mockCall('categories.list', {})) as Category[];
  const [c1, c2] = cats.filter((c) => c.kind === 'expense');
  const noted = await mk(checking.id, '2026-03-10', 'Quitanda Zéfiro');
  const imported = await mk(checking.id, '2026-03-11', 'PAG*QUITANDA ZEFIRO LTDA');
  patch('txn', noted, { category_id: importedCategory === 'other' ? c1!.id : null });
  patch('txn', imported, {
    import_id: 'lote-antigo',
    external_id: 'FIT-ZEF-1',
    category_id: c2!.id,
  });
  await act(async () => {
    await queryClient.invalidateQueries();
  });
  return { noted, imported, checking };
}

describe('04 · Lançamentos › noted and imported', () => {
  it('keeps the noted one with the bank data and carries the category over', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
    await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
    const { noted, imported } = await seed(queryClient);
    const notice = await screen.findByText(/1 lançamento anotado à mão também veio do extrato/);
    await user.click(
      within(notice.closest('[role="status"]')!).getByRole('button', { name: 'Revisar' }),
    );
    const dialog = await screen.findByRole('dialog', { name: 'Anotados e importados' });
    const list = within(dialog).getByRole('list', { name: 'Repetidos encontrados' });
    expect(within(list).getByText(/Fica \(anotado\)/)).toBeTruthy();
    expect(within(list).getByText(/Sai \(importado\)/)).toBeTruthy();
    expect(within(list).getByText(/Passa para o que fica: categoria/)).toBeTruthy();
    expect(
      within(list).getByRole<HTMLInputElement>('checkbox', { name: /Resolver Quitanda Zéfiro/ })
        .checked,
    ).toBe(true);
    await user.click(within(dialog).getByRole('button', { name: 'Resolver 1 repetido' }));
    expect(await screen.findByText('1 repetido resolvido')).toBeTruthy();
    await waitFor(() => expect(screen.queryByText(/também veio do extrato/)).toBeNull());
    await expect(mockCall('transactions.get', { id: imported })).rejects.toBeTruthy();
    const kept = (await mockCall('transactions.get', { id: noted })) as TxnView;
    expect(kept.date).toBe('2026-03-11');
    expect(kept.external_id).toBe('FIT-ZEF-1');
    expect(kept.category_id).not.toBeNull();
    expect(kept.description).toBe('Quitanda Zéfiro');
  });

  it('leaves a pair with two categories unchecked, with the reason', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
    await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
    const { imported } = await seed(queryClient, 'other');
    const notice = await screen.findByText(/também veio do extrato/);
    await user.click(
      within(notice.closest('[role="status"]')!).getByRole('button', { name: 'Revisar' }),
    );
    const dialog = await screen.findByRole('dialog', { name: 'Anotados e importados' });
    expect(within(dialog).getByText(/Assim se perde: categoria/)).toBeTruthy();
    const box = within(dialog).getByRole<HTMLInputElement>('checkbox', {
      name: /Resolver Quitanda Zéfiro/,
    });
    expect(box.checked).toBe(false);
    expect(
      within(dialog).getByRole<HTMLButtonElement>('button', { name: /Resolver 0 repetido/ })
        .disabled,
    ).toBe(true);
    // "Not a repeat": the pair goes away and nothing is deleted.
    await user.click(within(dialog).getByRole('button', { name: 'Não é repetido' }));
    await waitFor(() => expect(screen.queryByText(/também veio do extrato/)).toBeNull());
    expect(((await mockCall('transactions.get', { id: imported })) as TxnView).id).toBe(imported);
  });

  it('uses plain wording at the Basic level', async () => {
    const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
    await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await seed(queryClient);
    expect(
      await screen.findByText(/1 gasto aparece duas vezes: você anotou e o banco também trouxe/),
    ).toBeTruthy();
    expect(screen.getByText(/Contam em dobro até você revisar/)).toBeTruthy();
  });
});
