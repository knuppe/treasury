# Quick entry: noting an expense from the menu bar

A small window to note an expense in a few seconds, without opening the whole app: the amount,
what it was for, Enter. It opens from the Treasury icon in the macOS menu bar or the Windows tray
("Anotar gasto"), or with the command `treasury --quick`, which is also the way in on Linux. The
same menu shows how much the family can still spend today, while the vault is unlocked.

## The quick window

- **Route `/rapido`** of the same interface, in a window of its own (label `quick`): about
  440 × 500, always on top, without a taskbar entry, closed with Esc.
- **Fields**: amount, description, account and the category. Typing the description offers the
  similar transactions of the family's history (`transactions.suggest`, the same completion as the
  transaction dialog); picking one fills the account, the category and, if still empty, the last
  amount. Without a pick, the account is the first open checking account.
- **Enter saves** a normal manual expense dated today through `transactions.create`: it enters
  the history (change set) and the notice that follows offers to undo it, as any other change.
  The fields clear for the next one.
- **Locked vault**: the same window asks for the master password, Touch ID or the PIN first (the
  unlock components of the lock screen, in a compact form). Recovery and restoring a backup need
  room and stay in the main window: the link brings it up. Without a vault, the window only offers
  to open Treasury.
- **Today's allowance** appears at the top of the window too (hidden in privacy mode), the same
  number as the menu.
- **Every level is the same**: the window has no technical fields; at the Basic level the hint
  and the confirmation use plain words (`lancamentos-rapido-dica.simples`: "gasto" instead of
  "lançamento").

## `treasury --quick`

- With the app closed, it starts the app with only the quick window; the main window stays
  hidden until "Abrir o Treasury". Closing the quick window then quits the app, unless "keep
  running" is on.
- With the app open, the single-instance plugin hands the argument to the running app, which
  shows the quick window.
- On Linux there is no tray icon here: the person binds a system keyboard shortcut to the
  command (GNOME: Settings › Keyboard › Custom shortcuts; KDE: Shortcuts › Custom). On macOS the
  binary is `/Applications/Treasury.app/Contents/MacOS/treasury`, for a shortcut made with
  Shortcuts or another launcher. A global shortcut inside the app is out of scope.

## The menu bar and tray icon

macOS and Windows only, through the `tray-icon` feature of Tauri (the dependency is declared only
for those two systems, so Linux does not build `libappindicator`). Items:

1. **Anotar gasto**: opens the quick window.
2. **Pode gastar hoje: R$ 84**: `forecast.daily_allowance` (`today_left`, in whole units of the
   currency, rounded toward zero). Locked, it says "Desbloquear para ver"; with no income in the
   month, it says so. A click brings up the main window.
3. **Abrir o Treasury**: shows the main window.
4. **Sair do Treasury**: quits (with "keep running" there is no other way out on Windows).

Rules:

- The amount exists only in the text of the menu item, in memory. Nothing from the vault is
  written outside it to feed the menu; locked, the text goes back to "Desbloquear para ver".
- The item is refreshed after unlocking and locking, after every write (the `data://changed`
  events) and on the shell's 30-second routine. The refresh calls the core as `System`, so it is
  not activity: it never postpones the auto-lock.
- The texts follow the installation's language (`casca-bandeja-*` in `casca.ftl`, read with
  `i18n::t` like the macOS app menu) and change with it.

## Keep running and open at login

Both in Settings › Preferences › "Barra de menus e início", off by default, per installation in
`config.toml` (`keep_running`, `open_at_login`), because the shell reads them with the vault
locked (`system.shell_settings`, `system.set_shell_settings`).

- **Keep running when the window is closed** (macOS and Windows): closing the main window hides
  it; the icon stays and the Dock icon or the menu brings the window back. Off, closing the main
  window quits as before, closing the quick window too; the icon goes away with the app. Linux
  does not offer it: without the icon nothing would be left on screen.
- **Open at login**: written by the app, without a plugin. macOS: a LaunchAgent
  (`~/Library/LaunchAgents/io.github.knuppe.treasury.plist`) that runs `open -a` on the bundle.
  Windows: the value `io.github.knuppe.treasury` in
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, through `reg.exe`. Linux: an autostart
  entry in `~/.config/autostart` (or `$XDG_CONFIG_HOME`), pointing at the AppImage file when
  there is one. The shell makes the entry match the setting on every start (a moved or updated
  app keeps the right path) and when the setting changes. Development builds never touch it.
