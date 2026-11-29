/**
 * Quick window (docs/quick-entry.md): `/rapido` takes a note with the vault locked (kept
 * outside the vault until it is unlocked and confirmed in the Inbox) or unlocks it, completes
 * category and account from the description, saves a normal manual transaction with Enter,
 * offers to undo it, keeps the auto-lock, and reaches only the core commands the app shell
 * lets the quick window call (`src-tauri/quick-commands.json`).
 */
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { AccountView } from '@/api/generated/AccountView';
import type { Category } from '@/api/generated/Category';
import type { TxnPage } from '@/api/generated/TxnPage';
import { MOCK_PASSWORD, mockCall, mockCallLog } from '@/api/mock';
import { todayIso } from '@/lib/format';
import { renderApp } from '@/test/renderApp';

import { STATUS_POLL_MS } from './QuickEntry';
import { closeQuickWindow, showMainWindow } from './quickWindow';

import allowed from '../../../src-tauri/quick-commands.json';

vi.mock('./quickWindow', () => ({
  closeQuickWindow: vi.fn(() => Promise.resolve()),
  showMainWindow: vi.fn(() => Promise.resolve()),
}));

const QUICK = '#/rapido';

/** Locked, the window opens on the note: "Desbloquear" brings the unlock form. */
async function unlockFromQuick(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('button', { name: 'Desbloquear' }, { timeout: 15_000 }));
  await user.type(await screen.findByLabelText('Senha mestra'), MOCK_PASSWORD);
  await user.click(screen.getByRole('button', { name: 'Desbloquear' }));
}

async function seed() {
  const wallet = (await mockCall('accounts.create', {
    name: 'Carteira Zebulom',
    kind: 'checking',
  })) as AccountView;
  const categories = (await mockCall('categories.list', {})) as Category[];
  const category = categories.find((c) => c.kind === 'expense' && c.parent_id)!;
  await mockCall('transactions.create', {
    account_id: wallet.id,
    date: '2026-01-10',
    amount: -3_250,
    description: 'Quitanda Ximenes',
    category_id: category.id,
  });
  return { wallet, category };
}

async function todays(): Promise<TxnPage['items']> {
  const page = (await mockCall('transactions.query', { limit: 500 })) as TxnPage;
  return page.items.filter((t) => t.date === todayIso());
}

