use super::*;
use rust_decimal_macros::dec;

#[test]
fn current_rules() {
    let r = TaxRules::for_year(2026);
    assert_eq!(r.swing_rate, dec!(0.15));
    assert_eq!(r.irrf_swing, dec!(0.00005));
    assert_eq!(r.stock_exemption_limit, 2_000_000);
    assert_eq!(r.darf_code, "6015");
}
