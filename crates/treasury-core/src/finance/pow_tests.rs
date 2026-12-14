use super::*;
use rust_decimal_macros::dec;

#[test]
fn pow_dec_exact_and_fractional() {
    assert_eq!(pow_dec(dec!(1.1), dec!(1)), dec!(1.1));
    assert_eq!(pow_dec(dec!(1.1), dec!(2)), dec!(1.21));
    assert_eq!(pow_dec(dec!(1.21), dec!(0.5)).round_dp(10), dec!(1.1));
    assert!((pow_dec(dec!(1.1), dec!(1.5)) - dec!(1.15368973)).abs() < dec!(0.0000001));
}
