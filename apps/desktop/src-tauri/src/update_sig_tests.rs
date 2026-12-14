use base64::Engine;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256, Sha512};

use super::*;

const APP: &str = "ssh:treasury-update";
const BOTH: u8 = USER_PRESENT | USER_VERIFIED;

/// Test key of either type, signing the way the YubiKey signs.
enum TestKey {
    Ed(Ed25519KeyPair),
    Ec(EcdsaKeyPair),
}

fn key_pair(seed: u8) -> TestKey {
    TestKey::Ed(Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap())
}

fn ecdsa_key_pair() -> TestKey {
    let rng = SystemRandom::new();
    let alg = &ECDSA_P256_SHA256_FIXED_SIGNING;
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(alg, &rng).unwrap();
    TestKey::Ec(EcdsaKeyPair::from_pkcs8(alg, pkcs8.as_ref(), &rng).unwrap())
}

/// Positive integer in SSH `mpint` format: no leading zeros, with one zero in
/// front when the first bit is set.
fn mpint(n: &[u8]) -> Vec<u8> {
    let n = &n[n.iter().position(|b| *b != 0).unwrap_or(n.len() - 1)..];
    let mut out = Vec::new();
    if n[0] & 0x80 != 0 {
        out.push(0);
    }
    out.extend_from_slice(n);
    out
}

impl TestKey {
    fn kind(&self) -> &'static str {
        match self {
            Self::Ed(_) => SK_ED25519,
            Self::Ec(_) => SK_ECDSA_P256,
        }
    }

    fn pub_blob(&self) -> Vec<u8> {
        let mut b = Vec::new();
        put_string(&mut b, self.kind().as_bytes());
        match self {
            Self::Ed(kp) => put_string(&mut b, kp.public_key().as_ref()),
            Self::Ec(kp) => {
                put_string(&mut b, NISTP256.as_bytes());
                put_string(&mut b, kp.public_key().as_ref());
            }
        }
        put_string(&mut b, APP.as_bytes());
        b
    }

    fn pub_line(&self, comment: &str) -> String {
        let b64 = base64::engine::general_purpose::STANDARD;
        format!("{} {} {comment}", self.kind(), b64.encode(self.pub_blob()))
    }

    /// The line of a key declared as the Mac's Secure Enclave.
    fn enclave_line(&self, comment: &str) -> String {
        format!("{SECURE_ENCLAVE} {}", self.pub_line(comment))
    }

    /// The signature field as it goes in SSH: 64 bytes for Ed25519, `mpint r` and
    /// `mpint s` for ECDSA.
    fn sign_field(&self, msg: &[u8]) -> Vec<u8> {
        match self {
            Self::Ed(kp) => kp.sign(msg).as_ref().to_vec(),
            Self::Ec(kp) => {
                let sig = kp.sign(&SystemRandom::new(), msg).unwrap();
                let (r, s) = sig.as_ref().split_at(32);
                let mut out = Vec::new();
                put_string(&mut out, &mpint(r));
                put_string(&mut out, &mpint(s));
                out
            }
        }
    }
}

/// Signature in the format that the YubiKey and `ssh-keygen -Y sign` produce. `sig_kind` is
/// the type written inside the signature (the key's own, except in the test that swaps types).
fn sign_as(kp: &TestKey, data: &[u8], namespace: &str, flags: u8, sig_kind: &str) -> String {
    let digest = Sha512::digest(data);
    let mut signed = MAGIC.to_vec();
    put_string(&mut signed, namespace.as_bytes());
    put_string(&mut signed, b"");
    put_string(&mut signed, b"sha512");
    put_string(&mut signed, &digest);
    let counter = 7u32;
    let mut msg = Sha256::digest(APP.as_bytes()).to_vec();
    msg.push(flags);
    msg.extend_from_slice(&counter.to_be_bytes());
    msg.extend_from_slice(&Sha256::digest(&signed));
    let mut sig_blob = Vec::new();
    put_string(&mut sig_blob, sig_kind.as_bytes());
    put_string(&mut sig_blob, &kp.sign_field(&msg));
    sig_blob.push(flags);
    sig_blob.extend_from_slice(&counter.to_be_bytes());
    let mut raw = MAGIC.to_vec();
    raw.extend_from_slice(&1u32.to_be_bytes());
    put_string(&mut raw, &kp.pub_blob());
    put_string(&mut raw, namespace.as_bytes());
    put_string(&mut raw, b"");
    put_string(&mut raw, b"sha512");
    put_string(&mut raw, &sig_blob);
    let b64 = base64::engine::general_purpose::STANDARD.encode(raw);
    let lines: Vec<&str> = b64
        .as_bytes()
        .chunks(70)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    format!(
        "-----BEGIN SSH SIGNATURE-----\n{}\n-----END SSH SIGNATURE-----\n",
        lines.join("\n")
    )
}

