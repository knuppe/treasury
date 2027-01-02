/**
 * The split of one house expense chosen by hand (docs/household-settlement.md): like the other
 * expenses (the month's split), all of it for one person, or amounts that add up to it.
 */
import { useState } from 'react';

import type { SettlementEntry } from '@/api/generated/SettlementEntry';
import type { SettlementMember } from '@/api/generated/SettlementMember';
import { useSettlementEntry } from '@/api/hooks/household';
import { Button, Dialog, Field, MoneyInput, Select } from '@/design/components';
import { InlineError, Segmented } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';
import { formatMoney } from '@/lib/format';

type Choice = 'usual' | 'one' | 'amounts';

/** The single participant the whole expense belongs to, when that is how it was chosen. */
export function soleOwner(entry: SettlementEntry): string | null {
  const parts = Object.entries(entry.shares ?? {}).filter(([, v]) => v !== 0);
  return parts.length === 1 && parts[0]![1] === entry.amount ? parts[0]![0] : null;
}

export interface EntrySplitDialogProps {
  entry: SettlementEntry;
  members: readonly SettlementMember[];
  currency: string;
  onOpenChange: (open: boolean) => void;
}

export function EntrySplitDialog({
  entry,
  members,
  currency,
  onOpenChange,
}: EntrySplitDialogProps) {
  const save = useSettlementEntry();
  const owner = soleOwner(entry);
  const [choice, setChoice] = useState<Choice>(
    entry.shares === null ? 'usual' : owner ? 'one' : 'amounts',
  );
  const [who, setWho] = useState(
    () => owner ?? members.find((m) => m.member_id !== entry.paid_by)?.member_id ?? '',
  );
  const [amounts, setAmounts] = useState<Record<string, number | null>>(() =>
    Object.fromEntries(members.map((m) => [m.member_id, entry.shares?.[m.member_id] ?? null])),
  );
  const money = (cents: number) => formatMoney(cents, currency);
  const name = (id: string | null) => members.find((m) => m.member_id === id)?.name ?? '';
  const sum = members.reduce((a, m) => a + (amounts[m.member_id] ?? 0), 0);
  const canSave = choice === 'usual' || (choice === 'one' ? who !== '' : sum === entry.amount);

  const submit = () => {
    const chosen =
      choice === 'usual'
        ? null
        : choice === 'one'
          ? { [who]: entry.amount }
          : Object.fromEntries(members.map((m) => [m.member_id, amounts[m.member_id] ?? 0]));
    save.mutate(
      {
        txn_id: entry.txn_id,
        ...(entry.split_id ? { split_id: entry.split_id } : {}),
        amounts: chosen,
      },
      { onSuccess: () => onOpenChange(false) },
    );
  };

  return (
    <Dialog
      open
      onOpenChange={onOpenChange}
      title={t('familia-acerto-entrada-titulo')}
      description={t('familia-acerto-entrada-resumo', {
        descricao: entry.description,
        valor: money(entry.amount),
        nome: name(entry.paid_by),
      })}
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t('comum-cancelar')}
          </Button>
          <Button variant="primary" disabled={!canSave || save.isPending} onClick={submit}>
            {t('comum-salvar')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <Segmented
          label={t('familia-acerto-entrada-como')}
          value={choice}
          onChange={setChoice}
          options={[
            { value: 'usual', label: t('familia-acerto-entrada-normal') },
            { value: 'one', label: t('familia-acerto-entrada-uma') },
            { value: 'amounts', label: t('familia-acerto-entrada-valores') },
          ]}
        />
        {choice === 'one' ? (
          <Field label={t('familia-acerto-entrada-quem')}>
            <Select
              aria-label={t('familia-acerto-entrada-quem')}
              value={who}
              onValueChange={setWho}
              options={members.map((m) => ({ value: m.member_id, label: m.name }))}
            />
          </Field>
        ) : null}
        {choice === 'amounts' ? (
          <div className="grid gap-3 sm:grid-cols-2">
            {members.map((m) => (
              <Field key={m.member_id} label={t('familia-acerto-entrada-parte', { nome: m.name })}>
                <MoneyInput
                  currency={currency}
                  allowNegative={entry.amount < 0}
                  value={amounts[m.member_id] ?? null}
                  onValueChange={(v) => setAmounts({ ...amounts, [m.member_id]: v })}
                />
              </Field>
            ))}
            <p className="text-[12.5px] text-dim sm:col-span-2">
              {t('familia-acerto-entrada-soma', { soma: money(sum), total: money(entry.amount) })}
            </p>
          </div>
        ) : null}
      </div>
      <InlineError error={save.error} />
    </Dialog>
  );
}
