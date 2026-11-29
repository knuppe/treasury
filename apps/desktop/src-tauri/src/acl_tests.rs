//! The app's ACL (capabilities `main-window` and `quick-window` + the command manifest from
//! `build.rs`): the `main` webview, on a page of the app itself, calls the app's commands; the
//! `quick` webview (docs/quick-entry.md) only what noting an expense needs. Any other webview
//! gets nothing, even on a local page; remote pages reach nothing either.

use tauri::WebviewUrl;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;

/// Same name as the real command (the ACL works by name); here it only replies.
#[tauri::command]
fn api_call() -> &'static str {
    "ok"
}

/// Same, for reading files from the Downloads folder.
#[tauri::command]
fn downloads_read() -> &'static str {
    "ok"
}

/// Same, for sending an imported file from Downloads to the Trash.
#[tauri::command]
fn downloads_trash() -> &'static str {
    "ok"
}

/// Same, for opening a link in the system browser.
#[tauri::command]
fn open_external() -> &'static str {
    "ok"
}

/// Same, for the test notification.
#[tauri::command]
fn system_notify() -> &'static str {
    "ok"
}

/// Same, for closing the app (terms of use screen).
#[tauri::command]
fn quit_app() -> &'static str {
    "ok"
}

/// Same, for the quick window asking for the main one.
#[tauri::command]
fn show_main_window() -> &'static str {
    "ok"
}

/// Same, for the Touch ID unlock (status and unlock).
#[tauri::command]
fn biometric_status() -> &'static str {
    "ok"
}

#[tauri::command]
fn unlock_biometric() -> &'static str {
    "ok"
}

fn request(cmd: &str, url: &str) -> InvokeRequest {
    InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url.parse().unwrap(),
        body: InvokeBody::default(),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    }
}

#[test]
fn only_the_main_webview_reaches_commands() {
    let app = mock_builder()
        .invoke_handler(tauri::generate_handler![
            api_call,
            downloads_read,
            downloads_trash,
            open_external,
            system_notify,
            quit_app
        ])
        .build(tauri::generate_context!(test = true))
        .unwrap();
    let main = tauri::WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .unwrap();
    let local = "tauri://localhost";
    let commands = [
        "api_call",
        "downloads_read",
        "downloads_trash",
        "open_external",
        "system_notify",
        "quit_app",
    ];
    for cmd in commands {
        assert!(
            get_ipc_response(&main, request(cmd, local)).is_ok(),
            "the interface calls {cmd}"
        );
    }
    // Remote page in the main webview (never happens, but it would gain nothing).
    assert!(get_ipc_response(&main, request("api_call", "https://golpe.com/")).is_err());

    // Another webview (different label), even with a local page: nothing.
    let other = tauri::WebviewWindowBuilder::new(
        &app,
        "outra",
        WebviewUrl::External("https://www.banco.com.br/".parse().unwrap()),
    )
    .build()
    .unwrap();
    for url in ["https://www.banco.com.br/", local] {
        let e = get_ipc_response(&other, request("api_call", url)).unwrap_err();
        assert!(e.to_string().contains("not allowed"), "{url}: {e}");
        for cmd in commands {
            assert!(
                get_ipc_response(&other, request(cmd, url)).is_err(),
                "{cmd} on {url}"
            );
        }
        // Plugins (events, dialogs) are not reachable either.
        for cmd in ["plugin:event|listen", "plugin:dialog|open"] {
            assert!(
                get_ipc_response(&other, request(cmd, url)).is_err(),
                "{cmd} on {url}"
            );
        }
    }
}

#[test]
fn the_quick_window_reaches_only_what_it_needs() {
    let app = mock_builder()
        .invoke_handler(tauri::generate_handler![
            api_call,
            downloads_read,
            downloads_trash,
            open_external,
            system_notify,
            quit_app,
            show_main_window,
            biometric_status,
            unlock_biometric
        ])
        .build(tauri::generate_context!(test = true))
        .unwrap();
    let quick = tauri::WebviewWindowBuilder::new(&app, "quick", WebviewUrl::default())
        .build()
        .unwrap();
    let local = "tauri://localhost";
    for cmd in [
        "api_call",
        "show_main_window",
        "biometric_status",
        "unlock_biometric",
    ] {
        assert!(
            get_ipc_response(&quick, request(cmd, local)).is_ok(),
            "the quick window calls {cmd}"
        );
    }
    // Files, links, notifications, quitting, dialogs and events: not for the quick window.
    for cmd in [
        "downloads_read",
        "downloads_trash",
        "open_external",
        "system_notify",
        "quit_app",
        "plugin:dialog|open",
        "plugin:dialog|save",
        "plugin:event|listen",
    ] {
        assert!(
            get_ipc_response(&quick, request(cmd, local)).is_err(),
            "{cmd} in the quick window"
        );
    }
    // A remote page in the quick webview gains nothing.
    assert!(get_ipc_response(&quick, request("api_call", "https://golpe.com/")).is_err());
}

/// The note kept outside the vault while it is locked (`quick.note`, `quick.waiting`): Tauri's
/// ACL lets the main and quick windows call `api_call`, and inside it the shell keeps these
/// commands for the quick window alone (docs/quick-entry.md).
#[test]
fn only_the_quick_window_notes_with_the_vault_locked() {
    for cmd in ["quick.note", "quick.waiting"] {
        assert!(crate::quick::webview_may_call("quick", cmd), "{cmd}");
        for label in ["main", "outra"] {
            assert!(
                !crate::quick::webview_may_call(label, cmd),
                "{cmd} in {label}"
            );
        }
    }
    // Reading the notes back is not in the quick window's list.
    for cmd in [
        "import.inbox_list",
        "import.inbox_file",
        "import.note_preview",
    ] {
        assert!(!crate::quick::webview_may_call("quick", cmd), "{cmd}");
    }
}
