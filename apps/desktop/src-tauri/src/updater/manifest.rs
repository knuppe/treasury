//! O `latest.json` da release: a versão anunciada, as notas e, por pacote, o endereço e as
//! duas assinaturas. O formato é o que o `scripts/sign-release.sh` monta.
//!
//! A entrada de cada pacote é `<sistema>-<arquitetura>-<pacote>` (`darwin-aarch64-app`,
//! `linux-x86_64-appimage`, `windows-x86_64-nsis`…), com `<sistema>-<arquitetura>` de
//! reserva para o pacote padrão do sistema.

use std::collections::HashMap;

use serde::Deserialize;
use tauri::Url;

#[derive(Debug, Deserialize)]
struct Raw {
    version: String,
    notes: Option<String>,
    pub_date: Option<String>,
    #[serde(default)]
    platforms: HashMap<String, Platform>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Platform {
    pub url: String,
    /// O `.sig` minisign em base64.
    pub signature: String,
    /// A assinatura SSHSIG da YubiKey (texto `-----BEGIN SSH SIGNATURE-----`).
    pub yubikey_signature: Option<String>,
}

/// Uma versão anunciada, com o pacote desta instalação.
#[derive(Debug, Clone)]
pub struct Release {
    pub version: semver::Version,
    pub notes: Option<String>,
    pub date: Option<String>,
    pub url: Url,
    pub platform: Platform,
}

/// Pacote instalado, pela marca que o empacotador do Tauri grava no executável.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installer {
    App,
    AppImage,
    Deb,
    Rpm,
    Nsis,
    Msi,
}

impl Installer {
    pub fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::AppImage => "appimage",
            Self::Deb => "deb",
            Self::Rpm => "rpm",
            Self::Nsis => "nsis",
            Self::Msi => "msi",
        }
    }

    /// O desta instalação. No Linux e no Windows, sem a marca (compilado à mão), nenhum.
    pub fn current() -> Option<Self> {
        use tauri::utils::config::BundleType;
        use tauri::utils::platform::bundle_type;
        bundle_type().and_then(|b| match b {
            BundleType::App | BundleType::Dmg => Some(Self::App),
            BundleType::AppImage => Some(Self::AppImage),
            BundleType::Deb => Some(Self::Deb),
            BundleType::Rpm => Some(Self::Rpm),
            BundleType::Nsis => Some(Self::Nsis),
            BundleType::Msi => Some(Self::Msi),
            // A package Treasury does not publish (Arch Linux): pacman updates it, not the app.
            BundleType::Pacman => None,
        })
    }
}

pub fn os() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("darwin")
    } else if cfg!(target_os = "linux") {
        Some("linux")
    } else if cfg!(target_os = "windows") {
        Some("windows")
    } else {
        None
    }
}

pub fn arch() -> Option<&'static str> {
    if cfg!(target_arch = "x86_64") {
        Some("x86_64")
    } else if cfg!(target_arch = "aarch64") {
        Some("aarch64")
    } else {
        None
    }
}

/// Entradas a procurar, na ordem: a do pacote e a do sistema.
pub fn targets(os: &str, arch: &str, installer: Option<Installer>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(i) = installer {
        out.push(format!("{os}-{arch}-{}", i.name()));
    }
    out.push(format!("{os}-{arch}"));
    out
}

/// Lê o `latest.json` e escolhe o pacote. `Ok(None)`: a versão anunciada não é mais nova que
/// a instalada.
pub fn parse(
    json: &[u8],
    current: &semver::Version,
    targets: &[String],
) -> Result<Option<Release>, String> {
    let raw: Raw =
        serde_json::from_slice(json).map_err(|e| format!("latest.json ilegível: {e}"))?;
    let version = semver::Version::parse(raw.version.trim().trim_start_matches('v'))
        .map_err(|_| format!("versão ilegível no latest.json: {}", raw.version))?;
    if version <= *current {
        return Ok(None);
    }
    let platform = targets
        .iter()
        .find_map(|t| raw.platforms.get(t))
        .cloned()
        .ok_or_else(|| {
            format!(
                "a versão {version} não tem pacote para {}",
                targets.join(", ")
            )
        })?;
    let url =
        Url::parse(&platform.url).map_err(|_| format!("endereço ilegível: {}", platform.url))?;
    Ok(Some(Release {
        version,
        notes: raw.notes,
        date: raw.pub_date,
        url,
        platform,
    }))
}

/// O pacote vem do mesmo repositório do `latest.json`: https, mesmo host e o caminho
/// `/<dono>/<repositório>/releases/download/`.
pub fn same_releases(endpoint: &Url, download: &Url) -> bool {
    let Some(base) = endpoint.path().split("/releases/").next() else {
        return false;
    };
    download.scheme() == "https"
        && download.host_str() == endpoint.host_str()
        && download.port() == endpoint.port()
        && download
            .path()
            .starts_with(&format!("{base}/releases/download/"))
}

#[cfg(test)]
#[path = "manifest_tests.rs"]
mod tests;
