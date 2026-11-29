import { expect, test, type Page } from '@playwright/test';

import { openVault } from './helpers';

/** A date `days` before today in the app's time zone, as `YYYY-MM-DD`. */
function daysAgo(days: number): string {
  const d = new Date(Date.now() - days * 86_400_000);
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'America/Sao_Paulo' }).format(d);
}

/** `YYYY-MM-DD` → `dd/mm/yyyy`, the way the screens show it in pt-BR. */
function br(iso: string): string {
  const [y, m, d] = iso.split('-');
  return `${d}/${m}/${y}`;
}

/** A checking-account OFX with invented rows (date, amount, bank id, text). */
function ofx(rows: { date: string; amount: string; id: string; memo: string }[]): string {
  const day = (iso: string) => `${iso.replaceAll('-', '')}000000[-3:BRT]`;
  const lines = rows
    .map(
      (r) => `          <STMTTRN>
            <TRNTYPE>DEBIT</TRNTYPE>
            <DTPOSTED>${day(r.date)}</DTPOSTED>
            <TRNAMT>${r.amount}</TRNAMT>
            <FITID>${r.id}</FITID>
            <MEMO>${r.memo}</MEMO>
          </STMTTRN>`,
    )
    .join('\n');
  return `<?xml version="1.0" encoding="UTF-8"?>
<?OFX OFXHEADER="200" VERSION="211" SECURITY="NONE" OLDFILEUID="NONE" NEWFILEUID="NONE"?>
<OFX>
  <SIGNONMSGSRSV1>
    <SONRS>
      <STATUS><CODE>0</CODE><SEVERITY>INFO</SEVERITY></STATUS>
      <DTSERVER>${day(daysAgo(0))}</DTSERVER>
      <LANGUAGE>POR</LANGUAGE>
    </SONRS>
  </SIGNONMSGSRSV1>
  <BANKMSGSRSV1>
    <STMTTRNRS>
      <TRNUID>1</TRNUID>
      <STATUS><CODE>0</CODE><SEVERITY>INFO</SEVERITY></STATUS>
      <STMTRS>
        <CURDEF>BRL</CURDEF>
        <BANKACCTFROM>
          <BANKID>0999</BANKID>
          <BRANCHID>4321</BRANCHID>
          <ACCTID>55501-9</ACCTID>
          <ACCTTYPE>CHECKING</ACCTTYPE>
        </BANKACCTFROM>
        <BANKTRANLIST>
          <DTSTART>${day(daysAgo(5))}</DTSTART>
          <DTEND>${day(daysAgo(0))}</DTEND>
${lines}
        </BANKTRANLIST>
      </STMTRS>
    </STMTTRNRS>
  </BANKMSGSRSV1>
</OFX>
`;
}

async function goTo(page: Page, hash: string): Promise<void> {
  await page.evaluate((h) => {
    window.location.hash = h;
  }, hash);
}

const ACCOUNT = 'Conta Lumen E2E';
const FILE = 'extrato-lumen-e2e.ofx';

/**
 * Stage 1 of the import on the real core (docs/import-matching.md, docs/learned-rules.md): a
 * bank row that is an expense noted by hand comes as "Já anotado" and adopts it; a category
 * picked on one row fills the similar row and, with "Lembrar sempre", becomes a rule in the
 * import's change set. Undoing the import removes the rule and the imported rows and puts the
 * noted expense back as it was.
 */
