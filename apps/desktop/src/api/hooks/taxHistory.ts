/**
 * The family's estimated taxes year by year (`tax_burden.history`, docs/tax-evolution.md). Key
 * `['tax_burden', 'history', args]`: it belongs to the `tax_burden` group, so every write that
 * changes the estimate also refreshes the series.
 */
import { keepPreviousData } from '@tanstack/react-query';

import type { TaxHistory } from '../generated/TaxHistory';
import { useCore } from './coreQuery';

/** Up to ten years, with the same period of last year; `real` = amounts in today's money. */
export const useTaxHistory = (real: boolean, enabled = true) =>
  useCore<TaxHistory>('tax_burden', 'history', real ? { real: true } : {}, {
    enabled,
    placeholderData: keepPreviousData,
  });
