use super::*;
use serde_json::json;

fn v(s: &str) -> semver::Version {
    semver::Version::parse(s).unwrap()
}

fn manifest() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "version": "1.2.0",
        "notes": "Treasury 1.2.0",
        "pub_date": "2026-11-20T21:00:00Z",
        "platforms": {
            "darwin-aarch64-app": {"url": "https://exemplo.invalid/a.app.tar.gz", "signature": "s1", "yubikey_signature": "y1"},
            "darwin-aarch64": {"url": "https://exemplo.invalid/a.app.tar.gz", "signature": "s1", "yubikey_signature": "y1"},
            "linux-x86_64-deb": {"url": "https://exemplo.invalid/a.deb", "signature": "s2", "yubikey_signature": "y2"},
            "linux-x86_64": {"url": "https://exemplo.invalid/a.AppImage", "signature": "s3"}
        }
    }))
    .unwrap()
}

#[test]
fn picks_the_package_then_the_system_default() {
    let deb = targets("linux", "x86_64", Some(Installer::Deb));
    assert_eq!(deb, ["linux-x86_64-deb", "linux-x86_64"]);
    let r = parse(&manifest(), &v("1.1.9"), &deb).unwrap().unwrap();
    assert_eq!(r.version, v("1.2.0"));
    assert_eq!(r.platform.signature, "s2");
    assert_eq!(r.date.as_deref(), Some("2026-11-20T21:00:00Z"));
    // AppImage with no entry of its own: the system one.
    let appimage = targets("linux", "x86_64", Some(Installer::AppImage));
    let r = parse(&manifest(), &v("1.1.9"), &appimage).unwrap().unwrap();
    assert_eq!(r.platform.signature, "s3");
    assert_eq!(r.platform.yubikey_signature, None);
    // No package for the system: an error (not "nothing new").
    let win = targets("windows", "x86_64", Some(Installer::Nsis));
    assert!(parse(&manifest(), &v("1.1.9"), &win).is_err());
}

#[test]
fn only_newer_versions_count() {
    let t = targets("darwin", "aarch64", Some(Installer::App));
    assert!(parse(&manifest(), &v("1.2.0"), &t).unwrap().is_none());
    assert!(parse(&manifest(), &v("1.3.0"), &t).unwrap().is_none());
    assert!(
        parse(&manifest(), &v("1.2.0-beta.1"), &t)
            .unwrap()
            .is_some()
    );
    let prefixed = br#"{"version": "v1.2.1", "platforms": {"darwin-aarch64": {"url": "https://exemplo.invalid/x", "signature": "s"}}}"#;
    assert_eq!(
        parse(prefixed, &v("1.2.0"), &t).unwrap().unwrap().version,
        v("1.2.1")
    );
    assert!(parse(b"{}", &v("1.0.0"), &t).is_err());
    assert!(parse(br#"{"version": "nova"}"#, &v("1.0.0"), &t).is_err());
}

#[test]
fn packages_only_come_from_the_same_releases() {
    let endpoint =
        Url::parse("https://github.com/knuppe/treasury/releases/latest/download/latest.json")
            .unwrap();
    let ok = |u: &str| same_releases(&endpoint, &Url::parse(u).unwrap());
    assert!(ok(
        "https://github.com/knuppe/treasury/releases/download/v1.2.3/Treasury_1.2.3_aarch64.app.tar.gz"
    ));
    assert!(!ok(
        "http://github.com/knuppe/treasury/releases/download/v1.2.3/x.tar.gz"
    ));
    assert!(!ok(
        "https://exemplo.invalid/knuppe/treasury/releases/download/v1.2.3/x.tar.gz"
    ));
    assert!(!ok(
        "https://github.com/outro/treasury/releases/download/v1.2.3/x.tar.gz"
    ));
    assert!(!ok(
        "https://github.com/knuppe/treasury-falso/releases/download/v1/x.tar.gz"
    ));
    assert!(!ok(
        "https://github.com:8443/knuppe/treasury/releases/download/v1/x.tar.gz"
    ));
}
