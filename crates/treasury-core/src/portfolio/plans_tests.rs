use super::*;

#[test]
fn whole_shares_on_b3_and_fractions_elsewhere() {
    let d = |s: &str| Decimal::from_str(s).unwrap();
    assert_eq!(
        quantity_for(d("500"), d("32.10"), AssetClass::StockBr),
        Some(d("15"))
    );
    assert_eq!(
        quantity_for(d("500"), d("15432.10"), AssetClass::TreasuryBr),
        Some(d("0.03"))
    );
    assert_eq!(
        quantity_for(d("100"), d("3.0"), AssetClass::Fund),
        Some(d("33.333333"))
    );
    assert_eq!(quantity_for(d("10"), d("32.10"), AssetClass::StockBr), None);
    assert_eq!(quantity_for(d("10"), d("0"), AssetClass::Fund), None);
}
