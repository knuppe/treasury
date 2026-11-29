import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { Rule } from '@/api/generated/Rule';
import type { TxnPage } from '@/api/generated/TxnPage';
import { mockCall } from '@/api/mock';
import { todayIso } from '@/lib/format';
import { renderApp } from '@/test/renderApp';

/** Invented merchants, dated today so they sit at the top of the list. */
async function seed(
  queryClient: { invalidateQueries: () => Promise<void> },
  descriptions: string[],
) {
  await screen.findByRole('grid', { name: 'Lançamentos' });
  const accounts = (await mockCall('accounts.list', {})) as AccountView[];
  const account = accounts.find((a) => a.kind === 'checking')!;
  for (const description of descriptions)
    await mockCall('transactions.create', {
      account_id: account.id,
      date: todayIso(),
      amount: -1_890,
      description,
    });
  await act(async () => {
    await queryClient.invalidateQueries();
  });
}

async function categorize(user: ReturnType<typeof userEvent.setup>, description: string) {
  await screen.findByRole('grid', { name: 'Lançamentos' });
  await user.click(
    await screen.findByRole(
      'button',
      { name: new RegExp(`^Categoria de ${description}`) },
      { timeout: 15_000 },
    ),
  );
  await user.type(await screen.findByRole('combobox', { name: /^Buscar categoria/ }), 'Padaria');
  await user.click(await screen.findByRole('option', { name: /Padaria/ }));
}

const offerTitle = /Usar Alimentação › Padaria sempre para “sorveteria cristal”\?/;

const category = async (text: string) =>
  ((await mockCall('transactions.query', { text })) as TxnPage).items.map((t) => t.category_path);

describe('rule offered after a category change', () => {
  it('offers the rule when the merchant has another transaction, and creates it', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
    await seed(queryClient, ['SORVETERIA CRISTAL 01', 'SORVETERIA CRISTAL 02']);
    await categorize(user, 'SORVETERIA CRISTAL 01');
    const notice = (await screen.findByText(offerTitle)).closest('li')!;
    expect(within(notice).getByText('Resolve mais 1 sem categoria')).toBeTruthy();
    await user.click(within(notice).getByRole('button', { name: 'Criar regra' }));
    await waitFor(async () =>
      expect(await category('sorveteria cristal')).toEqual([
        'Alimentação › Padaria',
        'Alimentação › Padaria',
      ]),
    );
    const rules = (await mockCall('rules.list', {})) as Rule[];
    expect(rules.filter((r) => r.conditions[0]?.value === 'sorveteria')).toHaveLength(1);
  });

  it('"do not suggest" turns the offer off; a merchant seen once gets none', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
    await seed(queryClient, ['SORVETERIA CRISTAL 01', 'SORVETERIA CRISTAL 02', 'TABACARIA ORION']);
    await categorize(user, 'TABACARIA ORION');
    await waitFor(async () =>
      expect(await category('tabacaria orion')).toEqual(['Alimentação › Padaria']),
    );
    expect(screen.queryByText(/sempre para “tabacaria orion”/)).toBeNull();

    await categorize(user, 'SORVETERIA CRISTAL 01');
    const notice = (await screen.findByText(offerTitle)).closest('li')!;
    const before = ((await mockCall('rules.list', {})) as Rule[]).length;
    await user.click(within(notice).getByRole('button', { name: 'Não sugerir' }));
    await waitFor(() => expect(screen.queryByText(offerTitle)).toBeNull());
    expect(((await mockCall('rules.list', {})) as Rule[]).length).toBe(before);
    expect(await mockCall('rules.offer_for_txn', { txn_ids: [] })).toBeNull();
    const [id] = (
      (await mockCall('transactions.query', { text: 'sorveteria cristal 01' })) as TxnPage
    ).items;
    expect(await mockCall('rules.offer_for_txn', { txn_id: id!.id })).toBeNull();
  });
});
