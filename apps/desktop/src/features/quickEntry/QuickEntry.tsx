/**
 * Quick window (route `/rapido`, docs/quick-entry.md): note an expense from the menu bar, the
 * tray or `treasury --quick`. Amount and description; the description completes category and
 * account from the family's history (`transactions.suggest`), and Enter saves a normal manual
 * transaction (undoable). With the vault locked the same window unlocks it first. The same at
 * every level, with plain wording where a label has a technical variant.
 *
 * Locking stays with the core (it counts inactivity by itself, so the vault locks on schedule
 * with the main window closed) and with the main window. Here, inactivity only closes the
 * window, and the vault state is read again every 30 s (`vault.status` is not activity), so a
 * lock made elsewhere shows the unlock form.
 */
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import type { TxnSuggestion } from '@/api/generated/TxnSuggestion';
import { useAccounts } from '@/api/hooks/accounts';
import { useDailyAllowance } from '@/api/hooks/planning';
import { useCreateTxn } from '@/api/hooks/transactions';
import { useUndoToast } from '@/api/hooks/undoToast';
import { clearSensitiveCache, useVaultStatus, vaultKeys } from '@/api/vaultQueries';
import { AutoLock } from '@/app/AutoLock';
import { PlainTextScope } from '@/app/PlainText';
import { Button, Field, Icon, MoneyInput, PRIVACY_MASK, Select } from '@/design/components';
import { DescriptionInput } from '@/features/transactions/ui/DescriptionInput';
import { InlineError } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';
import { formatMoney, todayIso } from '@/lib/format';
import { usePrivacy } from '@/state/ui';
import { CompactUnlock } from '@/vault/UnlockVault';

import { closeQuickWindow, showMainWindow } from './quickWindow';

/** How often the window reads the vault state again. */
export const STATUS_POLL_MS = 30_000;

export default function QuickEntry() {
  const client = useQueryClient();
  const { data: status, isPending } = useVaultStatus();
  const state = status?.state;
  useEffect(() => {
    const id = window.setInterval(
      () => void client.invalidateQueries({ queryKey: vaultKeys.status }),
      STATUS_POLL_MS,
    );
    return () => window.clearInterval(id);
  }, [client]);
  // Locked (here, by the core or in the main window): nothing of the vault stays in memory.
  useEffect(() => {
    if (state && state !== 'unlocked') clearSensitiveCache(client);
  }, [state, client]);
  // Esc closes the window, whatever has focus (an open suggestion list closes first).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented) void closeQuickWindow();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  let body;
  if (isPending) body = <p className="text-[13px] text-dim">{t('lancamentos-rapido-abrindo')}</p>;
  else if (!status || status.state === 'no_vault')
    body = (
      <div className="flex flex-col gap-3">
        <p className="text-[13.5px] text-fg">{t('lancamentos-rapido-sem-cofre')}</p>
        <Button variant="secondary" onClick={() => void showMainWindow()}>
          {t('lancamentos-rapido-abrir-app')}
        </Button>
      </div>
    );
  else if (status.state === 'locked')
    body = <CompactUnlock status={status} onMore={() => void showMainWindow()} />;
  else
    body = (
      <PlainTextScope>
        <AutoLock minutes={status.auto_lock_minutes} onLock={() => void closeQuickWindow()} />
        <QuickForm />
      </PlainTextScope>
    );

  return (
    <div className="flex min-h-screen flex-col gap-4 overflow-y-auto bg-canvas px-5 py-4">
      <header className="flex items-center justify-between" data-tauri-drag-region>
        <h1 className="text-[15px] font-semibold text-fg">{t('lancamentos-rapido-titulo')}</h1>
        {status?.state === 'unlocked' ? <Allowance /> : null}
      </header>
      {body}
    </div>
  );
}

/** "Pode gastar hoje", the same number as the menu bar item (hidden in privacy mode). */
function Allowance() {
  const { data } = useDailyAllowance();
  const privacy = usePrivacy();
  if (!data || data.status === 'no_income') return null;
  return (
    <span className="num text-[12px] text-dim">
      {t('lancamentos-rapido-pode-gastar', {
        valor: privacy ? PRIVACY_MASK : formatMoney(Math.max(0, data.today_left), data.currency),
      })}
    </span>
  );
}

