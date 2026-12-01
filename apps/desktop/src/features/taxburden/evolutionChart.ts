/**
 * The evolution chart (pure function): one column per year with the parts of the estimate
 * stacked (share of gross income or amounts), and the band between the conservative and the
 * high scenarios as two dashed lines over the columns. A year without data keeps its place,
 * empty.
 */
import type { EChartsOption } from '@/charts/echarts';
import {
  barStyle,
  baseOption,
  categoryAxis,
  compactMoney,
  tooltipMoney,
  valueAxis,
  type ChartTheme,
} from '@/charts/theme';
import { motion, pct, tooltipHtml, type TooltipRow } from '@/charts/tooltip';
import { t as tr } from '@/i18n';

export type EvolutionMeasure = 'share' | 'amount';

export interface EvolutionSeries {
  key: string;
  name: string;
  /** One value per year: a ratio (0–1) or cents; `null` = year without data. */
  values: readonly (number | null)[];
}

export interface EvolutionInput {
  /** Axis labels (a partial year carries a mark). */
  years: readonly string[];
  /** Tooltip titles (the partial year says until when). */
  titles: readonly string[];
  parts: readonly EvolutionSeries[];
  low: EvolutionSeries;
  high: EvolutionSeries;
  /** Total in the chosen scenario, for the tooltip. */
  total: EvolutionSeries;
  measure: EvolutionMeasure;
  currency: string;
  /** Without the legend (the basic mode's small chart). */
  compact?: boolean;
}

export function evolutionHeight(compact: boolean): number {
  return compact ? 180 : 260;
}

export function evolutionOption(t: ChartTheme, input: EvolutionInput): EChartsOption {
  const base = baseOption(t);
  const fmt = (v: number | null | undefined) =>
    v == null
      ? '—'
      : input.measure === 'share'
        ? pct(v, t)
        : tooltipMoney(Math.round(v), t, input.currency);
  const axis = (v: number) =>
    input.measure === 'share' ? pct(v, t, 0) : compactMoney(v, t, input.currency);
  const color = (i: number) => t.series[i % t.series.length] ?? t.accent;
  return {
    ...base,
    ...motion(),
    grid: { left: 8, right: 16, top: input.compact ? 12 : 36, bottom: 8, containLabel: true },
    legend: input.compact
      ? { show: false }
      : {
          ...(base.legend as object),
          data: [
            ...input.parts.map((p) => ({ name: p.name, icon: 'roundRect' })),
            { name: input.low.name, icon: 'path://M0,4 L4,4 L4,6 L0,6 Z M6,4 L10,4 L10,6 L6,6 Z' },
            { name: input.high.name, icon: 'path://M0,4 L4,4 L4,6 L0,6 Z M6,4 L10,4 L10,6 L6,6 Z' },
          ],
        },
    tooltip: {
      ...(base.tooltip as object),
      trigger: 'axis',
      axisPointer: { type: 'shadow', shadowStyle: { color: t.line, opacity: 0.35 } },
      formatter: (params: { dataIndex: number }[]) => {
        const i = params[0]?.dataIndex ?? 0;
        if (input.total.values[i] == null) {
          return tooltipHtml(t, input.titles[i] ?? '', [], tr('impostos-evolucao-sem-dados'));
        }
        const rows: TooltipRow[] = [
          { label: input.total.name, value: fmt(input.total.values[i]), strong: true },
          {
            label: tr('impostos-evolucao-faixa'),
            value: `${fmt(input.low.values[i])} – ${fmt(input.high.values[i])}`,
          },
          ...input.parts
            .map((p, k) => ({ p, k }))
            .filter(({ p }) => (p.values[i] ?? 0) !== 0)
            .reverse()
            .map(({ p, k }) => ({ label: p.name, value: fmt(p.values[i]), color: color(k) })),
        ];
        return tooltipHtml(t, input.titles[i] ?? '', rows);
      },
    },
    xAxis: categoryAxis(t, [...input.years]),
    yAxis: valueAxis(t, axis),
    series: [
      ...input.parts.map((p, k) => ({
        type: 'bar',
        name: p.name,
        stack: 'impostos',
        ...barStyle(t),
        itemStyle: { ...(barStyle(t).itemStyle as object), color: color(k), borderRadius: 0 },
        emphasis: { focus: 'series' },
        data: p.values.map((v) => v ?? '-'),
      })),
      ...[input.low, input.high].map((s) => ({
        type: 'line',
        name: s.name,
        data: s.values.map((v) => v ?? '-'),
        connectNulls: false,
        symbol: 'circle',
        symbolSize: 5,
        showSymbol: true,
        lineStyle: { width: 1.5, type: 'dashed', color: t.textDim },
        itemStyle: { color: t.textDim },
        z: 5,
      })),
    ],
  };
}
