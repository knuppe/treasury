//! Quick entry (docs/quick-entry.md): the small "Anotar gasto" window (route `/rapido`), the
//! menu bar icon on macOS and the tray icon on Windows, and what closing the main window does.
//!
//! - The quick window has its own capability (`capabilities/quick.json`) and, through
//!   `api_call`, reaches only the core commands in `quick-commands.json`.
//! - `treasury --quick` opens it: on a first launch directly, with the app already open
//!   through the single-instance plugin. On Linux, which has no tray here, that command is the
//!   way in (the person binds a system shortcut to it).
//! - The menu shows today's allowance only while the vault is unlocked. The text lives in the
//!   menu item, in memory; nothing from the vault is written outside it.
//! - "Keep running" (`config.toml`, off by default): closing the main window hides it and the
//!   icon stays. Off, closing it quits as it always did.

use std::sync::LazyLock;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};

/// Label of the quick window (capability `quick-window`).
pub const LABEL: &str = "quick";
/// Command-line flag that opens the quick window.
pub const FLAG: &str = "--quick";

/// Core commands the quick window may call (the UI tests read the same file).
static COMMANDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../quick-commands.json")).expect("quick-commands.json")
});

/// Whether the quick window may call this core command.
pub fn allows(cmd: &str) -> bool {
    COMMANDS.iter().any(|c| c == cmd)
}

/// Whether a webview may call this core command: the quick window only its list; the others
/// everything but the `quick.*` commands (the note kept outside the vault while it is locked),
/// which only the quick window needs.
pub fn webview_may_call(label: &str, cmd: &str) -> bool {
    if label == LABEL {
        allows(cmd)
    } else {
        !cmd.starts_with("quick.")
    }
}

/// Whether the arguments of a launch ask for the quick window.
pub fn wants_quick<S: AsRef<str>>(args: &[S]) -> bool {
    args.iter().any(|a| a.as_ref() == FLAG)
}

/// Shows the quick window (creates it the first time, or after it was closed).
pub fn open(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html#/rapido".into()))
        .title(treasury_core::i18n::t("casca-bandeja-anotar"))
        .inner_size(440.0, 500.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .background_color(tauri::window::Color(7, 11, 15, 255))
        .theme(Some(tauri::Theme::Dark))
        .build();
    match built {
        Ok(w) => {
            let _ = w.set_focus();
        }
        Err(e) => tracing::warn!("quick window: {e}"),
    }
}

/// Brings the main window back (from the menu, the quick window or a second launch).
pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// The quick window asks for the main one (unlock with recovery, a damaged vault, no vault).
#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    show_main(&app);
}

/// The "keep running" setting (off when the file cannot be read).
fn keep_running(app: &AppHandle) -> bool {
    app.try_state::<crate::AppState>().is_some_and(|s| {
        treasury_core::config::shell_settings(&s.api.paths().config_path).keep_running
    })
}

/// Window events: the main window hides instead of closing when the app keeps running; the
/// quick window, closed while nothing else is on screen, quits the app unless it keeps running.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match (window.label(), event) {
        ("main", WindowEvent::CloseRequested { api, .. }) => {
            if keep_running(app) {
                api.prevent_close();
                let _ = window.hide();
                if let Some(q) = app.get_webview_window(LABEL) {
                    let _ = q.close();
                }
            } else if let Some(q) = app.get_webview_window(LABEL) {
                // As before: closing the main window quits, even with the quick one open.
                let _ = q.destroy();
            }
        }
        (LABEL, WindowEvent::Destroyed) => {
            let main_visible = app
                .get_webview_window("main")
                .and_then(|w| w.is_visible().ok())
                .unwrap_or(false);
            if !main_visible && !keep_running(app) {
                app.exit(0);
            }
        }
        _ => {}
    }
}

/// Text of the allowance item from the `forecast.daily_allowance` answer (`None`: locked).
fn allowance_text(answer: Option<&serde_json::Value>) -> String {
    use treasury_core::i18n;
    let Some(v) = answer else {
        return i18n::t("casca-bandeja-desbloquear");
    };
    if v["status"] == "no_income" {
        return i18n::t("casca-bandeja-sem-receita");
    }
    let cents = v["today_left"].as_i64().unwrap_or(0);
    let currency = v["currency"].as_str().unwrap_or("BRL");
    i18n::t_args(
        "casca-bandeja-pode-gastar",
        &i18n::args(&[(
            "valor",
            i18n::money_whole(i18n::current(), cents, currency).into(),
        )]),
    )
}

