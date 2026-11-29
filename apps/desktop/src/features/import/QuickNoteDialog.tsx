/**
 * A quick note from the Inbox (docs/inbox.md): each line of the .txt is a draft with the
 * account and category from history. The person records the lines one by one or all at once;
 * they become ordinary manual transactions (one change set each time, with undo), so the bank
 * statement later adopts them as "already noted". Unread lines stay visible and keep the item in
 * the Inbox unless the person confirms.
 */
import { useState } from 'react';

import type { QuickNoteCommitLine } from '@/api/generated/QuickNoteCommitLine';
import type { QuickNoteDraft } from '@/api/generated/QuickNoteDraft';
import type { QuickNoteSource } from '@/api/generated/QuickNoteSource';
import { useAccounts } from '@/api/hooks/accounts';
import { useCommitQuickNote, useQuickNote } from '@/api/hooks/inbox';
import { useUndoToast } from '@/api/hooks/undoToast';
import { Button, Dialog, DialogClose, Money, Select } from '@/design/components';
import { ErrorBlock, LoadingBlock } from '@/features/portfolio/components/States';
import { CategoryPicker } from '@/features/transactions/ui/CategoryPicker';
import { Checkbox, InlineError } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';
import { formatDate } from '@/lib/format';

/** What the person changed in a draft (account; category, `null` = none). */
type Choice = { account_id?: string; category_id?: string | null };

