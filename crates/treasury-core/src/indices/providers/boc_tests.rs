use super::*;
use crate::time::parse_date;
use rust_decimal_macros::dec;

#[test]
fn valet_fx() {
    let v = parse_valet(include_str!("fixtures/boc_fx.json"), "FXUSDCAD").unwrap();
    assert!(v.len() >= 3);
    assert!(v.windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(v.last().unwrap().0, parse_date("2026-10-14").unwrap());
    assert_eq!(v.last().unwrap().1, dec!(1.4263));
    // Another series in the same body: nothing.
    assert!(
        parse_valet(include_str!("fixtures/boc_fx.json"), "FXEURCAD")
            .unwrap()
            .is_empty()
    );
    assert!(parse_valet(r#"{"message":"Series not found"}"#, "X").is_err());
    assert!(parse_valet("<html>", "X").is_err());
}
