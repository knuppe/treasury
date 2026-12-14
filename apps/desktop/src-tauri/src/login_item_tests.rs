use super::*;

#[test]
fn the_bundle_is_found_from_the_executable() {
    assert_eq!(
        bundle_of(Path::new(
            "/Applications/Treasury.app/Contents/MacOS/treasury"
        )),
        Some(PathBuf::from("/Applications/Treasury.app"))
    );
    assert_eq!(bundle_of(Path::new("/repo/target/debug/treasury")), None);
}

#[test]
fn the_launch_agent_opens_the_bundle() {
    let plist = launch_agent(Path::new("/Applications/Tre & Co.app"));
    assert!(plist.contains("<string>io.github.knuppe.treasury</string>"));
    assert!(plist.contains(
        "<string>/usr/bin/open</string><string>-a</string><string>/Applications/Tre &amp; Co.app</string>"
    ));
    assert!(plist.contains("<key>RunAtLoad</key><true/>"));
}

#[test]
fn the_autostart_entry_quotes_the_path() {
    let entry = desktop_entry(Path::new("/home/ana/Apps/Treasury $1.AppImage"));
    assert!(entry.contains("Exec=\"/home/ana/Apps/Treasury \\$1.AppImage\"\n"));
    assert!(entry.starts_with("[Desktop Entry]\nType=Application\n"));
}

#[test]
fn the_entry_file_comes_and_goes() {
    let dir = std::env::temp_dir().join(format!("treasury-login-{}", std::process::id()));
    let file = dir.join("autostart/x.desktop");
    write_or_remove(&file, true, "on").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "on");
    write_or_remove(&file, false, "").unwrap();
    assert!(!file.exists());
    // Off twice: nothing to remove, no error.
    write_or_remove(&file, false, "").unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
