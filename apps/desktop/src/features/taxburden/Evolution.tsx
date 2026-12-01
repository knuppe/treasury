/**
 * Evolution (docs/tax-evolution.md): the family's estimated taxes year by year, from
 * `tax_burden.history`. The main measure is the share of gross income; amounts, nominal or in
 * today's money, are the second reading. Beside the chart: this year against the same period of
 * last year and the dated rule changes (the last three, with "see all").
 *
 * Basic mode: the sentence and the small chart; the rest waits under "See details". One
 * discreet line says it is an approximate estimate, and one link opens the screen's sources
 * dialog: no notice boxes repeated here.
 */
import { useCallback, useMemo, useState } from 'react';

import type { DatasetInfo } from '@/api/generated/DatasetInfo';
import type { RuleChange } from '@/api/generated/RuleChange';
import type { Scenario } from '@/api/generated/Scenario';
import type { TaxDataset } from '@/api/generated/TaxDataset';
import type { TaxHistory } from '@/api/generated/TaxHistory';
import type { TaxHistoryYear } from '@/api/generated/TaxHistoryYear';
import type { TaxPartKind } from '@/api/generated/TaxPartKind';
import { useTaxHistory } from '@/api/hooks/taxHistory';
import { ChartFrame, EChart, type ChartTheme } from '@/charts';
import { InstrumentCard, Money, Private, useFold } from '@/design/components';
import type { PageFigure } from '@/features/companion/pageContext';
import { Segmented } from '@/features/reports/controls';
import { t } from '@/i18n';
import { formatDate, formatNumber, formatPercent } from '@/lib/format';

import { evolutionHeight, evolutionOption, type EvolutionSeries } from './evolutionChart';
import { PART_SHORT, pick, scenarioDef } from './model';
import { SourcesDialog, sourceDate } from './SourcesDialog';

export type EvolutionView = 'share' | 'amount' | 'today';

const PART_ORDER: readonly TaxPartKind[] = [
  'consumption',
  'income_tax',
  'social_security',
  'property',
  'investments',
  'other',
];

/** How many rule changes show before "see all". */
const RECENT_CHANGES = 3;

/** `01/01 – 30/11` without the year. */
function dayMonth(iso: string): string {
  return formatDate(iso)
    .replace(/\/\d{4}$/, '')
    .replace(/,? \d{4}$/, '');
}

/** The year as the axis shows it: the partial year carries a mark. */
const axisYear = (y: TaxHistoryYear) => (y.partial ? `${y.year}*` : String(y.year));

/** `2026 (até 30/11)` for the partial year, the year otherwise. */
export function yearLabel(y: Pick<TaxHistoryYear, 'year' | 'partial' | 'to'>): string {
  return y.partial
    ? t('impostos-evolucao-ano-parcial', { ano: String(y.year), data: dayMonth(y.to) })
    : String(y.year);
}

/** "In 2026, about 23% of your income went to taxes; in 2025, 22%. Estimate." */
export function evolutionSentence(h: TaxHistory, scenario: Scenario): string | null {
  const years = h.years.filter((y) => y.has_data && y.income_base > 0);
  const last = years.at(-1);
  if (!last) return null;
  const share = (y: TaxHistoryYear) =>
    formatPercent(pick(y.share_of_income, scenario), { decimals: 0 });
  const prev = years.at(-2);
  return prev
    ? t('impostos-evolucao-frase', {
        ano: yearLabel(last),
        pct: share(last),
        anterior: String(prev.year),
        pctAnterior: share(prev),
      })
    : t('impostos-evolucao-frase-um', { ano: yearLabel(last), pct: share(last) });
}

/** What the agent sees of the evolution, next to the screen's figures. */
export function evolutionFigures(
  h: TaxHistory | undefined,
  scenario: Scenario,
): Record<string, PageFigure> {
  if (!h || h.years.length === 0) return {};
  const shares = h.years
    .filter((y) => y.has_data)
    .map(
      (y) =>
        `${y.year}${y.partial ? '*' : ''}: ${formatPercent(pick(y.share_of_income, scenario))}`,
    )
    .join('; ');
  const out: Record<string, PageFigure> = {
    share_of_income_by_year: shares,
    rule_changes: h.rule_changes.length,
  };
  if (h.same_period) {
    out.same_period_this_year = pick(h.same_period.current.share_of_income, scenario);
    out.same_period_last_year = pick(h.same_period.previous.share_of_income, scenario);
    out.same_period_until = h.same_period.current.to;
  }
  return out;
}

