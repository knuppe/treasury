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
 * Quick window on the real core (docs/quick-entry.md): with the vault locked, `/rapido` unlocks
 * it on request, completes the account and category from the history and saves with Enter a normal
 * manual transaction that the history can undo.
 */
test('quick window: unlock, complete from history and save with Enter', async ({
  page,
  request,
}) => {
  await openVault(page);
  const account = await core<{ id: string }>(request, 'accounts.create', {
    name: 'Carteira Rápida E2E',
    kind: 'checking',
  });
  await core(request, 'transactions.create', {
    account_id: account.id,
    date: '2026-01-12',
    amount: -2_150,
    description: 'Feira Quintino Bocaiúva',
  });
  await core(request, 'vault.lock', null);

  await page.goto('/#/rapido');
  // Locked, the window opens on the note kept outside the vault; "Desbloquear" brings the form.
  await page.getByRole('button', { name: 'Desbloquear' }).click();
  await page.getByLabel('Senha mestra').fill(PASSWORD);
  await page.getByRole('button', { name: 'Desbloquear' }).click();
  await page.getByLabel('Valor').fill('12,34');
  await page.getByRole('combobox', { name: 'Descrição' }).fill('Feira Quin');
  await expect(page.getByRole('option', { name: /Feira Quintino Bocaiúva/ })).toBeVisible();
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  // The toast region, not the screen reader's live copy of the same text.
  await expect(page.getByRole('region', { name: /^Notifications/ })).toContainText(
    /Lançamento anotado: Feira Quintino Bocaiúva/,
  );

  const found = await core<{ items: { amount: number; account_id: string; kind: string }[] }>(
    request,
    'transactions.query',
    { text: 'Feira Quintino', limit: 10 },
  );
  expect(found.items.map((t) => t.amount).sort((a, b) => a - b)).toEqual([-2_150, -1_234]);
  const noted = found.items.find((t) => t.amount === -1_234)!;
  expect(noted).toMatchObject({ account_id: account.id, kind: 'expense' });

  // Undo, as any other change made in the app.
  await page.getByRole('button', { name: 'Desfazer' }).click();
  await expect
    .poll(async () => {
      const after = await core<{ items: unknown[] }>(request, 'transactions.query', {
        text: 'Feira Quintino',
        limit: 10,
      });
      return after.items.length;
    })
    .toBe(1);
});
