use super::unit_count;

#[test]
fn unit_count_ignores_ticker_digits() {
    assert_eq!(unit_count("1 ON / 2 PN"), 3);
    assert_eq!(unit_count("1 ON e 2PNs"), 3);
    assert_eq!(unit_count("1 KLBN3 + 4 KLBN4"), 5);
    assert_eq!(unit_count("2 ações preferenciais e 1 ação ordinária"), 3);
    assert_eq!(unit_count("1 ON E 2 PNA"), 3);
    assert_eq!(unit_count(""), 0);
}
