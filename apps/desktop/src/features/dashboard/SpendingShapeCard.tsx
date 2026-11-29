/**
 * Fixed, variable, can be cut (docs/spending-shape.md): the month's expenses of the dashboard
 * split three ways, with the subscriptions one could cancel inside the fixed part and the fixed
 * bills still due beside the total (never added to it). Shown at every level, plain wording at
 * Basic through the `.simples` variants.
 */
import { useNavigate } from 'react-router';

import type { Basis } from '@/api/generated/Basis';
import { useSpendingShape } from '@/api/hooks/reports';
import { useViewAs } from '@/app/viewAs';
import { Button, Icon, InstrumentCard, Money, Private } from '@/design/components';
import { capitalize } from '@/features/reports/controls';
import { categoryDrill } from '@/features/reports/model/drill';
import { t } from '@/i18n';
import { formatMonthLong, formatPercent } from '@/lib/format';
import { monthBounds } from '@/lib/months';
import { txnLink } from '@/lib/txnLink';

const PARTS = [
  { key: 'fixed', label: 'painel-forma-fixo', hint: 'painel-forma-fixo-dica', bar: 'bg-accent' },
  {
    key: 'variable',
    label: 'painel-forma-variavel',
    hint: 'painel-forma-variavel-dica',
    bar: 'bg-line-strong',
  },
  {
    key: 'can_cut',
    label: 'painel-forma-cortar',
    hint: 'painel-forma-cortar-dica',
    bar: 'bg-warning',
  },
] as const;

export function SpendingShapeCard({
  month,
  basis,
  index,
  className,
}: {
  month: string;
  /** The dashboard's basis when chosen; omitted, the core uses the same default. */
  basis?: Basis | null;
  index: string;
  className?: string;
}) {
  const navigate = useNavigate();
  const { memberId } = useViewAs();
  const query = useSpendingShape({
    month,
    ...(basis ? { basis } : {}),
    ...(memberId ? { member_id: memberId } : {}),
  });
  const s = query.data;
  const period = monthBounds(month);
  return (
    <InstrumentCard
      index={index}
      title={t('painel-forma')}
      className={className}
      footer={
        s
          ? [
              { label: t('painel-forma-total'), value: <Money cents={s.expense} /> },
              { label: t('painel-periodo'), value: capitalize(formatMonthLong(month)) },
            ]
          : undefined
      }
    >
      {!s ? (
        <p className="text-[13px] text-dim">{t('painel-forma-carregando')}</p>
      ) : s.expense === 0 && s.fixed === 0 && s.variable === 0 && s.can_cut === 0 ? (
        <p className="text-[13px] text-dim">{t('painel-forma-vazio')}</p>
      ) : (
        <div className="flex flex-col gap-3">
          <div
            role="img"
            aria-label={t('painel-forma-barra')}
            className="flex h-2.5 w-full overflow-hidden rounded-[2px] bg-line/50"
          >
            {s.expense > 0
              ? PARTS.map((p) => {
                  const v = Math.max(0, s[p.key]);
                  return v > 0 ? (
                    <span
                      key={p.key}
                      className={`block h-full ${p.bar}`}
                      style={{ width: `${(v / s.expense) * 100}%` }}
                    />
                  ) : null;
                })
              : null}
          </div>
          <dl className="flex flex-col gap-2.5">
            {PARTS.map((p) => (
              <div key={p.key} className="flex flex-col gap-0.5" data-part={p.key}>
                <div className="flex items-baseline justify-between gap-3 text-[13px]">
                  <dt className="flex items-center gap-2 text-fg">
                    <span aria-hidden className={`size-2 shrink-0 rounded-[2px] ${p.bar}`} />
                    {t(p.label)}
                  </dt>
                  <dd className="num shrink-0 text-fg">
                    <Money cents={s[p.key]} estimated={s.estimated} />
                    {s.expense > 0 ? (
                      <span className="ml-2 text-[11.5px] text-dim">
                        <Private>{formatPercent(s[p.key] / s.expense, { decimals: 0 })}</Private>
                      </span>
                    ) : null}
                  </dd>
                </div>
                <p className="text-[12px] text-dim">{t(p.hint)}</p>
                {p.key === 'fixed' && s.fixed_can_cut > 0 ? (
                  <p className="flex items-baseline justify-between gap-3 pl-4 text-[12.5px] text-dim">
                    <span>{t('painel-forma-fixo-cortar')}</span>
                    <Money cents={s.fixed_can_cut} />
                  </p>
                ) : null}
                {p.key === 'can_cut' && s.can_cut_category_ids.length > 0 ? (
                  <div>
                    <Button
                      size="sm"
                      variant="ghost"
                      iconRight={<Icon name="arrowRight" size={12} />}
                      onClick={() =>
                        void navigate(
                          txnLink(
                            categoryDrill(
                              {
                                period,
                                basis: s.basis,
                                memberIds: memberId ? [memberId] : null,
                              },
                              s.can_cut_category_ids,
                            ),
                          ),
                        )
                      }
                    >
                      {t('painel-forma-ver-cortar')}
                    </Button>
                  </div>
                ) : null}
              </div>
            ))}
          </dl>
          {s.still_to_come !== null && s.still_to_come > 0 ? (
            <div
              className="flex flex-col gap-0.5 border-t border-line pt-3"
              data-part="still_to_come"
            >
              <div className="flex items-baseline justify-between gap-3 text-[13px]">
                <span className="text-fg">{t('painel-forma-ainda-vem')}</span>
                <Money cents={s.still_to_come} className="num text-fg" />
              </div>
              <p className="text-[12px] text-dim">{t('painel-forma-ainda-vem-dica')}</p>
            </div>
          ) : null}
        </div>
      )}
    </InstrumentCard>
  );
}
