/**
 * Fixed, variable, can be cut (`reports.spending_shape`), as the core
 * (`reports/spending_shape.rs`): the month's expenses of the month flow split into fixed
 * (recurrence, detected subscription charge or paid contract installment), can be cut (the rest
 * in Non-essential categories) and variable (everything else, uncategorized included). The
 * three parts add up to the dashboard's `flow.expense`. "Still to come" is the daily
 * allowance's `fixed_remaining`, only for the current month and the family.
 */
import type { Basis } from '@/api/generated/Basis';
import type { DailyAllowance } from '@/api/generated/DailyAllowance';
import type { SpendingShape } from '@/api/generated/SpendingShape';
import type { SubscriptionReport } from '@/api/generated/SubscriptionReport';
import { extraMockHandler } from '@/api/mockRegistry';
import { monthBounds } from '@/lib/months';

import { flowParts, Fx } from './engine';
import { BASE, category } from './fixture';
import { getLedger } from './ledger';
import { loanLinks } from './loanLinks';

function optional<T>(cmd: string): T | null {
  const handler = extraMockHandler(cmd);
  return handler ? (handler({}) as T) : null;
}

export function spendingShape(month: string, basis: Basis, memberId: string | null): SpendingShape {
  const { from, to } = monthBounds(month);
  const charges = new Set(
    (optional<SubscriptionReport>('subscriptions.list')?.items ?? []).flatMap((s) =>
      s.charges.map((c) => c.txn_id),
    ),
  );
  const loans = loanLinks();
  const fx = new Fx();
  const cut = new Set<string>();
  let fixed = 0;
  let fixedCanCut = 0;
  let variable = 0;
  let canCut = 0;
  for (const p of flowParts({
    from,
    to,
    basis,
    kind: 'expense',
    member_ids: memberId ? [memberId] : null,
  })) {
    const c = fx.convert(p.amount, p.txn.currency, p.txn.date);
    if (!c) continue;
    const v = -c.amount;
    const loan = loans.has(p.txn.id);
    const isFixed = loan || Boolean(p.txn.recurrence_id) || charges.has(p.txn.id);
    const cat = category(p.category_id);
    const nonEssential =
      !loan && Boolean(cat) && (cat?.spend_group ?? 'non_essential') === 'non_essential';
    if (isFixed) {
      fixed += v;
      if (nonEssential) fixedCanCut += v;
    } else if (nonEssential) {
      canCut += v;
      if (v !== 0 && p.category_id) cut.add(p.category_id);
    } else variable += v;
  }
  const current = month === getLedger().today.slice(0, 7);
  return {
    month,
    basis,
    currency: BASE,
    expense: fixed + variable + canCut,
    fixed,
    fixed_can_cut: fixedCanCut,
    variable,
    can_cut: canCut,
    can_cut_category_ids: [...cut].sort(),
    still_to_come:
      current && !memberId
        ? (optional<DailyAllowance>('forecast.daily_allowance')?.fixed_remaining ?? 0)
        : null,
    missing_fx: [...fx.missing].sort(),
    estimated: fx.estimated,
  };
}
