import { expect, test, type APIRequestContext } from '@playwright/test';

import { openVault, PASSWORD } from './helpers';

async function core<T>(request: APIRequestContext, cmd: string, args: unknown): Promise<T> {
  const res = await request.post('http://127.0.0.1:7799/api', {
    headers: { Authorization: 'Bearer e2e-token' },
    data: { cmd, args },
  });
  const body = (await res.json()) as { ok: boolean; data?: T; error?: unknown };
  if (!body.ok) throw new Error(`${cmd}: ${JSON.stringify(body.error)}`);
  return body.data as T;
}

/**
 * Noting with the vault locked on the real core (docs/quick-entry.md): `/rapido` keeps the note
 * outside the vault, the unlock brings it into the Inbox as a quick note, and confirming it
 * records the transaction once, with the account suggested from history at that moment.
 */
test('quick window: note while locked, unlock, confirm in the Inbox once', async ({
  page,
  request,
}) => {
  await openVault(page);
  const account = await core<{ id: string }>(request, 'accounts.create', {
    name: 'Carteira Trancada E2E',
    kind: 'checking',
  });
  await core(request, 'transactions.create', {
    account_id: account.id,
    date: '2026-01-14',
    amount: -1_900,
    description: 'Quiosque Zanzibar',
  });
  await core(request, 'vault.lock', null);

  // A fresh load of the window, as the shell opens it (the page still had the unlocked state).
  await page.goto('/#/rapido');
  await page.reload();
  await expect(page.getByText(/O cofre está bloqueado/)).toBeVisible();
  await expect(page.getByLabel('Senha mestra')).toHaveCount(0);
  await page.getByLabel('Valor').fill('7,35');
  await page.getByRole('textbox', { name: 'Descrição' }).fill('Quiosque Zanzibar');
  await page.keyboard.press('Enter');
  // The toast region, not the screen reader's live copy of the same text.
  await expect(page.getByRole('region', { name: /^Notifications/ })).toContainText(
    /Anotado: Quiosque Zanzibar/,
  );
  await expect(page.getByText('1 anotação esperando para conferir')).toBeVisible();
  // Still locked: the note waits outside the vault, and only its count is readable.
  expect(await core<{ state: string }>(request, 'vault.status', null)).toMatchObject({
    state: 'locked',
  });
  expect(await core(request, 'quick.waiting', null)).toEqual({ waiting: 1 });

  // Unlocking in the main window: the note is in the Inbox, nothing recorded yet.
  await page.goto('/#/lancamentos?aba=caixa');
  await page.getByLabel('Senha mestra').fill(PASSWORD);
  await page.getByRole('button', { name: 'Desbloquear' }).click();
  const list = page.getByRole('list', { name: 'Arquivos na caixa de entrada' });
  const open = list.getByRole('button', {
    name: 'Conferir e lançar Anotado com o cofre bloqueado',
  });
  await expect(open).toHaveCount(1);
  expect(await core(request, 'quick.waiting', null)).toEqual({ waiting: 0 });
  const before = await core<{ items: { amount: number }[] }>(request, 'transactions.query', {
    text: 'Quiosque Zanzibar',
    limit: 10,
  });
  expect(before.items.map((t) => t.amount)).toEqual([-1_900]);

  await open.click();
  const dialog = page.getByRole('dialog', { name: 'Anotação Anotado com o cofre bloqueado' });
  await dialog.getByRole('button', { name: 'Lançar todas' }).click();
  await expect(dialog).toBeHidden();

  const after = await core<{ items: { amount: number; account_id: string; kind: string }[] }>(
    request,
    'transactions.query',
    { text: 'Quiosque Zanzibar', limit: 10 },
  );
  expect(after.items.map((t) => t.amount).sort((a, b) => a - b)).toEqual([-1_900, -735]);
  expect(after.items.find((t) => t.amount === -735)).toMatchObject({
    account_id: account.id,
    kind: 'expense',
  });
  // A second confirmation records nothing more, and no other item shows up.
  const items = await core<{ id: string; filename: string }[]>(request, 'import.inbox_list', {
    include_done: true,
  });
  const item = items.find((i) => i.filename === 'Anotado com o cofre bloqueado')!;
  const again = await core<{ created: string[] }>(request, 'import.note_commit', {
    inbox_id: item.id,
    lines: [{ line: 1 }],
  });
  expect(again.created).toEqual([]);
  expect(items.filter((i) => i.filename === 'Anotado com o cofre bloqueado')).toHaveLength(1);
});
