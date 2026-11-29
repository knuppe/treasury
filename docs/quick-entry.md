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
- **Locked vault**: the window still takes the note, reduced to the amount and the description
  (dated today), with one line saying that the vault is locked and that the note is kept on this
  computer, waiting to be confirmed when the vault is unlocked. Enter keeps it and clears the
  fields for the next one; the window shows how many notes are waiting. For the suggestions
  right away, "Desbloquear" shows the unlock form (password, Touch ID or the PIN: the unlock
  components of the lock screen, in a compact form; "Voltar para a anotação" goes back) and
  "Abrir o Treasury" brings up the main window. Recovery and restoring a backup need room and
  stay in the main window. Without a vault, the window only offers to open Treasury. See
  [Noting with the vault locked](#noting-with-the-vault-locked).
- **Today's allowance** appears at the top of the window too (hidden in privacy mode), the same
  number as the menu; never while the vault is locked.
- **Every level is the same**: the window has no technical fields; at the Basic level the hint
  and the confirmation use plain words (`lancamentos-rapido-dica.simples`: "gasto" instead of
  "lançamento"). The locked note cannot know the profile (it lives in the vault), so, like the
  lock screen, it uses the standard wording, written plainly for everyone.

## Noting with the vault locked

Approved trade-off: **the note is readable on this computer's disk until the vault is
unlocked**, then it moves into the vault (an Inbox item) and the plain copy is removed. The
vault's encryption and password are untouched: nothing of the vault is opened, read or stored
outside it to take the note.

- **The command** `quick.note {amount, description, date?}` (core
  `import/quick_pending.rs`) takes the amount in positive cents, the description and the date
  (default today) and answers only `{waiting}`, the number of notes waiting for this vault.
  `quick.waiting` gives the same count. Both work with the vault locked or unlocked, never open
  the vault and are refused to MCP clients; nothing reads the notes back while the vault is
  locked. They do not count as activity for the auto-lock.
- **Validated in the core**: amount above zero and at most 100,000,000.00; description of 1 to
  140 characters after cleaning (control characters become spaces, `;` becomes `,`, spaces
  collapse); a plausible date (`time::parse_record_date`); at most **100 notes waiting per
  vault**, beyond which the note is refused with a message asking to unlock and confirm the ones
  there. The line is read back with the quick note parser before it is written, so `#tag` and
  `@account` words work as in the phone notes (a description made only of them is refused).
- **The box**: `~/.treasury/quick-notes/<vault id>-<hash>.txt`, in the app's own data
  directory (never the Inbox folder, which may be synced to a cloud). The name carries the
  vault's id and the first 8 bytes of the SHA-256 of its file path, as listed in `config.toml`
  ([vaults.md](vaults.md)): a note taken for one vault never lands in another, even when an id is
  reused for another file. The folder is 0700 and the file 0600 (on Unix); each note rewrites it
  through a temporary file and a rename. One line per note in the quick note format
  ([inbox.md](inbox.md#quick-notes)): `2026-11-29;12,50;padaria`. Removing a vault from the list
  deletes its box.
- **Absorbing**: every Inbox read with the vault unlocked (the shell's 3-second routine and
  `import.inbox_list`, also with the folder watch off) takes the box as one Inbox item,
  "Anotado com o cofre bloqueado", of kind `quick_note`. From there it is an ordinary quick
  note: Transactions › Inbox, "Conferir e lançar", the same review as the phone notes, the account
  and category suggested from history at that moment, one by one or all at once, or "Descartar".
  Nothing becomes a transaction without the confirmation. A notice (`inbox://new`) says it
  arrived.
- **Crash safety**: absorbing renames the box to `<key>.<batch id>.absorbing` (new notes go to a
  new box from then on, so a batch never changes), stores the batch in the vault as an Inbox
  item whose hash comes from the batch id, and only then removes the batch file. A crash before
  the item is stored leaves the batch for the next read; a crash after it leaves a batch whose
  item already exists, so the next read only removes the file. Two batches with the same lines
  (the same coffee on two days) are both kept. Confirming is idempotent per line: the lines
  recorded are kept with the item (`inbox_note:<id>`) in the same transaction as the
  transactions, so a second confirmation (a double click, two windows) records nothing more.
- **Read-only sessions** (`treasury mcp` with the app closed) leave the box alone.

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
  allowance; the locked note and its count), and refuses `quick.*` to every other webview.
  `acl_tests.rs` checks the capability and that `quick.*` is the quick window's alone, `quick.rs`
  the list, and the UI test checks that the window calls nothing outside it (locked, only
  `quick.note`, `quick.waiting` and the vault status).
- Privacy mode is an interface preference: the menu does not know it and shows the amount
  whenever the vault is unlocked.

## In the code

- Shell: `apps/desktop/src-tauri/src/quick.rs` (window, list of commands, close behavior, tray),
  `login_item.rs` (open at login), `lib.rs` (single instance, `api_call`, setup, routines),
  `capabilities/quick.json`, `quick-commands.json`, `tauri.conf.json` (the main window starts
  hidden and the shell shows it, so `--quick` does not flash it).
- Core: `config.rs` (`ShellSettings`), `api/system.rs` (`system.shell_settings`,
  `system.set_shell_settings`, `quick.note`, `quick.waiting`), `import/quick_pending.rs` (the
  box, absorbing, tests in `quick_pending_tests.rs`), `import/inbox.rs` (`add_batch`,
  `scan_all`), `i18n::money_whole`.
- Interface: `src/features/quickEntry/` (window and tests), `vault/UnlockVault.tsx`
  (`CompactUnlock`), `features/settings/GeneralSections.tsx` (`ShellCard`),
  `api/hooks/lockedNotes.ts`, the mocks `api/mock/shell.ts` and `api/mock/lockedNotes.ts`
  (absorbed by the Inbox mock in `api/mock/import.ts`), the scenarios `e2e/z-quick-entry.spec.ts`
  and `e2e/z-quick-locked.spec.ts`.
- No migration.

## Manual checklist

The icon and the native windows cannot be tested automatically. With a release build:

macOS

1. The icon appears in the menu bar with the four items; locked, the second one says
   "Desbloquear para ver".
2. "Anotar gasto" opens the small window on top of other apps; locked, it shows the short note
   form, and "Desbloquear" then Touch ID unlocks it, and the menu then shows "Pode gastar hoje:
   R$ …" within a few seconds.
3. Locked, a note kept with Enter shows "1 anotação esperando"; `~/.treasury/quick-notes/` holds
   one 0600 file with the line. After unlocking, the note shows up in Transactions › Inbox within
   a few seconds (with the notice), the file is gone, and "Conferir e lançar" records it once.
4. An expense saved with Enter shows up in Transactions and undoes from the notice.
5. Esc closes the quick window; the app keeps running if the main window is open.
6. With "keep running" on, closing the main window hides it; the Dock icon and "Abrir o Treasury"
   bring it back. With it off, closing the main window quits and the icon goes away.
7. Leave the vault unlocked with the main window closed (keep running on): after the auto-lock
   time the menu goes back to "Desbloquear para ver", and an open quick window closes itself.
8. `…/Contents/MacOS/treasury --quick` with the app open shows the quick window; with the app
   closed, it opens only the quick window, and closing it quits.
9. "Open at login" creates the LaunchAgent and the app opens at the next login; turning it off
   removes the file.
10. Changing the language in Settings changes the menu texts.

Windows

1. The tray icon appears with the same items; left click opens the menu.
2. Items 2 to 8 above, with "Sair do Treasury" as the way out when the window is hidden.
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
- A note taken with the vault locked is plain text on the disk until the vault is unlocked (see
  [Noting with the vault locked](#noting-with-the-vault-locked)); a backup of the computer made
  meanwhile may copy it. It never carries an account or a category: those come at confirmation.
- The menu shows the amount even in privacy mode (see Security).
