use super::*;

#[test]
fn cost_rounds_up_and_uses_cache_price() {
    assert_eq!(per_mtok(1, 3_000_000), 3);
    assert_eq!(per_mtok(1_000_000, 3_000_000), 3_000_000);
    assert_eq!(per_mtok(1, 1), 1);
    assert_eq!(per_mtok(0, 5), 0);
    assert_eq!(approx_tokens(8), 2);
}
