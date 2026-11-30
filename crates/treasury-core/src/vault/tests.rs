use super::*;

#[test]
fn derivation_is_deterministic_and_salted() {
    let s1 = [1u8; SALT_LEN];
    let s2 = [2u8; SALT_LEN];
    let a = DbKey::derive("senha forte", s1, KDF_TEST).unwrap();
    let b = DbKey::derive("senha forte", s1, KDF_TEST).unwrap();
    let c = DbKey::derive("senha forte", s2, KDF_TEST).unwrap();
    assert_eq!(a.key_bytes(), b.key_bytes());
    assert_ne!(a.key_bytes(), c.key_bytes());
    assert!(a.pragma_value().starts_with("x'"));
    assert_eq!(a.pragma_value().len(), 2 + 96 + 1);
}

#[test]
fn recovery_code_roundtrip() {
    let k = DbKey::derive("x", [9u8; SALT_LEN], KDF_TEST).unwrap();
    let code = k.recovery_code();
    let back = DbKey::from_recovery_code(&code.to_lowercase(), [9u8; SALT_LEN]).unwrap();
    assert_eq!(back.key_bytes(), k.key_bytes());
    assert_eq!(back.kdf_version(), k.kdf_version());
    assert!(DbKey::from_recovery_code("AAAA-BBBB", [0; SALT_LEN]).is_err());
}

#[test]
fn locked_key_lives_on_its_own_page() {
    let a = LockedKey::new(&[7u8; KEY_LEN]);
    let b = a.clone();
    let page = key_page().align();
    assert_eq!(a.0.as_ptr() as usize % page, 0);
    assert_ne!(a.0.as_ptr() as usize / page, b.0.as_ptr() as usize / page);
    drop(a);
    assert_eq!(*b, [7u8; KEY_LEN]);
}

#[test]
fn secret_hex_roundtrip() {
    let k = DbKey::derive("y", [3u8; SALT_LEN], KDF_TEST).unwrap();
    let back = DbKey::from_secret_hex(&k.to_secret_hex()).unwrap();
    assert_eq!(back.key_bytes(), k.key_bytes());
    assert_eq!(back.salt(), k.salt());
}