- The old "Manter rotinas na bandeja" switch (`close_to_tray`, in the vault) was never read by the
  shell; it left Settings and the field stays only so saved settings still parse.

## Security

- **Auto-lock**: the vault still locks on schedule with the main window closed. The core counts
  inactivity itself (`Api::tick`, every 30 s, from the last command of the interface), and the
  main window keeps its `AutoLock` while hidden. The quick window does not lock the vault on its
  own timer (it would lock it while the person works in the main window): after the same idle
  time it closes itself, and it reads `vault.status` every 30 s (handled before the activity
  clock, so the reading is not activity) to show the unlock form after a lock made elsewhere,
  dropping the cached data as the main window does. Typing in it postpones the core's lock, as
  in the main window (`vault.touch`). Locking by sleep or screen lock (item 3 of
  [local-security.md](local-security.md)) is unchanged.
- **ACL**: the quick window has its own capability (`capabilities/quick.json`): `api_call`, the
  Touch ID unlock, secure input for the password field, `show_main_window`, closing itself and
  content protection. No files, links, notifications, dialogs or events. On top of that,
  `api_call` refuses for the `quick` webview any core command outside
  `src-tauri/quick-commands.json` (vault status, unlock, lock and touch; accounts, members and the
  profile to read; suggestions, creating a transaction, the last change and its undo; the
  allowance). `acl_tests.rs` checks the capability, `quick.rs` the list, and the UI test checks that
  the window calls nothing outside it.
- Privacy mode is an interface preference: the menu does not know it and shows the amount
  whenever the vault is unlocked.

## In the code

- Shell: `apps/desktop/src-tauri/src/quick.rs` (window, list of commands, close behavior, tray),
  `login_item.rs` (open at login), `lib.rs` (single instance, `api_call`, setup, routines),
  `capabilities/quick.json`, `quick-commands.json`, `tauri.conf.json` (the main window starts
  hidden and the shell shows it, so `--quick` does not flash it).
- Core: `config.rs` (`ShellSettings`), `api/system.rs` (`system.shell_settings`,
  `system.set_shell_settings`), `i18n::money_whole`.
- Interface: `src/features/quickEntry/` (window and tests), `vault/UnlockVault.tsx`
  (`CompactUnlock`), `features/settings/GeneralSections.tsx` (`ShellCard`), the mock
  `api/mock/shell.ts`, the scenario `e2e/z-quick-entry.spec.ts`.
- No migration.

## Manual checklist

The icon and the native windows cannot be tested automatically. With a release build:

macOS

1. The icon appears in the menu bar with the four items; locked, the second one says
   "Desbloquear para ver".
2. "Anotar gasto" opens the small window on top of other apps; locked, Touch ID unlocks it, and
   the menu then shows "Pode gastar hoje: R$ …" within a few seconds.
3. An expense saved with Enter shows up in Transactions and undoes from the notice.
4. Esc closes the quick window; the app keeps running if the main window is open.
5. With "keep running" on, closing the main window hides it; the Dock icon and "Abrir o Treasury"
   bring it back. With it off, closing the main window quits and the icon goes away.
6. Leave the vault unlocked with the main window closed (keep running on): after the auto-lock
   time the menu goes back to "Desbloquear para ver", and an open quick window closes itself.
7. `…/Contents/MacOS/treasury --quick` with the app open shows the quick window; with the app
   closed, it opens only the quick window, and closing it quits.
8. "Open at login" creates the LaunchAgent and the app opens at the next login; turning it off
   removes the file.
9. Changing the language in Settings changes the menu texts.

Windows

1. The tray icon appears with the same items; left click opens the menu.
2. Items 2 to 7 above, with "Sair do Treasury" as the way out when the window is hidden.
3. "Open at login" creates the value in `HKCU\…\Run` and removes it when turned off.

Linux

1. No tray icon; Settings does not offer "keep running".
2. A system shortcut bound to `treasury --quick` opens the quick window with the app closed or
   open (single instance).
3. "Open at login" creates `~/.config/autostart/io.github.knuppe.treasury.desktop` pointing at
   the AppImage (or the installed binary).

## Limitations

- No global keyboard shortcut inside the app; on every system, a shortcut made in the system for
  `treasury --quick` does the job.
- The macOS menu bar icon is the app icon in color, not a monochrome template image.
- Expenses only, dated today; income, transfers, installments and other dates stay in the
  transaction dialog of the main window.
- The menu shows the amount even in privacy mode (see Security).
