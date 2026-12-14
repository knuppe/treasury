use super::*;

#[test]
fn each_package_needs_its_own_format() {
    assert_eq!(kind_of(&[0x1f, 0x8b, 8, 0]), Some(Kind::Gzip));
    assert_eq!(kind_of(b"\x7fELF\x02\x01"), Some(Kind::Elf));
    assert_eq!(kind_of(b"!<arch>\ndebian-binary   "), Some(Kind::Deb));
    assert_eq!(kind_of(&[0xed, 0xab, 0xee, 0xdb, 3]), Some(Kind::Rpm));
    assert_eq!(kind_of(b"MZ\x90\0"), Some(Kind::Exe));
    assert_eq!(
        kind_of(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0]),
        Some(Kind::Msi)
    );
    assert_eq!(kind_of(b"<html>"), None);
    // A .deb in place of the AppImage does not reach the installer.
    let r = install(
        Installer::AppImage,
        "9.9.9",
        b"!<arch>\ndebian-binary",
        None,
    );
    assert!(matches!(r, Err(Failure::Failed(_))));
}

#[test]
fn scratch_dirs_are_private_and_go_away() {
    let base = std::env::temp_dir();
    let dir = private_dir(&base, "treasury-teste-").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
    drop(Scratch {
        dir: dir.clone(),
        keep: false,
    });
    assert!(!dir.exists());
}
