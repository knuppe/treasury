/**
 * Income of a quantity received in crypto. The income record of a staking yield, an airdrop or
 * a mined coin is stored as "other"; what it was comes in the record's `reward` field (the
 * kind of the trade row that entered the quantity). This helper names the income by it in the
 * income lists.
 */
import type { IncomeKind } from '@/api/generated/IncomeKind';
import type { TradeKind } from '@/api/generated/TradeKind';
import { t } from '@/i18n';

import { INCOME_KIND_LABEL } from './labels';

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
export function incomeKindLabel(kind: IncomeKind, reward?: TradeKind | null): string {
  return (reward && rewardLabel(reward)) || INCOME_KIND_LABEL[kind];
}
