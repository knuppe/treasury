//! Open at login (docs/quick-entry.md), written by us without a plugin: a LaunchAgent on macOS,
//! the `Run` key of the current user on Windows, an XDG autostart entry on Linux. The setting
//! lives in `config.toml` (`open_at_login`); the shell makes the system entry match it when the
//! app starts and when the setting changes, so a moved or updated app keeps the right path.
//!
//! Development builds never touch the system entry: they would point it at `target/debug`.

use std::path::{Path, PathBuf};

/// Name of the system entry (LaunchAgent label, `Run` value, `.desktop` file).
const LABEL: &str = "io.github.knuppe.treasury";

/// Makes the system entry match the setting.
pub fn apply(enabled: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        tracing::debug!("open at login: not applied in a development build ({enabled})");
        return Ok(());
    }
    let program = program().ok_or("open at login: the app path is unknown")?;
    imp::apply(enabled, &program)
}

/// Applies the saved setting (at startup).
pub fn reconcile(config_path: &Path) {
    let on = treasury_core::config::shell_settings(config_path).open_at_login;
    if let Err(e) = apply(on) {
        tracing::warn!("{e}");
    }
}

/// What the system starts: the `.app` bundle on macOS, the AppImage file on Linux (the binary
/// inside it lives in a temporary mount), the executable otherwise.
fn program() -> Option<PathBuf> {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Some(PathBuf::from(appimage));
    }
    let exe = std::env::current_exe().ok()?;
    Some(bundle_of(&exe).unwrap_or(exe))
}

/// `/Applications/Treasury.app/Contents/MacOS/treasury` -> `/Applications/Treasury.app`.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension()? == "app")
        .then(|| app.to_path_buf())
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The LaunchAgent: `open` starts the bundle as the Finder would (one instance, normal app).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn launch_agent(program: &Path) -> String {
    let path = program.to_string_lossy();
    let args = if program.extension().is_some_and(|e| e == "app") {
        format!(
            "<string>/usr/bin/open</string><string>-a</string><string>{}</string>",
            xml_escape(&path)
        )
    } else {
        format!("<string>{}</string>", xml_escape(&path))
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key><array>{args}</array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#
    )
}

/// The XDG autostart entry (the path quoted, as the Desktop Entry spec asks).
#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn desktop_entry(program: &Path) -> String {
    let path = program
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$");
    format!(
        "[Desktop Entry]\nType=Application\nName=Treasury\nExec=\"{path}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// Writes (on) or removes (off) a file entry; removing one that is not there is fine.
#[cfg_attr(target_os = "windows", allow(dead_code))]
fn write_or_remove(file: &Path, enabled: bool, content: &str) -> Result<(), String> {
    if enabled {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("open at login: {e}"))?;
        }
        std::fs::write(file, content).map_err(|e| format!("open at login: {e}"))
    } else {
        match std::fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("open at login: {e}")),
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    pub fn apply(enabled: bool, program: &Path) -> Result<(), String> {
        let home = std::env::var_os("HOME").ok_or("open at login: no HOME")?;
        let file = Path::new(&home)
            .join("Library/LaunchAgents")
            .join(format!("{}.plist", super::LABEL));
        super::write_or_remove(&file, enabled, &super::launch_agent(program))
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    /// No console window flashing while `reg.exe` runs.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn apply(enabled: bool, program: &Path) -> Result<(), String> {
        let mut cmd = Command::new("reg");
        if enabled {
            let value = format!("\"{}\"", program.display());
            cmd.args([
                "add",
                RUN,
                "/v",
                super::LABEL,
                "/t",
                "REG_SZ",
                "/d",
                &value,
                "/f",
            ]);
        } else {
            cmd.args(["delete", RUN, "/v", super::LABEL, "/f"]);
        }
        let out = cmd
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("open at login: {e}"))?;
        // Deleting a value that is not there fails, and that is fine.
        if out.status.success() || !enabled {
            Ok(())
        } else {
            Err(format!(
                "open at login: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use std::path::{Path, PathBuf};

    pub fn apply(enabled: bool, program: &Path) -> Result<(), String> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or("open at login: no HOME")?;
        let file = config
            .join("autostart")
            .join(format!("{}.desktop", super::LABEL));
        super::write_or_remove(&file, enabled, &super::desktop_entry(program))
    }
}

#[cfg(test)]
mod tests {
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
}
