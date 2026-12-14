use super::*;

#[test]
fn normalizes_and_rejects_internal_codes() {
    // Made-up GTINs, with the check digit computed.
    assert_eq!(gtin14("7890000000017").as_deref(), Some("07890000000017"));
    assert_eq!(gtin14("07890000000017").as_deref(), Some("07890000000017"));
    assert_eq!(gtin14("7890000000018"), None);
    // Scale (2…), internal use (04…), coupon (05…), voucher (98…).
    assert_eq!(gtin14("2000000000015"), None);
    assert_eq!(gtin14("0400000000004"), None);
    assert_eq!(gtin14("0500000000009"), None);
    assert_eq!(gtin14("9800000000009"), None);
    assert_eq!(gtin14("0000000000000"), None);
    assert_eq!(gtin14("12345"), None);
    // US UPC-A becomes a GTIN-14 with two zeros.
    assert_eq!(gtin14("036000291452").as_deref(), Some("00036000291452"));
    assert_eq!(display("07890000000017"), "7890000000017");
    // What the person types: spaces and dashes do not count; each error has its own message.
    assert_eq!(check("789 0000 00001-7").unwrap(), "07890000000017");
    let msg = |c: &str| check(c).unwrap_err().message();
    assert_ne!(msg("78900"), msg("7890000000018"));
    assert_ne!(msg("7890000000018"), msg("2000000000015"));
    assert_eq!(display("00036000291452"), "036000291452");
}
