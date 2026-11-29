/**
 * The quick window and the app shell (docs/quick-entry.md). In the dev browser and in tests
 * there is no second window: closing does nothing and "open Treasury" goes to the app's home.
 */
import { isTauri } from '@/api/client';

export async function closeQuickWindow(): Promise<void> {
  if (!isTauri()) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow()
    .close()
    .catch(() => undefined);
}

export async function showMainWindow(): Promise<void> {
  if (!isTauri()) {
    window.location.hash = '#/';
    return;
  }
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('show_main_window').catch(() => undefined);
}