function QuickForm() {
  const { data: accounts = [] } = useAccounts();
  const create = useCreateTxn();
  const undoToast = useUndoToast();
  const amountRef = useRef<HTMLInputElement>(null);
  const [amount, setAmount] = useState<number | null>(null);
  const [description, setDescription] = useState('');
  const [accountId, setAccountId] = useState('');
  const [category, setCategory] = useState<{ id: string; path: string } | null>(null);
  const [error, setError] = useState<string | null>(null);

  const open = accounts.filter((a) => !a.archived);
  const fallback = open.find((a) => a.kind === 'checking')?.id ?? open[0]?.id ?? '';
  const account = open.find((a) => a.id === (accountId || fallback));

  const pick = (s: TxnSuggestion) => {
    setDescription(s.description);
    if (s.category_id) setCategory({ id: s.category_id, path: s.category_path ?? '' });
    if (open.some((a) => a.id === s.account_id)) setAccountId(s.account_id);
    if (!amount && s.last_amount) setAmount(Math.abs(s.last_amount));
  };

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (create.isPending) return;
    if (!amount || amount <= 0) return setError(t('lancamentos-rapido-erro-valor'));
    if (!description.trim()) return setError(t('lancamentos-rapido-erro-descricao'));
    if (!account) return setError(t('lancamentos-rapido-erro-conta'));
    setError(null);
    const text = description.trim();
    create.mutate(
      {
        account_id: account.id,
        date: todayIso(),
        amount: -amount,
        kind: 'expense',
        description: text,
        ...(category ? { category_id: category.id } : {}),
      },
      {
        onSuccess: () => {
          undoToast({
            title: t('lancamentos-rapido-salvo', {
              descricao: text,
              valor: formatMoney(amount, account.currency),
            }),
          });
          setAmount(null);
          setDescription('');
          setCategory(null);
          amountRef.current?.focus();
        },
      },
    );
  };

  return (
    <form noValidate onSubmit={onSubmit} className="flex flex-col gap-4">
      <Field label={t('lancamentos-rapido-valor')}>
        <MoneyInput
          ref={amountRef}
          autoFocus
          value={amount}
          currency={account?.currency}
          onValueChange={(v) => {
            setAmount(v);
            setError(null);
          }}
        />
      </Field>
      <Field label={t('lancamentos-rapido-descricao')}>
        <DescriptionInput
          value={description}
          kind="expense"
          accountId={account?.id}
          placeholder={t('lancamentos-rapido-descricao-dica')}
          onChange={(v) => {
            setDescription(v);
            setError(null);
          }}
          onPick={pick}
        />
      </Field>
      <div className="grid grid-cols-2 gap-3">
        <Field label={t('lancamentos-rapido-conta')}>
          <Select
            value={account?.id}
            onValueChange={setAccountId}
            options={open.map((a) => ({ value: a.id, label: a.name }))}
          />
        </Field>
        <Field label={t('lancamentos-rapido-categoria')}>
          <div className="flex h-9 min-w-0 items-center gap-1 text-[13px]">
            <span className={category ? 'truncate text-fg' : 'truncate text-dim'}>
              {category?.path || t('lancamentos-rapido-sem-categoria')}
            </span>
            {category ? (
              <button
                type="button"
                aria-label={t('lancamentos-rapido-tirar-categoria')}
                onClick={() => setCategory(null)}
                className="shrink-0 rounded p-1 text-dim hover:text-fg"
              >
                <Icon name="x" size={12} />
              </button>
            ) : null}
          </div>
        </Field>
      </div>
      <InlineError error={error ? { message: error } : create.error} />
      <div className="flex items-center justify-between gap-3">
        <span className="text-[12px] text-dim">{t('lancamentos-rapido-dica')}</span>
        <Button
          type="submit"
          variant="primary"
          loading={create.isPending}
          icon={<Icon name="check" size={14} />}
        >
          {t('lancamentos-rapido-salvar')}
        </Button>
      </div>
    </form>
  );
}