fn sign(kp: &TestKey, data: &[u8], namespace: &str, flags: u8) -> String {
    sign_as(kp, data, namespace, flags, kp.kind())
}

#[test]
fn the_signature_of_one_of_the_yubikeys_is_accepted() {
    let (a, b) = (key_pair(1), key_pair(2));
    let keys = parse_keys(&format!(
        "# chaves de teste\n{}\n\n{}\n",
        a.pub_line("yubikey-1"),
        b.pub_line("yubikey-2")
    ))
    .unwrap();
    assert_eq!(keys.len(), 2);
    let data = b"pacote inventado";
    let ns = namespace("1.2.3");
    assert_eq!(
        verify(&keys, &sign(&b, data, &ns, BOTH), data, &ns).unwrap(),
        "yubikey-2"
    );
}

/// The older YubiKey signs with ECDSA P-256; it is valid next to an Ed25519 one.
#[test]
fn an_ecdsa_yubikey_is_accepted_next_to_an_ed25519_one() {
    let (a, b) = (key_pair(1), ecdsa_key_pair());
    let keys = parse_keys(&format!(
        "{}\n{}\n",
        a.pub_line("yubikey-1"),
        b.pub_line("yubikey-2")
    ))
    .unwrap();
    assert_eq!(keys.len(), 2);
    let data = b"pacote inventado";
    let ns = namespace("1.2.3");
    // Several times: `r` and `s` change with every signature (with and without a leading zero).
    for _ in 0..40 {
        assert_eq!(
            verify(&keys, &sign(&b, data, &ns, BOTH), data, &ns).unwrap(),
            "yubikey-2"
        );
    }
    assert_eq!(
        verify(&keys, &sign(&a, data, &ns, BOTH), data, &ns).unwrap(),
        "yubikey-1"
    );
}

#[test]
fn altered_package_unknown_key_other_namespace_or_no_touch_are_refused() {
    for (a, stranger) in [
        (key_pair(1), key_pair(9)),
        (ecdsa_key_pair(), ecdsa_key_pair()),
    ] {
        let keys = parse_keys(&a.pub_line("yubikey-1")).unwrap();
        let data = b"pacote inventado";
        let ns = namespace("1.2.3");
        let good = sign(&a, data, &ns, BOTH);
        assert!(verify(&keys, &good, data, &ns).is_ok());
        assert!(verify(&keys, &good, b"pacote inventadO", &ns).is_err());
        assert!(verify(&keys, &sign(&stranger, data, &ns, BOTH), data, &ns).is_err());
        assert!(verify(&keys, &sign(&a, data, "git", BOTH), data, &ns).is_err());
        // Touch only, PIN only or neither: refused.
        assert!(verify(&keys, &sign(&a, data, &ns, USER_PRESENT), data, &ns).is_err());
        assert!(verify(&keys, &sign(&a, data, &ns, USER_VERIFIED), data, &ns).is_err());
        assert!(verify(&keys, &sign(&a, data, &ns, 0), data, &ns).is_err());
        assert!(verify(&keys, "-----BEGIN SSH SIGNATURE-----\nAAAA\n", data, &ns).is_err());
        // A signature of an old version is not valid for the version announced now.
        let old = sign(&a, data, &namespace("1.0.0"), BOTH);
        assert!(verify(&keys, &old, data, &ns).is_err());
    }
}

