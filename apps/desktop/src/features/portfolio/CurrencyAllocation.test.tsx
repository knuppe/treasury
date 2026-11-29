/**
 * Stablecoins in the allocation: apart from the other crypto assets in the sector card and
 * counted in the currency they are pegged to in the currency card.
 */
import { render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import type { AssetBrief } from '@/api/generated/AssetBrief';
import type { PortfolioSummary } from '@/api/generated/PortfolioSummary';
import type { PositionView } from '@/api/generated/PositionView';
import { mockCall } from '@/api/mock';
import { stablePeg } from '@/api/mock/portfolio';
import { renderApp } from '@/test/renderApp';

import { CurrencyAllocation } from './CurrencyAllocation';
import { sectorSlices } from './SectorAllocation';
import { PORTFOLIO_UI_DEFAULTS, usePortfolioUi } from './state';
import { fixToday, quietCanvas } from './testing';

beforeAll(quietCanvas);
beforeEach(() => {
  fixToday();
  usePortfolioUi.setState({ ...PORTFOLIO_UI_DEFAULTS });
});
afterEach(() => {
  vi.useRealTimers();
});

function position(asset: Partial<AssetBrief> & { id: string }, value: number): PositionView {
  return {
    asset: {
      ticker: asset.id.toUpperCase(),
      name: asset.id,
      class: 'crypto',
      class_label: 'Cripto',
      currency: 'USD',
      ...asset,
    },
    market_value_base: value,
    cost_base: value,
    quantity: '1',
  } as PositionView;
}

const POSITIONS = [
  position({ id: 'usdc', stable_peg: 'USD' }, 40_000),
  position({ id: 'usdt', stable_peg: 'USD' }, 10_000),
  position({ id: 'eurc', stable_peg: 'EUR' }, 5_000),
  position({ id: 'btc' }, 30_000),
  position({ id: 'aapl', class: 'stock_us', class_label: 'Ações EUA' }, 15_000),
];

function summary(byCurrency: PortfolioSummary['by_currency']): PortfolioSummary {
  return {
    base_currency: 'BRL',
    positions: POSITIONS,
    by_currency: byCurrency,
  } as PortfolioSummary;
}

describe('stablecoins in the allocation', () => {
  it('the sector card keeps stablecoins apart from the other crypto, by peg', () => {
    const slices = sectorSlices(summary([]), (id) => (id === 'aapl' ? 'Tecnologia' : null));
    expect(slices.map((s) => [s.label, s.value, s.count])).toEqual([
      ['Tecnologia', 15_000, 1],
      ['Stablecoins (USD)', 50_000, 2],
      ['Cripto', 30_000, 1],
      ['Stablecoins (EUR)', 5_000, 1],
    ]);
  });

  it('the currency card counts a stablecoin in its peg and leaves crypto without a currency', () => {
    render(
      <CurrencyAllocation
        index="03b"
        summary={summary([
          { currency: 'USD', market_value_base: 65_000, weight: 0.65, stablecoins_base: 50_000 },
          { currency: null, market_value_base: 30_000, weight: 0.3, stablecoins_base: 0 },
          { currency: 'EUR', market_value_base: 5_000, weight: 0.05, stablecoins_base: 5_000 },
          { currency: 'GBP', market_value_base: 0, weight: 0, stablecoins_base: 0 },
        ])}
      />,
    );
    const items = within(screen.getByRole('list', { name: 'Por moeda' })).getAllByRole('listitem');
    expect(items).toHaveLength(3);
    expect(items[0]!.textContent).toContain('USD');
    expect(items[0]!.textContent).toMatch(/R\$\s500,00 em stablecoins/);
    expect(items[1]!.textContent).toContain('Cripto, sem moeda de referência');
    expect(items[1]!.textContent).not.toContain('stablecoins');
    expect(items[2]!.textContent).toMatch(/R\$\s50,00 em stablecoins/);
  });

  it('the mock summary mirrors the core: pegs by symbol and the lines add up to the total', async () => {
    expect(stablePeg({ class: 'crypto', ticker: 'USDC-USD' })).toBe('USD');
    expect(stablePeg({ class: 'crypto', ticker: 'brz' })).toBe('BRL');
    expect(stablePeg({ class: 'crypto', ticker: 'BTC' })).toBeUndefined();
    expect(stablePeg({ class: 'stock_us', ticker: 'USDT' })).toBeUndefined();
    renderApp('unlocked', {}, '#/carteira?aba=alocacao');
    const s = (await mockCall('portfolio.summary', {})) as PortfolioSummary;
    expect(s.by_currency.reduce((t, c) => t + c.market_value_base, 0)).toBe(s.market_value);
    // The crypto class is the coins with no reference currency plus the stablecoins, and the
    // sample's dollar stablecoin counts in the dollar line.
    const crypto = s.by_class.find((c) => c.class === 'crypto');
    const stable = s.by_currency.reduce((t, c) => t + c.stablecoins_base, 0);
    expect(s.by_currency.find((c) => c.currency === 'USD')?.stablecoins_base).toBe(stable);
    expect(stable).toBeGreaterThan(0);
    expect((s.by_currency.find((c) => c.currency === null)?.market_value_base ?? 0) + stable).toBe(
      crypto?.market_value_base,
    );
    const list = await screen.findByRole('list', { name: 'Por moeda' }, { timeout: 15_000 });
    expect(within(list).getByText('BRL')).toBeTruthy();
  });
});
