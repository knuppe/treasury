/**
 * Brazil's consumption tax reform on the Consumption screen
 * (docs/brazil/consumption-tax-reform.md), only for a family living in Brazil:
 *
 * - `ReformSpendCard`: how the month's purchase items fall under the reform (zero rate,
 *   reduced, standard, or "depends on the product") and what the invoices itemize;
 * - `ProductTreatment`: the treatment of one product, on its detail.
 */
import type { FoodReformSpend } from '@/api/generated/FoodReformSpend';
import { useCountryFeatures } from '@/api/hooks/country';
import { useReformTreatment } from '@/api/hooks/taxBurden';
import { InstrumentCard, Money } from '@/design/components';
import { cx } from '@/design/cx';
import { TreatmentBadge } from '@/features/taxburden/Reform';
import { t } from '@/i18n';
import { formatMoney } from '@/lib/format';

const PARTS = [
  { key: 'zero', color: 'bg-accent', label: () => t('reforma-consumo-zero') },
  { key: 'reduced', color: 'bg-accent/50', label: () => t('reforma-consumo-reduzida') },
  { key: 'standard', color: 'bg-warning/70', label: () => t('reforma-consumo-cheia') },
  { key: 'uncertain', color: 'bg-line-strong', label: () => t('reforma-consumo-incerto') },
] as const;

/** The month's items by treatment: one bar, the amounts and what the invoices itemize. */
export function ReformSpendCard({ reform: r }: { reform: FoodReformSpend | null | undefined }) {
  const on = useCountryFeatures().tax_reform;
  if (!on || !r) return null;
  const total = PARTS.reduce((s, p) => s + Math.max(0, r[p.key]), 0);
  if (total <= 0) return null;
  const classified = r.zero + r.reduced + r.standard;
  const itemized = r.cbs + r.ibs + r.selective;
  return (
    <InstrumentCard index="06.14" title={t('reforma-consumo-titulo')}>
      <div className="flex flex-col gap-3">
        <p className="text-[12.5px] leading-relaxed text-dim">{t('reforma-consumo-texto')}</p>
        <div className="flex h-3 overflow-hidden rounded-full bg-surface-2" aria-hidden>
          {PARTS.map((p) => (
            <span
              key={p.key}
              className={p.color}
              style={{ width: `${(Math.max(0, r[p.key]) / total) * 100}%` }}
            />
          ))}
        </div>
        <ul className="flex flex-col gap-1 text-[13px]" aria-label={t('reforma-consumo-titulo')}>
          {PARTS.map((p) => (
            <li key={p.key} className="flex items-center justify-between gap-3">
              <span className="flex items-center gap-2">
                <span className={cx('size-2.5 rounded-full', p.color)} />
                {p.label()}
              </span>
              <span>
                <Money cents={r[p.key]} />{' '}
                <span className="text-dim">· {Math.round((r[p.key] / total) * 100)}%</span>
              </span>
            </li>
          ))}
        </ul>
        {classified > 0 ? (
          <p className="text-[12px] leading-snug text-dim">
            {t('reforma-consumo-da-nota', {
              pct: `${Math.round((r.from_invoice / classified) * 100)}%`,
            })}
          </p>
        ) : null}
        {itemized > 0 ? (
          <p className="text-[12px] leading-snug text-dim">
            {t('reforma-consumo-destacado', {
              cbs: formatMoney(r.cbs),
              ibs: formatMoney(r.ibs),
              seletivo: formatMoney(r.selective),
            })}
          </p>
        ) : null}
        {r.selective_spent > 0 ? (
          <p className="text-[12px] leading-snug text-dim">
            {t('reforma-consumo-seletivo', { valor: formatMoney(r.selective_spent) })}
          </p>
        ) : null}
      </div>
    </InstrumentCard>
  );
}

/** How the reform treats one product: by its latest invoice or, without one, by its category. */
export function ProductTreatment({ productId }: { productId: string }) {
  const on = useCountryFeatures().tax_reform;
  const q = useReformTreatment(on ? { product_id: productId } : null);
  if (!on || !q.data) return null;
  return (
    <p className="mb-3 flex flex-wrap items-baseline gap-x-2 text-[12.5px] text-dim">
      <span>{t('reforma-produto')}:</span>
      <TreatmentBadge treatment={q.data} />
    </p>
  );
}
