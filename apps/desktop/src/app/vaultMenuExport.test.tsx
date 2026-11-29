import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import { mockCall } from '@/api/mock';
import { renderApp } from '@/test/renderApp';

async function openMenuAndExport(name: string) {
  const user = userEvent.setup();
  await user.click(await screen.findByRole('button', { name: /Cofres/ }, { timeout: 15_000 }));
  const dialog = await screen.findByRole('dialog', { name: 'Cofres' });
  await user.click(within(dialog).getByRole('button', { name }));
  // Settings › Data, with the export that warns it comes out unencrypted.
  expect(await screen.findByText(/sem criptografia/, {}, { timeout: 15_000 })).toBeTruthy();
  expect(window.location.hash).toContain('secao=dados');
  expect(screen.queryByRole('dialog', { name: 'Cofres' })).toBeNull();
}

describe('vault menu: export in plain sight', () => {
  it('opens Settings › Data', async () => {
    renderApp('unlocked', {}, '#/');
    await openMenuAndExport('Exportar meus dados…');
  });

  it('at the Basic level, in plain words', async () => {
    const { queryClient } = renderApp('unlocked', {}, '#/');
    await mockCall('profile.set', { level: 'iniciante', tone: 'simples' });
    await act(async () => {
      await queryClient.invalidateQueries();
    });
    await openMenuAndExport('Baixar uma cópia dos meus dados…');
  });
});
