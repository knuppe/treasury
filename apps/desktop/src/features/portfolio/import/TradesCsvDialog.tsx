/**
 * Import of investment trades from a CSV with a column mapping (docs/import-trades-csv.md):
 * the account and the file → the columns the core recognized by the header (to confirm or
 * fix) → the preview, one line per row with what it becomes or why it is left out
 * (`trade_csv.preview` runs the import and rolls it back) → the write (`trade_csv.commit`),
 * with undo through the history.
 *
 * Nothing here knows a specific exchange: the same dialog reads a crypto exchange's order
 * history and a broker's list of stock trades.
 */
import { useMemo, useState } from 'react';

import type { TradeCsvDetect } from '@/api/generated/TradeCsvDetect';
import type { TradeCsvMapping } from '@/api/generated/TradeCsvMapping';
import type { TradeCsvPreview } from '@/api/generated/TradeCsvPreview';
import type { TradeCsvResult } from '@/api/generated/TradeCsvResult';
import type { TradeCsvRow } from '@/api/generated/TradeCsvRow';
import { useAccounts } from '@/api/hooks/accounts';
import { useUndo } from '@/api/hooks/changes';
import { supportEvent } from '@/api/hooks/support';
import { detectTradeCsv, previewTradeCsv, useCommitTradeCsv } from '@/api/hooks/tradeCsv';
import {
  Button,
  Dialog,
  Field,
  KeyValue,
  Money,
  MoreOptions,
  Private,
  Select,
  toast,
} from '@/design/components';
import { dateOptions } from '@/features/import/ImportWizard';
import { Checkbox, FileInput, InlineError, Switch } from '@/features/transactions/ui/controls';
import { formatBytes } from '@/features/transactions/ui/hooks';
import { t } from '@/i18n';
import type { MessageKey, Messages } from '@/i18n/keys';
import { formatDate } from '@/lib/format';

import { AccountSelect } from '../components/Fields';
import { formatQuantity, formatUnitPrice } from '../decimal';
import {
  PreviewTable,
  readFiles,
  RowNote,
  StatusChip,
  StatusFilter,
  Steps,
  decimal,
  Warnings,
  type PickedFile,
  type Tone,
} from './shared';

type Step = 'file' | 'columns' | 'preview' | 'done';

const steps = (): { id: Step; label: string }[] => [
  { id: 'file', label: t('importacao-opcsv-etapa-arquivo') },
  { id: 'columns', label: t('importacao-opcsv-etapa-colunas') },
  { id: 'preview', label: t('importacao-opcsv-etapa-previa') },
  { id: 'done', label: t('importacao-opcsv-etapa-resultado') },
];

const NONE = '__none__';
const AUTO = '__auto__';

/** Keys that take no arguments. */
type Key = { [K in MessageKey]: [Messages[K]] extends [never] ? K : never }[MessageKey];

type ColumnKey = Exclude<
  {
    [K in keyof TradeCsvMapping]: K extends `${string}_column` ? K : never;
  }[keyof TradeCsvMapping],
  undefined
>;

/** The columns every file needs, then the ones only some files have. */
const MAIN: readonly (readonly [ColumnKey, Key])[] = [
  ['date_column', 'importacao-opcsv-col-data'],
  ['side_column', 'importacao-opcsv-col-lado'],
  ['asset_column', 'importacao-opcsv-col-ativo'],
  ['pair_column', 'importacao-opcsv-col-par'],
  ['quantity_column', 'importacao-opcsv-col-quantidade'],
  ['price_column', 'importacao-opcsv-col-preco'],
  ['total_column', 'importacao-opcsv-col-total'],
  ['fee_column', 'importacao-opcsv-col-taxa'],
];
const MORE: readonly (readonly [ColumnKey, Key])[] = [
  ['fee_currency_column', 'importacao-opcsv-col-moeda-taxa'],
  ['quote_column', 'importacao-opcsv-col-cotacao'],
  ['kind_column', 'importacao-opcsv-col-tipo'],
  ['id_column', 'importacao-opcsv-col-id'],
  ['time_column', 'importacao-opcsv-col-hora'],
];

