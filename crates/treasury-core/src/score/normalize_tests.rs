use super::*;

#[test]
fn interp_clamps_and_interpolates() {
    let a = [(1.5, 0.0), (8.0, 100.0)];
    assert_eq!(interp(&a, 0.0), 0.0);
    assert_eq!(interp(&a, 1.5), 0.0);
    assert!((interp(&a, 4.75) - 50.0).abs() < 1e-9);
    assert_eq!(interp(&a, 20.0), 100.0);
    // Optimal range: rises, plateau, falls.
    let r = [(0.0, 20.0), (0.25, 100.0), (0.75, 100.0), (1.0, 50.0)];
    assert_eq!(interp(&r, 0.5), 100.0);
    assert!((interp(&r, 0.875) - 75.0).abs() < 1e-9);
}

#[test]
fn percentile_uses_mid_rank() {
    let p = sorted([1.0, 2.0, 3.0, 4.0]);
    assert_eq!(percentile_rank(&p, 0.5), Some(0.0));
    assert_eq!(percentile_rank(&p, 2.0), Some(37.5));
    assert_eq!(percentile_rank(&p, 2.5), Some(50.0));
    assert_eq!(percentile_rank(&p, 10.0), Some(100.0));
    assert_eq!(percentile_rank(&[], 1.0), None);
}

#[test]
fn winsorize_cuts_the_tails() {
    let p = sorted((1..=41).map(f64::from).chain([1000.0]));
    let (w, lo, hi) = winsorize(&p, 0.025, 0.975);
    assert!(lo > 1.0 && hi < 1000.0);
    assert_eq!(*w.last().unwrap(), hi);
    assert_eq!(w.len(), p.len());
}

#[test]
fn robust_z_and_phi() {
    assert!((phi(0.0) - 0.5).abs() < 1e-7);
    assert!((phi(1.96) - 0.975).abs() < 1e-3);
    let p = sorted([1.0, 2.0, 3.0, 4.0, 5.0]);
    assert!((robust_z_score(&p, 3.0).unwrap() - 50.0).abs() < 1e-6);
    assert!(robust_z_score(&p, 5.0).unwrap() > 80.0);
}

#[test]
fn series_stats() {
    assert_eq!(mean(&[1.0, 2.0, 3.0]), Some(2.0));
    assert!((stdev(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]).unwrap() - 2.138).abs() < 1e-3);
    let s = slope(&[(0.0, 1.0), (1.0, 3.0), (2.0, 5.0)]).unwrap();
    assert!((s - 2.0).abs() < 1e-12);
    assert_eq!(slope(&[(0.0, 1.0), (1.0, 2.0)]), None);
}
