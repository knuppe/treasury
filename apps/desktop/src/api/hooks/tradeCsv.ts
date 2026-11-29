/**
 * Hooks of `trade_csv.*` (CSV of investment trades with a column mapping,
 * docs/import-trades-csv.md). Detect and preview are direct calls (the file does not go to the
 * cache); the commit is a mutation.
 */
import type { TradeCsvArgs } from '../generated/TradeCsvArgs';
import type { TradeCsvDetect } from '../generated/TradeCsvDetect';
import type { TradeCsvDetectArgs } from '../generated/TradeCsvDetectArgs';
import type { TradeCsvPreview } from '../generated/TradeCsvPreview';
import type { TradeCsvResult } from '../generated/TradeCsvResult';
import { call } from '../client';
import { useCoreMutation } from './coreQuery';

export const detectTradeCsv = (args: TradeCsvDetectArgs) =>
  call<TradeCsvDetect>('trade_csv.detect', args);

export const previewTradeCsv = (args: TradeCsvArgs) =>
  call<TradeCsvPreview>('trade_csv.preview', args);

export const useCommitTradeCsv = () =>
  useCoreMutation<TradeCsvArgs, TradeCsvResult>('trade_csv.commit', {
    affects: ['ledger', 'market'],
  });
