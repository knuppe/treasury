/**
 * Guided setup of the settlement between members (docs/household-settlement.md): three
 * questions, one per step: who takes part, how to split, which categories are the house's.
 * The usual categories come checked as a suggestion on the last step; nothing is marked until
 * the person finishes.
 */
import { useState } from 'react';

import type { SettlementSetup } from '@/api/generated/SettlementSetup';
import type { SplitMode } from '@/api/generated/SplitMode';
import { useCategories } from '@/api/hooks/categories';
import { useConfigureSettlement, useMembers } from '@/api/hooks/household';
import { Button, Dialog, Field, Input, Select } from '@/design/components';
import { Checkbox, InlineError, Segmented } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';
import { formatMonthLong, todayIso } from '@/lib/format';
import { monthOf, shiftMonth } from '@/lib/months';

export interface SettlementSetupDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  setup: SettlementSetup;
  onDone?: () => void;
}

export function SettlementSetupDialog({
  open,
  onOpenChange,
  setup,
  onDone,
}: SettlementSetupDialogProps) {
  const members = (useMembers().data ?? []).filter((m) => !m.archived);
  const categories = (useCategories({ kind: 'expense' }).data ?? []).filter((c) => !c.archived);
  const configure = useConfigureSettlement();
  const cfg = setup.config;
  const thisMonth = monthOf(todayIso());
  const [step, setStep] = useState(1);
  const [people, setPeople] = useState<string[] | null>(cfg?.participants ?? null);
  const [mode, setMode] = useState<SplitMode>(cfg?.mode ?? 'equal');
  const [weights, setWeights] = useState<Record<string, string>>(() =>
    Object.fromEntries(Object.entries(cfg?.weights ?? {}).map(([k, v]) => [k, String(v)])),
  );
  const [start, setStart] = useState(cfg?.start_month ?? thisMonth);
  // Already set up: the marked ones; first time: the suggestion, shown for the person to confirm.
  const [picked, setPicked] = useState<ReadonlySet<string>>(
    () => new Set(cfg ? setup.shared_category_ids : setup.suggested_category_ids),
  );
  const chosen = people ?? members.map((m) => m.id);
  const sum = chosen.reduce((a, id) => a + (Number(weights[id]) || 0), 0);
  const canGo =
    step === 1 ? chosen.length >= 2 : step === 2 ? mode !== 'fixed' || sum === 100 : true;
  const suggested = new Set(setup.suggested_category_ids);
  const ordered = [
    ...categories.filter((c) => suggested.has(c.id)),
    ...categories.filter((c) => !suggested.has(c.id)),
  ];
  const nSuggested = ordered.filter((c) => suggested.has(c.id)).length;
  const months = Array.from({ length: 13 }, (_, i) => shiftMonth(thisMonth, -i));
  if (!months.includes(start)) months.push(start);

  const finish = () =>
    configure.mutate(
      {
        participants: chosen,
        mode,
        ...(mode === 'fixed'
          ? { weights: Object.fromEntries(chosen.map((id) => [id, Number(weights[id]) || 0])) }
          : {}),
        start_month: start,
        category_ids: [...picked],
      },
      {
        onSuccess: () => {
          onOpenChange(false);
          setStep(1);
          onDone?.();
        },
      },
    );

  const toggle = (id: string, on: boolean) =>
    setPicked((cur) => {
      const next = new Set(cur);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('familia-acerto-setup-titulo')}
      description={t('familia-acerto-passo', { n: step })}
      footer={
        <>
          {step > 1 ? (
            <Button variant="ghost" onClick={() => setStep(step - 1)}>
              {t('familia-acerto-voltar')}
            </Button>
          ) : null}
          {step < 3 ? (
            <Button variant="primary" disabled={!canGo} onClick={() => setStep(step + 1)}>
              {t('familia-acerto-avancar')}
            </Button>
          ) : (
            <Button variant="primary" disabled={configure.isPending} onClick={finish}>
              {t('familia-acerto-concluir')}
            </Button>
          )}
        </>
      }
    >
      {step === 1 ? (
        <fieldset className="flex flex-col gap-2">
          <legend className="mb-1 text-[14px] font-medium text-fg">{t('familia-acerto-q1')}</legend>
          <p className="text-[12.5px] text-dim">{t('familia-acerto-q1-dica')}</p>
          {members.map((m) => (
            <Checkbox
              key={m.id}
              label={m.name}
              checked={chosen.includes(m.id)}
              onChange={(on) =>
                setPeople(on ? [...chosen, m.id] : chosen.filter((id) => id !== m.id))
              }
            />
          ))}
        </fieldset>
      ) : null}
      {step === 2 ? (
        <div className="flex flex-col gap-3">
          <p className="text-[14px] font-medium text-fg">{t('familia-acerto-q2')}</p>
          <Segmented
            label={t('familia-acerto-q2')}
            value={mode}
            onChange={setMode}
            options={[
              { value: 'equal', label: t('familia-acerto-modo-equal', { n: chosen.length }) },
              { value: 'income', label: t('familia-acerto-modo-income') },
              { value: 'fixed', label: t('familia-acerto-modo-fixed') },
            ]}
          />
          {mode === 'income' ? (
            <p className="text-[12.5px] text-dim">{t('familia-acerto-modo-income-dica')}</p>
          ) : null}
          {mode === 'fixed' ? (
            <div className="grid gap-3 sm:grid-cols-2">
              {chosen.map((id) => {
                const name = members.find((m) => m.id === id)?.name ?? '';
                return (
                  <Field key={id} label={t('familia-acerto-porcentagem', { nome: name })}>
                    <Input
                      numeric
                      inputMode="numeric"
                      value={weights[id] ?? ''}
                      onChange={(e) => setWeights({ ...weights, [id]: e.target.value })}
                    />
                  </Field>
                );
              })}
              <p className="text-[12.5px] text-dim sm:col-span-2">
                {t('familia-acerto-soma', { soma: sum })}
              </p>
            </div>
          ) : null}
          <Field label={t('familia-acerto-inicio')}>
            <Select
              value={start}
              onValueChange={setStart}
              options={months.map((m) => ({ value: m, label: formatMonthLong(m) }))}
            />
          </Field>
        </div>
      ) : null}
      {step === 3 ? (
        <fieldset className="flex flex-col gap-2">
          <legend className="mb-1 text-[14px] font-medium text-fg">{t('familia-acerto-q3')}</legend>
          <p className="text-[12.5px] text-dim">{t('familia-acerto-q3-dica')}</p>
          <div className="flex max-h-[50vh] flex-col gap-1.5 overflow-y-auto">
            {ordered.map((c, i) => (
              <div key={c.id}>
                {i === nSuggested && i > 0 ? (
                  <p className="label-caps mt-2 mb-1">{t('familia-acerto-outras')}</p>
                ) : null}
                <Checkbox
                  label={c.path}
                  checked={picked.has(c.id)}
                  onChange={(on) => toggle(c.id, on)}
                />
              </div>
            ))}
          </div>
        </fieldset>
      ) : null}
      <InlineError error={configure.error} />
    </Dialog>
  );
}
