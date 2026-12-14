use super::*;

#[test]
fn compares_versions_by_number() {
    assert!(newer("0.10.0", "0.9.9"));
    assert!(newer("1.0.0", "0.99.1"));
    assert!(!newer("0.8.9", "0.8.9"));
    assert!(!newer("0.8.9-dev", "0.8.9"));
    assert!(newer("0.8.10", "0.8.9+abc"));
}
