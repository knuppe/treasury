use super::*;

#[test]
fn allocation_closes_the_total() {
    assert_eq!(allocate(118, &[285000, 7000, 160000]), vec![75, 1, 42]);
    assert_eq!(
        allocate(118, &[285000, 7000, 160000]).iter().sum::<i64>(),
        118
    );
    assert_eq!(allocate(8, &[0, 0, 160000]), vec![0, 0, 8]);
    assert_eq!(allocate(5, &[0, 0]), vec![0, 0]);
}

#[test]
fn spec_name_and_kind() {
    assert_eq!(base_name("PETROBRAS PN N2"), "petrobras");
    assert_eq!(base_name("FII HGLG PAX HGLG11 CI"), "hglg pax hglg11");
    assert_eq!(kind_suffix("PETROBRAS PN N2"), Some("4"));
    assert_eq!(kind_suffix("VALE ON NM"), Some("3"));
    assert_eq!(kind_suffix("TAESA UNT N2"), Some("11"));
}