/// Today's allowance for the menu. Called as `System`: a refresh is not activity, so it never
/// postpones the auto-lock.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn allowance_label(api: &treasury_core::SharedApi) -> String {
    if !api.is_unlocked() {
        return allowance_text(None);
    }
    let answer = api
        .call_as(
            &treasury_core::Actor::System,
            "forecast.daily_allowance",
            serde_json::Value::Null,
        )
        .ok();
    allowance_text(answer.as_ref())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod tray {
    use std::sync::atomic::{AtomicBool, Ordering};

    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::TrayIconBuilder;
    use tauri::{AppHandle, Manager, Wry};
    use treasury_core::i18n::t;

    /// The menu items whose text changes (allowance, language).
    pub struct TrayItems {
        quick: MenuItem<Wry>,
        allowance: MenuItem<Wry>,
        open: MenuItem<Wry>,
        quit: MenuItem<Wry>,
        refreshing: AtomicBool,
    }

    pub fn setup(app: &AppHandle) -> tauri::Result<()> {
        let quick = MenuItem::with_id(app, "quick", t("casca-bandeja-anotar"), true, None::<&str>)?;
        let allowance = MenuItem::with_id(
            app,
            "allowance",
            t("casca-bandeja-desbloquear"),
            true,
            None::<&str>,
        )?;
        let open = MenuItem::with_id(app, "open", t("casca-bandeja-abrir"), true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", t("casca-bandeja-sair"), true, None::<&str>)?;
        let menu = Menu::with_items(
            app,
            &[
                &quick,
                &allowance,
                &PredefinedMenuItem::separator(app)?,
                &open,
                &PredefinedMenuItem::separator(app)?,
                &quit,
            ],
        )?;
        let mut builder = TrayIconBuilder::with_id("treasury")
            .tooltip("Treasury")
            .menu(&menu)
            .show_menu_on_left_click(true)
            .on_menu_event(|app, e| match e.id().as_ref() {
                "quick" => super::open(app),
                // Unlocked, the dashboard has the details; locked, the main window unlocks.
                "allowance" | "open" => super::show_main(app),
                "quit" => app.exit(0),
                _ => {}
            });
        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }
        builder.build(app)?;
        app.manage(TrayItems {
            quick,
            allowance,
            open,
            quit,
            refreshing: AtomicBool::new(false),
        });
        Ok(())
    }

    pub fn refresh(app: &AppHandle) {
        let Some(items) = app.try_state::<TrayItems>() else {
            return;
        };
        // One refresh at a time: an import writes many rows in a row.
        if items.refreshing.swap(true, Ordering::AcqRel) {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let Some(state) = app.try_state::<crate::AppState>() else {
                return;
            };
            let api = state.api.clone();
            let text = tauri::async_runtime::spawn_blocking(move || super::allowance_label(&api))
                .await
                .unwrap_or_else(|_| super::allowance_text(None));
            if let Some(items) = app.try_state::<TrayItems>() {
                let _ = items.allowance.set_text(text);
                items.refreshing.store(false, Ordering::Release);
            }
        });
    }

    pub fn relabel(app: &AppHandle) {
        if let Some(items) = app.try_state::<TrayItems>() {
            let _ = items.quick.set_text(t("casca-bandeja-anotar"));
            let _ = items.open.set_text(t("casca-bandeja-abrir"));
            let _ = items.quit.set_text(t("casca-bandeja-sair"));
        }
        refresh(app);
    }
}

/// Creates the menu bar / tray icon (macOS and Windows; nothing on Linux).
pub fn setup_tray(app: &AppHandle) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if let Err(e) = tray::setup(app) {
        tracing::warn!("tray icon: {e}");
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = app;
}

/// Updates the allowance item (after unlocking, locking, a write, or on the routine tick).
pub fn refresh_tray(app: &AppHandle) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    tray::refresh(app);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = app;
}

/// The installation language changed: the menu follows.
pub fn relabel_tray(app: &AppHandle) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    tray::relabel(app);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_window_reaches_only_what_it_needs() {
        for cmd in [
            "vault.status",
            "vault.unlock",
            "vault.unlock_pin",
            "transactions.suggest",
            "transactions.create",
            "changes.undo",
        ] {
            assert!(allows(cmd), "{cmd}");
        }
        for cmd in [
            "transactions.delete",
            "vault.change_password",
            "vault.unlock_keychain",
            "backup.restore",
            "export.run",
            "mcp.create_key",
            "system.set_shell_settings",
            "settings.set",
            "import.inbox_list",
            "import.note_preview",
        ] {
            assert!(!allows(cmd), "{cmd}");
        }
    }

    #[test]
    fn only_the_quick_window_notes_with_the_vault_locked() {
        for cmd in ["quick.note", "quick.waiting"] {
            assert!(allows(cmd), "{cmd}");
            assert!(webview_may_call(LABEL, cmd), "{cmd}");
            assert!(!webview_may_call("main", cmd), "{cmd} in the main window");
        }
        assert!(webview_may_call("main", "transactions.create"));
        assert!(!webview_may_call(LABEL, "import.inbox_list"));
    }

    #[test]
    fn the_flag_opens_the_quick_window() {
        assert!(wants_quick(&[
            "/Applications/Treasury.app/x/treasury",
            "--quick"
        ]));
        assert!(!wants_quick(&["treasury"]));
        assert!(!wants_quick(&["treasury", "--quickly"]));
    }

    #[test]
    fn the_menu_shows_the_amount_only_with_an_answer() {
        let locked = allowance_text(None);
        assert!(!locked.contains("R$"), "{locked}");
        let open = allowance_text(Some(&serde_json::json!({
            "status": "ok", "today_left": 8_499, "currency": "BRL"
        })));
        assert!(open.contains("R$ 84"), "{open}");
        assert!(!open.contains("84,99"), "{open}");
        let no_income = allowance_text(Some(&serde_json::json!({
            "status": "no_income", "today_left": 0, "currency": "BRL"
        })));
        assert!(!no_income.contains("R$"), "{no_income}");
    }
}