describe('quick window', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('unlocks from the locked note and then notes an expense with Enter', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('locked', {}, QUICK);
    await unlockFromQuick(user);
    const amount = await screen.findByLabelText('Valor', {}, { timeout: 15_000 });
    const { wallet, category } = await seed();
    await act(async () => {
      await queryClient.invalidateQueries();
    });

    await user.type(amount, '18,40');
    const description = screen.getByRole('combobox', { name: 'Descrição' });
    await user.type(description, 'Quitanda');
    const list = await screen.findByRole('listbox');
    expect(within(list).getByText('Quitanda Ximenes')).toBeTruthy();
    // Enter picks the suggestion (category and account), a second Enter saves.
    await user.keyboard('{Enter}');
    expect(await screen.findByText(category.path ?? category.name)).toBeTruthy();
    await user.keyboard('{Enter}');

    expect(await screen.findByText(/Lançamento anotado: Quitanda Ximenes/)).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Desfazer' })).toBeTruthy();
    const saved = (await todays()).filter((t) => t.description === 'Quitanda Ximenes');
    expect(saved).toHaveLength(1);
    expect(saved[0]).toMatchObject({
      amount: -1_840,
      kind: 'expense',
      account_id: wallet.id,
      category_id: category.id,
    });
    // Ready for the next one.
    await waitFor(() => expect(screen.getByLabelText<HTMLInputElement>('Valor').value).toBe(''));
  });

  it('asks for the amount and the description before saving', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, QUICK);
    const amount = await screen.findByLabelText('Valor', {}, { timeout: 15_000 });
    await seed();
    const before = (await todays()).length;
    await user.click(screen.getByRole('button', { name: 'Salvar' }));
    expect(await screen.findByText('Digite o valor do gasto.')).toBeTruthy();
    await user.type(amount, '5');
    await user.click(screen.getByRole('button', { name: 'Salvar' }));
    expect(await screen.findByText('Escreva com o que foi o gasto.')).toBeTruthy();
    expect(await todays()).toHaveLength(before);
  });

  it('uses plain wording at the Basic level', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('unlocked', {}, QUICK);
    await screen.findByLabelText('Valor', {}, { timeout: 15_000 });
    expect(screen.getByText('Enter salva o lançamento · Esc fecha')).toBeTruthy();
    await seed();
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    expect(await screen.findByText('Enter guarda o gasto · Esc fecha')).toBeTruthy();
    // Same fields at every level.
    await user.type(await screen.findByLabelText('Valor'), '9,90');
    await user.type(screen.getByRole('combobox', { name: 'Descrição' }), 'Banca Quixabeira');
    await user.keyboard('{Enter}');
    expect(await screen.findByText(/Gasto anotado: Banca Quixabeira/)).toBeTruthy();
  });

  it('calls only the core commands the shell allows for the quick window', async () => {
    const user = userEvent.setup();
    const { queryClient } = renderApp('locked', {}, QUICK);
    await unlockFromQuick(user);
    const amount = await screen.findByLabelText('Valor', {}, { timeout: 15_000 });
    const start = mockCallLog().length;
    await seed();
    const end = mockCallLog().length;
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    await user.type(amount, '7');
    await user.type(screen.getByRole('combobox', { name: 'Descrição' }), 'Quitanda');
    await screen.findByRole('listbox');
    await user.keyboard('{Enter}{Enter}');
    await screen.findByText(/Lançamento anotado/);
    // The seeding goes straight to the mock: what the window called is before and after it.
    const log = mockCallLog();
    const used = new Set([...log.slice(0, start), ...log.slice(end)]);
    // The mock's `transactions.suggest` reads the history through `transactions.query`
    // itself; the real core answers it in one command.
    used.delete('transactions.query');
    const extra = [...used].filter((cmd) => !allowed.includes(cmd));
    expect(extra).toEqual([]);
  });

  it('closes itself after the auto-lock time and follows a lock made by the core', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    renderApp('unlocked', { autoLockMinutes: 1 }, QUICK);
    await screen.findByLabelText('Valor', {}, { timeout: 15_000 });
    await act(() => vi.advanceTimersByTimeAsync(61_000));
    // Idle: the window goes away; locking is the core's and the main window's job.
    expect(closeQuickWindow).toHaveBeenCalled();
    expect(mockCallLog()).not.toContain('vault.lock');
    // The core locks on schedule (main window closed): the next status read shows the locked
    // note, without the allowance.
    await mockCall('vault.lock', {});
    await act(() => vi.advanceTimersByTimeAsync(STATUS_POLL_MS));
    expect(await screen.findByText(/O cofre está bloqueado/)).toBeTruthy();
    expect(screen.queryByText(/Pode gastar hoje/)).toBeNull();
  });
});