function chartInput(h: TaxHistory, scenario: Scenario, view: EvolutionView) {
  const share = view === 'share';
  const value = (y: TaxHistoryYear, cents: number) =>
    !y.has_data || (view === 'today' && y.inflation_factor == null)
      ? null
      : share
        ? y.income_base > 0
          ? cents / y.income_base
          : null
        : cents;
  const kinds = PART_ORDER.filter((k) => h.years.some((y) => y.parts.some((p) => p.kind === k)));
  const parts: EvolutionSeries[] = kinds.map((k) => ({
    key: k,
    name: PART_SHORT[k],
    values: h.years.map((y) => {
      const p = y.parts.find((x) => x.kind === k);
      return value(y, p ? pick(p.amount, scenario) : 0);
    }),
  }));
  const line = (s: Scenario, name: string): EvolutionSeries => ({
    key: s,
    name,
    values: h.years.map((y) =>
      share ? (y.has_data ? pick(y.share_of_income, s) : null) : value(y, pick(y.totals, s)),
    ),
  });
  return {
    years: h.years.map(axisYear),
    titles: h.years.map(yearLabel),
    parts,
    low: line('conservative', scenarioDef('conservative').label),
    high: line('high', scenarioDef('high').label),
    total: line(scenario, t('impostos-evolucao-total', { cenario: scenarioDef(scenario).label })),
    measure: share ? ('share' as const) : ('amount' as const),
    currency: h.currency,
  };
}

