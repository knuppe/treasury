//! Vários cofres (docs/vaults.md): cada cofre é um arquivo .db cifrado próprio, com senha,
//! desbloqueio rápido (keychain, PIN, chave física) e backups separados. A lista fica no
//! `config.toml`, fora dos cofres; o app abre um de cada vez.
//!
//! Sem lista no `config.toml` (quem já usava o app), existe só o **principal**, no caminho de
//! sempre (`db_path` do config ou `~/.treasury/data/treasury.db`), com os backups de sempre.
//! Os outros guardam os backups numa subpasta com o id deles.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::config::{Config, VaultEntry};
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};

pub const PRINCIPAL: &str = "principal";

/// O cofre principal: o arquivo de sempre (com o nome no idioma da instalação até a lista ir
/// para o `config.toml`).
fn principal(cfg: &Config, root: &Path) -> VaultEntry {
    VaultEntry {
        id: PRINCIPAL.into(),
        name: t("nucleo-cofre-principal"),
        path: cfg
            .db_path
            .clone()
            .unwrap_or_else(|| root.join("data").join("treasury.db")),
        purpose: None,
        added_at: None,
        demo: false,
    }
}

/// Os cofres conhecidos (com o principal quando a lista está vazia).
pub fn entries(cfg: &Config, root: &Path) -> Vec<VaultEntry> {
    if cfg.vaults.is_empty() {
        vec![principal(cfg, root)]
    } else {
        cfg.vaults.clone()
    }
}

/// O cofre ativo (o escolhido, se ainda existir na lista; senão o primeiro).
pub fn active(cfg: &Config, root: &Path) -> VaultEntry {
    let all = entries(cfg, root);
    cfg.active_vault
        .as_deref()
        .and_then(|id| all.iter().find(|v| v.id == id).cloned())
        .unwrap_or_else(|| all[0].clone())
}

/// Pasta dos backups de um cofre: a de sempre para o principal, uma subpasta para os outros.
pub fn backups_dir(cfg: &Config, root: &Path, entry: &VaultEntry) -> PathBuf {
    let base = cfg
        .backups_dir
        .clone()
        .unwrap_or_else(|| root.join("backups"));
    if entry.id == PRINCIPAL {
        base
    } else {
        base.join(&entry.id)
    }
}

/// Um cofre na lista, como a tela mostra.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VaultInfo {
    pub id: String,
    pub name: String,
    pub purpose: Option<String>,
    pub path: String,
    /// O arquivo existe (falso: cofre novo ainda sem criar, ou arquivo movido/apagado).
    pub exists: bool,
    pub active: bool,
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
    /// Demonstração sem senha (abre pela chave fixa do app).
    pub demo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VaultList {
    pub active_id: String,
    pub vaults: Vec<VaultInfo>,
    /// Pasta padrão dos cofres novos.
    pub data_dir: String,
}

pub fn list(cfg: &Config, root: &Path) -> VaultList {
    let active = active(cfg, root);
    VaultList {
        active_id: active.id.clone(),
        vaults: entries(cfg, root)
            .into_iter()
            .map(|v| {
                let meta = std::fs::metadata(&v.path).ok();
                VaultInfo {
                    exists: meta.is_some(),
                    bytes: meta.map(|m| m.len()),
                    active: v.id == active.id,
                    path: v.path.to_string_lossy().into_owned(),
                    demo: v.demo,
                    id: v.id,
                    name: v.name,
                    purpose: v.purpose,
                }
            })
            .collect(),
        data_dir: root.join("data").to_string_lossy().into_owned(),
    }
}

/// Id a partir do nome: minúsculas sem acento, só letras, números e hífens; único na lista.
fn new_id(cfg: &Config, root: &Path, name: &str) -> String {
    let base: String = crate::import::text::fold(name)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = if base.is_empty() {
        "cofre".to_string()
    } else {
        base
    };
    let taken: Vec<String> = entries(cfg, root).into_iter().map(|v| v.id).collect();
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

fn not_found(id: &str) -> Error {
    Error::not_found(t_args(
        "nucleo-cofre-cofre",
        &args(&[("id", id.to_string().into())]),
    ))
}

fn with_path(key: &str, path: &Path) -> String {
    t_args(
        key,
        &args(&[("caminho", path.display().to_string().into())]),
    )
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(Error::invalid(t("nucleo-cofre-erro-sem-nome")));
    }
    if n.chars().count() > 60 {
        return Err(Error::invalid(t_args(
            "nucleo-cofre-erro-nome-longo",
            &args(&[("maximo", 60.into())]),
        )));
    }
    Ok(n.to_string())
}

fn clean_purpose(p: Option<&str>) -> Option<String> {
    p.map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| p.chars().take(120).collect())
}

