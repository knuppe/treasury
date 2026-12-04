import { useCallback } from 'react';

import { consortiumOption, type ConsortiumChartInput } from './consortiumOption';
import { EChart } from './EChart';
import type { ChartTheme } from './theme';

/** Consórcio against investing and financing, by contemplation month. */
export function ConsortiumChart({
  input,
  ariaLabel,
  height = 280,
}: {
  input: ConsortiumChartInput;
  ariaLabel: string;
  height?: number;
}) {
  const option = useCallback((t: ChartTheme) => consortiumOption(t, input), [input]);
  return <EChart option={option} height={height} ariaLabel={ariaLabel} />;
}
