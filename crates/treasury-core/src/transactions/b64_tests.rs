use super::*;

#[test]
fn roundtrip_and_rfc_vectors() {
    for (raw, enc) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(encode(raw.as_bytes()), enc);
        assert_eq!(decode(enc).unwrap(), raw.as_bytes());
    }
    let bin: Vec<u8> = (0..=255u8).collect();
    assert_eq!(decode(&encode(&bin)).unwrap(), bin);
    // No padding, with line breaks, URL safe and data URL.
    assert_eq!(decode("Zm9vYg").unwrap(), b"foob");
    assert_eq!(decode("Zm9v\nYmFy\n").unwrap(), b"foobar");
    assert_eq!(decode("-_8=").unwrap(), decode("+/8=").unwrap());
    assert_eq!(
        decode("data:text/plain;base64,Zm9v").unwrap(),
        b"foo".to_vec()
    );
    assert!(decode("Zm9v!").is_err());
    assert!(decode("Z").is_err());
    assert!(decode("Zg==Zg==").is_err());
    assert!(decode("Zh==").is_err(), "leftover bits");
}