/// A lista passa a existir no config (com o principal) antes da primeira mudança.
fn materialize(cfg: &mut Config, root: &Path) {
    if cfg.vaults.is_empty() {
        cfg.vaults.push(principal(cfg, root));
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Registra um arquivo .db que já existe (de outro computador, de um backup copiado…).
pub fn add_existing(
    cfg: &mut Config,
    root: &Path,
    path: &Path,
    name: Option<&str>,
    purpose: Option<&str>,
) -> Result<VaultEntry> {
    if !path.is_absolute() {
        return Err(Error::invalid(t("nucleo-cofre-erro-caminho-completo")));
    }
    let meta = std::fs::metadata(path)
        .map_err(|_| Error::invalid(with_path("nucleo-cofre-erro-arquivo-nao-encontrado", path)))?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(Error::invalid(t("nucleo-cofre-erro-escolha-arquivo")));
    }
    // Um SQLite sem cifra começa com este cabeçalho; os cofres do Treasury nunca.
    let mut head = [0u8; 16];
    if let Ok(mut f) = std::fs::File::open(path) {
        use std::io::Read;
        let _ = f.read(&mut head);
    }
    if &head == b"SQLite format 3\0" {
        return Err(Error::invalid(t("nucleo-cofre-erro-sqlite-sem-cifra")));
    }
    if entries(cfg, root).iter().any(|v| same_file(&v.path, path)) {
        return Err(Error::conflict(t("nucleo-cofre-erro-arquivo-na-lista")));
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| t("nucleo-cofre-nome-padrao"));
    let name = clean_name(name.unwrap_or(&stem))?;
    materialize(cfg, root);
    let entry = VaultEntry {
        id: new_id(cfg, root, &name),
        name,
        path: path.to_path_buf(),
        purpose: clean_purpose(purpose),
        added_at: Some(crate::time::now_utc()),
        demo: false,
    };
    cfg.vaults.push(entry.clone());
    Ok(entry)
}

/// Registra um cofre novo (o arquivo é criado depois, com a senha, em `vault.create`).
pub fn add_new(
    cfg: &mut Config,
    root: &Path,
    name: &str,
    purpose: Option<&str>,
    path: Option<&Path>,
) -> Result<VaultEntry> {
    let name = clean_name(name)?;
    materialize(cfg, root);
    let id = new_id(cfg, root, &name);
    let path = match path {
        Some(p) => {
            if !p.is_absolute() {
                return Err(Error::invalid(t("nucleo-cofre-erro-caminho-completo")));
            }
            p.to_path_buf()
        }
        None => root.join("data").join(format!("{id}.db")),
    };
    if path.exists() {
        return Err(Error::conflict(with_path(
            "nucleo-cofre-erro-arquivo-existe",
            &path,
        )));
    }
    if entries(cfg, root).iter().any(|v| same_file(&v.path, &path)) {
        return Err(Error::conflict(t("nucleo-cofre-erro-caminho-na-lista")));
    }
    let entry = VaultEntry {
        id,
        name,
        path,
        purpose: clean_purpose(purpose),
        added_at: Some(crate::time::now_utc()),
        demo: false,
    };
    cfg.vaults.push(entry.clone());
    Ok(entry)
}

pub fn update(
    cfg: &mut Config,
    root: &Path,
    id: &str,
    name: Option<&str>,
    purpose: Option<Option<&str>>,
) -> Result<()> {
    materialize(cfg, root);
    let v = cfg
        .vaults
        .iter_mut()
        .find(|v| v.id == id)
        .ok_or_else(|| not_found(id))?;
    if let Some(n) = name {
        v.name = clean_name(n)?;
    }
    if let Some(p) = purpose {
        v.purpose = clean_purpose(p);
    }
    Ok(())
}

/// Registra a cópia de um cofre: entrada nova, com arquivo próprio na pasta dos cofres (o
/// arquivo é copiado depois, por `vaults.copy`). Devolve a origem e a cópia.
pub fn add_copy(
    cfg: &mut Config,
    root: &Path,
    id: &str,
    name: Option<&str>,
) -> Result<(VaultEntry, VaultEntry)> {
    let src = entries(cfg, root)
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| not_found(id))?;
    if !src.path.exists() {
        return Err(Error::invalid(t("nucleo-cofre-erro-nao-criado")));
    }
    let name = match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => n.to_string(),
        None => {
            let base: String = src.name.chars().take(52).collect();
            t_args("nucleo-cofre-copia", &args(&[("nome", base.into())]))
        }
    };
    let mut copy = add_new(cfg, root, &name, src.purpose.as_deref(), None)?;
    // A cópia de um cofre de demonstração sem senha também abre pela chave fixa.
    if src.demo {
        mark_demo(cfg, &copy.id);
        copy.demo = true;
    }
    Ok((src, copy))
}

/// Marca o cofre como demonstração sem senha (abre pela chave fixa do app).
pub fn mark_demo(cfg: &mut Config, id: &str) {
    if let Some(v) = cfg.vaults.iter_mut().find(|v| v.id == id) {
        v.demo = true;
    }
}

/// Tira o cofre da lista (o arquivo fica onde está). O cofre aberto não sai.
pub fn remove(cfg: &mut Config, root: &Path, id: &str) -> Result<()> {
    if active(cfg, root).id == id {
        return Err(Error::invalid(t("nucleo-cofre-erro-em-uso")));
    }
    materialize(cfg, root);
    let before = cfg.vaults.len();
    cfg.vaults.retain(|v| v.id != id);
    if cfg.vaults.len() == before {
        return Err(not_found(id));
    }
    Ok(())
}

pub fn select(cfg: &mut Config, root: &Path, id: &str) -> Result<()> {
    if !entries(cfg, root).iter().any(|v| v.id == id) {
        return Err(not_found(id));
    }
    materialize(cfg, root);
    cfg.active_vault = Some(id.to_string());
    Ok(())
}

#[cfg(test)]
#[path = "vaults_tests.rs"]
mod tests;
