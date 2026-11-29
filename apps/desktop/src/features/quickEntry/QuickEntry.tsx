/**
 * Quick window (route `/rapido`, docs/quick-entry.md): note an expense from the menu bar, the
 * tray or `treasury --quick`. Amount and description; the description completes category and
 * account from the family's history (`transactions.suggest`), and Enter saves a normal manual
 * transaction (undoable). With the vault locked the window takes a note anyway: amount and
 * description only, kept by the core in a local box outside the vault and waiting in the Inbox
 * to be confirmed once the vault is unlocked (`quick.note`); unlocking stays one click away for
 * the suggestions. The same at every level, with plain wording where a label has a technical
 * variant (the locked note cannot know the profile, which is in the vault: its texts are
 * written plainly for everyone).
 *
 * Locking stays with the core (it counts inactivity by itself, so the vault locks on schedule
 * with the main window closed) and with the main window. Here, inactivity only closes the
 * window, and the vault state is read again every 30 s (`vault.status` is not activity), so a
 * lock made elsewhere shows the unlock form.
 */
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import type { TxnSuggestion } from '@/api/generated/TxnSuggestion';
import type { VaultStatus } from '@/api/generated/VaultStatus';
import { useAccounts } from '@/api/hooks/accounts';
import { useLockedNotesWaiting, useNoteLocked } from '@/api/hooks/lockedNotes';
import { useDailyAllowance } from '@/api/hooks/planning';
import { useCreateTxn } from '@/api/hooks/transactions';
import { useUndoToast } from '@/api/hooks/undoToast';
import { clearSensitiveCache, useVaultStatus, vaultKeys } from '@/api/vaultQueries';
import { AutoLock } from '@/app/AutoLock';
import { PlainTextScope } from '@/app/PlainText';
import {
  Button,
  Field,
  Icon,
  Input,
  MoneyInput,
  PRIVACY_MASK,
  Select,
  toast,
} from '@/design/components';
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
  else if (status.state === 'locked') body = <LockedNote status={status} />;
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

/** The note kept outside the vault while it is locked; "Desbloquear" shows the unlock form. */
function LockedNote({ status }: { status: VaultStatus }) {
  const [unlocking, setUnlocking] = useState(false);
  if (unlocking)
    return (
      <div className="flex flex-col gap-3">
        <CompactUnlock status={status} onMore={() => void showMainWindow()} />
        <Button variant="ghost" size="sm" onClick={() => setUnlocking(false)}>
          {t('lancamentos-rapido-bloqueado-voltar')}
        </Button>
      </div>
    );
  return <LockedForm onUnlock={() => setUnlocking(true)} />;
}

const MAX_DESCRIPTION = 140;

function LockedForm({ onUnlock }: { onUnlock: () => void }) {
  const note = useNoteLocked();
  const { data: waiting } = useLockedNotesWaiting();
  const amountRef = useRef<HTMLInputElement>(null);
  const [amount, setAmount] = useState<number | null>(null);
  const [description, setDescription] = useState('');
  const [error, setError] = useState<string | null>(null);

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (note.isPending) return;
    if (!amount || amount <= 0) return setError(t('lancamentos-rapido-erro-valor'));
    const text = description.trim();
    if (!text) return setError(t('lancamentos-rapido-erro-descricao'));
    setError(null);
    note.mutate(
      { amount, description: text, date: todayIso() },
      {
        onSuccess: () => {
          toast({
            tone: 'success',
            title: t('lancamentos-rapido-bloqueado-salvo', {
              descricao: text,
              valor: formatMoney(amount),
            }),
          });
          setAmount(null);
          setDescription('');
          amountRef.current?.focus();
        },
      },
    );
  };

  const n = waiting?.waiting ?? 0;
  return (
    <form noValidate onSubmit={onSubmit} className="flex flex-col gap-4">
      <p className="flex gap-2 text-[12.5px] text-dim">
        <Icon name="lock" size={14} className="mt-0.5 shrink-0" />
        <span>{t('lancamentos-rapido-bloqueado-aviso')}</span>
      </p>
      <Field label={t('lancamentos-rapido-valor')}>
        <MoneyInput
          ref={amountRef}
          autoFocus
          value={amount}
          onValueChange={(v) => {
            setAmount(v);
            setError(null);
          }}
        />
      </Field>
      <Field label={t('lancamentos-rapido-descricao')}>
        <Input
          value={description}
          maxLength={MAX_DESCRIPTION}
          placeholder={t('lancamentos-rapido-descricao-dica')}
          autoComplete="off"
          onChange={(e) => {
            setDescription(e.target.value);
            setError(null);
          }}
        />
      </Field>
      <InlineError error={error ? { message: error } : note.error} />
      <div className="flex items-center justify-between gap-3">
        <span className="text-[12px] text-dim">{t('lancamentos-rapido-bloqueado-dica')}</span>
        <Button
          type="submit"
          variant="primary"
          loading={note.isPending}
          icon={<Icon name="check" size={14} />}
        >
          {t('lancamentos-rapido-salvar')}
        </Button>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
        <span className="text-[12px] text-dim">
          {n > 0 ? t('lancamentos-rapido-bloqueado-esperando', { n }) : null}
        </span>
        <div className="flex gap-2">
          <Button type="button" variant="ghost" size="sm" onClick={() => void showMainWindow()}>
            {t('lancamentos-rapido-abrir-app')}
          </Button>
          <Button type="button" variant="secondary" size="sm" onClick={onUnlock}>
            {t('lancamentos-rapido-bloqueado-desbloquear')}
          </Button>
        </div>
      </div>
    </form>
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
