/**
 * Consórcio against the alternatives, by contemplation month (pure function): how much less
 * (above zero) or more (below zero) the consórcio costs, in today's money, than investing the
 * same installment and than financing. The vertical mark is the month the person picked.
 *
 * Drawn without animation: the mark moves with a slider, and an animated redraw on every tick
 * left the zero line and the mark half drawn while the person was still dragging.
 */
import { t as tr } from '@/i18n';

import type { EChartsOption } from './echarts';
import {
  baseOption,
  categoryAxis,
  compactMoney,
  lineStyle,
  tooltipMoney,
  valueAxis,
  type ChartTheme,
} from './theme';
import { pct, tooltipHtml, type TooltipRow } from './tooltip';

export interface ConsortiumChartInput {
  /** One point per contemplation month, in order. */
  months: readonly number[];
  /** Cents: the alternative's cost minus the consórcio's. */
  vsInvest: readonly number[];
  /** Empty without a financing to compare. */
  vsFinance: readonly (number | null)[];
  /** Odds of a draw up to each month (0 to 1). */
  drawOdds: readonly number[];
  /** Month marked on the chart. */
  chosen: number;
  currency: string;
}

/**
 * Plot area, fixed (no `containLabel`) so that the slider under the chart can sit exactly under
 * the month axis: the gutter on the left fits the widest money label ("−R$ 400 mil").
 */
export const CONSORTIUM_GRID = { left: 88, right: 16 } as const;

/** Month labels: whole years, further apart on long terms, so the axis reads 12, 24, 36… */
export function monthLabelStep(months: number): number {
  if (months <= 24) return 6;
  if (months <= 240) return 12;
  if (months <= 480) return 24;
  return 60;
}

/**
 * Without a bid and without a cost of waiting the month changes nothing: every point has the
 * same value. Two level lines say nothing, so the screen writes the sentence instead.
 */
export function consortiumCurveIsFlat(
  input: Pick<ConsortiumChartInput, 'vsInvest' | 'vsFinance'>,
): boolean {
  const level = (values: readonly (number | null)[]) => {
    const v = values.filter((x): x is number => x != null);
    return v.length === 0 || Math.max(...v) - Math.min(...v) <= 100;
  };
  return input.vsInvest.length > 1 && level(input.vsInvest) && level(input.vsFinance);
}

const signed = (cents: number, t: ChartTheme, currency: string) =>
  `${cents > 0 ? '+' : ''}${tooltipMoney(cents, t, currency)}`;

export function consortiumOption(t: ChartTheme, input: ConsortiumChartInput): EChartsOption {
  const base = baseOption(t);
  const investName = tr('consorcio-grafico-investir');
  const financeName = tr('consorcio-grafico-financiar');
  const hasFinance = input.vsFinance.some((v) => v != null);
  const line = 'path://M0,4 L14,4 L14,6 L0,6 Z';
  const chosenAt = input.months.indexOf(input.chosen);
  const step = monthLabelStep(input.months[input.months.length - 1] ?? 0);
  return {
    ...base,
    animation: false,
    grid: { ...CONSORTIUM_GRID, top: 36, bottom: 28, containLabel: false },
    legend: {
      ...(base.legend as object),
      data: [
        { name: investName, icon: line },
        ...(hasFinance ? [{ name: financeName, icon: line }] : []),
      ],
    },
    tooltip: {
      ...(base.tooltip as object),
      trigger: 'axis',
      axisPointer: { type: 'line', lineStyle: { color: t.lineStrong, width: 1 } },
      formatter: (params: { dataIndex: number }[]) => {
        const i = params[0]?.dataIndex ?? 0;
        const rows: TooltipRow[] = [
          {
            label: investName,
            value: signed(input.vsInvest[i] ?? 0, t, input.currency),
            color: t.accent,
            strong: true,
          },
        ];
        const fin = input.vsFinance[i];
        if (fin != null) {
          rows.push({
            label: financeName,
            value: signed(fin, t, input.currency),
            color: t.warning,
            strong: true,
          });
        }
        rows.push({
          label: tr('consorcio-grafico-sorteio'),
          value: `≈ ${pct(input.drawOdds[i] ?? 0, t)}`,
        });
        return tooltipHtml(
          t,
          tr('consorcio-grafico-mes', { mes: input.months[i] ?? 0 }),
          rows,
          tr('consorcio-grafico-nota'),
        );
      },
    },
    xAxis: {
      ...categoryAxis(
        t,
        input.months.map((m) => String(m)),
      ),
      boundaryGap: false,
      axisLabel: {
        color: t.textDim,
        fontFamily: t.fontNumeric,
        fontSize: 11,
        hideOverlap: true,
        interval: (index: number) => {
          const month = input.months[index] ?? 0;
          return month === 1 || month % step === 0;
        },
      },
    },
    yAxis: valueAxis(t, (v) => compactMoney(v, t, input.currency)),
    series: [
      {
        type: 'line',
        name: investName,
        ...lineStyle(),
        color: t.accent,
        lineStyle: { width: 2, color: t.accent },
        z: 5,
        data: [...input.vsInvest],
        markLine: {
          silent: true,
          symbol: 'none',
          label: { show: false },
          data: [
            { yAxis: 0, lineStyle: { color: t.lineStrong, width: 1, type: 'solid' } },
            ...(chosenAt >= 0
              ? [{ xAxis: chosenAt, lineStyle: { color: t.textDim, width: 1, type: 'dashed' } }]
              : []),
          ],
        },
      },
      ...(hasFinance
        ? [
            {
              type: 'line',
              name: financeName,
              ...lineStyle(),
              color: t.warning,
              lineStyle: { width: 2, color: t.warning, type: 'dashed' },
              z: 4,
              data: [...input.vsFinance],
            },
          ]
        : []),
    ],
  };
}
