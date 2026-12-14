use super::*;

#[test]
fn fees_compound_over_decades() {
    // R$ 100k, 4% real, 2% management × 0.5%, no contributions, 30 years.
    let p = project(100_000.0, 0.0, 0.04, 0.02, 0.0, 0.0, 0.005, 0.0, 30);
    let no_fees = 100_000.0 * 1.04f64.powi(30);
    assert!((p.no_fees as f64 - no_fees).abs() < 1.0, "{p:?}");
    let current = 100_000.0 * (1.04f64 * 0.98).powi(30);
    assert!((p.current as f64 - current).abs() < 1.0, "{p:?}");
    // About 44% of what net worth would be without fees.
    assert!(p.cost as f64 / no_fees > 0.4);
    assert!(p.savings > 0);
    // Load only weighs on the contributions.
    let with_loading = project(0.0, 1000.0, 0.04, 0.0, 0.0, 0.05, 0.0, 0.0, 10);
    assert!((with_loading.current as f64 / with_loading.no_fees as f64 - 0.95).abs() < 1e-4);
}
