use super::checked;

#[test]
fn only_web_addresses_open() {
    assert!(checked("https://brapi.dev/dashboard").is_ok());
    assert!(checked(" http://www.bcb.gov.br ").is_ok());
    for bad in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "x-apple.systempreferences:",
        "ssh://host",
        "https://",
        "nada",
    ] {
        assert!(checked(bad).is_err(), "{bad}");
    }
}
