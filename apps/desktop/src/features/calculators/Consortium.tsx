/**
 * Consórcio × invest × finance (docs/calculators.md, Brazil only): the numbers of a proposal
 * against investing the same installment and against a loan. The account lives in the core
 * (`debt.consortium_simulate`), so this screen and the agent's tool give the same answer.
 *
 * A quick simulation asks for three things: the kind of asset, its price and what the person has
 * saved (plus the rent, for a home). Everything else starts from the official averages and the
 * vault's indices, which the core fills in and names; the screen lists those assumptions with
 * their source and date, and every one of them can be replaced under "Ajustar os números". The
 * result shows numbers side by side and marks which path costs least and which costs most with
 * the numbers given (green and red, always with a label); it never recommends a product.
 */
import { keepPreviousData } from '@tanstack/react-query';
import { useDeferredValue, useMemo, useState, type ReactNode } from 'react';

import type { ConsortiumArgs } from '@/api/generated/ConsortiumArgs';
import type { ConsortiumAssumptions } from '@/api/generated/ConsortiumAssumptions';
import type { ConsortiumBidMode } from '@/api/generated/ConsortiumBidMode';
import type { ConsortiumBreakeven } from '@/api/generated/ConsortiumBreakeven';
import type { ConsortiumFinanceSystem } from '@/api/generated/ConsortiumFinanceSystem';
import type { ConsortiumPath } from '@/api/generated/ConsortiumPath';
import type { ConsortiumReference } from '@/api/generated/ConsortiumReference';
import type { ConsortiumSegment } from '@/api/generated/ConsortiumSegment';
import type { ConsortiumSimulation } from '@/api/generated/ConsortiumSimulation';
import type { ConsortiumTax } from '@/api/generated/ConsortiumTax';
import type { RateAssumption } from '@/api/generated/RateAssumption';
import type { RateReferences } from '@/api/generated/RateReferences';
import { useCore } from '@/api/hooks/coreQuery';
import { cx } from '@/design/cx';
import { ConsortiumChart } from '@/charts/ConsortiumChart';
import { CONSORTIUM_GRID, consortiumCurveIsFlat } from '@/charts/consortiumOption';
import { Field, KeyValue, Money, MoneyInput, MoreOptions, useFold } from '@/design/components';
import { InlineError } from '@/features/transactions/ui/controls';
import { slot, withSlots } from '@/features/transactions/ui/slots';
import { t } from '@/i18n';
import { formatDate, formatMoney, formatMonthShort, formatPercent } from '@/lib/format';

import { Segmented } from '../portfolio/components/Segmented';
import { Layout } from './Calculators';
import { MoneyField, NumberField, UseReference, pctLabel, useMinor } from './shared';

const SEGMENTS: readonly ConsortiumSegment[] = ['real_estate', 'car', 'motorcycle', 'other'];

const SEGMENT_LABEL = {
  real_estate: 'consorcio-tipo-imovel',
  car: 'consorcio-tipo-carro',
  motorcycle: 'consorcio-tipo-moto',
  other: 'consorcio-tipo-outro',
} as const;

/**
 * Round example numbers per kind of asset: the price the fields start with, and what stands in
 * for the official averages until the first answer arrives.
 */
const EXAMPLE: Record<
  ConsortiumSegment,
  { price: number; months: number; fee: number; finRate: number; finMonths: number }
> = {
  real_estate: { price: 200_000, months: 200, fee: 20, finRate: 11, finMonths: 360 },
  car: { price: 80_000, months: 80, fee: 15, finRate: 25, finMonths: 48 },
  motorcycle: { price: 20_000, months: 60, fee: 20, finRate: 25, finMonths: 36 },
  other: { price: 50_000, months: 100, fee: 18, finRate: 0, finMonths: 48 },
};

const frac = (percent: number) => percent / 100;
const toPercent = (rate: number) => Math.round(rate * 10000) / 100;

const useConsortiumReference = () =>
  useCore<ConsortiumReference>('debt', 'consortium_reference', undefined, {
    staleTime: Infinity,
  });

/** Read-only account; keeps the previous result on screen while the new one arrives. */
const useConsortiumSimulation = (args: ConsortiumArgs) =>
  useCore<ConsortiumSimulation>('debt', 'consortium_simulate', args, {
    placeholderData: keepPreviousData,
    retry: false,
  });

/** A chip that fills a field with a suggested value; the full value and its date in the title. */
function UseValue({ label, title, onUse }: { label: string; title: string; onUse: () => void }) {
  return (
    <button
      type="button"
      className="chip !h-6 !px-2 !text-[11.5px]"
      aria-pressed={false}
      title={title}
      onClick={onUse}
    >
      {label}
    </button>
  );
}

function Chips({ children }: { children: ReactNode }) {
  return <span className="flex flex-wrap gap-1.5">{children}</span>;
}

function Group({ title, hint }: { title: string; hint?: string }) {
  return (
    <div className="col-span-full mt-1 flex flex-col gap-0.5 border-t border-line pt-3">
      <h4 className="label-caps">{title}</h4>
      {hint ? <p className="text-[12px] text-dim">{hint}</p> : null}
    </div>
  );
}

function Choice<T extends string>({
  label,
  value,
  onChange,
  options,
}: {
  label: string;
  value: T;
  onChange: (v: T) => void;
  options: readonly { value: T; label: string }[];
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <span className="label-caps">{label}</span>
      <Segmented<T> label={label} value={value} onChange={onChange} options={options} />
    </div>
  );
}

