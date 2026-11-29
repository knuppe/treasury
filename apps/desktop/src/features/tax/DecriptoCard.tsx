/**
 * DeCripto in the month's tax data (`tax.decripto`): the crypto operations in accounts held
 * abroad or in the person's own wallet, which the person reports to the Receita Federal when
 * the month's total goes over the limit (IN RFB 2.291/2025; IN RFB 1.888/2019 before July
 * 2026). The card shows the total against the limit, the due date and the operations, copies
 * the table to paste elsewhere and keeps the mark of a filed month. From July 2026 the month
 * can also be saved as a file in the Receita's layout (`DecriptoFileDialog`). Nothing is sent:
 * the statement is typed or uploaded by the person in the Coleta Nacional system in e-CAC.
 */
import { useState } from 'react';

import { useDecriptoMonth, useSetDecriptoFiled } from '@/api/hooks/tax';
import type { DecriptoMonth } from '@/api/generated/DecriptoMonth';
import type { DecriptoOperation } from '@/api/generated/DecriptoOperation';
import type { TaxMonth } from '@/api/generated/TaxMonth';
import { Button, KeyValue, Money, Private, TechTable, toast } from '@/design/components';
import { cx } from '@/design/cx';
import { Notice } from '@/features/portfolio/components/States';
import { formatDecimal } from '@/features/portfolio/decimal';
import { InlineError, QueryState, SectionTitle } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';
import { formatDate, formatMonthLong } from '@/lib/format';

import { copyToClipboard } from './CopyValue';
import { CryptoCustodyPicker } from './CryptoCustodyPicker';
import { DecriptoFileDialog } from './DecriptoFileDialog';
import { copyText } from './transform';

/** Quantity as the statement takes it: up to ten decimal places. */
function quantity(text: string): string {
  return formatDecimal(text, { maxDecimals: 10 });
}

function assetOf(o: DecriptoOperation): string {
  return o.ticker ?? o.asset_name;
}

/** The table as tab-separated text, with a header, to paste into a spreadsheet. */
export function decriptoTable(d: DecriptoMonth): string {
  const header = [
    t('ir-data'),
    t('ir-decripto-col-tipo'),
    t('ir-decripto-col-conta'),
    t('ir-decripto-col-cripto'),
    t('ir-quantidade'),
    t('ir-decripto-col-recebido'),
    t('ir-decripto-col-valor'),
    t('ir-decripto-col-taxas'),
  ];
  const rows = d.operations.map((o) => [
    formatDate(o.date),
    o.kind_label,
    o.counterpart ? `${o.account} › ${o.counterpart}` : o.account,
    assetOf(o),
    quantity(o.quantity),
    o.received_quantity
      ? `${quantity(o.received_quantity)} ${o.received_ticker ?? o.received_asset_name ?? ''}`.trim()
      : '',
    o.missing_value ? '' : copyText(o.value),
    copyText(o.fees),
  ]);
  return [header, ...rows].map((r) => r.join('\t')).join('\n');
}

type Status = 'to_file' | 'filed' | 'exempt';

const STATUS_TONE: Record<Status, string> = {
  to_file: 'border-warning/60 text-warning',
  filed: 'border-positive/50 text-positive',
  exempt: 'border-line text-dim',
};

function statusOf(d: { required: boolean; filed_at: string | null }): Status {
  if (d.filed_at) return 'filed';
  return d.required ? 'to_file' : 'exempt';
}

const STATUS_LABEL: Record<Status, () => string> = {
  to_file: () => t('ir-decripto-selo-entregar'),
  filed: () => t('ir-decripto-selo-entregue'),
  exempt: () => t('ir-decripto-selo-dispensada'),
};