export function QuickNoteDialog({
  source,
  onClose,
}: {
  /** The note (Inbox item or file); `null` closes. */
  source: QuickNoteSource | null;
  onClose: () => void;
}) {
  const q = useQuickNote(source);
  const { data: accounts = [] } = useAccounts();
  const commit = useCommitQuickNote();
  const undoToast = useUndoToast();
  const [choices, setChoices] = useState<Record<number, Choice>>({});
  const [confirmUnread, setConfirmUnread] = useState(false);
  // Another note: start from its suggestions again.
  const [shown, setShown] = useState(source);
  if (shown !== source) {
    setShown(source);
    setChoices({});
    setConfirmUnread(false);
  }

  const preview = q.data;
  const pending = preview?.drafts.filter((d) => !d.launched) ?? [];
  const accountOf = (d: QuickNoteDraft) => choices[d.line]?.account_id ?? d.account_id;
  const categoryOf = (d: QuickNoteDraft) =>
    choices[d.line] && 'category_id' in choices[d.line]!
      ? (choices[d.line]!.category_id ?? null)
      : d.category_id;
  const choose = (line: number, c: Choice) =>
    setChoices((cur) => ({ ...cur, [line]: { ...cur[line], ...c } }));
  const lineArgs = (d: QuickNoteDraft): QuickNoteCommitLine => {
    const c = choices[d.line];
    return {
      line: d.line,
      ...(c?.account_id ? { account_id: c.account_id } : {}),
      ...(c && 'category_id' in c ? { category_id: c.category_id ?? null } : {}),
    };
  };

  const run = (drafts: QuickNoteDraft[]) => {
    if (!source) return;
    commit.mutate(
      {
        ...source,
        lines: drafts.map(lineArgs),
        ...(confirmUnread ? { confirm_unread: true } : {}),
      },
      {
        onSuccess: (r) => {
          if (r.created.length)
            undoToast({
              title: t('caixa-nota-lancados', { n: r.created.length }),
              changeSetId: r.change_set_id,
            });
          if (r.item?.status === 'imported') onClose();
        },
      },
    );
  };

  const accountOptions = accounts
    .filter((a) => !a.archived)
    .map((a) => ({ value: a.id, label: a.name }));
  const missingAccount = pending.some((d) => !accountOf(d));
  const unread = preview?.unread ?? [];

  return (
    <Dialog
      open={source != null}
      onOpenChange={(o) => !o && onClose()}
      size="lg"
      title={t('caixa-nota-titulo', { nome: preview?.filename ?? source?.filename ?? '' })}
      description={
        preview ? t('caixa-nota-explica', { data: formatDate(preview.date) }) : undefined
      }
      footer={
        <>
          {unread.length > 0 ? (
            <Checkbox
              checked={confirmUnread}
              onChange={setConfirmUnread}
              label={t('caixa-nota-confirmar-nao-lidas')}
            />
          ) : null}
          <DialogClose asChild>
            <Button variant="ghost">{t('comum-fechar')}</Button>
          </DialogClose>
          <Button
            variant="primary"
            disabled={
              !preview ||
              missingAccount ||
              (pending.length === 0 && !(confirmUnread && unread.length > 0))
            }
            loading={commit.isPending}
            onClick={() => run(pending)}
          >
            {t('caixa-nota-lancar-todas')}
          </Button>
        </>
      }
    >
      <InlineError error={commit.error} />
      {q.isPending && source ? (
        <LoadingBlock />
      ) : q.isError ? (
        <ErrorBlock error={q.error} onRetry={() => void q.refetch()} />
      ) : preview ? (
        <div className="flex max-h-[60vh] flex-col gap-3 overflow-auto">
          {preview.drafts.length > 0 ? (
            <ul
              aria-label={t('caixa-nota-lista')}
              className="flex flex-col rounded-card border border-line px-3"
            >
              {preview.drafts.map((d) => (
                <li
                  key={d.line}
                  className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-line/60 py-2 last:border-0"
                >
                  <div className="flex min-w-40 flex-1 flex-col">
                    <span className="text-[13px] text-fg">{d.description}</span>
                    <span className="text-[11.5px] text-dim">
                      {[formatDate(d.date), ...d.tags.map((x) => `#${x}`)].join(' · ')}
                    </span>
                    {d.warning ? (
                      <span className="text-[11.5px] text-warning">{d.warning}</span>
                    ) : null}
                  </div>
                  <Money cents={d.amount} signed tone={d.amount < 0 ? 'negative' : 'positive'} />
                  {d.launched ? (
                    <span className="text-[12px] text-dim">{t('caixa-nota-lancado')}</span>
                  ) : (
                    <>
                      <Select
                        aria-label={t('caixa-nota-conta-de', { descricao: d.description })}
                        value={accountOf(d) ?? ''}
                        onValueChange={(v) => choose(d.line, { account_id: v })}
                        options={accountOptions}
                        placeholder={t('caixa-nota-conta-escolher')}
                        invalid={!accountOf(d)}
                        className="w-44"
                      />
                      <CategoryPicker
                        compact
                        className="w-48"
                        label={t('caixa-nota-categoria-de', { descricao: d.description })}
                        kind={d.amount < 0 ? 'expense' : 'income'}
                        value={categoryOf(d)}
                        onChange={(id) => choose(d.line, { category_id: id })}
                      />
                      <Button
                        size="sm"
                        variant="ghost"
                        aria-label={t('caixa-nota-lancar-nome', { descricao: d.description })}
                        disabled={!accountOf(d) || commit.isPending}
                        onClick={() => run([d])}
                      >
                        {t('caixa-nota-lancar')}
                      </Button>
                    </>
                  )}
                </li>
              ))}
            </ul>
          ) : null}
          {unread.length > 0 ? (
            <section aria-label={t('caixa-nota-nao-lidas')} className="flex flex-col gap-1">
              <h3 className="text-[12.5px] font-medium text-fg">{t('caixa-nota-nao-lidas')}</h3>
              <p className="text-[12px] text-dim">{t('caixa-nota-nao-lidas-explica')}</p>
              <ul className="flex flex-col gap-1">
                {unread.map((u) => (
                  <li key={u.line} className="text-[12px]">
                    <span className="font-mono text-fg">
                      {t('caixa-nota-linha', { linha: u.line })}: {u.text}
                    </span>{' '}
                    <span className="text-dim">({u.reason})</span>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
        </div>
      ) : null}
    </Dialog>
  );
}