function YearTable({ h, scenario }: { h: TaxHistory; scenario: Scenario }) {
  const def = scenarioDef(scenario);
  // Brazil: what employers paid because of the CLT jobs, next to the total and never in it.
  const withEmployer = h.years.some((y) => y.employer);
  return (
    <table className="w-full text-[12.5px]">
      <caption className="sr-only">{t('impostos-evolucao-tabela')}</caption>
      <thead>
        <tr className="label-caps text-left">
          <th className="py-1.5 font-normal">{t('impostos-evolucao-ano')}</th>
          <th className="py-1.5 text-right font-normal">{t('impostos-pct-renda')}</th>
          <th className="py-1.5 text-right font-normal">
            {t('impostos-evolucao-total', { cenario: def.label })}
          </th>
          <th className="py-1.5 text-right font-normal">{t('impostos-evolucao-faixa')}</th>
          <th className="py-1.5 text-right font-normal">{t('impostos-evolucao-dias')}</th>
          {withEmployer ? (
            <th className="py-1.5 text-right font-normal">{t('impostos-evolucao-empregador')}</th>
          ) : null}
        </tr>
      </thead>
      <tbody>
        {h.years.map((y) => (
          <tr key={y.year} className="border-t border-line/70">
            <th scope="row" className="py-1.5 text-left font-normal text-fg">
              {yearLabel(y)}
            </th>
            {y.has_data ? (
              <>
                <td className="num py-1.5 text-right">
                  <Private>{formatPercent(pick(y.share_of_income, scenario))}</Private>
                </td>
                <td className="py-1.5 text-right">
                  <Money cents={pick(y.totals, scenario)} currency={h.currency} estimated />
                </td>
                <td className="num py-1.5 text-right text-dim">
                  <Private>
                    {formatPercent(y.share_of_income.conservative)} –{' '}
                    {formatPercent(y.share_of_income.high)}
                  </Private>
                </td>
                <td className="num py-1.5 text-right text-dim">
                  {y.work_days ? (
                    <Private>{String(Math.round(pick(y.work_days, scenario)))}</Private>
                  ) : (
                    '—'
                  )}
                </td>
                {withEmployer ? (
                  <td className="py-1.5 text-right text-dim">
                    {y.employer ? (
                      <Money
                        cents={pick(y.employer.public_total, scenario)}
                        currency={h.currency}
                        estimated
                      />
                    ) : (
                      '—'
                    )}
                  </td>
                ) : null}
              </>
            ) : (
              <td colSpan={withEmployer ? 5 : 4} className="py-1.5 text-right text-dim">
                {t('impostos-evolucao-sem-dados')}
              </td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function SamePeriodBlock({ h, scenario }: { h: TaxHistory; scenario: Scenario }) {
  const sp = h.same_period;
  if (!sp) return null;
  const { current: cur, previous: prev } = sp;
  const range = (p: typeof cur) => `${dayMonth(p.from)} – ${dayMonth(p.to)}`;
  const shareDiff = pick(cur.share_of_income, scenario) - pick(prev.share_of_income, scenario);
  const totalDiff = pick(cur.totals, scenario) - pick(prev.totals, scenario);
  return (
    <section aria-label={t('impostos-evolucao-mesmo-periodo')} className="flex flex-col gap-2">
      <h3 className="label-caps text-fg">
        {t('impostos-evolucao-mesmo-periodo-titulo', { periodo: range(cur) })}
      </h3>
      <table className="w-full text-[12.5px]">
        <caption className="sr-only">{t('impostos-evolucao-mesmo-periodo')}</caption>
        <thead>
          <tr className="label-caps text-left">
            <th className="py-1 font-normal" />
            <th className="py-1 text-right font-normal">{String(prev.year)}</th>
            <th className="py-1 text-right font-normal">{String(cur.year)}</th>
            <th className="py-1 text-right font-normal">{t('impostos-evolucao-diferenca')}</th>
          </tr>
        </thead>
        <tbody>
          <tr className="border-t border-line/70">
            <th scope="row" className="py-1 text-left font-normal text-fg">
              {t('impostos-pct-renda')}
            </th>
            <td className="num py-1 text-right">
              <Private>{formatPercent(pick(prev.share_of_income, scenario))}</Private>
            </td>
            <td className="num py-1 text-right">
              <Private>{formatPercent(pick(cur.share_of_income, scenario))}</Private>
            </td>
            <td className="num py-1 text-right text-dim">
              <Private>
                {t('impostos-evolucao-pontos', {
                  valor: `${shareDiff > 0.0005 ? '+' : ''}${formatNumber(shareDiff * 100, 1)}`,
                })}
              </Private>
            </td>
          </tr>
          <tr className="border-t border-line/70">
            <th scope="row" className="py-1 text-left font-normal text-fg">
              {t('impostos-evolucao-total', { cenario: scenarioDef(scenario).label })}
            </th>
            <td className="py-1 text-right">
              <Money cents={pick(prev.totals, scenario)} currency={h.currency} estimated />
            </td>
            <td className="py-1 text-right">
              <Money cents={pick(cur.totals, scenario)} currency={h.currency} estimated />
            </td>
            <td className="py-1 text-right text-dim">
              <Money cents={totalDiff} currency={h.currency} signed />
            </td>
          </tr>
        </tbody>
      </table>
    </section>
  );
}

function ChangesList({ changes }: { changes: readonly RuleChange[] }) {
  const [all, setAll] = useState(false);
  const recent = [...changes].reverse();
  const shown = all ? recent : recent.slice(0, RECENT_CHANGES);
  return (
    <section aria-label={t('impostos-evolucao-mudancas')} className="flex flex-col gap-2">
      <h3 className="label-caps text-fg">{t('impostos-evolucao-mudancas')}</h3>
      {changes.length === 0 ? (
        <p className="text-[12.5px] text-dim">{t('impostos-evolucao-mudancas-vazio')}</p>
      ) : (
        <ul className="flex flex-col gap-1.5">
          {shown.map((c) => (
            <li
              key={`${c.date}-${c.area}-${c.key}`}
              className="flex flex-col gap-0.5 border-l-2 border-line pl-3"
            >
              <span className="text-[12.5px] leading-snug text-fg">
                <span className="num text-dim">{sourceDate(c.date)}</span> · {c.text}
              </span>
              <span className="text-[11.5px] text-dim">{c.legal_basis}</span>
            </li>
          ))}
        </ul>
      )}
      {changes.length > RECENT_CHANGES ? (
        <button
          type="button"
          aria-expanded={all}
          onClick={() => setAll((v) => !v)}
          className="self-start text-[12px] text-accent underline-offset-2 hover:underline"
        >
          {all
            ? t('impostos-evolucao-ver-menos')
            : t('impostos-evolucao-ver-todas', { n: changes.length })}
        </button>
      ) : null}
    </section>
  );
}

export function EvolutionCard({
  scenario,
  dataset,
  info,
}: {
  scenario: Scenario;
  dataset: TaxDataset | undefined;
  info: DatasetInfo;
}) {
  const [view, setView] = useState<EvolutionView>('share');
  const fold = useFold({ minLevel: 'intermediario', label: t('impostos-evolucao-detalhes') });
  const nominal = useTaxHistory(false);
  const real = useTaxHistory(true, view === 'today');
  const h = view === 'today' ? (real.data ?? nominal.data) : nominal.data;
  const compact = fold.hidden;
  const input = useMemo(() => (h ? chartInput(h, scenario, view) : null), [h, scenario, view]);
  const option = useCallback(
    (theme: ChartTheme) => (input ? evolutionOption(theme, { ...input, compact }) : {}),
    [input, compact],
  );
  const def = scenarioDef(scenario);
  const sentence = h ? evolutionSentence(h, scenario) : null;
  const partial = h?.years.find((y) => y.partial && y.has_data);
  const index =
    h?.deflator === 'ipca'
      ? t('impostos-evolucao-indice-ipca')
      : t('impostos-evolucao-indice-pais');
  const source =
    view === 'today' && h?.real_as_of
      ? t('impostos-evolucao-fonte-hoje', { indice: index, data: formatDate(h.real_as_of) })
      : t('impostos-evolucao-fonte');
  const footer = (
    <p className="flex flex-wrap items-baseline gap-x-2 text-[12px] leading-snug text-dim">
      <span>{t('impostos-evolucao-aproximada')}</span>
      {dataset ? (
        <SourcesDialog
          dataset={dataset}
          info={info}
          trigger={
            <button
              type="button"
              className="text-accent underline-offset-2 hover:underline focus-visible:outline focus-visible:outline-accent"
            >
              {t('impostos-evolucao-como-calculamos')}
            </button>
          }
        />
      ) : null}
    </p>
  );
  return (
    <InstrumentCard
      index="10.14"
      title={t('impostos-evolucao-titulo')}
      className="@min-[1040px]:col-span-12"
      footer={footer}
      actions={
        fold.hidden ? null : (
          <Segmented<EvolutionView>
            label={t('impostos-evolucao-medida')}
            value={view}
            onChange={setView}
            options={[
              { value: 'share', label: t('impostos-evolucao-medida-renda') },
              { value: 'amount', label: t('impostos-evolucao-medida-valores') },
              { value: 'today', label: t('impostos-evolucao-medida-hoje') },
            ]}
          />
        )
      }
    >
      {!h ? (
        <p className="text-[13px] text-dim">{t('impostos-evolucao-carregando')}</p>
      ) : h.years.length === 0 || !input ? (
        <p className="text-[13px] text-dim">{t('impostos-evolucao-vazio')}</p>
      ) : (
        <div className="flex flex-col gap-4">
          {sentence ? <p className="text-[14px] leading-relaxed text-fg">{sentence}</p> : null}
          <div className="grid grid-cols-1 gap-5 @min-[1040px]:grid-cols-12">
            <div className="flex min-w-0 flex-col gap-2 @min-[1040px]:col-span-7">
              <ChartFrame
                index="01"
                title={t('impostos-evolucao-grafico', { cenario: def.label })}
                source={
                  partial
                    ? `${source} · ${t('impostos-evolucao-parcial-nota', { ano: String(partial.year), data: formatDate(partial.to) })}`
                    : source
                }
                chart={
                  <EChart
                    option={option}
                    height={evolutionHeight(compact)}
                    ariaLabel={t('impostos-evolucao-grafico-aria', { cenario: def.label })}
                  />
                }
                table={<YearTable h={h} scenario={scenario} />}
              />
              {fold.toggle}
              {!fold.hidden && h.notes.length > 0 ? (
                <ul
                  aria-label={t('impostos-evolucao-notas')}
                  className="flex flex-col gap-1 text-[12px] leading-snug text-dim"
                >
                  {h.notes.map((n) => (
                    <li key={n}>{n}</li>
                  ))}
                </ul>
              ) : null}
            </div>
            {fold.hidden ? null : (
              <div className="flex min-w-0 flex-col gap-5 @min-[1040px]:col-span-5">
                <SamePeriodBlock h={h} scenario={scenario} />
                <ChangesList changes={h.rule_changes} />
              </div>
            )}
          </div>
        </div>
      )}
    </InstrumentCard>
  );
}