export function DecriptoCard({ month: m, memberId }: { month: TaxMonth; memberId: string | null }) {
  const query = useDecriptoMonth({ month: m.month, ...(memberId ? { member_id: memberId } : {}) });
  const setFiled = useSetDecriptoFiled();
  const [fileOpen, setFileOpen] = useState(false);
  const summary = m.decripto;
  if (!summary) return null;
  const d = query.data?.month === m.month ? query.data : null;
  const status = statusOf(d ?? summary);
  const mark = (filed: boolean) =>
    setFiled.mutate({ month: m.month, filed, ...(memberId ? { member_id: memberId } : {}) });
  const copy = (data: DecriptoMonth) =>
    void copyToClipboard(decriptoTable(data)).then((ok) =>
      toast(
        ok
          ? {
              tone: 'success',
              title: t('ir-decripto-tabela-copiada'),
              description: t('ir-decripto-tabela-copiada-texto', { n: data.operations.length }),
            }
          : {
              tone: 'error',
              title: t('componentes-nao-copiou'),
              description: t('ir-copiar-a-mao'),
            },
      ),
    );
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <SectionTitle>{t('ir-decripto-titulo')}</SectionTitle>
          <span
            className={cx(
              'label-caps inline-flex h-5 items-center rounded-control border px-1.5 whitespace-nowrap',
              STATUS_TONE[status],
            )}
          >
            {STATUS_LABEL[status]()}
          </span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {d && d.operations.length > 0 ? (
            <Button variant="ghost" size="sm" onClick={() => copy(d)}>
              {t('ir-decripto-copiar-tabela')}
            </Button>
          ) : null}
          {/* The Receita's layout is the DeCripto one: it only exists from July 2026. */}
          {summary.rule === 'in2291' && summary.operations > 0 ? (
            <Button variant="ghost" size="sm" onClick={() => setFileOpen(true)}>
              {t('ir-decripto-arquivo-botao')}
            </Button>
          ) : null}
          {status === 'filed' ? (
            <Button
              variant="ghost"
              size="sm"
              loading={setFiled.isPending}
              onClick={() => mark(false)}
            >
              {t('ir-decripto-desmarcar')}
            </Button>
          ) : status === 'to_file' ? (
            <Button
              variant="primary"
              size="sm"
              loading={setFiled.isPending}
              onClick={() => mark(true)}
            >
              {t('ir-decripto-marcar')}
            </Button>
          ) : null}
        </div>
      </div>
      <InlineError error={setFiled.error} />
      <div className="rounded-card border border-line p-3.5">
        <KeyValue
          layout="stacked"
          items={[
            { label: t('ir-decripto-total'), value: <Money cents={summary.total} /> },
            {
              label: t('ir-decripto-limite'),
              value: summary.rule ? (
                <span className="inline-flex flex-wrap items-baseline gap-2">
                  <Money cents={summary.limit} />
                  <span className="text-[12px] text-dim">
                    {summary.rule === 'in2291'
                      ? t('ir-decripto-regra-in2291')
                      : t('ir-decripto-regra-in1888')}
                  </span>
                </span>
              ) : (
                '—'
              ),
            },
            {
              label: t('ir-decripto-situacao'),
              value: !summary.rule
                ? t('ir-decripto-sem-regra')
                : summary.required
                  ? t('ir-decripto-obrigatoria')
                  : t('ir-decripto-dispensada'),
            },
            ...(summary.required
              ? [{ label: t('ir-decripto-prazo'), value: formatDate(summary.due_date) }]
              : []),
            ...((d ?? summary).filed_at
              ? [
                  {
                    label: t('ir-decripto-entregue-em'),
                    value: formatDate((d ?? summary).filed_at!),
                  },
                ]
              : []),
          ]}
        />
        {d?.incomplete ? (
          <Notice className="mt-3" title={t('ir-decripto-incompleta-titulo')}>
            {t('ir-decripto-incompleta')}
          </Notice>
        ) : null}
        {d && d.unconfirmed_accounts.length > 0 ? (
          <p className="mt-3 text-[12.5px] text-warning">
            {t('ir-decripto-confirmar-contas', { contas: d.unconfirmed_accounts.join(', ') })}
          </p>
        ) : null}
        <QueryState
          loading={query.isPending}
          error={query.error}
          onRetry={() => void query.refetch()}
          label={t('ir-decripto-carregando')}
        >
          {d ? (
            <div className="mt-3">
              <TechTable<DecriptoOperation>
                label={t('ir-decripto-de', { mes: formatMonthLong(m.month) })}
                prefsId="DeCripto do mês"
                dense
                rows={d.operations}
                getRowId={(o) => o.trade_id}
                columns={[
                  {
                    key: 'date',
                    header: t('ir-data'),
                    cell: (o) => <span className="num">{formatDate(o.date)}</span>,
                  },
                  { key: 'kind', header: t('ir-decripto-col-tipo'), cell: (o) => o.kind_label },
                  {
                    key: 'account',
                    header: t('ir-decripto-col-conta'),
                    cell: (o) => (
                      <span>
                        {o.account}
                        {o.counterpart ? (
                          <span className="text-dim"> › {o.counterpart}</span>
                        ) : null}
                      </span>
                    ),
                  },
                  {
                    key: 'asset',
                    header: t('ir-decripto-col-cripto'),
                    cell: (o) => (
                      <span>
                        {assetOf(o)}
                        {o.received_quantity ? (
                          <span className="text-dim">
                            {' '}
                            ›{' '}
                            <Private>
                              {quantity(o.received_quantity)}{' '}
                              {o.received_ticker ?? o.received_asset_name}
                            </Private>
                          </span>
                        ) : null}
                      </span>
                    ),
                  },
                  {
                    key: 'quantity',
                    header: t('ir-quantidade'),
                    numeric: true,
                    cell: (o) => <Private>{quantity(o.quantity)}</Private>,
                  },
                  {
                    key: 'value',
                    header: t('ir-decripto-col-valor'),
                    numeric: true,
                    cell: (o) =>
                      o.missing_value ? (
                        <span className="text-warning">{t('ir-decripto-sem-valor')}</span>
                      ) : (
                        <Money cents={o.value} />
                      ),
                  },
                  {
                    key: 'fees',
                    header: t('ir-decripto-col-taxas'),
                    numeric: true,
                    cell: (o) =>
                      o.fees === 0 ? <span className="text-dim">—</span> : <Money cents={o.fees} />,
                  },
                ]}
              />
            </div>
          ) : null}
        </QueryState>
        <p className="mt-3 text-[12px] text-dim">{t('ir-decripto-nota')}</p>
        {!m.crypto ? (
          <div className="mt-3 border-t border-line pt-3">
            <CryptoCustodyPicker />
          </div>
        ) : null}
      </div>
      {fileOpen ? (
        <DecriptoFileDialog
          month={m.month}
          memberId={memberId}
          onClose={() => setFileOpen(false)}
        />
      ) : null}
    </div>
  );
}