describe('quick window with the vault locked', () => {
  it('keeps the note outside the vault and asks for nothing of it', async () => {
    const user = userEvent.setup();
    renderApp('locked', {}, QUICK);
    expect(
      await screen.findByText(
        'O cofre está bloqueado. A anotação fica guardada neste computador e espera você desbloquear o cofre para conferir.',
        {},
        { timeout: 15_000 },
      ),
    ).toBeTruthy();
    // Amount and description only: no account, no category, no password, no allowance.
    expect(screen.queryByLabelText('Senha mestra')).toBeNull();
    expect(screen.queryByText('Conta')).toBeNull();
    expect(screen.queryByText('Categoria')).toBeNull();
    expect(screen.queryByText(/Pode gastar hoje/)).toBeNull();
    const start = mockCallLog().length;

    await user.click(screen.getByRole('button', { name: 'Salvar' }));
    expect(await screen.findByText('Digite o valor do gasto.')).toBeTruthy();
    await user.type(screen.getByLabelText('Valor'), '12,50');
    await user.type(screen.getByRole('textbox', { name: 'Descrição' }), 'Padoca Zirconita{Enter}');
    expect(
      await screen.findByText(
        'Anotado: Padoca Zirconita, R$ 12,50. Fica esperando você desbloquear o cofre.',
      ),
    ).toBeTruthy();
    expect(await screen.findByText('1 anotação esperando para conferir')).toBeTruthy();
    await waitFor(() => expect(screen.getByLabelText<HTMLInputElement>('Valor').value).toBe(''));
    await user.type(screen.getByLabelText('Valor'), '4');
    await user.type(screen.getByRole('textbox', { name: 'Descrição' }), 'Bala Quimera{Enter}');
    expect(await screen.findByText('2 anotações esperando para conferir')).toBeTruthy();

    // Only the write-only note and the count: nothing else, and all of it allowed here.
    const used = new Set(mockCallLog().slice(start));
    const writeOnly = ['quick.note', 'quick.waiting', 'vault.status', 'vault.touch'];
    expect([...used].filter((cmd) => !writeOnly.includes(cmd))).toEqual([]);
    expect([...used].filter((cmd) => !allowed.includes(cmd))).toEqual([]);
    expect(used.has('transactions.create')).toBe(false);
    // Nothing was recorded: the notes wait for the unlock.
    expect(await mockCall('quick.waiting', {})).toEqual({ waiting: 2 });
  });

  it('the core rule refuses what the form cannot send', async () => {
    renderApp('locked', {}, QUICK);
    await screen.findByText(/O cofre está bloqueado/, {}, { timeout: 15_000 });
    await expect(mockCall('quick.note', { amount: 0, description: 'x' })).rejects.toMatchObject({
      code: 'invalid',
    });
    await expect(
      mockCall('quick.note', { amount: 100, description: 'x'.repeat(141) }),
    ).rejects.toMatchObject({ code: 'invalid' });
    for (let i = 0; i < 100; i++)
      await mockCall('quick.note', { amount: 100 + i, description: 'Bala Quimera' });
    await expect(
      mockCall('quick.note', { amount: 100, description: 'Bala Quimera' }),
    ).rejects.toMatchObject({ code: 'invalid' });
  });

  it('offers to unlock or open Treasury for the suggestions', async () => {
    const user = userEvent.setup();
    renderApp('locked', {}, QUICK);
    await user.click(
      await screen.findByRole('button', { name: 'Desbloquear' }, { timeout: 15_000 }),
    );
    expect(await screen.findByLabelText('Senha mestra')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Voltar para a anotação' }));
    expect(await screen.findByText(/O cofre está bloqueado/)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Abrir o Treasury' }));
    expect(showMainWindow).toHaveBeenCalled();
  });
});

describe('menu bar settings', () => {
  it('keep running and open at login start off and are saved outside the vault', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=preferencias');
    const keep = await screen.findByRole(
      'switch',
      { name: /Continuar aberto ao fechar a janela/ },
      { timeout: 15_000 },
    );
    const login = screen.getByRole('switch', { name: /Abrir ao entrar no computador/ });
    expect(keep.getAttribute('aria-checked')).toBe('false');
    expect(login.getAttribute('aria-checked')).toBe('false');
    await user.click(keep);
    await waitFor(() => expect(keep.getAttribute('aria-checked')).toBe('true'));
    expect(await mockCall('system.shell_settings', {})).toMatchObject({
      keep_running: true,
      open_at_login: false,
    });
    // The old in-vault switch, which nothing read, is gone.
    expect(screen.queryByText(/Manter rotinas na bandeja/)).toBeNull();
  });
});