/// The type written in the signature must be the key's: one does not pass for the other.
#[test]
fn the_signature_type_must_match_the_key() {
    let data = b"pacote inventado";
    let ns = namespace("1.2.3");
    let ed = key_pair(1);
    let keys = parse_keys(&ed.pub_line("yubikey-1")).unwrap();
    assert!(
        verify(
            &keys,
            &sign_as(&ed, data, &ns, BOTH, SK_ECDSA_P256),
            data,
            &ns
        )
        .is_err()
    );
    let ec = ecdsa_key_pair();
    let keys = parse_keys(&ec.pub_line("yubikey-2")).unwrap();
    assert!(verify(&keys, &sign_as(&ec, data, &ns, BOTH, SK_ED25519), data, &ns).is_err());
    assert!(
        verify(
            &keys,
            &sign_as(&ec, data, &ns, BOTH, "ecdsa-sha2-nistp256"),
            data,
            &ns
        )
        .is_err()
    );
}

/// The Mac key signs with the presence flag only (macOS does not set verification); the
/// exception holds only for the declared key, never for the others.
#[test]
fn a_declared_secure_enclave_key_needs_presence_only() {
    let (mac, yubi) = (ecdsa_key_pair(), key_pair(1));
    let keys = parse_keys(&format!(
        "{}\n{}\n",
        mac.enclave_line("mac-1"),
        yubi.pub_line("yubikey-1")
    ))
    .unwrap();
    let data = b"pacote inventado";
    let ns = namespace("1.2.3");
    // The flags macOS sets (0x21) and presence alone.
    for flags in [0x21, USER_PRESENT, BOTH] {
        assert_eq!(
            verify(&keys, &sign(&mac, data, &ns, flags), data, &ns).unwrap(),
            "mac-1"
        );
    }
    assert!(verify(&keys, &sign(&mac, data, &ns, 0), data, &ns).is_err());
    assert!(verify(&keys, &sign(&mac, data, &ns, 0x20), data, &ns).is_err());
    // The rest still applies to it: package, version and key.
    let good = sign(&mac, data, &ns, 0x21);
    assert!(verify(&keys, &good, b"pacote inventadO", &ns).is_err());
    assert!(
        verify(
            &keys,
            &sign(&mac, data, &namespace("1.0.0"), 0x21),
            data,
            &ns
        )
        .is_err()
    );
    assert!(verify(&keys, &sign(&ecdsa_key_pair(), data, &ns, 0x21), data, &ns).is_err());
    // The YubiKey in the same file still needs the PIN.
    assert!(verify(&keys, &sign(&yubi, data, &ns, USER_PRESENT), data, &ns).is_err());
    assert!(verify(&keys, &sign(&yubi, data, &ns, 0x21), data, &ns).is_err());
    assert!(verify(&keys, &sign(&yubi, data, &ns, BOTH), data, &ns).is_ok());
    // The same P-256 key without the word is treated as a YubiKey: no PIN, refused.
    let keys = parse_keys(&mac.pub_line("mac-1")).unwrap();
    assert!(verify(&keys, &sign(&mac, data, &ns, 0x21), data, &ns).is_err());
}

#[test]
fn the_secure_enclave_word_is_only_for_p256_hardware_keys() {
    let (ed, ec) = (key_pair(1), ecdsa_key_pair());
    assert!(parse_keys(&ec.enclave_line("mac-1")).is_ok());
    assert!(parse_keys(&ed.enclave_line("mac-1")).is_err());
    // Unknown word, or glued to the type, is not an option: it is an unsupported type.
    assert!(parse_keys(&format!("no-pin {}", ec.pub_line("x"))).is_err());
    assert!(parse_keys(&format!("{SECURE_ENCLAVE}{}", ec.pub_line("x"))).is_err());
    assert!(parse_keys(SECURE_ENCLAVE).is_err());
}

