import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { StatementDetail } from '@/api/generated/StatementDetail';
import { mockCall } from '@/api/mock';
import { patch, rows } from '@/api/mock/ledger/store';
import { renderApp } from '@/test/renderApp';

vi.mock('@/charts/EChart', () => import('@/test/echartsMock'));

const CARD = 'acc-nucard';

/** Opens the card's current statement and its pay dialog. */
async function openPay(user: ReturnType<typeof userEvent.setup>) {
  await user.click(
    await screen.findByRole('button', { name: 'Pagar fatura' }, { timeout: 15_000 }),
  );
  return screen.findByRole('dialog', { name: /^Pagar fatura de/ });
}

async function payAndCheck(user: ReturnType<typeof userEvent.setup>, dialog: HTMLElement) {
  const cardLegsBefore = rows('txn').filter(
    (t) => t.account_id === CARD && t.kind === 'card_payment',
  ).length;
  const legsElsewhere = () =>
    rows('txn').filter((t) => t.account_id !== CARD && t.kind === 'card_payment').length;
  const elsewhereBefore = legsElsewhere();
  await user.click(within(dialog).getByRole('button', { name: 'Pagar' }));
  expect(await screen.findByText(/por uma conta fora do Treasury/)).toBeTruthy();
  // Only the card side: one more leg on the card, none in another account.
  const legs = rows('txn').filter((t) => t.account_id === CARD && t.kind === 'card_payment');
  expect(legs.length).toBe(cardLegsBefore + 1);
  expect(legs.at(-1)!.transfer_id).toBeNull();
  expect(legsElsewhere()).toBe(elsewhereBefore);
}

describe('pay a statement from an account outside Treasury', () => {
  it('is an option next to the paying account, which it hides', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, `#/contas?conta=${CARD}`);
    const dialog = await openPay(user);
    const outside = within(dialog).getByRole('switch', {
      name: /Paguei por uma conta que não está no Treasury/,
    });
    expect(outside.getAttribute('aria-checked')).toBe('false');
    expect(within(dialog).getByText('Pagar com')).toBeTruthy();
    await user.click(outside);
    expect(within(dialog).queryByText('Pagar com')).toBeNull();
    await payAndCheck(user, dialog);
  });

  it('is the default, and comes first, when the vault has no other account', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, '#/contas');
    await screen.findByRole('grid', { name: 'Contas' }, { timeout: 15_000 });
    for (const a of rows('account'))
      if (a.kind !== 'credit_card') patch('account', a.id, { archived: true });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    window.location.hash = `#/contas?conta=${CARD}`;
    const dialog = await openPay(user);
    const outside = within(dialog).getByRole('switch', {
      name: /Paguei por uma conta que não está no Treasury/,
    });
    expect(outside.getAttribute('aria-checked')).toBe('true');
    expect(within(dialog).queryByText('Pagar com')).toBeNull();
    // The option is the first field of the form.
    const fields = within(dialog)
      .getAllByRole('switch')
      .concat(within(dialog).getAllByRole('textbox'));
    expect(
      fields.sort((a, b) =>
        a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1,
      )[0],
    ).toBe(outside);
    await payAndCheck(user, dialog);
  });

  it('without an account and without "outside", the payment is refused as before', async () => {
    renderApp('unlocked', {}, '#/contas');
    await screen.findByRole('grid', { name: 'Contas' }, { timeout: 15_000 });
    patch('credit_card', CARD, { payment_account_id: null });
    const statements = (await mockCall('cards.list_statements', { account_id: CARD })) as {
      id: string;
      remaining: number;
    }[];
    const st = statements.find((s) => s.remaining > 0)!;
    await expect(mockCall('cards.pay_statement', { statement_id: st.id })).rejects.toThrow(
      /conta que paga a fatura/,
    );
    await expect(
      mockCall('cards.pay_statement', {
        statement_id: st.id,
        outside: true,
        from_account_id: 'acc-itau',
      }),
    ).rejects.toThrow(/não leva conta pagadora/);
    const detail = (await mockCall('cards.get_statement', { id: st.id })) as StatementDetail;
    await waitFor(() => expect(detail.statement.remaining).toBe(st.remaining));
  });
});
