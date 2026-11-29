/**
 * Income of a quantity received in crypto. The income record of a staking yield, an airdrop or
 * a mined coin is stored as "other" with the source `reward`; what it was is on the trade row
 * that entered the quantity, tied to the income by `link_id`. These helpers name the income by
 * that kind in the income lists.
 */
import { useMemo } from 'react';

import type { IncomeKind } from '@/api/generated/IncomeKind';
import type { TradeKind } from '@/api/generated/TradeKind';
import { usePeriodTrades } from '@/api/hooks/portfolio';
import { t } from '@/i18n';

import { INCOME_KIND_LABEL } from './labels';

/** Source of the income record that pairs with a received quantity (`crypto_ops::REWARD_SOURCE`). */
export const REWARD_SOURCE = 'reward';

interface IncomeRow {
  id: string;
  pay_date: string;
  source: string;
}

/** Kind of the received quantity behind each reward income, by the income's id. */
export function useRewardKinds(
  rows: readonly (IncomeRow | null | undefined)[],
): ReadonlyMap<string, TradeKind> {
  const days = rows
    .filter((r): r is IncomeRow => r?.source === REWARD_SOURCE)
    .map((r) => r.pay_date)
    .sort((a, b) => a.localeCompare(b));
  const trades = usePeriodTrades(days[0] ?? null, days.at(-1) ?? null).data;
  return useMemo(() => {
    const kinds = new Map<string, TradeKind>();
    for (const tr of trades ?? []) {
      if (tr.link_id && tr.kind && rewardLabel(tr.kind)) kinds.set(tr.link_id, tr.kind);
    }
    return kinds;
  }, [trades]);
}

function rewardLabel(kind: TradeKind): string | null {
  switch (kind) {
    case 'staking':
      return t('carteira-provento-staking');
    case 'airdrop':
      return t('carteira-provento-airdrop');
    case 'mining':
      return t('carteira-provento-mineracao');
    case 'reward':
      return t('carteira-provento-recebimento');
    default:
      return null;
  }
}

/** Name of an income record: what the received quantity was, or the kind of the income. */
export function incomeKindLabel(kind: IncomeKind, reward?: TradeKind): string {
  return (reward && rewardLabel(reward)) || INCOME_KIND_LABEL[kind];
}