#[test]
fn only_fido2_keys_are_accepted_in_the_key_file() {
    // Ordinary keys, in a file, of both algorithms.
    assert!(
        parse_keys(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl x"
        )
        .is_err()
    );
    let b64 = base64::engine::general_purpose::STANDARD;
    let TestKey::Ec(ec) = ecdsa_key_pair() else {
        unreachable!()
    };
    let mut plain = Vec::new();
    put_string(&mut plain, b"ecdsa-sha2-nistp256");
    put_string(&mut plain, NISTP256.as_bytes());
    put_string(&mut plain, ec.public_key().as_ref());
    assert!(parse_keys(&format!("ecdsa-sha2-nistp256 {} x", b64.encode(&plain))).is_err());
    // Line type different from the type inside the key.
    let ed = key_pair(1);
    let line = format!("{SK_ECDSA_P256} {} x", b64.encode(ed.pub_blob()));
    assert!(parse_keys(&line).is_err());
    // Another curve and a compressed point.
    for (curve, point) in [
        ("nistp384", ec.public_key().as_ref().to_vec()),
        (NISTP256, {
            let mut p = ec.public_key().as_ref()[..33].to_vec();
            p[0] = 0x02;
            p
        }),
    ] {
        let mut blob = Vec::new();
        put_string(&mut blob, SK_ECDSA_P256.as_bytes());
        put_string(&mut blob, curve.as_bytes());
        put_string(&mut blob, &point);
        put_string(&mut blob, APP.as_bytes());
        assert!(parse_keys(&format!("{SK_ECDSA_P256} {} x", b64.encode(&blob))).is_err());
    }
    assert!(parse_keys("# só comentário\n").unwrap().is_empty());
}

#[test]
fn ssh_integers_become_32_bytes() {
    assert_eq!(mpint_32(&[1]).unwrap()[31], 1);
    assert_eq!(mpint_32(&[0, 0x80]).unwrap()[31], 0x80);
    let mut full = vec![0u8];
    full.extend_from_slice(&[0xff; 32]);
    assert_eq!(mpint_32(&full).unwrap(), [0xff; 32]);
    assert!(mpint_32(&[]).is_err());
    assert!(mpint_32(&[0x80]).is_err(), "negative");
    assert!(mpint_32(&[1; 33]).is_err(), "too large");
}

/// The repository file always parses: a wrong key in it would break the update.
#[test]
fn the_embedded_key_file_parses() {
    embedded().unwrap();
}

/// Manual check against OpenSSH: writes a test key and signature of each
/// type to `TREASURY_SSHSIG_OUT` for `ssh-keygen -Y verify` (docs/auto-update.md).
#[test]
#[ignore]
fn write_vector_for_ssh_keygen() {
    let Ok(dir) = std::env::var("TREASURY_SSHSIG_OUT") else {
        return;
    };
    let dir = std::path::Path::new(&dir);
    let data = b"pacote inventado";
    std::fs::write(dir.join("pacote.bin"), data).unwrap();
    for (name, key) in [("ed25519", key_pair(1)), ("ecdsa", ecdsa_key_pair())] {
        std::fs::write(
            dir.join(format!("pacote.bin.{name}.sig")),
            sign(&key, data, &namespace("1.2.3"), BOTH),
        )
        .unwrap();
        std::fs::write(
            dir.join(format!("allowed_signers.{name}")),
            format!(
                "teste namespaces=\"treasury-update@1.2.3\" {}\n",
                key.pub_line("")
            ),
        )
        .unwrap();
    }
}

/// Check with the real keys (YubiKey and Mac): `TREASURY_SSHSIG_REAL` points to
/// a folder with `chaves.pub` (the lines of `update-keys.pub`), `pacote.bin` and the
/// `pacote.bin.*.sig` signatures made with `ssh-keygen -Y sign -n treasury-update@0.0.0`.
#[test]
#[ignore]
fn real_yubikey_signatures_are_accepted() {
    let Ok(dir) = std::env::var("TREASURY_SSHSIG_REAL") else {
        return;
    };
    let dir = std::path::Path::new(&dir);
    let keys = parse_keys(&std::fs::read_to_string(dir.join("chaves.pub")).unwrap()).unwrap();
    let data = std::fs::read(dir.join("pacote.bin")).unwrap();
    let ns = namespace("0.0.0");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "sig") {
            let sig = std::fs::read_to_string(&path).unwrap();
            let who = verify(&keys, &sig, &data, &ns).unwrap();
            println!("{}: {who}", path.display());
            assert!(verify(&keys, &sig, b"outro pacote", &ns).is_err());
            checked += 1;
        }
    }
    assert!(checked > 0, "no signature in {}", dir.display());
}
