import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { Category } from '@/api/generated/Category';
import type { Rule } from '@/api/generated/Rule';
import type { TxnPage } from '@/api/generated/TxnPage';
import { mockCall } from '@/api/mock';
import { addDays } from '@/api/mock/ledger/dates';
import { patch } from '@/api/mock/ledger/store';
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

  describe('a nameless transfer (Pix, TED) with the same amount', () => {
    /** Two older TEDs of the same amount already in the category, and the one to categorize. */
    async function seedPix(queryClient: { invalidateQueries: () => Promise<void> }) {
      await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
      const accounts = (await mockCall('accounts.list', {})) as AccountView[];
      const account = accounts.find((a) => a.kind === 'checking')!;
      const cats = (await mockCall('categories.list', {})) as Category[];
      const bakery = cats.find((c) => c.name === 'Padaria')!;
      for (const [description, days] of [
        ['0611 TED ENVIADA', 7],
        ['1311 TED ENVIADA', 14],
      ] as const) {
        const { id } = (await mockCall('transactions.create', {
          account_id: account.id,
          date: addDays(todayIso(), -days),
          amount: -18_000,
          description,
        })) as { id: string };
        patch('txn', id, { category_id: bakery.id });
      }
      await mockCall('transactions.create', {
        account_id: account.id,
        date: todayIso(),
        amount: -18_000,
        description: 'TED ENVIADA',
      });
      await act(async () => {
        await queryClient.invalidateQueries();
      });
    }

    it('offers a rule by text, amount and account, and creates it', async () => {
      const user = userEvent.setup();
      const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
      await seedPix(queryClient);
      await categorize(user, 'TED ENVIADA');
      const notice = (
        await screen.findByText(/^TED de R\$\s180,00 nesta conta = Padaria\?$/)
      ).closest('li')!;
      await user.click(within(notice).getByRole('button', { name: 'Criar regra' }));
      await waitFor(async () => {
        const rules = (await mockCall('rules.list', {})) as Rule[];
        const rule = rules.find((r) => r.conditions.some((c) => c.field === 'amount'));
        expect(rule?.conditions.map((c) => c.field)).toEqual([
          'description',
          'amount',
          'account_id',
        ]);
      });
    });

    it('uses plain wording at the Basic level and "do not suggest" turns it off', async () => {
      const user = userEvent.setup();
      const { queryClient } = renderApp('unlocked', {}, '#/lancamentos');
      await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
      await seedPix(queryClient);
      await categorize(user, 'TED ENVIADA');
      const title = /Todo TED de R\$\s180,00 desta conta é Padaria\?/;
      const notice = (await screen.findByText(title)).closest('li')!;
      await user.click(within(notice).getByRole('button', { name: 'Não sugerir' }));
      await waitFor(() => expect(screen.queryByText(title)).toBeNull());
      const [pix] = (
        (await mockCall('transactions.query', { text: 'ted enviada' })) as TxnPage
      ).items.filter((t) => t.description === 'TED ENVIADA');
      expect(await mockCall('rules.offer_for_txn', { txn_id: pix!.id })).toBeNull();
    });
  });
});