/** "Mês 43", "Hoje" or "Não alcança". */
function acquired(p: ConsortiumPath): string {
  if (p.acquired_month == null) return t('consorcio-bem-nunca');
  return p.acquired_month === 0
    ? t('consorcio-bem-hoje')
    : t('consorcio-bem-mes', { mes: p.acquired_month });
}

const monthOf = (date: string | null) => (date ? formatMonthShort(date.slice(0, 7)) : '');

/**
 * The assumptions behind the answer, each with where it came from: what lets a quick simulation
 * ask for so little without hiding what it took for granted.
 */
function Premises({
  assumptions: a,
  waiting,
  currency,
}: {
  assumptions: ConsortiumAssumptions;
  waiting: number;
  currency: string;
}) {
  const from = (r: RateAssumption, vault: 'cdi' | 'index'): string => {
    switch (r.source) {
      case 'user':
        return t('consorcio-fonte-voce');
      case 'reference':
        return t('consorcio-fonte-media', { data: monthOf(r.date) });
      case 'vault':
        return vault === 'index'
          ? t('consorcio-fonte-indice', {
              nome: (a.index_series ?? '').toUpperCase(),
              data: monthOf(r.date),
            })
          : t('consorcio-fonte-cdi', { data: r.date ? formatDate(r.date) : '' });
      case 'vault_average':
        return t('consorcio-fonte-cdi-media', { data: r.date ? formatDate(r.date) : '' });
      default:
        return t('consorcio-fonte-padrao');
    }
  };
  const yearly = (r: RateAssumption) => t('consorcio-premissa-ao-ano', { taxa: pctLabel(r.value) });
  const rows: { label: string; value: string; source: string }[] = [
    {
      label: t('consorcio-premissa-prazo'),
      value: t('consorcio-premissa-prazo-valor', { meses: Math.round(a.months.value) }),
      source: from(a.months, 'cdi'),
    },
    {
      label: t('consorcio-premissa-taxa'),
      value: t('consorcio-premissa-taxa-valor', { taxa: pctLabel(a.admin_fee.value) }),
      source: from(a.admin_fee, 'cdi'),
    },
    {
      label: t('consorcio-premissa-rendimento'),
      value: yearly(a.invest_rate),
      source: from(a.invest_rate, 'cdi'),
    },
    {
      label: t('consorcio-premissa-indice'),
      value: yearly(a.index_rate),
      source: from(a.index_rate, 'index'),
    },
  ];
  if (a.fin_rate) {
    rows.push({
      label: t('consorcio-premissa-financiamento'),
      value: t('consorcio-premissa-financiamento-valor', {
        taxa: pctLabel(a.fin_rate.value),
        meses: a.fin_months ?? 0,
      }),
      source: from(a.fin_rate, 'cdi'),
    });
  }
  if (waiting > 0) {
    rows.push({
      label: t('consorcio-premissa-espera'),
      value: t('consorcio-premissa-espera-valor', { valor: formatMoney(waiting, currency) }),
      source: t('consorcio-fonte-voce'),
    });
  }
  return (
    <section
      aria-label={t('consorcio-premissas')}
      className="col-span-full flex flex-col gap-2 rounded-md border border-line px-3 py-2.5"
    >
      <h4 className="label-caps">{t('consorcio-premissas')}</h4>
      <dl className="flex flex-col gap-2">
        {rows.map((r) => (
          <div key={r.label} className="grid grid-cols-[minmax(0,1fr)_auto] items-baseline gap-x-4">
            <dt className="text-[12.5px] text-fg">{r.label}</dt>
            <dd className="num row-span-2 text-right text-[12.5px] text-fg">{r.value}</dd>
            <dd className="text-[11.5px] text-dim">{r.source}</dd>
          </div>
        ))}
      </dl>
      <p className="text-[12px] text-dim">{t('consorcio-premissas-dica')}</p>
    </section>
  );
}

export type Standing = 'best' | 'worst' | 'neutral';

/**
 * Where each path stands by its cost in today's money: the lowest is the best and the highest
 * the worst. A tie (less than one real apart) marks nobody.
 */
export function standings(costs: readonly number[]): Standing[] {
  const same = (a: number, b: number) => Math.abs(a - b) < 100;
  const min = Math.min(...costs);
  const max = Math.max(...costs);
  if (costs.length < 2 || same(min, max)) return costs.map(() => 'neutral');
  const alone = (v: number) => costs.filter((c) => same(c, v)).length === 1;
  return costs.map((c) =>
    same(c, min) && alone(min) ? 'best' : same(c, max) && alone(max) ? 'worst' : 'neutral',
  );
}

/** Green for the best, red for the worst, the usual colour for the rest. */
const STANDING_TEXT: Record<Standing, string> = {
  best: 'text-positive',
  worst: 'text-negative',
  neutral: 'text-fg',
};

function PathCard({
  title,
  path,
  standing,
}: {
  title: string;
  path: ConsortiumPath;
  standing: Standing;
}) {
  return (
    <section aria-label={title} className="flex min-w-0 flex-col gap-1">
      <h4 className="label-caps">{title}</h4>
      <p className={cx('num text-[22px] leading-tight', STANDING_TEXT[standing])}>
        <Money cents={path.cost_today} />
      </p>
      <p className="text-[12px] text-dim">{t('consorcio-custo-hoje')}</p>
      {/* Never colour alone: the label says it to whoever does not tell green from red. */}
      {standing === 'neutral' ? null : (
        <p className={cx('label-caps', STANDING_TEXT[standing])}>
          {t(standing === 'best' ? 'consorcio-menor-custo' : 'consorcio-maior-custo')}
        </p>
      )}
    </section>
  );
}

