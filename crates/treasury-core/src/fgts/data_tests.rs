use super::*;

#[test]
fn anniversary_bands_at_the_edges() {
    assert_eq!(anniversary_amount(50_000).0, 25_000);
    // 500,01: 40% + 50 = 250,00 (rounded).
    assert_eq!(anniversary_amount(50_001).0, 25_000);
    assert_eq!(anniversary_amount(2_000_000).0, 390_000);
    // 20.000,01: 5% + 2.900 = 3.900,00.
    assert_eq!(anniversary_amount(2_000_001).0, 390_000);
    assert_eq!(anniversary_amount(850_000).0, 235_000);
    assert_eq!(anniversary_amount(0).0, 0);
}

#[test]
fn jam_day_moves_to_21_in_april_2024() {
    assert_eq!(jam_day(2024, 3), 10);
    assert_eq!(jam_day(2024, 4), 21);
    assert_eq!(deposit_due_day(2024, 2), 7);
    assert_eq!(deposit_due_day(2024, 3), 20);
}
