use super::*;

#[test]
fn token_comparison() {
    assert!(token_eq("abc", "abc"));
    assert!(!token_eq("abd", "abc"));
    assert!(!token_eq("ab", "abc"));
    let t = new_token().unwrap();
    assert_eq!(t.len(), 43);
    assert_ne!(t, new_token().unwrap());
}