test('import: already-noted match, similar rows and the learned rule, all undone', async ({
  page,
}) => {
  const noted = daysAgo(2);
  const bank = daysAgo(1);
  await openVault(page);
  await expect(page.getByRole('heading', { level: 1, name: /Painel/ })).toBeVisible();

  // An account of its own, so the matches look only at this scenario's transactions.
  await goTo(page, '#/contas');
  await page.getByRole('button', { name: 'Nova conta' }).first().click();
  const accountForm = page.getByRole('dialog', { name: 'Nova conta' });
  await accountForm.getByLabel('Nome').fill(ACCOUNT);
  await accountForm.getByLabel(/Saldo inicial/).fill('800,00');
  await accountForm.getByRole('button', { name: 'Criar conta' }).click();
  await expect(accountForm).toBeHidden();
  await expect(page.getByRole('main')).toContainText(ACCOUNT);

  // 1. The expense noted by hand, two days ago.
  await goTo(page, '#/lancamentos?periodo=tudo');
  await expect(page.getByRole('heading', { level: 1, name: /Lançamentos/ })).toBeVisible();
  await page.waitForLoadState('networkidle');
  const txnDialog = page.getByRole('dialog', { name: 'Novo lançamento' });
  await expect(async () => {
    await page
      .getByRole('button', { name: /Novo lançamento/ })
      .first()
      .click();
    await expect(txnDialog).toBeVisible({ timeout: 2000 });
  }).toPass();
  await txnDialog.getByLabel('Conta', { exact: true }).click();
  await page.getByRole('option', { name: ACCOUNT }).click();
  await txnDialog.getByLabel('Data', { exact: true }).fill(br(noted));
  await txnDialog.getByLabel('Descrição').fill('Padaria Lumen');
  await txnDialog.getByLabel(/Valor \(BRL\)/).fill('12,50');
  await txnDialog.getByRole('button', { name: 'Lançar' }).click();
  await expect(txnDialog).toBeHidden();
  const notedRow = page.getByRole('row').filter({ hasText: 'Padaria Lumen' });
  await expect(notedRow).toHaveCount(1);
  await expect(notedRow).toContainText(br(noted));

  // 2. The statement: the bakery a day later, and two rows of a merchant with no category.
  await goTo(page, '#/lancamentos?aba=importacoes');
  const wizard = page.getByRole('dialog', { name: 'Importar extrato' });
  await expect(async () => {
    await page.getByRole('button', { name: 'Importar extrato' }).first().click();
    await expect(wizard).toBeVisible({ timeout: 2000 });
  }).toPass();
  await wizard.getByLabel('Conta de destino').click();
  await page.getByRole('option', { name: new RegExp(ACCOUNT) }).click();
  await wizard.getByLabel('Arquivo do banco').setInputFiles({
    name: FILE,
    mimeType: 'application/x-ofx',
    buffer: Buffer.from(
      ofx([
        { date: bank, amount: '-12.50', id: 'lumen-e2e-0001', memo: 'PAG*PADARIA LUMEN' },
        { date: daysAgo(3), amount: '-48.20', id: 'lumen-e2e-0002', memo: 'QUITANDA ZIMBRA 0412' },
        { date: bank, amount: '-31.75', id: 'lumen-e2e-0003', memo: 'QUITANDA ZIMBRA 0587' },
      ]),
    ),
  });
  await wizard.getByRole('button', { name: 'Gerar prévia' }).click();
  const preview = wizard.getByRole('table', { name: 'Prévia da importação' });
  await expect(preview).toBeVisible();
  const row = (n: number) =>
    preview.getByRole('row').filter({ has: page.getByLabel(`Descrição da linha ${n}`) });

  // 3. The bakery row is the expense noted by hand.
  await expect(row(1)).toContainText('Já anotado');
  await expect(row(1)).toContainText(`é o “Padaria Lumen” que você anotou em ${br(noted)}`);
  await expect(row(1)).toContainText('como você anotou');
  await expect(row(2)).toContainText('Nova');
  await expect(row(3)).toContainText('Nova');

  // 4. A category on one row of the merchant fills the other one; "Lembrar sempre" is checked.
  await row(2)
    .getByRole('button', { name: /^Categoria da linha 2:/ })
    .click();
  await page.getByRole('combobox', { name: 'Buscar categoria da linha 2' }).fill('Mercado');
  await page.getByRole('option', { name: 'Alimentação › Mercado', exact: true }).click();
  const strip = wizard.getByRole('list', { name: 'Categorias aplicadas a linhas parecidas' });
  await expect(strip).toContainText('Aplicado a mais 1 linha de “quitanda zimbra”');
  await expect(strip.getByRole('checkbox', { name: 'Lembrar sempre' })).toBeChecked();
  await expect(row(3).getByRole('button', { name: /^Categoria da linha 3:/ })).toHaveAccessibleName(
    /Mercado/,
  );

  // 5. Import: the notice names the rule created and the already-noted match.
  await wizard.getByRole('button', { name: 'Importar 3 lançamentos' }).click();
  await expect(wizard).toBeHidden();
  // The toast region, not the screen reader's live copy of the same text.
  const notices = page.getByRole('region', { name: /^Notifications/ });
  await expect(notices).toContainText('1 já estava anotado e virou o lançamento do extrato.');
  await expect(notices).toContainText('Regra criada: “quitanda” → Alimentação › Mercado.');

  // The noted expense took the bank's date; the two new rows came in with the category.
  await goTo(page, '#/lancamentos?periodo=tudo');
  await expect(notedRow).toHaveCount(1);
  await expect(notedRow).toContainText(br(bank));
  const imported = page.getByRole('row').filter({ hasText: /quitanda zimbra/i });
  await expect(imported).toHaveCount(2);
  await expect(imported.first()).toContainText('Mercado');

  // 6. The rule is listed in Transactions › Rules.
  await goTo(page, '#/lancamentos?aba=regras');
  const rule = page.getByRole('main').getByText('Descrição contém “QUITANDA”');
  await expect(rule.first()).toBeVisible();

  // 7. Undo the import from the Imports tab.
  await goTo(page, '#/lancamentos?aba=importacoes');
  const batch = page.getByRole('row').filter({ hasText: FILE });
  await batch.getByRole('button', { name: 'Desfazer' }).click();
  await expect(notices).toContainText('Importação desfeita');

  await goTo(page, '#/lancamentos?aba=regras');
  await expect(page.getByRole('heading', { name: 'Regras de categorização' })).toBeVisible();
  await expect(rule).toHaveCount(0);

  await goTo(page, '#/lancamentos?periodo=tudo');
  await expect(imported).toHaveCount(0);
  await expect(notedRow).toHaveCount(1);
  await expect(notedRow).toContainText(br(noted));
  await expect(notedRow).not.toContainText(br(bank));
  await expect(page.getByRole('gridcell', { name: 'Padaria Lumen', exact: true })).toBeVisible();
});
