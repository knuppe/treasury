/**
 * Allocation by currency (`PortfolioSummary.by_currency`): each asset in the currency it is
 * quoted in, a stablecoin in the currency it is pegged to and the other crypto assets, which
 * follow no currency, in a line of their own.
 */
import type { PortfolioSummary } from '@/api/generated/PortfolioSummary';
import { InstrumentCard, Money, Private } from '@/design/components';
import { t } from '@/i18n';
import { formatMoney } from '@/lib/format';

import { Pct } from './components/Pct';

export function CurrencyAllocation({
  summary,
  index,
}: {
  summary: PortfolioSummary;
  index: string;
}) {
  const lines = summary.by_currency.filter((c) => c.market_value_base > 0);
  return (
    <InstrumentCard
      index={index}
      title={t('carteira-moeda-titulo')}
      footer={<span className="text-[12px] text-dim">{t('carteira-moeda-rodape')}</span>}
    >
      {lines.length === 0 ? (
        <p className="text-[12.5px] text-dim">{t('carteira-setor-vazio')}</p>
      ) : (
        <ul className="flex flex-col gap-2" aria-label={t('carteira-moeda-titulo')}>
          {lines.map((c) => (
            <li key={c.currency ?? '-'} className="flex flex-col gap-1">
              <span className="flex items-baseline gap-2 text-[13px]">
                <span className={c.currency ? 'text-fg' : 'text-dim italic'}>
                  {c.currency ?? t('carteira-moeda-cripto')}
                </span>
                {c.stablecoins_base > 0 ? (
                  <span className="text-[11px] text-dim">
                    <Private>
                      {t('carteira-moeda-stablecoins', {
                        valor: formatMoney(c.stablecoins_base, summary.base_currency),
                      })}
                    </Private>
                  </span>
                ) : null}
                <span className="grow" />
                <Money cents={c.market_value_base} currency={summary.base_currency} />
                <span className="num w-14 text-right">
                  <Pct value={c.weight} />
                </span>
              </span>
              <span className="h-1.5 w-full rounded-full bg-line/50">
                <span
                  className={
                    c.currency
                      ? 'block h-full rounded-full bg-accent'
                      : 'block h-full rounded-full bg-dim/60'
                  }
                  style={{ width: `${Math.max(1, c.weight * 100)}%` }}
                />
              </span>
            </li>
          ))}
        </ul>
      )}
    </InstrumentCard>
  );
}
