import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { AppSettings } from '@/api/generated/AppSettings';
import type { TxnPage } from '@/api/generated/TxnPage';
import { MOCK_PASSWORD, mockCall } from '@/api/mock';
import { mockInboxAdd } from '@/api/mock/import';
import { todayIso } from '@/lib/format';
import { renderApp } from '@/test/renderApp';

async function seed() {
  const [checking] = (await mockCall('accounts.list', {})) as AccountView[];
  // History: the account and category of the note's first line come from here.
  await mockCall('transactions.create', {
    account_id: checking!.id,
    date: todayIso(),
    amount: -1_100,
    description: 'Padoca Zinabre',
  });
  const at = `@${checking!.name.replace(/\s+/g, '')}`;
  mockInboxAdd(
    'gastos.txt',
    `12,50 padoca zinabre\n4 bala quarzolina ${at} #doce\nsem valor aqui\n`,
  );
  return checking!;
}

async function count(text: string) {
  return ((await mockCall('transactions.query', { text })) as TxnPage).total;
}

async function openNote(user: ReturnType<typeof userEvent.setup>, viaTab = true) {
  if (viaTab) await user.click(screen.getByRole('tab', { name: 'Caixa de entrada' }));
  const list = await screen.findByRole('list', { name: 'Arquivos na caixa de entrada' });
  const row = (await within(list).findByText('gastos.txt')).closest('li')!;
  expect(within(row).getByText(/Anotação rápida \(2 lançamentos\)/)).toBeTruthy();
  // A note is reviewed here, not in the import window.
  expect(within(row).queryByRole('button', { name: 'Importar' })).toBeNull();
  await user.click(within(row).getByRole('button', { name: 'Conferir e lançar gastos.txt' }));
  return { list, dialog: await screen.findByRole('dialog', { name: 'Anotação gastos.txt' }) };
}

describe('quick note in the inbox', () => {
  it('records one line, then all, and keeps the note while lines are unread', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/lancamentos');
    await screen.findByRole('grid', { name: 'Lançamentos' }, { timeout: 15_000 });
    await seed();
    const { dialog } = await openNote(user);
    const drafts = await within(dialog).findByRole('list', { name: 'Lançamentos da anotação' });
    expect(within(drafts).getAllByRole('listitem')).toHaveLength(2);
    // The unread line is shown as written, never dropped.
    const unread = within(dialog).getByRole('region', { name: 'Linhas não lidas' });
    expect(within(unread).getByText(/sem valor aqui/)).toBeTruthy();

    // One by one.
    await user.click(within(dialog).getByRole('button', { name: 'Lançar padoca zinabre' }));
    await waitFor(() => expect(within(drafts).getByText('lançado')).toBeTruthy());
    expect(await count('padoca zinabre')).toBe(2);

    // All the rest: with an unread line the note stays until the person confirms.
    await user.click(within(dialog).getByRole('button', { name: 'Lançar todas' }));
    await waitFor(() => expect(within(drafts).getAllByText('lançado')).toHaveLength(2));
    expect(await count('bala quarzolina')).toBe(1);
    expect(screen.getByRole('dialog', { name: 'Anotação gastos.txt' })).toBeTruthy();
    await user.click(
      within(dialog).getByRole('checkbox', {
        name: 'Tirar da caixa de entrada mesmo com linhas não lidas',
      }),
    );
    await user.click(within(dialog).getByRole('button', { name: 'Lançar todas' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Anotação gastos.txt' })).toBeNull(),
    );
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Conferir e lançar gastos.txt' })).toBeNull(),
    );
    // Ordinary manual transactions, with the tag.
    const page = (await mockCall('transactions.query', { text: 'bala quarzolina' })) as TxnPage;
    expect(page.items[0]!.import_id ?? null).toBeNull();
  });

  it('uses plain wording at the Basic level', async () => {
    const user = userEvent.setup();
    // The Inbox tab is not in the Basic layout; the "Review" notice opens it by address.
    const { queryClient } = renderApp('unlocked', {}, '#/lancamentos?aba=caixa');
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await seed();
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const { dialog } = await openNote(user, false);
    expect(await within(dialog).findByRole('button', { name: 'Lançar tudo' })).toBeTruthy();
    expect(within(dialog).getByText(/O Treasury não entendeu estas linhas/)).toBeTruthy();
  });
});