const STATUS: Record<TradeCsvRow['status'], { key: Key; tone: Tone }> = {
  new: { key: 'importacao-opcsv-situacao-nova', tone: 'positive' },
  duplicate: { key: 'importacao-opcsv-situacao-repetida', tone: 'dim' },
  left_out: { key: 'importacao-opcsv-situacao-fora', tone: 'warning' },
};
const STATUS_ORDER: TradeCsvRow['status'][] = ['new', 'duplicate', 'left_out'];

const ACTION: Record<NonNullable<TradeCsvRow['action']>, Key> = {
  buy: 'importacao-opcsv-acao-compra',
  sell: 'importacao-opcsv-acao-venda',
  swap: 'importacao-opcsv-acao-troca',
  reward: 'importacao-opcsv-acao-recebimento',
};

const CONFIDENCE = {
  high: 'importacao-opcsv-confianca-alta',
  medium: 'importacao-opcsv-confianca-media',
  low: 'importacao-opcsv-confianca-baixa',
} as const satisfies Record<TradeCsvDetect['confidence'], MessageKey>;

/** Kinds of account that hold assets (an exchange, a broker, a wallet kept as "other"). */
const ACCOUNT_KINDS = ['brokerage', 'foreign', 'other'];

function ColumnsStep({
  detect,
  mapping,
  onChange,
}: {
  detect: TradeCsvDetect;
  mapping: TradeCsvMapping;
  onChange: (m: TradeCsvMapping) => void;
}) {
  const set = (patch: Partial<TradeCsvMapping>) => onChange({ ...mapping, ...patch });
  const columns = useMemo(
    () =>
      detect.headers.map((h, i) => ({
        value: String(i),
        label: h || t('importacao-csv-coluna', { n: String(i + 1) }),
      })),
    [detect.headers],
  );
  const options = [{ value: NONE, label: '—' }, ...columns];
  const pick = ([key, label]: readonly [ColumnKey, Key]) => (
    <Field key={key} label={t(label)}>
      <Select
        value={mapping[key] ?? NONE}
        onValueChange={(v) => set({ [key]: v === NONE ? undefined : v })}
        options={options}
      />
    </Field>
  );
  return (
    <section aria-label={t('importacao-opcsv-etapa-colunas')} className="flex flex-col gap-4">
      <p
        role="status"
        className={
          detect.confidence === 'high' ? 'text-[13px] text-dim' : 'text-[13px] text-warning'
        }
      >
        {detect.remembered
          ? t('importacao-opcsv-lembrado')
          : t(CONFIDENCE[detect.confidence], { n: detect.row_count })}
      </p>
      <div className="grid gap-3 sm:grid-cols-4">
        {MAIN.map(pick)}
        <MoreOptions className="sm:col-span-4">
          {MORE.map(pick)}
          <Field label={t('importacao-csv-formato-data')}>
            <Select
              value={mapping.date_format ?? AUTO}
              onValueChange={(v) => set({ date_format: v === AUTO ? undefined : v })}
              options={[
                { value: AUTO, label: t('importacao-opcsv-formato-auto') },
                ...dateOptions(mapping.date_format ?? '%d/%m/%Y'),
              ]}
            />
          </Field>
          <div className="flex flex-wrap items-center gap-x-6 gap-y-2 sm:col-span-4">
            <Checkbox
              label={t('importacao-csv-virgula')}
              checked={mapping.decimal_comma}
              onChange={(decimal_comma) => set({ decimal_comma })}
            />
          </div>
        </MoreOptions>
      </div>
      <Switch
        checked={mapping.assume_crypto ?? false}
        onChange={(assume_crypto) => set({ assume_crypto })}
        label={t('importacao-opcsv-cripto')}
        description={t('importacao-opcsv-cripto-dica')}
      />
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

export function TradesCsvDialog({
  open,
  onOpenChange,
  initialAccountId,
  initialFile,
  onImported,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  initialAccountId?: string;
  /** File already chosen (the import window). */
  initialFile?: PickedFile | null;
  /** After writing, with the name of the file written. */
  onImported?: (filenames: string[]) => void;
}) {
  const accountsQ = useAccounts();
  const accounts = useMemo(
    () => (accountsQ.data ?? []).filter((a) => !a.archived && ACCOUNT_KINDS.includes(a.kind)),
    [accountsQ.data],
  );
  const commit = useCommitTradeCsv();
  const undo = useUndo();

  const [step, setStep] = useState<Step>('file');
  const [accountId, setAccountId] = useState(initialAccountId ?? '');
  const [file, setFile] = useState<PickedFile | null>(null);
  const [detect, setDetect] = useState<TradeCsvDetect | null>(null);
  const [mapping, setMapping] = useState<TradeCsvMapping | null>(null);
  const [preview, setPreview] = useState<TradeCsvPreview | null>(null);
  const [skip, setSkip] = useState<Set<number>>(new Set());
  const [cash, setCash] = useState(false);
  const [filter, setFilter] = useState<TradeCsvRow['status'] | 'all'>('all');
  const [result, setResult] = useState<TradeCsvResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [lastOpen, setLastOpen] = useState(open);

  if (open !== lastOpen) {
    setLastOpen(open);
    // On opening and on closing: nothing of the previous import stays.
    setStep('file');
    setFile(open && initialFile ? initialFile : null);
    setDetect(null);
    setMapping(null);
    setPreview(null);
    setSkip(new Set());
    setCash(false);
    setFilter('all');
    setResult(null);
    setError(null);
    if (initialAccountId) setAccountId(initialAccountId);
  }
  if (!accountId && accounts[0]) setAccountId(accounts[0].id);
  const account = accounts.find((a) => a.id === accountId);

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

  const fileArgs = (f: PickedFile) => ({ filename: f.filename, content_base64: f.content_base64 });

  const read = (f: PickedFile) =>
    void run(async () => {
      const d = await detectTradeCsv({ file: fileArgs(f), account_id: accountId });
      setDetect(d);
      setMapping(d.mapping);
      setPreview(null);
      setSkip(new Set());
      setStep('columns');
    });

  const loadPreview = () =>
    void run(async () => {
      if (!file || !mapping) return;
      const p = await previewTradeCsv({
        file: fileArgs(file),
        account_id: accountId,
        mapping,
        cash_movement: cash,
      });
      setPreview(p);
      setSkip(new Set());
      setFilter('all');
      setStep('preview');
    });

  const onFiles = (list: FileList | null) =>
    void run(async () => {
      const [picked] = await readFiles(list);
      setFile(picked ?? null);
    });

  const willWrite = (r: TradeCsvRow) => r.status === 'new' && !skip.has(r.index);
  const writeCount = preview ? preview.rows.filter(willWrite).length : 0;

  const doCommit = () =>
    void run(async () => {
      if (!file || !mapping) return;
      const res = await commit.mutateAsync({
        file: fileArgs(file),
        account_id: accountId,
        mapping,
        skip: [...skip],
        cash_movement: cash,
      });
      setResult(res);
      setStep('done');
      onImported?.([file.filename]);
      supportEvent('import');
      toast({
        tone: 'success',
        title: t('importacao-opcsv-gravadas', { n: res.counts.new }),
        description: file.filename,
      });
    });

  const visible = useMemo(
    () => (preview ? preview.rows.filter((r) => filter === 'all' || r.status === filter) : []),
    [preview, filter],
  );

  const footer =
    step === 'file' ? (
      <>
        <Button variant="ghost" onClick={() => onOpenChange(false)}>
          {t('comum-cancelar')}
        </Button>
        <Button
          variant="primary"
          loading={busy}
          disabled={!file || !accountId}
          onClick={() => file && read(file)}
        >
          {t('importacao-opcsv-ler')}
        </Button>
      </>
    ) : step === 'columns' ? (
      <>
        <Button variant="ghost" onClick={() => setStep('file')}>
          {t('comum-voltar')}
        </Button>
        <Button variant="primary" loading={busy} disabled={!mapping} onClick={loadPreview}>
          {t('importacao-opcsv-ver-previa')}
        </Button>
      </>
    ) : step === 'preview' ? (
      <>
        <Button variant="ghost" onClick={() => setStep('columns')}>
          {t('comum-voltar')}
        </Button>
        <Button variant="primary" loading={busy} disabled={writeCount === 0} onClick={doCommit}>
          {t('importacao-opcsv-gravar-n', { n: writeCount })}
        </Button>
      </>
    ) : (
      <>
        {result?.change_set_id ? (
          <Button
            variant="ghost"
            loading={undo.isPending}
            onClick={() =>
              undo.mutate(
                { id: result.change_set_id! },
                {
                  onSuccess: () => {
                    toast({ tone: 'success', title: t('importacao-opcsv-desfeita') });
                    onOpenChange(false);
                  },
                  onError: setError,
                },
              )
            }
          >
            {t('b3-desfazer')}
          </Button>
        ) : null}
        <Button variant="primary" onClick={() => onOpenChange(false)}>
          {t('b3-concluir')}
        </Button>
      </>
    );

  return (
    <Dialog
      resizable
      resizeId="trades-csv-import"
      open={open}
      onOpenChange={onOpenChange}
      index="06"
      size="xl"
      title={t('importacao-opcsv-titulo')}
      footer={footer}
    >
      <Steps steps={steps()} current={step} />

      {step === 'file' ? (
        <div className="flex flex-col gap-4">
          <Field label={t('importacao-opcsv-conta')} hint={t('importacao-opcsv-conta-dica')}>
            <AccountSelect
              accounts={accounts}
              value={accountId || undefined}
              onChange={setAccountId}
            />
          </Field>
          <Field label={t('importacao-opcsv-arquivo')} hint={t('importacao-opcsv-arquivo-dica')}>
            <FileInput
              accept=".csv,text/csv,.txt,text/plain,.tsv"
              disabled={busy}
              onChange={(e) => onFiles(e.target.files)}
            />
          </Field>
          {file ? (
            <p className="text-[12.5px] text-dim">
              <span className="text-fg">{file.filename}</span>
              {` · ${formatBytes(file.size)}`}
            </p>
          ) : null}
          <p className="text-[12px] text-dim">{t('importacao-opcsv-generico')}</p>
          {busy ? <p className="label-caps text-accent">{t('importacao-opcsv-lendo')}</p> : null}
        </div>
      ) : null}

      {step === 'columns' && detect && mapping ? (
        <ColumnsStep detect={detect} mapping={mapping} onChange={setMapping} />
      ) : null}

      {step === 'preview' && preview ? (
        <div className="flex flex-col gap-4">
          <KeyValue
            items={[
              { label: t('b3-conta'), value: account?.name ?? '' },
              { label: t('importacao-opcsv-arquivo'), value: file?.filename ?? '' },
              {
                label: t('importacao-opcsv-linhas'),
                value: t('importacao-opcsv-resumo', {
                  novas: preview.counts.new,
                  repetidas: preview.counts.duplicate,
                  fora: preview.counts.left_out,
                }),
              },
              ...(preview.counts.assets_created
                ? [
                    {
                      label: t('importacao-opcsv-ativos-rotulo'),
                      value: t('importacao-opcsv-ativos-novos', {
                        n: preview.counts.assets_created,
                      }),
                    },
                  ]
                : []),
            ]}
          />
          <Warnings items={preview.warnings} />
          <StatusFilter
            label={t('importacao-opcsv-filtrar')}
            value={filter}
            onChange={setFilter}
            total={preview.rows.length}
            options={STATUS_ORDER.map((s) => ({
              value: s,
              label: t(STATUS[s].key),
              tone: STATUS[s].tone,
              count: preview.rows.filter((r) => r.status === s).length,
            }))}
          />
          <PreviewTable
            label={t('importacao-opcsv-tabela')}
            prefsId="Operações do CSV"
            rows={visible}
            getRowId={(r) => r.index}
            rowClassName={(r) => !willWrite(r) && 'opacity-60'}
            columns={[
              {
                key: 'write',
                header: t('importacao-opcsv-gravar'),
                hideable: false,
                sortable: false,
                cell: (r) => (
                  <Checkbox
                    hideLabel
                    label={t('importacao-opcsv-gravar-linha', { n: r.line })}
                    checked={willWrite(r)}
                    disabled={r.status !== 'new'}
                    onChange={(on) =>
                      setSkip((s) => {
                        const next = new Set(s);
                        if (on) next.delete(r.index);
                        else next.add(r.index);
                        return next;
                      })
                    }
                  />
                ),
              },
              {
                key: 'status',
                header: t('importacao-opcsv-col-situacao'),
                sortValue: (r) => STATUS_ORDER.indexOf(r.status),
                cell: (r) => (
                  <>
                    <StatusChip tone={STATUS[r.status].tone}>{t(STATUS[r.status].key)}</StatusChip>
                    <RowNote tone={r.status === 'left_out' ? 'warning' : undefined}>
                      {r.reason}
                    </RowNote>
                  </>
                ),
              },
              {
                key: 'date',
                header: t('importacao-opcsv-col-data'),
                sortValue: (r) => r.date ?? '',
                cell: (r) => (
                  <>
                    <span className="num whitespace-nowrap">
                      {r.date ? formatDate(r.date) : '—'}
                    </span>
                    <span className="block text-[11px] text-dim">
                      {t('importacao-opcsv-linha-n', { n: r.line })}
                    </span>
                  </>
                ),
              },
              {
                key: 'action',
                header: t('importacao-opcsv-col-operacao'),
                sortValue: (r) => r.action ?? '',
                cell: (r) => (
                  <span
                    className={
                      r.action === 'buy' || r.action === 'reward'
                        ? 'text-positive'
                        : r.action === 'sell'
                          ? 'text-negative'
                          : undefined
                    }
                  >
                    {r.action ? t(ACTION[r.action]) : '—'}
                  </span>
                ),
              },
              {
                key: 'asset',
                header: t('importacao-opcsv-col-ativo'),
                hideable: false,
                sortValue: (r) => r.asset ?? '',
                cell: (r) => (
                  <>
                    <span className="font-medium text-fg">{r.asset ?? '?'}</span>
                    {r.counter_asset ? (
                      <span className="block text-[11px] text-dim">
                        <Private>
                          {t('importacao-opcsv-recebe', {
                            quantidade: formatQuantity(r.counter_quantity),
                            ativo: r.counter_asset,
                          })}
                        </Private>
                      </span>
                    ) : null}
                    {r.creates_asset || r.counter_creates_asset ? (
                      <span className="block text-[11px] text-accent">
                        {t('importacao-opcsv-cadastra')}
                      </span>
                    ) : null}
                  </>
                ),
              },
              {
                key: 'quantity',
                header: t('importacao-opcsv-col-quantidade'),
                numeric: true,
                sortValue: (r) => decimal(r.quantity),
                cell: (r) => <Private>{formatQuantity(r.quantity)}</Private>,
              },
              {
                key: 'price',
                header: t('importacao-opcsv-col-preco'),
                numeric: true,
                sortValue: (r) => decimal(r.price),
                cell: (r) =>
                  r.price && r.currency ? (
                    <Private>{formatUnitPrice(r.price, r.currency)}</Private>
                  ) : (
                    '—'
                  ),
              },
              {
                key: 'total',
                header: t('importacao-opcsv-col-valor'),
                numeric: true,
                sortValue: (r) => r.total,
                cell: (r) =>
                  r.total != null ? (
                    <Money cents={r.total} currency={r.currency ?? preview.base_currency} />
                  ) : (
                    '—'
                  ),
              },
              {
                key: 'fees',
                header: t('importacao-opcsv-col-taxa'),
                numeric: true,
                sortValue: (r) => r.fees,
                cell: (r) =>
                  r.fees ? (
                    <Money cents={r.fees} currency={r.currency ?? preview.base_currency} />
                  ) : (
                    '—'
                  ),
              },
            ]}
          />
          <Switch
            checked={cash}
            onChange={setCash}
            label={t('importacao-opcsv-caixa')}
            description={t('importacao-opcsv-caixa-dica')}
          />
        </div>
      ) : null}

      {step === 'done' && result ? (
        <div className="flex flex-col gap-3" role="status">
          <p className="text-[15px] text-fg">
            {t('importacao-opcsv-resultado', {
              n: result.counts.new,
              conta: account?.name ?? '',
            })}
          </p>
          <KeyValue
            items={[
              { label: t('b3-ativos-cadastrados'), value: result.counts.assets_created },
              { label: t('importacao-opcsv-situacao-repetida'), value: result.counts.duplicate },
              { label: t('importacao-opcsv-situacao-fora'), value: result.counts.left_out },
              { label: t('b3-desfazer-rotulo'), value: t('b3-desfazer-como') },
            ]}
          />
        </div>
      ) : null}

      <InlineError error={error} />
    </Dialog>
  );
}
