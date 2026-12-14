#[test]
fn trims_bytes_after_eof() {
    let mut v = b"%PDF-1.4 ... startxref 10 %%EOF".to_vec();
    v.extend([0u8; 64]);
    assert_eq!(super::sanitize(&v), b"%PDF-1.4 ... startxref 10 %%EOF");
    assert_eq!(super::sanitize(b"sem fim"), b"sem fim");
}