interface PathColumn {
  title: string;
  path: ConsortiumPath;
  standing: Standing;
}

/** The three paths side by side, one line per number. */
function PathTable({
  columns,
  sim,
}: {
  columns: readonly PathColumn[];
  sim: ConsortiumSimulation;
}) {
  const money = (cents: number) => <Money cents={cents} />;
  const rows: { label: string; cell: (p: ConsortiumPath, i: number) => ReactNode }[] = [
    { label: t('consorcio-tenho-o-bem'), cell: (p) => acquired(p) },
    { label: t('consorcio-preco-na-compra'), cell: (p) => money(p.price_at_purchase) },
    {
      label: t('consorcio-primeira-parcela'),
      cell: (p) => (p.payments > 0 ? money(p.first_installment) : '—'),
    },
    {
      label: t('consorcio-ultima-parcela'),
      cell: (p) => (p.payments > 0 ? money(p.last_installment) : '—'),
    },
    { label: t('consorcio-parcelas'), cell: (p) => (p.payments > 0 ? p.payments : '—') },
    { label: t('consorcio-total-pago'), cell: (p) => money(p.total_paid) },
  ];
  if (columns.some((c) => c.path.waiting_cost > 0)) {
    rows.push({
      label: t('consorcio-custo-espera'),
      cell: (p) => (p.waiting_cost > 0 ? money(p.waiting_cost) : '—'),
    });
  }
  // Bid lines only make sense in the consórcio column (the first one).
  if (sim.bid_paid > 0) {
    rows.push({
      label: t('consorcio-lance-pago'),
      cell: (_, i) => (i === 0 ? money(sim.bid_paid) : '—'),
    });
  }
  if (sim.own_top_up > 0) {
    rows.push(
      {
        label: t('consorcio-credito-recebido'),
        cell: (_, i) => (i === 0 ? money(sim.credit_received) : '—'),
      },
      {
        label: t('consorcio-completa'),
        cell: (_, i) => (i === 0 ? money(sim.own_top_up) : '—'),
      },
    );
  }
  return (
    <div className="overflow-x-auto">
      <table className="w-full min-w-[480px] border-collapse text-[12px]">
        <caption className="sr-only">{t('consorcio-tabela')}</caption>
        <thead>
          <tr>
            <td />
            {columns.map((c) => (
              <th
                key={c.title}
                scope="col"
                className={cx(
                  'label-caps py-1.5 pl-4 text-right',
                  c.standing !== 'neutral' && STANDING_TEXT[c.standing],
                )}
              >
                {c.title}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.label} className="border-t border-line">
              <th scope="row" className="label-caps py-1.5 text-left font-normal">
                {r.label}
              </th>
              {columns.map((c, i) => (
                <td key={c.title} className="num py-1.5 pl-4 text-right text-fg">
                  {r.cell(c.path, i)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const BREAKEVEN = {
  investir: {
    none: 'consorcio-virada-investir-nenhum',
    all: 'consorcio-virada-investir-todos',
    until: 'consorcio-virada-investir-ate',
    between: 'consorcio-virada-investir-entre',
  },
  financiar: {
    none: 'consorcio-virada-financiar-nenhum',
    all: 'consorcio-virada-financiar-todos',
    until: 'consorcio-virada-financiar-ate',
    between: 'consorcio-virada-financiar-entre',
  },
} as const;

/** The sentence of the break-even against one alternative. */
function breakevenText(
  b: ConsortiumBreakeven,
  months: number,
  other: keyof typeof BREAKEVEN,
): string {
  const keys = BREAKEVEN[other];
  if (b.months === 0) return t(keys.none);
  if (b.months >= months) return t(keys.all);
  if (b.first_month === 1) return t(keys.until, { mes: b.last_month ?? 0 });
  return t(keys.between, { de: b.first_month ?? 0, ate: b.last_month ?? 0 });
}

const signedPct = (rate: number) => formatPercent(Math.abs(rate), { decimals: 2 });

/** Half of the slider's handle: its centre runs from the first to the last month of the axis. */
const HANDLE_HALF = 12;
const SLIDER_INSET = {
  marginLeft: CONSORTIUM_GRID.left - HANDLE_HALF,
  marginRight: CONSORTIUM_GRID.right - HANDLE_HALF,
  width: 'auto',
} as const;

function Results({
  sim,
  currency,
  month,
  onMonth,
  indexName,
}: {
  sim: ConsortiumSimulation;
  currency: string;
  month: number;
  onMonth: (m: number) => void;
  indexName: string;
}) {
  const n = Math.round(sim.assumptions.months.value);
  // The mark and the sentence under the chart follow the slider at once: the curve already has
  // every month, so they do not wait for the simulation of the month just picked.
  const marked = Math.min(Math.max(1, month), n);
  const chart = useMemo(
    () => ({
      months: sim.curve.map((p) => p.month),
      vsInvest: sim.curve.map((p) => p.vs_invest),
      vsFinance: sim.curve.map((p) => p.vs_finance),
      drawOdds: sim.curve.map((p) => p.draw_odds),
      chosen: marked,
      currency,
    }),
    [sim, currency, marked],
  );
  const flat = consortiumCurveIsFlat(chart);
  const hasBid = sim.bid_paid > 0 || sim.own_top_up > 0;
  const at = sim.curve.find((p) => p.month === marked);
  const diff = (cents: number) =>
    cents > 0
      ? t('consorcio-mes-menos', { valor: formatMoney(cents, currency) })
      : cents < 0
        ? t('consorcio-mes-mais', { valor: formatMoney(-cents, currency) })
        : t('consorcio-mes-igual');
  const odds = (b: ConsortiumBreakeven | null) =>
    b?.draw_odds != null && b.months < n
      ? t('consorcio-chance', {
          mes: b.last_month ?? 0,
          chance: formatPercent(b.draw_odds, { decimals: 0 }),
        })
      : null;
  // The paths in the order of the cards, each with its place by cost in today's money.
  const paths = [
    {
      path: sim.consortium,
      column: t('consorcio-coluna-consorcio'),
      name: t('consorcio-nome-consorcio'),
    },
    {
      path: sim.invest,
      column: t('consorcio-coluna-investir'),
      name: t('consorcio-nome-investir'),
    },
    ...(sim.finance
      ? [
          {
            path: sim.finance,
            column: t('consorcio-coluna-financiar'),
            name: t('consorcio-nome-financiar'),
          },
        ]
      : []),
  ];
  const [atConsortium = 'neutral', atInvest = 'neutral', atFinance = 'neutral'] = standings(
    paths.map((p) => p.path.cost_today),
  );
  const place = [atConsortium, atInvest, atFinance];
  const columns: PathColumn[] = paths.map((p, i) => ({
    title: p.column,
    path: p.path,
    standing: place[i] ?? 'neutral',
  }));
  const byCost = [...paths].sort((a, b) => a.path.cost_today - b.path.cost_today);
  const best = atConsortium === 'best' || atInvest === 'best' || atFinance === 'best';
  const e = sim.equivalent;
  const x = sim.exit;
  // The chart and the two extremes are for whoever wants to dig: one click away at the basic level.
  const details = useFold({ label: t('consorcio-detalhes'), minLevel: 'intermediario' });
  return (
    <>
      {best && byCost[0] && byCost[1] ? (
        // The answer first: which path costs least with these numbers, and by how much.
        <p className="text-[13.5px] text-fg" role="status">
          {withSlots(
            t('consorcio-veredito', {
              mes: sim.contemplation_month,
              melhor: slot(0),
              valor: slot(1),
              segundo: byCost[1].name,
            }),
            [
              <strong key="b" className="font-medium text-positive">
                {byCost[0].name}
              </strong>,
              <Money key="v" cents={byCost[1].path.cost_today - byCost[0].path.cost_today} />,
            ],
          )}
        </p>
      ) : null}
      <div className="@container">
        <div className="grid gap-5 @min-[620px]:grid-cols-3">
          <PathCard
            title={t('consorcio-caminho-consorcio', { mes: sim.contemplation_month })}
            path={sim.consortium}
            standing={atConsortium}
          />
          <PathCard title={t('consorcio-caminho-investir')} path={sim.invest} standing={atInvest} />
          {sim.finance ? (
            <PathCard
              title={t('consorcio-caminho-financiar')}
              path={sim.finance}
              standing={atFinance}
            />
          ) : null}
        </div>
      </div>
      <PathTable columns={columns} sim={sim} />
      <p className="text-[12px] text-dim">
        {t('consorcio-como', { taxa: pctLabel(sim.assumptions.discount_rate) })}
      </p>

      <section aria-label={t('consorcio-virada-titulo')} className="flex flex-col gap-1.5">
        <h4 className="label-caps">{t('consorcio-virada-titulo')}</h4>
        <p className="text-[13px] text-fg" role="status">
          {breakevenText(sim.vs_invest, n, 'investir')}
        </p>
        {odds(sim.vs_invest) ? (
          <p className="text-[12.5px] text-dim">{odds(sim.vs_invest)}</p>
        ) : null}
        {sim.vs_finance ? (
          <>
            <p className="text-[13px] text-fg" role="status">
              {breakevenText(sim.vs_finance, n, 'financiar')}
            </p>
            {odds(sim.vs_finance) ? (
              <p className="text-[12.5px] text-dim">{odds(sim.vs_finance)}</p>
            ) : null}
          </>
        ) : null}
      </section>

      <section aria-label={t('consorcio-corrida-titulo')} className="flex flex-col gap-1.5">
        <h4 className="label-caps">{t('consorcio-corrida-titulo')}</h4>
        <p className="text-[13px] text-fg">
          {sim.race.purchase_month == null
            ? withSlots(t('consorcio-corrida-nao', { saldo: slot(0), carta: slot(1), prazo: n }), [
                <Money key="s" cents={sim.race.balance_at_term} />,
                <Money key="c" cents={sim.race.credit_at_term} />,
              ])
            : sim.race.purchase_month === 0
              ? t('consorcio-corrida-hoje')
              : t('consorcio-corrida-mes', {
                  mes: sim.race.purchase_month,
                  prazo: n,
                  chance: formatPercent(sim.race.draw_odds_before, { decimals: 0 }),
                })}
        </p>
      </section>

      {details.toggle}
      {details.hidden ? null : (
        <>
          <section aria-label={t('consorcio-grafico-titulo')} className="flex flex-col gap-2">
            <h4 className="label-caps">{t('consorcio-grafico-titulo')}</h4>
            {flat ? (
              // Level lines say nothing: the sentence does, and tells what gives the chart a shape.
              <p className="text-[12.5px] text-fg" role="note">
                {t('consorcio-grafico-reto')} {t('consorcio-grafico-reto-dica')}
              </p>
            ) : (
              <>
                <p className="text-[12px] text-dim">{t('consorcio-grafico-leitura')}</p>
                <ConsortiumChart input={chart} ariaLabel={t('consorcio-grafico-titulo')} />
                {hasBid ? (
                  <p className="text-[12px] text-dim">{t('consorcio-grafico-degraus')}</p>
                ) : null}
              </>
            )}
            <label className="flex flex-col gap-1.5 text-[12.5px] text-dim">
              <span>{t('consorcio-mes-escolhido', { mes: marked, total: n })}</span>
              <input
                type="range"
                min={1}
                max={n}
                step={1}
                value={marked}
                onChange={(ev) => onMonth(Number(ev.target.value))}
                className="w-full accent-[var(--accent)]"
                // Under the plot area, so the handle sits under the mark it moves.
                style={flat ? undefined : SLIDER_INSET}
              />
            </label>
            {at ? (
              <p className="text-[12.5px] text-fg">
                {t('consorcio-mes-resumo', {
                  mes: at.month,
                  investir: diff(at.vs_invest),
                  chance: formatPercent(at.draw_odds, { decimals: 0 }),
                })}
                {at.vs_finance != null
                  ? ` ${t('consorcio-mes-resumo-financiar', { financiar: diff(at.vs_finance) })}`
                  : ''}
              </p>
            ) : null}
          </section>

          {e ? (
            <section
              aria-label={t('consorcio-equivalente-titulo')}
              className="flex flex-col gap-1.5"
            >
              <h4 className="label-caps">{t('consorcio-equivalente-titulo')}</h4>
              <p className="text-[13px] text-fg">
                {t(
                  e.borrow_first_month >= 0
                    ? 'consorcio-equivalente-primeiro'
                    : 'consorcio-equivalente-primeiro-abaixo',
                  { indice: indexName, taxa: signedPct(e.borrow_first_month) },
                )}
              </p>
              <p className="text-[13px] text-fg">
                {t(
                  e.save_last_month < 0
                    ? 'consorcio-equivalente-ultimo'
                    : 'consorcio-equivalente-ultimo-acima',
                  { indice: indexName, taxa: signedPct(e.save_last_month) },
                )}
              </p>
              <p className="text-[12px] text-dim">{t('consorcio-equivalente-nota')}</p>
            </section>
          ) : null}
        </>
      )}

      {x ? (
        <section aria-label={t('consorcio-saida-titulo')} className="flex flex-col gap-2">
          <h4 className="label-caps">{t('consorcio-saida-titulo-mes', { mes: x.month })}</h4>
          <KeyValue
            layout="stacked"
            items={[
              {
                label: t('consorcio-saida-pago'),
                value: withSlots(
                  t('consorcio-saida-pct', {
                    valor: slot(0),
                    pct: formatPercent(x.paid_pct, { decimals: 2 }),
                  }),
                  [<Money key="v" cents={x.paid} />],
                ),
              },
              {
                label: t('consorcio-saida-taxas'),
                value: t('consorcio-saida-da-carta', {
                  pct: formatPercent(x.fees_pct, { decimals: 2 }),
                }),
              },
              {
                label: t('consorcio-saida-volta'),
                value: withSlots(
                  t('consorcio-saida-pct', {
                    valor: slot(0),
                    pct: formatPercent(x.refund_pct, { decimals: 2 }),
                  }),
                  [<Money key="v" cents={x.refund_now} />],
                ),
              },
            ]}
          />
          <p className="text-[12px] text-dim">
            {withSlots(t('consorcio-saida-quando', { mes: x.latest_month, fim: slot(0) }), [
              <Money key="v" cents={x.refund_at_end} />,
            ])}
          </p>
        </section>
      ) : null}

      <section aria-label={t('consorcio-avisos-titulo')} className="flex flex-col gap-1.5">
        <h4 className="label-caps">{t('consorcio-avisos-titulo')}</h4>
        <ul className="flex list-disc flex-col gap-1 pl-4 text-[12px] text-dim">
          {sim.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      </section>
    </>
  );
}

export function ConsortiumCalculator({ refs }: { refs: RateReferences | undefined }) {
  const { currency, toMinor, toUnits } = useMinor();
  const reference = useConsortiumReference().data;

  const [segment, setSegment] = useState<ConsortiumSegment>('real_estate');
  const [price, setPrice] = useState(EXAMPLE.real_estate.price);
  const [savings, setSavings] = useState(40_000);
  const [waiting, setWaiting] = useState(0);
  // What the core fills in when the person says nothing (`null`): the official averages and the
  // vault's indices. A number here is the person's own, from the proposal in hand.
  const [months, setMonthsRaw] = useState<number | null>(null);
  const [fee, setFee] = useState<number | null>(null);
  const [investRate, setInvestRate] = useState<number | null>(null);
  const [indexRate, setIndexRate] = useState<number | null>(null);
  const [indexName, setIndexName] = useState<string | null>(null);
  const [finRate, setFinRate] = useState<number | null>(null);
  const [finMonths, setFinMonths] = useState<number | null>(null);
  // The rest of the contract and of the comparison.
  const [reserve, setReserve] = useState(0);
  const [insurance, setInsurance] = useState(0);
  const [upfront, setUpfront] = useState(0);
  const [freeBid, setFreeBid] = useState(0);
  const [embeddedBid, setEmbeddedBid] = useState(0);
  const [bidMode, setBidMode] = useState<ConsortiumBidMode>('reduce_term');
  const [quotas, setQuotas] = useState(0);
  const [draws, setDraws] = useState(0);
  const [bids, setBids] = useState(0);
  const [finSystem, setFinSystem] = useState<ConsortiumFinanceSystem>('sac');
  const [down, setDown] = useState<number | null>(null);
  const [tax, setTax] = useState<ConsortiumTax>('regressive');
  const [horizon, setHorizon] = useState(30);
  const [exitMonth, setExitMonth] = useState(0);
  const [exitPenalty, setExitPenalty] = useState(0);
  const [picked, setPicked] = useState<number | null>(null);

  // Another term: the month chosen on the chart may no longer exist.
  const setMonths = (v: number | null) => {
    setMonthsRaw(v);
    setPicked(null);
  };

  const changeSegment = (s: ConsortiumSegment) => {
    setSegment(s);
    setPrice(EXAMPLE[s].price);
    setSavings(EXAMPLE[s].price * 0.2);
    // Each kind of asset has its own averages and its own index.
    setMonths(null);
    setFee(null);
    setIndexRate(null);
    setIndexName(null);
    setFinRate(null);
    setFinMonths(null);
    setWaiting(0);
    setExitMonth(0);
  };

  const args = useMemo<ConsortiumArgs>(
    () => ({
      segment,
      price: toMinor(price),
      savings: toMinor(savings),
      ...(months != null ? { months: Math.round(months) } : {}),
      ...(fee != null ? { admin_fee: frac(fee) } : {}),
      ...(investRate != null ? { invest_rate: frac(investRate) } : {}),
      ...(indexRate != null ? { index_rate: frac(indexRate) } : {}),
      // No rate, no financing to compare with: zero is "none", never "free money".
      ...(finRate ? { fin_rate: frac(finRate) } : {}),
      ...(finMonths != null ? { fin_months: Math.round(finMonths) } : {}),
      reserve_fund: frac(reserve),
      insurance_monthly: frac(insurance),
      upfront_fee: frac(upfront),
      tax,
      ...(picked != null ? { contemplation_month: picked } : {}),
      free_bid: frac(freeBid),
      embedded_bid: frac(embeddedBid),
      bid_mode: bidMode,
      ...(quotas > 0 && draws > 0
        ? { active_quotas: Math.round(quotas), draws_per_month: draws, bids_per_month: bids }
        : {}),
      fin_system: finSystem,
      ...(down != null ? { fin_down: toMinor(down) } : {}),
      waiting_cost_monthly: toMinor(waiting),
      horizon_months: Math.max(1, Math.round(horizon * 12)),
      ...(exitMonth >= 1 ? { exit_month: Math.round(exitMonth) } : {}),
      exit_penalty: frac(exitPenalty),
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [
      segment,
      price,
      savings,
      months,
      fee,
      investRate,
      indexRate,
      finRate,
      finMonths,
      reserve,
      insurance,
      upfront,
      tax,
      picked,
      freeBid,
      embeddedBid,
      bidMode,
      quotas,
      draws,
      bids,
      finSystem,
      down,
      waiting,
      horizon,
      exitMonth,
      exitPenalty,
      currency,
    ],
  );
  const sim = useConsortiumSimulation(useDeferredValue(args));
  // A number typed halfway (an empty term) is an error for a moment: the last good answer stays
  // on screen under the message instead of the whole panel blinking away.
  const [last, setLast] = useState<ConsortiumSimulation | null>(null);
  if (sim.data && sim.data !== last) setLast(sim.data);
  const data = sim.data ?? last;

  // What each field shows while the person has typed nothing: the number the account is using.
  const used = data?.assumptions;
  // The return the account picks by itself, kept for the way back once the person types one.
  const [ownReturn, setOwnReturn] = useState<RateAssumption | null>(null);
  const own = used && used.invest_rate.source !== 'user' ? used.invest_rate : null;
  if (
    own &&
    (own.value !== ownReturn?.value ||
      own.source !== ownReturn.source ||
      own.date !== ownReturn.date)
  )
    setOwnReturn(own);
  const example = EXAMPLE[segment];
  const shown = {
    months: months ?? used?.months.value ?? example.months,
    fee: fee ?? toPercent(used?.admin_fee.value ?? frac(example.fee)),
    investRate: investRate ?? toPercent(used?.invest_rate.value ?? 0.1),
    indexRate: indexRate ?? toPercent(used?.index_rate.value ?? 0.05),
    finRate: finRate ?? toPercent(used?.fin_rate?.value ?? frac(example.finRate)),
    finMonths: finMonths ?? used?.fin_months ?? example.finMonths,
  };
  const month = picked ?? data?.contemplation_month ?? Math.ceil(shown.months / 2);

  const avg = reference?.segments.find((s) => s.segment === segment);
  const avgDate = reference ? formatMonthShort(reference.date.slice(0, 7)) : '';
  const finDate = reference ? formatMonthShort(reference.financing_date.slice(0, 7)) : '';
  const average = t('consorcio-usar-media');
  const indexLabel = (id: string, window: number) =>
    t(window === 12 ? 'consorcio-indice-12m' : 'consorcio-indice-10a', { nome: id.toUpperCase() });
  const home = segment === 'real_estate';
  const rent = (
    <MoneyField
      label={t(home ? 'consorcio-aluguel' : 'consorcio-espera')}
      value={waiting}
      onChange={setWaiting}
      hint={
        <span className="flex flex-col gap-1.5">
          {home ? <span>{t('consorcio-aluguel-dica')}</span> : null}
          {reference?.family_rent != null ? (
            <Chips>
              <UseValue
                label={t('consorcio-espera-usar')}
                title={t('consorcio-espera-usar-dica', {
                  valor: formatMoney(reference.family_rent, currency),
                })}
                onUse={() => setWaiting(toUnits(reference.family_rent ?? 0))}
              />
            </Chips>
          ) : null}
        </span>
      }
    />
  );
  // Nothing the person filled in stays out of sight.
  const adjusted =
    months != null ||
    fee != null ||
    investRate != null ||
    indexRate != null ||
    finRate != null ||
    finMonths != null ||
    reserve > 0 ||
    insurance > 0 ||
    upfront > 0 ||
    freeBid > 0 ||
    embeddedBid > 0 ||
    quotas > 0 ||
    (!home && waiting > 0) ||
    exitMonth > 0 ||
    down != null;

  return (
    <Layout
      inputs={
        <>
          <div className="col-span-full flex flex-col gap-1.5">
            <span className="label-caps">{t('consorcio-tipo')}</span>
            <Segmented<ConsortiumSegment>
              label={t('consorcio-tipo')}
              value={segment}
              onChange={changeSegment}
              options={SEGMENTS.map((s) => ({ value: s, label: t(SEGMENT_LABEL[s]) }))}
            />
          </div>
          <MoneyField
            label={t('consorcio-valor')}
            value={price}
            onChange={setPrice}
            hint={t('consorcio-valor-dica')}
          />
          <MoneyField
            label={t('consorcio-guardado')}
            value={savings}
            onChange={setSavings}
            hint={t('consorcio-guardado-dica')}
          />
          {home ? rent : null}
          {used ? (
            <Premises assumptions={used} waiting={toMinor(waiting)} currency={currency} />
          ) : null}
          <MoreOptions
            always
            label={t('consorcio-ajustar')}
            className="col-span-full"
            defaultOpen={adjusted}
          >
            <Group title={t('consorcio-grupo-contrato')} />
            <NumberField
              label={t('consorcio-prazo')}
              value={shown.months}
              onChange={setMonths}
              maxDecimals={0}
              hint={
                months != null && avg ? (
                  <Chips>
                    <UseValue
                      label={average}
                      title={t('consorcio-media-prazo', { meses: avg.months, data: avgDate })}
                      onUse={() => setMonths(null)}
                    />
                  </Chips>
                ) : undefined
              }
            />
            <NumberField
              label={t('consorcio-taxa-adm')}
              value={shown.fee}
              onChange={setFee}
              hint={
                <span className="flex flex-col gap-1.5">
                  <span>{t('consorcio-taxa-adm-dica')}</span>
                  {fee != null && avg ? (
                    <Chips>
                      <UseValue
                        label={average}
                        title={t('consorcio-media-taxa', {
                          taxa: pctLabel(avg.admin_fee),
                          data: avgDate,
                        })}
                        onUse={() => setFee(null)}
                      />
                    </Chips>
                  ) : null}
                </span>
              }
            />
            <NumberField
              label={t('consorcio-reserva')}
              value={reserve}
              onChange={setReserve}
              hint={t('consorcio-reserva-dica')}
            />
            <NumberField
              label={t('consorcio-seguro')}
              value={insurance}
              onChange={setInsurance}
              maxDecimals={4}
              hint={t('consorcio-seguro-dica')}
            />
            <NumberField
              label={t('consorcio-antecipacao')}
              value={upfront}
              onChange={setUpfront}
              hint={t('consorcio-antecipacao-dica')}
            />
            <NumberField
              label={t('consorcio-indice')}
              value={shown.indexRate}
              onChange={(v) => {
                setIndexRate(v);
                setIndexName(null);
              }}
              hint={
                <span className="flex flex-col gap-1.5">
                  <span>{t('consorcio-indice-dica')}</span>
                  {reference && reference.indexes.length > 0 ? (
                    <Chips>
                      {reference.indexes.map((ix) => (
                        <UseValue
                          key={`${ix.series_id}-${ix.window_months}`}
                          label={indexLabel(ix.series_id, ix.window_months)}
                          title={t('consorcio-indice-usar', {
                            nome: indexLabel(ix.series_id, ix.window_months),
                            taxa: pctLabel(ix.rate),
                            data: formatMonthShort(ix.date.slice(0, 7)),
                          })}
                          onUse={() => {
                            setIndexRate(toPercent(ix.rate));
                            setIndexName(ix.series_id.toUpperCase());
                          }}
                        />
                      ))}
                    </Chips>
                  ) : null}
                </span>
              }
            />

            <Group title={t('consorcio-grupo-dinheiro')} />
            <NumberField
              label={t('consorcio-rendimento')}
              value={shown.investRate}
              onChange={setInvestRate}
              hint={
                <span className="flex flex-col gap-1.5">
                  <span>{t('consorcio-rendimento-dica')}</span>
                  <UseReference
                    refs={[
                      { kind: 'cdi', ref: refs?.cdi ?? null },
                      { kind: 'policy', ref: refs?.policy_rate ?? null },
                    ]}
                    onUse={setInvestRate}
                  />
                  {investRate != null && ownReturn?.source === 'vault_average' ? (
                    <Chips>
                      <UseValue
                        label={t('consorcio-rendimento-media')}
                        title={t('consorcio-rendimento-media-dica', {
                          taxa: pctLabel(ownReturn.value),
                          data: ownReturn.date ? formatDate(ownReturn.date) : '',
                        })}
                        onUse={() => setInvestRate(null)}
                      />
                    </Chips>
                  ) : null}
                </span>
              }
            />
            <Choice<ConsortiumTax>
              label={t('consorcio-imposto')}
              value={tax}
              onChange={setTax}
              options={[
                { value: 'regressive', label: t('consorcio-imposto-regressivo') },
                { value: 'exempt', label: t('consorcio-imposto-isento') },
              ]}
            />
            <NumberField
              label={t('consorcio-horizonte')}
              value={horizon}
              onChange={setHorizon}
              maxDecimals={0}
              hint={t('consorcio-horizonte-dica')}
            />

            <Group title={t('consorcio-grupo-lance')} hint={t('consorcio-grupo-lance-dica')} />
            <NumberField
              label={t('consorcio-lance-livre')}
              value={freeBid}
              onChange={setFreeBid}
              hint={t('consorcio-lance-livre-dica')}
            />
            <NumberField
              label={t('consorcio-lance-embutido')}
              value={embeddedBid}
              onChange={setEmbeddedBid}
              hint={t('consorcio-lance-embutido-dica')}
            />
            <Choice<ConsortiumBidMode>
              label={t('consorcio-lance-modo')}
              value={bidMode}
              onChange={setBidMode}
              options={[
                { value: 'reduce_term', label: t('consorcio-lance-prazo') },
                { value: 'reduce_installment', label: t('consorcio-lance-parcela') },
              ]}
            />

            <Group title={t('consorcio-grupo-meu')} hint={t('consorcio-grupo-meu-dica')} />
            <NumberField
              label={t('consorcio-cotas')}
              value={quotas}
              onChange={setQuotas}
              maxDecimals={0}
            />
            <NumberField
              label={t('consorcio-sorteios')}
              value={draws}
              onChange={setDraws}
              maxDecimals={1}
            />
            <NumberField
              label={t('consorcio-lances')}
              value={bids}
              onChange={setBids}
              maxDecimals={1}
            />

            <Group title={t('consorcio-grupo-financiamento')} />
            <NumberField
              label={t('consorcio-fin-cet')}
              value={shown.finRate}
              onChange={setFinRate}
              hint={
                <span className="flex flex-col gap-1.5">
                  <span>{t('consorcio-fin-cet-dica')}</span>
                  {finRate != null && avg?.fin_rate != null ? (
                    <Chips>
                      <UseValue
                        label={average}
                        title={t('consorcio-media-taxa', {
                          taxa: pctLabel(avg.fin_rate),
                          data: finDate,
                        })}
                        onUse={() => setFinRate(null)}
                      />
                    </Chips>
                  ) : null}
                </span>
              }
            />
            <NumberField
              label={t('consorcio-fin-prazo')}
              value={shown.finMonths}
              onChange={setFinMonths}
              maxDecimals={0}
            />
            <Choice<ConsortiumFinanceSystem>
              label={t('calc-alug-sistema')}
              value={finSystem}
              onChange={setFinSystem}
              options={[
                { value: 'sac', label: t('calc-alug-sac') },
                { value: 'price', label: t('calc-alug-price') },
              ]}
            />
            <Field label={t('consorcio-fin-entrada')} hint={t('consorcio-fin-entrada-dica')}>
              <MoneyInput
                value={down == null ? null : toMinor(down)}
                onValueChange={(c) => setDown(c == null ? null : toUnits(c))}
              />
            </Field>

            {home ? null : (
              <>
                <Group
                  title={t('consorcio-grupo-espera')}
                  hint={t('consorcio-grupo-espera-dica')}
                />
                {rent}
              </>
            )}

            <Group title={t('consorcio-grupo-saida')} hint={t('consorcio-grupo-saida-dica')} />
            <NumberField
              label={t('consorcio-saida-mes')}
              value={exitMonth}
              onChange={setExitMonth}
              maxDecimals={0}
            />
            <NumberField
              label={t('consorcio-saida-multa')}
              value={exitPenalty}
              onChange={setExitPenalty}
              hint={t('consorcio-saida-multa-dica')}
            />
          </MoreOptions>
        </>
      }
      result={
        data ? (
          <>
            {sim.error ? <InlineError error={sim.error} /> : null}
            <Results
              sim={data}
              currency={currency}
              month={month}
              onMonth={setPicked}
              indexName={
                (indexRate == null ? used?.index_series?.toUpperCase() : indexName) ??
                t('consorcio-indice-generico')
              }
            />
          </>
        ) : sim.error ? (
          <InlineError error={sim.error} />
        ) : (
          <p className="text-[12.5px] text-dim">{t('comum-carregando')}</p>
        )
      }
    />
  );
}
