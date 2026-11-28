import { expect, test, type Page } from '@playwright/test';

import { openVault } from './helpers';

/** Settings › Profile: picks the interface mode the way a person does. */
async function chooseMode(page: Page, name: RegExp): Promise<void> {
  await page.evaluate(() => {
    window.location.hash = '#/ajustes?secao=perfil';
  });
  const levels = page.getByRole('radiogroup', { name: 'Nível de experiência' });
  await levels.getByRole('radio', { name }).click();
  // The wording changes with the mode and the screen is drawn again: look the group up anew.
  await expect(
    page.getByRole('radiogroup', { name: 'Nível de experiência' }).getByRole('radio', { name }),
  ).toHaveAttribute('aria-checked', 'true');
}

/**
 * Basic mode on the real core (docs/profile.md): an account with four fields and an expense
 * with five, in everyday words, with the rest one click away. The vault goes back to the full
 * mode at the end, for the scenarios that follow.
 */
test('basic mode: short forms, few tabs and plain words', async ({ page }) => {
  await openVault(page);
  // A vault created just now still lands on the dashboard after the welcome; wait for it, or
  // that navigation would undo the one to Settings.
  await expect(page.getByRole('heading', { level: 1, name: /Painel/ })).toBeVisible();
  await chooseMode(page, /Básico/);
  try {
    // Accounts: the form asks for the essentials; the bank reference waits under "Mais opções".
    await page.evaluate(() => {
      window.location.hash = '#/contas';
    });
    await expect(page.getByText('Suas contas e cartões, com o saldo de cada um.')).toBeVisible();
    await page.getByRole('button', { name: 'Nova conta' }).first().click();
    const form = page.getByRole('dialog', { name: 'Nova conta' });
    await expect(form.getByText('Banco ou corretora')).toBeVisible();
    await expect(form.getByText('Agência')).toHaveCount(0);
    await form.getByRole('button', { name: 'Mais opções' }).click();
    await expect(form.getByText('Agência')).toBeVisible();
    await form.getByRole('button', { name: 'Mais opções' }).click();
    await form.getByLabel('Nome').fill('Conta do modo básico');
    await form.getByLabel(/Quanto há na conta para começar/).fill('500,00');
    await form.getByRole('button', { name: 'Criar conta' }).click();
    await expect(form).toBeHidden();
    await expect(page.getByRole('main')).toContainText('Conta do modo básico');

    // Transactions: three tabs and "Mais"; the new transaction is saved with five fields.
    await page.evaluate(() => {
      window.location.hash = '#/lancamentos';
    });
    await expect(page.getByRole('heading', { level: 1, name: /Lançamentos/ })).toBeVisible();
    const tabs = page.getByRole('tablist', { name: 'Seções de lançamentos' });
    await expect(tabs.getByRole('tab')).toHaveText(['Lançamentos', 'Recorrências', 'Importações']);
    await expect(tabs.getByRole('button', { name: 'Mais' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Transferência' })).toHaveCount(0);
    await page.waitForLoadState('networkidle');
    const dialog = page.getByRole('dialog', { name: 'Novo lançamento' });
    await expect(async () => {
      await page
        .getByRole('button', { name: /Novo lançamento/ })
        .first()
        .click();
      await expect(dialog).toBeVisible({ timeout: 2000 });
    }).toPass();
    await expect(dialog.getByText('Tags')).toHaveCount(0);
    await dialog.getByLabel('Conta', { exact: true }).click();
    await page.getByRole('option', { name: 'Conta do modo básico' }).click();
    await dialog.getByLabel('Descrição').fill('Feira do modo básico');
    await dialog.getByLabel(/Valor \(BRL\)/).fill('12,30');
    await dialog.getByRole('button', { name: 'Salvar' }).click();
    await expect(dialog).toBeHidden();
    await expect(
      page.getByRole('gridcell', { name: 'Feira do modo básico', exact: true }),
    ).toBeVisible();
  } finally {
    await chooseMode(page, /Completo/);
  }
  // Back in the full mode, everything is in view again.
  await page.evaluate(() => {
    window.location.hash = '#/lancamentos';
  });
  await expect(page.getByRole('button', { name: 'Transferência' })).toBeVisible();
  await expect(
    page.getByRole('tablist', { name: 'Seções de lançamentos' }).getByRole('tab'),
  ).toHaveCount(6);
});
