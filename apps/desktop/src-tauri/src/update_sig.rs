//! Segunda assinatura das atualizações, feita na YubiKey (docs/auto-update.md).
//!
//! A assinatura minisign (`updater/minisign.rs`) usa uma chave guardada em arquivo. Por
//! cima dela, o pacote precisa de uma assinatura SSH (`ssh-keygen -Y sign`, formato SSHSIG) de
//! uma chave FIDO2 que só existe dentro da YubiKey: cada assinatura pede o toque e o PIN na
//! chave física. Mesmo com a chave minisign vazada, nenhuma atualização entra sem a YubiKey.
//!
//! Dois tipos de chave são aceitos, sempre de hardware: `sk-ssh-ed25519` e
//! `sk-ecdsa-sha2-nistp256` (ECDSA P-256). Chave comum, em arquivo, nunca.
//!
//! Uma chave P-256 pode ser a do Secure Enclave do Mac do mantenedor, criada pelo macOS como
//! não exportável e com a digital exigida em cada assinatura (`sc_auth create-ctk-identity
//! -k p-256-ne -t bio`). O macOS não marca "usuário verificado" na assinatura, e uma chave
//! criada sem a digital assina igual: quem exige a digital é o chip, pela forma como a chave
//! foi criada, e o app não tem como conferir. Por isso essa chave é declarada com a palavra
//! `secure-enclave` no começo da linha em `update-keys.pub`; só para ela vale a marca de
//! presença sem a de verificação. Os scripts de release conferem a proteção `bio` da chave
//! antes de assinar (docs/auto-update.md).
//!
//! As chaves públicas aceitas ficam em `update-keys.pub` (uma por YubiKey, no formato do
//! `.pub` do OpenSSH). Com o arquivo sem chaves, o app recusa toda atualização
//! (`updater::hardware_check`).

use base64::Engine;
use sha2::{Digest, Sha256, Sha512};

/// Chaves aceitas, embutidas na compilação.
const KEYS: &str = include_str!("../update-keys.pub");
/// Namespace do `ssh-keygen -Y sign -n`, com a versão: a assinatura de um pacote não vale
/// para outra coisa nem para outra versão. Sem a versão, quem tivesse só a chave minisign
/// poderia republicar um pacote antigo, com a assinatura da YubiKey dele, como versão nova.
pub fn namespace(version: &str) -> String {
    format!("treasury-update@{version}")
}
const SK_ED25519: &str = "sk-ssh-ed25519@openssh.com";
const SK_ECDSA_P256: &str = "sk-ecdsa-sha2-nistp256@openssh.com";
const NISTP256: &str = "nistp256";
/// Palavra que declara, em `update-keys.pub`, uma chave do Secure Enclave do Mac.
const SECURE_ENCLAVE: &str = "secure-enclave";
const MAGIC: &[u8] = b"SSHSIG";
/// Flags do autenticador: presença (toque) e verificação do usuário (PIN).
const USER_PRESENT: u8 = 0x01;
const USER_VERIFIED: u8 = 0x04;

/// Tipo da chave FIDO2: o nome que o OpenSSH dá na chave e na assinatura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Ed25519,
    EcdsaP256,
}

impl Kind {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            SK_ED25519 => Some(Self::Ed25519),
            SK_ECDSA_P256 => Some(Self::EcdsaP256),
            _ => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Ed25519 => SK_ED25519,
            Self::EcdsaP256 => SK_ECDSA_P256,
        }
    }
}

/// O que a assinatura precisa provar, conforme onde a chave mora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    /// YubiKey: toque e PIN marcados na assinatura pelo próprio aparelho.
    TouchAndPin,
    /// Secure Enclave do Mac: a digital é exigida pelo chip e não aparece na assinatura.
    SecureEnclave,
}

/// Chave pública de hardware (YubiKey ou Secure Enclave do Mac).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareKey {
    /// Blob da chave pública como o OpenSSH grava (tipo, chave e `application`).
    blob: Vec<u8>,
    kind: Kind,
    policy: Policy,
    /// Ed25519: os 32 bytes da chave. ECDSA: o ponto P-256 sem compressão (65 bytes, 0x04 ‖ X ‖ Y).
    public: Vec<u8>,
    application: String,
    pub comment: String,
}

