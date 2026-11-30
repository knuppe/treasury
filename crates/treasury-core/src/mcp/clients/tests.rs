use super::*;

#[test]
fn a_new_pair_is_noticed_once_and_dismissed() {
    let dir = tempfile::tempdir().unwrap();
    let db = crate::storage::Db::create(
        &dir.path().join("t.db"),
        "senha-de-teste",
        crate::vault::KDF_TEST,
    )
    .unwrap();
    let c = db.conn();
    assert!(
        note(
            c,
            "Cliente A",
            Some("/Applications/A.app/Contents/MacOS/A"),
            Some(10)
        )
        .unwrap()
    );
    assert!(
        !note(
            c,
            "Cliente A",
            Some("/Applications/A.app/Contents/MacOS/A"),
            Some(11)
        )
        .unwrap()
    );
    // Same name, another program: new (someone impersonating the known client).
    assert!(note(c, "Cliente A", Some("/tmp/script"), Some(12)).unwrap());
    let list = notices(c).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].program.as_deref(), Some("/tmp/script"));
    assert_eq!(list[1].pid, Some(12));
    dismiss(c).unwrap();
    assert!(notices(c).unwrap().is_empty());
    assert!(!note(c, "Cliente A", Some("/tmp/script"), None).unwrap());
}

/// The test process itself is "our binary": what shows up is the parent (cargo).
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn the_peer_program_is_read_from_the_system() {
    let me = std::process::id() as i32;
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().into_owned();
    assert!(proc::path(me).unwrap().ends_with(&name));
    let parent = proc::parent(me).unwrap();
    let (path, pid) = peer_program(Some(me));
    assert_eq!(pid, Some(parent));
    assert!(path.is_some());
    assert_eq!(peer_program(None), (None, None));
}
