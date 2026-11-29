import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import { mockCall } from '@/api/mock';
import type { DataSources } from '@/api/generated/DataSources';
import { renderApp } from '@/test/renderApp';

describe('Settings › Data sources › CoinGecko', () => {
  it('stores the optional Demo key, never shows it back and removes it', async () => {
    const user = userEvent.setup();
    renderApp('unlocked', {}, '#/ajustes?secao=fontes');
    const card = await screen.findByRole('region', { name: /CoinGecko/ }, { timeout: 15_000 });
    // Works without a key: the text says what the key changes.
    expect(within(card).getByText(/Sem chave, o app usa a API pública/)).toBeTruthy();
    expect(within(card).getByText('não cadastrada')).toBeTruthy();
    const save = within(card).getByRole('button', { name: 'Salvar chave' });
    await user.type(within(card).getByLabelText('Chave da CoinGecko'), 'curta');
    expect(save).toHaveProperty('disabled', true);
    await user.clear(within(card).getByLabelText('Chave da CoinGecko'));
    await user.type(within(card).getByLabelText('Chave da CoinGecko'), 'CG-chave-inventada-123');
    await user.click(save);
    expect(await screen.findByText('Chave da CoinGecko cadastrada')).toBeTruthy();
    expect(await within(card).findByText('cadastrada')).toBeTruthy();
    expect(card.textContent).not.toContain('CG-chave-inventada-123');
    expect(((await mockCall('market.data_sources', {})) as DataSources).coingecko_key_set).toBe(
      true,
    );
    await user.click(within(card).getByRole('button', { name: 'Remover' }));
    expect(await screen.findByText('Chave da CoinGecko removida')).toBeTruthy();
    expect(((await mockCall('market.data_sources', {})) as DataSources).coingecko_key_set).toBe(
      false,
    );
  });
});
