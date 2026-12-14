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
