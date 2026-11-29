/**
 * "Trazer de outro app" (docs/migration-from-another-app.md): a CSV or spreadsheet from another
 * app or a spreadsheet of the person's own, with several accounts and categories, comes in as
 * one change set (one undo). Steps: the file and its columns (recognised by their header), each
 * account of the file (an existing one, a new one or left out), each category (matched, created
 * or left uncategorised), the preview per account with the transfers between them and, after
 * writing, the balance check of each account (`accounts.sync_balance` with the adjustment on the
 * first day of the history).
 *
 * Opened from the import window, from the next step of an empty vault and from the Basic
 * dashboard on first use (`?migrar=1` on any screen).
 */
import { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router';

import type { AccountKind } from '@/api/generated/AccountKind';
import type { CsvMapping } from '@/api/generated/CsvMapping';
import type { MigrateAccountAction } from '@/api/generated/MigrateAccountAction';
import type { MigrateCategoryAction } from '@/api/generated/MigrateCategoryAction';
import type { MigrateChoices } from '@/api/generated/MigrateChoices';
import type { MigrateDetect } from '@/api/generated/MigrateDetect';
import type { MigratePlan } from '@/api/generated/MigratePlan';
import type { MigratePreview } from '@/api/generated/MigratePreview';
import type { MigrateResult } from '@/api/generated/MigrateResult';
import type { MigrateResultAccount } from '@/api/generated/MigrateResultAccount';
import { useAccounts, useSyncBalance } from '@/api/hooks/accounts';
import { useCategories } from '@/api/hooks/categories';
import { migrateDetect, migratePlan, migratePreview, useMigrateCommit } from '@/api/hooks/import';
import {
  Button,
  Dialog,
  Field,
  Input,
  Money,
  MoneyInput,
  MoreOptions,
  Select,
  toast,
} from '@/design/components';
import { cx } from '@/design/cx';
import { Checkbox, FileInput, InlineError, Switch } from '@/features/transactions/ui/controls';
import { fileToBase64 } from '@/features/transactions/ui/hooks';
import { ACCOUNT_KIND } from '@/features/transactions/ui/labels';
import { t } from '@/i18n';
import type { MessageKey } from '@/i18n/keys';
import { formatDate, formatMoney, todayIso } from '@/lib/format';
import { useBaseCurrency } from '@/state/currency';

import { useImportHub } from './importHub';
import { dateOptions } from './ImportWizard';

type Step = 'file' | 'columns' | 'accounts' | 'categories' | 'preview' | 'balance';

const STEPS = [
  { id: 'file', key: 'importacao-migrar-etapa-arquivo' },
  { id: 'columns', key: 'importacao-migrar-etapa-colunas' },
  { id: 'accounts', key: 'importacao-migrar-etapa-contas' },
  { id: 'categories', key: 'importacao-migrar-etapa-categorias' },
  { id: 'preview', key: 'importacao-migrar-etapa-previa' },
  { id: 'balance', key: 'importacao-migrar-etapa-saldos' },
] as const satisfies readonly { id: Step; key: MessageKey }[];

const NONE = '__none__';
const CREATE = '__create__';
const SKIP = '__skip__';

/** Kinds a new account can take here (the others are made in Accounts). */
const NEW_KINDS: AccountKind[] = ['checking', 'savings', 'cash', 'credit_card', 'benefit', 'other'];

/** Optional columns of the mapping, with their label. */
const OPTIONAL = [
  ['account_column', 'importacao-migrar-col-conta'],
  ['category_column', 'importacao-migrar-col-categoria'],
  ['subcategory_column', 'importacao-migrar-col-subcategoria'],
] as const;
const MORE = [
  ['tags_column', 'importacao-migrar-col-tags'],
  ['notes_column', 'importacao-migrar-col-notas'],
  ['kind_column', 'importacao-migrar-col-tipo'],
  ['member_column', 'importacao-migrar-col-membro'],
] as const;

interface NewAccount {
  name: string;
  kind: AccountKind;
  currency: string;
  closing_day: number;
  due_day: number;
}

/** The person's answer for one account of the file (the select value plus a new account). */
interface AccountAnswer {
  value: string;
  create: NewAccount;
}

function toAction(a: AccountAnswer): MigrateAccountAction {
  if (a.value === SKIP) return { action: 'skip' };
  if (a.value === CREATE) {
    const card = a.create.kind === 'credit_card';
    return {
      action: 'create',
      name: a.create.name,
      kind: a.create.kind,
      currency: a.create.currency,
      ...(card ? { closing_day: a.create.closing_day, due_day: a.create.due_day } : {}),
    };
  }
  return { action: 'existing', account_id: a.value };
}

function toCategoryAction(v: string): MigrateCategoryAction {
  if (v === CREATE) return { action: 'create' };
  if (v === NONE) return { action: 'none' };
  return { action: 'existing', category_id: v };
}

export function MigrationWizard() {
  const open = useImportHub((s) => s.migrateOpen);
  const setOpen = useImportHub((s) => s.setMigrateOpen);
  const [params, setParams] = useSearchParams();
  // `?migrar=1` (the next step, the Basic dashboard): opens here and leaves the address clean.
  useEffect(() => {
    if (params.get('migrar') !== '1') return;
    setOpen(true);
    const next = new URLSearchParams(params);
    next.delete('migrar');
    setParams(next, { replace: true });
  }, [params, setParams, setOpen]);

  const [step, setStep] = useState<Step>('file');
  const [file, setFile] = useState<{ name: string; content_base64: string } | null>(null);
  const [detect, setDetect] = useState<MigrateDetect | null>(null);
  const [mapping, setMapping] = useState<CsvMapping | null>(null);
  const [plan, setPlan] = useState<MigratePlan | null>(null);
  const [accountAnswers, setAccountAnswers] = useState<Record<string, AccountAnswer>>({});
  const [categoryAnswers, setCategoryAnswers] = useState<Record<string, string>>({});
  const [preview, setPreview] = useState<MigratePreview | null>(null);
  const [includePossible, setIncludePossible] = useState(false);
  const [skipPairs, setSkipPairs] = useState<Set<number>>(new Set());
  const [result, setResult] = useState<MigrateResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const commit = useMigrateCommit();
  const accounts = useAccounts();
  const categories = useCategories();

  const reset = () => {
    setStep('file');
    setFile(null);
    setDetect(null);
    setMapping(null);
    setPlan(null);
    setAccountAnswers({});
    setCategoryAnswers({});
    setPreview(null);
    setIncludePossible(false);
    setSkipPairs(new Set());
    setResult(null);
    setError(null);
  };
  const close = (o: boolean) => {
    setOpen(o);
    if (!o) reset();
  };

  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  const onFile = (f: File | undefined) =>
    f &&
    void run(async () => {
      const content_base64 = await fileToBase64(f);
      const d = await migrateDetect({ filename: f.name, content_base64 });
      setFile({ name: f.name, content_base64 });
      setDetect(d);
      setMapping(d.mapping);
      setStep('columns');
    });

  const source = () => ({
    filename: file!.name,
    content_base64: file!.content_base64,
    mapping: mapping!,
  });

  const toAccounts = () =>
    void run(async () => {
      const p = await migratePlan({ source: source() });
      setPlan(p);
      const answers: Record<string, AccountAnswer> = {};
      for (const a of p.accounts)
        answers[a.name] = accountAnswers[a.name] ?? {
          value: a.account_id ?? CREATE,
          create: {
            name: a.name || t('importacao-migrar-conta-nova-nome'),
            kind: a.kind,
            currency: p.currency,
            closing_day: 1,
            due_day: 10,
          },
        };
      setAccountAnswers(answers);
      const cats: Record<string, string> = {};
      for (const c of p.categories) cats[c.key] = categoryAnswers[c.key] ?? c.category_id ?? CREATE;
      setCategoryAnswers(cats);
      setStep('accounts');
    });

  const choices = (): MigrateChoices => ({
    accounts: Object.entries(accountAnswers).map(([name, a]) => ({ name, action: toAction(a) })),
    categories: Object.entries(categoryAnswers).map(([key, v]) => ({
      key,
      action: toCategoryAction(v),
    })),
  });

  const toPreview = () =>
    void run(async () => {
      setPreview(await migratePreview({ source: source(), choices: choices() }));
      setSkipPairs(new Set());
      setStep('preview');
    });

  const toWrite = preview
    ? preview.counts.new +
      preview.counts.already_noted +
      (includePossible ? preview.counts.possible_duplicate : 0)
    : 0;

  const doCommit = () => {
    if (!preview) return;
    commit.mutate(
      {
        token: preview.token,
        include_possible_duplicates: includePossible,
        skip_transfers: [...skipPairs],
      },
      {
        onSuccess: (r) => {
          setResult(r);
          setStep('balance');
          toast({
            tone: 'success',
            title: t('importacao-migrar-concluida', { n: r.inserted }),
            description: t('importacao-migrar-concluida-dica'),
          });
        },
        onError: setError,
      },
    );
  };

  const at = STEPS.findIndex((s) => s.id === step);
  const footer =
    step === 'file' ? (
      <Button variant="ghost" onClick={() => close(false)}>
        {t('comum-cancelar')}
      </Button>
    ) : step === 'balance' ? (
      <Button variant="primary" onClick={() => close(false)}>
        {t('importacao-migrar-concluir')}
      </Button>
    ) : (
      <>
        <Button
          variant="ghost"
          disabled={busy}
          onClick={() =>
            setStep(step === 'preview' && !plan?.categories.length ? 'accounts' : STEPS[at - 1]!.id)
          }
        >
          {t('comum-voltar')}
        </Button>
        {step === 'columns' ? (
          <Button variant="primary" loading={busy} onClick={toAccounts}>
            {t('importacao-migrar-continuar')}
          </Button>
        ) : step === 'accounts' ? (
          <Button
            variant="primary"
            loading={busy}
            onClick={() => (plan?.categories.length ? setStep('categories') : toPreview())}
          >
            {t('importacao-migrar-continuar')}
          </Button>
        ) : null}
        {step === 'categories' ? (
          <Button variant="primary" loading={busy} onClick={toPreview}>
            {t('importacao-gerar-previa')}
          </Button>
        ) : null}
        {step === 'preview' ? (
          <Button
            variant="primary"
            loading={commit.isPending}
            disabled={toWrite === 0}
            onClick={doCommit}
          >
            {t('importacao-migrar-trazer', { n: toWrite })}
          </Button>
        ) : null}
      </>
    );

  return (
    <Dialog
      resizable
      resizeId="migration-wizard"
      open={open}
      onOpenChange={close}
      size="xl"
      title={t('importacao-migrar-titulo')}
      description={t('importacao-migrar-descricao')}
      footer={footer}
    >
      <ol className="flex flex-wrap items-center gap-2" aria-label={t('importacao-etapas')}>
        {STEPS.map((s, i) => (
          <li
            key={s.id}
            aria-current={s.id === step ? 'step' : undefined}
            className={cx(
              'label-caps flex items-center gap-2',
              s.id === step ? 'text-accent' : i < at ? 'text-fg' : undefined,
            )}
          >
            <span className="num">{String(i + 1).padStart(2, '0')}</span>
            {t(s.key)}
            {i < STEPS.length - 1 ? (
              <span aria-hidden className="text-line-strong">
                {'—'}
              </span>
            ) : null}
          </li>
        ))}
      </ol>
      <InlineError error={error} />

      {step === 'file' ? (
        <div className="flex flex-col gap-3">
          <p className="max-w-[70ch] text-[13px] leading-relaxed text-dim">
            {t('importacao-migrar-explicacao')}
          </p>
          <Field label={t('importacao-migrar-arquivo')} hint={t('importacao-migrar-arquivo-dica')}>
            <FileInput
              accept=".csv,.txt,.tsv,.xlsx,.xls,.ods,text/csv"
              disabled={busy}
              data-testid="migrate-file"
              onChange={(e) => onFile(e.target.files?.[0])}
            />
          </Field>
          {busy ? <p className="label-caps text-accent">{t('importacao-lendo-arquivo')}</p> : null}
        </div>
      ) : null}

      {step === 'columns' && detect && mapping ? (
        <ColumnsStep detect={detect} mapping={mapping} onChange={setMapping} />
      ) : null}

      {step === 'accounts' && plan ? (
        <section aria-label={t('importacao-migrar-etapa-contas')} className="flex flex-col gap-3">
          <p className="text-[13px] text-dim">
            {t('importacao-migrar-contas-dica', {
              n: plan.row_count,
              inicio: plan.first_date ? formatDate(plan.first_date) : '—',
              fim: plan.last_date ? formatDate(plan.last_date) : '—',
            })}
          </p>
          {plan.accounts.map((a) => {
            const ans = accountAnswers[a.name];
            if (!ans) return null;
            const set = (patch: Partial<AccountAnswer>) =>
              setAccountAnswers((cur) => ({ ...cur, [a.name]: { ...ans, ...patch } }));
            const setNew = (patch: Partial<NewAccount>) =>
              set({ create: { ...ans.create, ...patch } });
            const label = a.name || t('importacao-migrar-sem-conta');
            return (
              <div
                key={a.name}
                role="group"
                aria-label={label}
                className="flex flex-col gap-3 rounded-card border border-line p-3"
              >
                <div className="flex flex-wrap items-baseline gap-2">
                  <span className="text-[13.5px] text-fg">{label}</span>
                  <span className="text-[12px] text-dim">
                    {t('importacao-migrar-n-lancamentos', { n: a.rows })} ·{' '}
                    <Money cents={a.total} currency={plan.currency} />
                  </span>
                </div>
                <Field label={t('importacao-migrar-usar-conta')}>
                  <Select
                    value={ans.value}
                    onValueChange={(value) => set({ value })}
                    options={[
                      { value: CREATE, label: t('importacao-migrar-criar-conta') },
                      ...(accounts.data ?? [])
                        .filter((x) => !x.archived)
                        .map((x) => ({ value: x.id, label: x.name, hint: x.currency })),
                      { value: SKIP, label: t('importacao-migrar-deixar-fora') },
                    ]}
                  />
                </Field>
                {ans.value === CREATE ? (
                  <div className="grid gap-3 sm:grid-cols-3">
                    <Field label={t('importacao-migrar-nome-conta')}>
                      <Input
                        value={ans.create.name}
                        onChange={(e) => setNew({ name: e.target.value })}
                      />
                    </Field>
                    <Field label={t('contas-tipo')}>
                      <Select
                        value={ans.create.kind}
                        onValueChange={(kind) => setNew({ kind: kind as AccountKind })}
                        options={NEW_KINDS.map((k) => ({ value: k, label: ACCOUNT_KIND[k] }))}
                      />
                    </Field>
                    <Field label={t('importacao-migrar-moeda')}>
                      <Input
                        value={ans.create.currency}
                        maxLength={3}
                        onChange={(e) => setNew({ currency: e.target.value.toUpperCase() })}
                      />
                    </Field>
                    {ans.create.kind === 'credit_card' ? (
                      <>
                        <Field label={t('importacao-migrar-fechamento')}>
                          <Input
                            type="number"
                            numeric
                            min={1}
                            max={31}
                            value={ans.create.closing_day}
                            onChange={(e) => setNew({ closing_day: Number(e.target.value) })}
                          />
                        </Field>
                        <Field label={t('importacao-migrar-vencimento')}>
                          <Input
                            type="number"
                            numeric
                            min={1}
                            max={31}
                            value={ans.create.due_day}
                            onChange={(e) => setNew({ due_day: Number(e.target.value) })}
                          />
                        </Field>
                      </>
                    ) : null}
                  </div>
                ) : null}
              </div>
            );
          })}
          {plan.unknown_members.length ? (
            <p className="text-[12px] text-warning">
              {t('importacao-migrar-membros-desconhecidos', {
                nomes: plan.unknown_members.join(', '),
              })}
            </p>
          ) : null}
          {plan.error_count ? (
            <p className="text-[12px] text-warning">
              {t('importacao-migrar-erros', { n: plan.error_count })}
            </p>
          ) : null}
        </section>
      ) : null}

      {step === 'categories' && plan ? (
        <section
          aria-label={t('importacao-migrar-etapa-categorias')}
          className="flex flex-col gap-2"
        >
          <p className="text-[13px] text-dim">{t('importacao-migrar-categorias-dica')}</p>
          <ul className="divide-y divide-line rounded-control border border-line">
            {plan.categories.map((c) => {
              const value = categoryAnswers[c.key] ?? CREATE;
              const same = (categories.data ?? []).filter((x) => x.kind === c.kind && !x.archived);
              return (
                <li key={c.key} className="grid items-center gap-2 px-3 py-2 sm:grid-cols-2">
                  <span className="min-w-0">
                    <span className="block truncate text-[13px] text-fg">{c.key}</span>
                    <span className="block text-[11.5px] text-dim">
                      {t('importacao-migrar-n-lancamentos', { n: c.rows })} ·{' '}
                      <Money cents={c.total} currency={plan.currency} />
                      {c.category_id ? ` · ${t('importacao-migrar-encontrada')}` : ''}
                    </span>
                  </span>
                  <Select
                    aria-label={t('importacao-migrar-categoria-de', { nome: c.key })}
                    value={value}
                    onValueChange={(v) => setCategoryAnswers((cur) => ({ ...cur, [c.key]: v }))}
                    options={[
                      { value: CREATE, label: t('importacao-migrar-criar-categoria') },
                      { value: NONE, label: t('importacao-migrar-sem-categoria') },
                      ...same.map((x) => ({ value: x.id, label: x.path })),
                    ]}
                  />
                </li>
              );
            })}
          </ul>
        </section>
      ) : null}

      {step === 'preview' && preview ? (
        <PreviewStep
          preview={preview}
          includePossible={includePossible}
          onIncludePossible={setIncludePossible}
          skipPairs={skipPairs}
          onSkipPairs={setSkipPairs}
        />
      ) : null}

      {step === 'balance' && result ? <BalanceStep result={result} /> : null}
    </Dialog>
  );
}

function ColumnsStep({
  detect,
  mapping,
  onChange,
}: {
  detect: MigrateDetect;
  mapping: CsvMapping;
  onChange: (m: CsvMapping) => void;
}) {
  const set = (patch: Partial<CsvMapping>) => onChange({ ...mapping, ...patch });
  const columns = useMemo(
    () =>
      detect.headers.map((h, i) => ({
        value: String(i),
        label: h || t('importacao-csv-coluna', { n: String(i + 1) }),
      })),
    [detect.headers],
  );
  const opt = [{ value: NONE, label: '—' }, ...columns];
  const pick = (key: keyof CsvMapping, label: string) => (
    <Field key={key} label={label}>
      <Select
        value={(mapping[key] as string | undefined) ?? NONE}
        onValueChange={(v) => set({ [key]: v === NONE ? undefined : v })}
        options={opt}
      />
    </Field>
  );
  const split = !mapping.amount_column;
  return (
    <section aria-label={t('importacao-migrar-etapa-colunas')} className="flex flex-col gap-4">
      <p className="text-[13px] text-dim">
        {detect.recognized
          ? t('importacao-migrar-colunas-reconhecidas', { n: detect.row_count })
          : t('importacao-migrar-colunas-nao-reconhecidas')}
      </p>
      <div className="grid gap-3 sm:grid-cols-3">
        <Field label={t('importacao-csv-data')}>
          <Select
            value={mapping.date_column}
            onValueChange={(date_column) => set({ date_column })}
            options={columns}
          />
        </Field>
        <Field label={t('importacao-csv-formato-data')}>
          <Select
            value={mapping.date_format}
            onValueChange={(date_format) => set({ date_format })}
            options={dateOptions(mapping.date_format)}
          />
        </Field>
        <Field label={t('importacao-csv-descricao')}>
          <Select
            value={mapping.description_column}
            onValueChange={(description_column) => set({ description_column })}
            options={columns}
          />
        </Field>
        {split ? (
          <>
            {pick('credit_column', t('importacao-migrar-col-entrada'))}
            {pick('debit_column', t('importacao-migrar-col-saida'))}
          </>
        ) : (
          <Field label={t('importacao-csv-valor-sinal')}>
            <Select
              value={mapping.amount_column ?? undefined}
              onValueChange={(amount_column) => set({ amount_column })}
              options={columns}
            />
          </Field>
        )}
        {OPTIONAL.map(([key, label]) => pick(key, t(label)))}
        <MoreOptions className="sm:col-span-3">
          {MORE.map(([key, label]) => pick(key, t(label)))}
          <div className="flex flex-wrap items-center gap-x-6 gap-y-2 sm:col-span-3">
            <Checkbox
              label={t('importacao-migrar-entrada-saida')}
              checked={split}
              onChange={(on) =>
                set(
                  on
                    ? { amount_column: undefined, credit_column: '0', debit_column: '1' }
                    : {
                        amount_column: mapping.credit_column ?? '0',
                        credit_column: undefined,
                        debit_column: undefined,
                      },
                )
              }
            />
            <Checkbox
              label={t('importacao-csv-virgula')}
              checked={mapping.decimal_comma}
              onChange={(decimal_comma) => set({ decimal_comma })}
            />
            <Checkbox
              label={t('importacao-csv-inverter')}
              checked={mapping.invert_sign}
              onChange={(invert_sign) => set({ invert_sign })}
            />
          </div>
        </MoreOptions>
      </div>
      <div className="overflow-x-auto rounded-control border border-line">
        <table className="w-full text-[12px]" aria-label={t('importacao-migrar-amostra')}>
          <thead>
            <tr>
              {detect.headers.map((h, i) => (
                <th key={i} className="label-caps px-2 py-1 text-left whitespace-nowrap">
                  {h}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {detect.sample_rows.slice(0, 5).map((r, i) => (
              <tr key={i} className="border-t border-line">
                {r.map((c, j) => (
                  <td key={j} className="px-2 py-1 whitespace-nowrap text-dim">
                    {c}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function PreviewStep({
  preview,
  includePossible,
  onIncludePossible,
  skipPairs,
  onSkipPairs,
}: {
  preview: MigratePreview;
  includePossible: boolean;
  onIncludePossible: (on: boolean) => void;
  skipPairs: Set<number>;
  onSkipPairs: (s: Set<number>) => void;
}) {
  const currency = useBaseCurrency();
  return (
    <section aria-label={t('importacao-migrar-etapa-previa')} className="flex flex-col gap-4">
      {preview.warnings.map((w) => (
        <p key={w} className="text-[12.5px] text-warning">
          {w}
        </p>
      ))}
      <p className="text-[13px] text-fg">
        {t('importacao-migrar-resumo', {
          novos: preview.counts.new,
          anotados: preview.counts.already_noted,
          existentes: preview.counts.duplicate + preview.counts.possible_duplicate,
          erros: preview.counts.error,
        })}
      </p>
      {preview.accounts_to_create || preview.categories_to_create ? (
        <p className="text-[12.5px] text-dim">
          {t('importacao-migrar-a-criar', {
            contas: preview.accounts_to_create,
            categorias: preview.categories_to_create,
          })}
        </p>
      ) : null}
      <table className="w-full text-[12.5px]" aria-label={t('importacao-migrar-por-conta')}>
        <thead>
          <tr className="text-left">
            <th className="label-caps py-1">{t('importacao-migrar-conta')}</th>
            <th className="label-caps py-1 text-right">{t('importacao-migrar-novos')}</th>
            <th className="label-caps py-1 text-right">{t('importacao-migrar-ja-existem')}</th>
            <th className="label-caps py-1 text-right">{t('importacao-migrar-com-erro')}</th>
          </tr>
        </thead>
        <tbody>
          {preview.accounts.map((a) => (
            <tr key={a.name} className="border-t border-line">
              <td className="py-1">
                {a.account_name}
                {a.account_id ? null : (
                  <span className="ml-2 text-[11.5px] text-accent">
                    {t('importacao-migrar-nova')}
                  </span>
                )}
              </td>
              <td className="num py-1 text-right">{a.counts.new + a.counts.already_noted}</td>
              <td className="num py-1 text-right">
                {a.counts.duplicate + a.counts.possible_duplicate}
              </td>
              <td className="num py-1 text-right">{a.counts.error}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {preview.accounts.some((a) => a.errors.length) ? (
        <ul className="flex flex-col gap-1 text-[12px] text-dim">
          {preview.accounts.flatMap((a) =>
            a.errors.slice(0, 5).map((e) => (
              <li key={`${a.name}-${e.index}`}>
                {t('importacao-migrar-erro-linha', {
                  conta: a.account_name,
                  linha: String(e.line ?? e.index + 1),
                  erro: e.message,
                })}
              </li>
            )),
          )}
        </ul>
      ) : null}
      {preview.counts.possible_duplicate ? (
        <Switch
          checked={includePossible}
          onChange={onIncludePossible}
          label={t('importacao-migrar-incluir-possiveis', {
            n: preview.counts.possible_duplicate,
          })}
        />
      ) : null}
      {preview.transfers.length ? (
        <section aria-label={t('importacao-migrar-transferencias')} className="flex flex-col gap-2">
          <h3 className="label-caps text-fg">{t('importacao-migrar-transferencias')}</h3>
          <p className="text-[12px] text-dim">{t('importacao-migrar-transferencias-dica')}</p>
          <ul className="divide-y divide-line rounded-control border border-line">
            {preview.transfers.map((p) => (
              <li key={p.index} className="px-3 py-2">
                <Checkbox
                  checked={!skipPairs.has(p.index)}
                  onChange={(on) => {
                    const next = new Set(skipPairs);
                    if (on) next.delete(p.index);
                    else next.add(p.index);
                    onSkipPairs(next);
                  }}
                  label={t('importacao-migrar-par', {
                    data: formatDate(p.date),
                    de: p.from_account,
                    para: p.to_account,
                    valor: formatMoney(p.amount, currency),
                  })}
                />
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {preview.backup ? (
        <p className="text-[12px] text-dim">{t('importacao-migrar-backup')}</p>
      ) : null}
    </section>
  );
}

/** "Confira o saldo de cada conta": today's balance; the difference goes on the first day. */
function BalanceStep({ result }: { result: MigrateResult }) {
  return (
    <section aria-label={t('importacao-migrar-etapa-saldos')} className="flex flex-col gap-3">
      <p className="text-[13px] text-fg">
        {t('importacao-migrar-trazidos', {
          n: result.inserted,
          transferencias: result.transfers_linked,
        })}
      </p>
      <h3 className="text-[14px] font-medium text-fg">{t('importacao-migrar-confira-saldos')}</h3>
      <p className="max-w-[70ch] text-[12.5px] text-dim">
        {t('importacao-migrar-confira-saldos-dica')}
      </p>
      {result.accounts.map((a) => (
        <BalanceRow key={a.account_id} account={a} />
      ))}
    </section>
  );
}

function BalanceRow({ account }: { account: MigrateResultAccount }) {
  const accounts = useAccounts();
  const view = accounts.data?.find((x) => x.id === account.account_id);
  const [balance, setBalance] = useState<number | null>(null);
  const [done, setDone] = useState<number | null>(null);
  const sync = useSyncBalance();
  const check = () => {
    if (balance == null) return;
    sync.mutate(
      {
        account_id: account.account_id,
        date: todayIso(),
        balance,
        ...(account.first_date ? { adjust_from: account.first_date } : {}),
      },
      { onSuccess: (s) => setDone(s.difference) },
    );
  };
  return (
    <div
      role="group"
      aria-label={account.account_name}
      className="flex flex-wrap items-end gap-3 rounded-card border border-line p-3"
    >
      <div className="min-w-[180px] flex-1">
        <p className="text-[13.5px] text-fg">{account.account_name}</p>
        <p className="text-[12px] text-dim">
          {t('importacao-migrar-saldo-calculado')}{' '}
          {view ? <Money cents={view.balance} currency={account.currency} /> : '—'}
        </p>
      </div>
      <Field label={t('importacao-migrar-saldo-hoje')}>
        <MoneyInput
          currency={account.currency}
          allowNegative
          value={balance}
          onValueChange={setBalance}
        />
      </Field>
      <Button
        variant="secondary"
        loading={sync.isPending}
        disabled={balance == null}
        onClick={check}
      >
        {t('importacao-migrar-conferir')}
      </Button>
      <InlineError error={sync.error} />
      {done != null ? (
        <p role="status" className="w-full text-[12px] text-positive">
          {done === 0 ? t('importacao-migrar-saldo-bate') : t('importacao-migrar-saldo-ajustado')}
        </p>
      ) : null}
    </div>
  );
}