/// Leitor de campos SSH (`uint32` + bytes).
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("assinatura truncada".into());
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.bytes(1)?[0])
    }
    fn string(&mut self) -> Result<&'a [u8], String> {
        let n = self.u32()? as usize;
        self.bytes(n)
    }
    fn text(&mut self) -> Result<&'a str, String> {
        std::str::from_utf8(self.string()?).map_err(|_| "texto inválido na assinatura".into())
    }
    fn done(&self) -> bool {
        self.0.is_empty()
    }
}

fn put_string(out: &mut Vec<u8>, s: &[u8]) {
    out.extend_from_slice(&(s.len() as u32).to_be_bytes());
    out.extend_from_slice(s);
}

fn parse_blob(blob: &[u8]) -> Result<(Kind, Vec<u8>, String), String> {
    let mut r = Reader(blob);
    let kind = Kind::from_name(r.text()?).ok_or("a chave não é uma chave FIDO2 aceita")?;
    let public = match kind {
        Kind::Ed25519 => {
            let pk = r.string()?;
            if pk.len() != 32 {
                return Err("chave pública com tamanho errado".into());
            }
            pk.to_vec()
        }
        Kind::EcdsaP256 => {
            if r.text()? != NISTP256 {
                return Err("chave ECDSA de uma curva não aceita".into());
            }
            let point = r.string()?;
            if point.len() != 65 || point[0] != 0x04 {
                return Err("chave pública com tamanho errado".into());
            }
            point.to_vec()
        }
    };
    let application = r.text()?.to_string();
    if !r.done() {
        return Err("chave pública com dados a mais".into());
    }
    Ok((kind, public, application))
}

/// Inteiro SSH (`mpint`) positivo como 32 bytes, para o `r` e o `s` de uma assinatura P-256.
fn mpint_32(mut n: &[u8]) -> Result<[u8; 32], String> {
    if n.first().is_some_and(|b| b & 0x80 != 0) {
        return Err("assinatura ECDSA com número negativo".into());
    }
    while n.len() > 1 && n[0] == 0 {
        n = &n[1..];
    }
    if n.is_empty() || n.len() > 32 {
        return Err("assinatura ECDSA com tamanho errado".into());
    }
    let mut out = [0u8; 32];
    out[32 - n.len()..].copy_from_slice(n);
    Ok(out)
}

/// Lê as chaves no formato do `.pub` do OpenSSH, ignorando linhas vazias e comentários. A
/// linha de uma chave do Secure Enclave do Mac começa com `secure-enclave `.
pub fn parse_keys(text: &str) -> Result<Vec<HardwareKey>, String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut keys = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (policy, line) = match line.strip_prefix(SECURE_ENCLAVE) {
            Some(rest) if rest.starts_with(' ') => (Policy::SecureEnclave, rest.trim_start()),
            _ => (Policy::TouchAndPin, line),
        };
        let mut parts = line.splitn(3, ' ');
        let (kind, data) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if Kind::from_name(kind).is_none() {
            return Err(format!("chave de atualização com tipo não aceito: {kind}"));
        }
        let blob = b64
            .decode(data)
            .map_err(|e| format!("chave de atualização: {e}"))?;
        let (blob_kind, public, application) = parse_blob(&blob)?;
        if blob_kind.name() != kind {
            return Err("chave de atualização com tipo diferente do conteúdo".into());
        }
        // O Secure Enclave só faz P-256: a exceção não vale para outro tipo de chave.
        if policy == Policy::SecureEnclave && blob_kind != Kind::EcdsaP256 {
            return Err("chave secure-enclave tem de ser sk-ecdsa-sha2-nistp256".into());
        }
        keys.push(HardwareKey {
            blob,
            kind: blob_kind,
            policy,
            public,
            application,
            comment: parts.next().unwrap_or("").trim().to_string(),
        });
    }
    Ok(keys)
}

