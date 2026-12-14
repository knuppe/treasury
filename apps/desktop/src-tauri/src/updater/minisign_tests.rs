use super::*;

// Test key and signature, made with `tauri signer generate` and `tauri signer sign
// --app-version 9.9.9` (a throwaway key, only for this test).
const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEQxRUU5Mjk2MkMyNDgxNzUKUldSMWdTUXNscEx1MFVXTWtBRHc0L2tWY21xK1gzTEMvaWxhdFQ3Ykp5Wm5hc1lrSm9heUNVSTEK";
const TEST_SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSMWdTUXNscEx1MFVVQkRwWmxDNVBSNUh2YVB5ODg0dmRhK2NPMldhbm1YSUx4ZW1NS1BKUTA3dkllUGxzTDl0ejdzWkd0T2pNb0E0bDZRYXVYY1hJaTNnVWJxcTZNN1FrPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk1MTg2NjI0CWZpbGU6cGFjb3RlLmJpbgl2ZXJzaW9uOjkuOS45Clljd0FhZUxsTVpqVjk3dm5uN3BVQnQ0cWpBcENLZDRMT1M4NW9CMlpUMjkyZGxYR2lUT0JYU2ZlZ2ExYktjNXFFdnp3RVBzL3h4TGlwTDBuYjhMYkNRPT0K";
const DATA: &[u8] = b"pacote de teste do Treasury\n";

fn key() -> PublicKey {
    PublicKey::parse(&decode_field(TEST_KEY).unwrap()).unwrap()
}

#[test]
fn accepts_what_the_tauri_cli_signs() {
    let sig = decode_field(TEST_SIG).unwrap();
    let trusted = key().verify(&sig, DATA).unwrap();
    assert_eq!(signed_version(&trusted), Some("9.9.9"));
}

#[test]
fn rejects_other_bytes_other_keys_and_a_changed_comment() {
    let sig = decode_field(TEST_SIG).unwrap();
    assert!(key().verify(&sig, b"outro pacote").is_err());
    // The app's key (another id) does not accept the test signature.
    assert_eq!(
        embedded().unwrap().verify(&sig, DATA),
        Err("assinada por outra chave".into())
    );
    // Changing the version in the trusted comment breaks the global signature.
    let forged = sig.replace("version:9.9.9", "version:9.9.10");
    assert_eq!(
        key().verify(&forged, DATA),
        Err("assinatura global não confere".into())
    );
    assert!(key().verify("", DATA).is_err());
    assert!(key().verify("untrusted comment: x\nAAAA\n", DATA).is_err());
}

#[test]
fn the_embedded_key_is_readable() {
    let k = embedded().unwrap();
    // EA2245E4D9C5F3C5, the id shown in the key's comment (stored in reverse).
    assert_eq!(
        hex::encode_upper(k.id.iter().rev().copied().collect::<Vec<_>>()),
        "EA2245E4D9C5F3C5"
    );
}

#[test]
fn reads_the_signed_version() {
    assert_eq!(
        signed_version("timestamp:1\tfile:a\tversion:1.2.3"),
        Some("1.2.3")
    );
    assert_eq!(signed_version("timestamp:1\tfile:a"), None);
}
