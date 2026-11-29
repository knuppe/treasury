/**
 * Mock of `system.shell_settings` and `system.set_shell_settings` (docs/quick-entry.md): keep
 * running in the menu bar and open at login, which the core keeps in `config.toml`, outside
 * the vault. The mock behaves like macOS (the icon exists).
 */
import type { ShellSettings } from '@/api/generated/ShellSettings';

import { onMockReset, registerMockHandlers } from '../mockRegistry';

const DEFAULTS: ShellSettings = { keep_running: false, open_at_login: false, tray: true };
let settings: ShellSettings = { ...DEFAULTS };

onMockReset(() => {
  settings = { ...DEFAULTS };
});

registerMockHandlers({
  'system.shell_settings': () => ({ ...settings }),
  'system.set_shell_settings': (args) => {
    if (typeof args.keep_running !== 'boolean' || typeof args.open_at_login !== 'boolean')
      throw new Error('keep_running and open_at_login are required');
    settings = {
      keep_running: settings.tray && args.keep_running,
      open_at_login: args.open_at_login,
      tray: settings.tray,
    };
    return { ...settings };
  },
});