/// Chaves embutidas neste app. Arquivo inválido é erro, nunca "sem chaves": a atualização é
/// recusada em vez de passar sem a YubiKey.
pub fn embedded() -> Result<Vec<HardwareKey>, String> {
    parse_keys(KEYS)
}

/// Confere a assinatura SSHSIG (texto `-----BEGIN SSH SIGNATURE-----`) de `data` com uma das
/// chaves, feita para `namespace` (veja [`namespace`]). Devolve o comentário da chave.
pub fn verify(
    keys: &[HardwareKey],
    armored: &str,
    data: &[u8],
    expected_namespace: &str,
) -> Result<String, String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let body: String = armored
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("-----"))
        .collect();
    let raw = b64
        .decode(body)
        .map_err(|_| "assinatura da YubiKey ilegível".to_string())?;
    let mut r = Reader(&raw);
    if r.bytes(MAGIC.len())? != MAGIC || r.u32()? != 1 {
        return Err("não é uma assinatura SSH (SSHSIG v1)".into());
    }
    let key_blob = r.string()?;
    let namespace = r.string()?;
    let reserved = r.string()?;
    let hash_alg = r.text()?;
    let sig_blob = r.string()?;
    if !r.done() {
        return Err("assinatura com dados a mais".into());
    }
    if namespace != expected_namespace.as_bytes() {
        return Err("assinatura feita para outro uso ou outra versão (namespace)".into());
    }
    let key = keys
        .iter()
        .find(|k| k.blob == key_blob)
        .ok_or("assinada por uma chave que este app não conhece")?;
    let digest = match hash_alg {
        "sha512" => Sha512::digest(data).to_vec(),
        "sha256" => Sha256::digest(data).to_vec(),
        other => return Err(format!("hash não aceito: {other}")),
    };
    // O que o OpenSSH assina: preâmbulo, namespace, reservado, algoritmo e o hash do arquivo.
    let mut signed = MAGIC.to_vec();
    put_string(&mut signed, namespace);
    put_string(&mut signed, reserved);
    put_string(&mut signed, hash_alg.as_bytes());
    put_string(&mut signed, &digest);

    let mut s = Reader(sig_blob);
    // O tipo da assinatura tem de ser o da chave que a fez.
    if s.text()? != key.kind.name() {
        return Err("a assinatura não veio de uma chave FIDO2".into());
    }
    let sig = s.string()?;
    let flags = s.u8()?;
    let counter = s.u32()?;
    if !s.done() {
        return Err("assinatura com dados a mais".into());
    }
    if flags & USER_PRESENT == 0 {
        return Err("a assinatura não teve a presença de quem assina".into());
    }
    if key.policy == Policy::TouchAndPin && flags & USER_VERIFIED == 0 {
        return Err("a assinatura não teve o toque e o PIN na YubiKey".into());
    }
    // Chaves FIDO2 assinam hash(application) ‖ flags ‖ contador ‖ hash(mensagem).
    let mut msg = Sha256::digest(key.application.as_bytes()).to_vec();
    msg.push(flags);
    msg.extend_from_slice(&counter.to_be_bytes());
    msg.extend_from_slice(&Sha256::digest(&signed));
    let checked = match key.kind {
        Kind::Ed25519 => {
            ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &key.public)
                .verify(&msg, sig)
        }
        Kind::EcdsaP256 => {
            // No SSH a assinatura ECDSA são dois inteiros (r, s); o ring confere r ‖ s.
            let mut rs = Reader(sig);
            let (r_int, s_int) = (mpint_32(rs.string()?)?, mpint_32(rs.string()?)?);
            if !rs.done() {
                return Err("assinatura com dados a mais".into());
            }
            let fixed = [r_int, s_int].concat();
            ring::signature::UnparsedPublicKey::new(
                &ring::signature::ECDSA_P256_SHA256_FIXED,
                &key.public,
            )
            .verify(&msg, &fixed)
        }
    };
    checked.map_err(|_| "assinatura da YubiKey não confere com o pacote".to_string())?;
    Ok(key.comment.clone())
}

#[cfg(test)]
#[path = "update_sig_tests.rs"]
mod tests;
