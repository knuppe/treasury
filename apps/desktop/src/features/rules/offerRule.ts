/**
 * "Use <category> always for '<merchant>'?" right after the person changes the category of a
 * transaction (dialog, inline edit, bulk bar): `rules.offer_for_txn` (docs/learned-rules.md).
 * The notice never blocks; "Create rule" does what the suggested-rules panel does and "Do not
 * suggest" dismisses the merchant (or, for a rule by amount, that text + amount + account) for
 * good.
 */
import { useCallback } from 'react';

import type { LearnedRule } from '@/api/generated/LearnedRule';
import { call } from '@/api/client';
import { useApplyRules, useCreateRule, useIgnoreLearnedRule } from '@/api/hooks/rules';
import { toast } from '@/design/components';
import { errorText } from '@/features/transactions/ui/errors';
import { t } from '@/i18n';
import { formatMoney } from '@/lib/format';

/** Creates the learned rule and applies it to the merchant's uncategorized transactions. */
export function useAcceptLearned() {
  const { mutateAsync: createRule } = useCreateRule();
  const { mutateAsync: applyRules } = useApplyRules();
  return useCallback(
    async (item: LearnedRule) => {
      try {
        const rule = await createRule(item.rule);
        // The uncategorized ones take the rule now (undo in the history).
        const applied =
          item.uncategorized > 0 ? (await applyRules({ rule_ids: [rule.id] })).updated : 0;
        toast({
          tone: 'success',
          title: t('regras-sugeridas-criada'),
          description: t('regras-sugeridas-aplicada', { n: applied }),
        });
      } catch (e) {
        toast({ tone: 'error', title: t('regras-sugeridas-erro'), description: errorText(e) });
      }
    },
    [createRule, applyRules],
  );
}

/** The question of the notice: by merchant ("Use Food › Bakery always for 'padaria'?") or,
 * for a description with only payment words, by amount ("Pix of R$ 180.00 in this account =
 * Cleaner?"). */
export function offerTitle(offer: LearnedRule): string {
  const a = offer.by_amount;
  if (!a) return t('regras-oferta-titulo', { categoria: offer.category_path, trecho: offer.key });
  return t('regras-oferta-valor-titulo', {
    meio: a.method,
    valor: formatMoney(Math.abs(a.amount), a.currency),
    // The category's own name reads better in a short question than the whole path.
    categoria: offer.category_path.split(' › ').pop() || offer.category_path,
  });
}

/** Call after a successful category change with the transactions that changed. */
export function useOfferRule() {
  const accept = useAcceptLearned();
  const { mutate: ignore } = useIgnoreLearnedRule();
  return useCallback(
    (ids: string[]) => {
      if (ids.length === 0) return;
      void call<LearnedRule | null>(
        'rules.offer_for_txn',
        ids.length === 1 ? { txn_id: ids[0] } : { txn_ids: ids },
      )
        .then((offer) => {
          if (!offer) return;
          toast({
            tone: 'info',
            title: offerTitle(offer),
            ...(offer.uncategorized > 0
              ? { description: t('regras-oferta-resolve', { n: offer.uncategorized }) }
              : {}),
            duration: 12_000,
            action: { label: t('regras-sugeridas-criar'), onClick: () => void accept(offer) },
            secondaryAction: {
              label: t('regras-sugeridas-ignorar'),
              onClick: () => ignore({ key: offer.key }),
            },
          });
        })
        // A suggestion that could not be computed is just not offered.
        .catch(() => undefined);
    },
    [accept, ignore],
  );
}