describe('notes taken with the vault locked', () => {
  it('wait for the unlock and come into the inbox as a quick note to confirm', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('locked', {}, '#/lancamentos?aba=caixa');
    // The quick window, with the vault locked.
    await mockCall('quick.note', {
      amount: 1_250,
      description: 'Padoca Zirconita',
      date: todayIso(),
    });
    await mockCall('quick.note', {
      amount: 300,
      description: 'Chiclete Zoroastro',
      date: todayIso(),
    });
    await user.type(
      await screen.findByLabelText('Senha mestra', {}, { timeout: 15_000 }),
      MOCK_PASSWORD,
    );
    await user.click(screen.getByRole('button', { name: 'Desbloquear' }));
    // History at confirmation time: the account and the category come from here.
    const [checking] = (await mockCall('accounts.list', {})) as AccountView[];
    await mockCall('transactions.create', {
      account_id: checking!.id,
      date: '2026-01-10',
      amount: -1_100,
      description: 'Padoca Zirconita',
    });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    const list = await screen.findByRole(
      'list',
      { name: 'Arquivos na caixa de entrada' },
      { timeout: 15_000 },
    );
    const row = (await within(list).findByText('Anotado com o cofre bloqueado')).closest('li')!;
    expect(within(row).getByText(/Anotação rápida \(2 lançamentos\)/)).toBeTruthy();
    // Nothing is recorded before the confirmation.
    expect(await count('Padoca Zirconita')).toBe(1);
    expect(await count('Chiclete Zoroastro')).toBe(0);
    expect(await mockCall('quick.waiting', {})).toEqual({ waiting: 0 });

    await user.click(
      within(row).getByRole('button', { name: 'Conferir e lançar Anotado com o cofre bloqueado' }),
    );
    const dialog = await screen.findByRole('dialog', {
      name: 'Anotação Anotado com o cofre bloqueado',
    });
    const drafts = await within(dialog).findByRole('list', { name: 'Lançamentos da anotação' });
    expect(within(drafts).getAllByRole('listitem')).toHaveLength(2);
    await user.click(within(dialog).getByRole('button', { name: 'Lançar Padoca Zirconita' }));
    await waitFor(() => expect(within(drafts).getByText('lançado')).toBeTruthy());
    expect(await count('Padoca Zirconita')).toBe(2);
    const page = (await mockCall('transactions.query', { text: 'Padoca Zirconita' })) as TxnPage;
    expect(page.items.filter((t) => t.date === todayIso())[0]).toMatchObject({
      amount: -1_250,
      account_id: checking!.id,
    });
  });
});

describe('Settings › inbox folder', () => {
  it('warns that a cloud-synced folder passes through the person’s cloud', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=preferencias');
    const field = await screen.findByRole(
      'textbox',
      { name: 'Pasta da caixa de entrada' },
      {
        timeout: 15_000,
      },
    );
    expect(screen.queryByRole('note')).toBeNull();
    await user.type(field, '/Users/exemplo/Library/Mobile Documents/com~apple~CloudDocs/Treasury');
    expect((await screen.findByRole('note')).textContent).toMatch(
      /iCloud Drive.*o cofre nunca sai do computador/,
    );
    await user.click(screen.getByRole('button', { name: 'Salvar a pasta' }));
    await waitFor(async () =>
      expect(((await mockCall('settings.get', {})) as AppSettings).inbox_folder).toContain(
        'Mobile Documents',
      ),
    );
    await user.click(screen.getByRole('button', { name: 'Usar a pasta padrão' }));
    await waitFor(() => expect(screen.queryByRole('note')).toBeNull());
  });
});
