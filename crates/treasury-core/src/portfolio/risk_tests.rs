use super::*;

fn labels(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("2025-{:02}", i % 12 + 1)).collect()
}

#[test]
fn metrics_volatility_drawdown_and_sharpe() {
    // +10%, −20%, +5%, +10%: peak in month 1, trough in month 2, back in month 4 (1.1 × 0.8 ×
    // 1.05 × 1.1 = 1.0164 < 1.1: does not come back) → no recovery.
    let r = [Some(0.10), Some(-0.20), Some(0.05), Some(0.10)];
    let cdi = [Some(0.01); 4];
    let m = metrics(&labels(4), &r, &cdi).unwrap();
    assert_eq!(m.months, 4);
    assert!((m.max_drawdown - -0.20).abs() < 1e-9, "{m:?}");
    assert_eq!(m.drawdown_peak.as_deref(), Some("2025-01"));
    assert_eq!(m.drawdown_trough.as_deref(), Some("2025-02"));
    assert_eq!(m.drawdown_recovered, None);
    let sd = std(&[0.10, -0.20, 0.05, 0.10]);
    assert!((m.volatility - sd * 12f64.sqrt()).abs() < 1e-6);
    let excess = mean(&[0.09, -0.21, 0.04, 0.09]);
    assert!((m.sharpe.unwrap() - excess / sd * 12f64.sqrt()).abs() < 1e-3);
    assert!((m.cdi_annual.unwrap() - (1.01f64.powi(12) - 1.0)).abs() < 1e-6);
    assert_eq!(m.worst_month, Some(-0.2));
    // Recovers when it passes the peak.
    let r = [Some(0.10), Some(-0.10), Some(0.20)];
    let m = metrics(&labels(3), &r, &[None; 3]).unwrap();
    assert_eq!(m.drawdown_recovered.as_deref(), Some("2025-03"));
    assert_eq!(m.sharpe, None, "no CDI");
    // Drop right in month 1: the peak is the start.
    let m = metrics(&labels(2), &[Some(-0.05), Some(0.01)], &[None; 2]).unwrap();
    assert_eq!(m.drawdown_peak.as_deref(), Some("início"));
    assert_eq!(m.drawdown_recovered, None);
    // And it comes back when it passes the initial level (before, recovery never showed up).
    let m = metrics(
        &labels(3),
        &[Some(-0.05), Some(0.01), Some(0.06)],
        &[None; 3],
    )
    .unwrap();
    assert_eq!(m.drawdown_peak.as_deref(), Some("início"));
    assert_eq!(m.drawdown_recovered.as_deref(), Some("2025-03"));
}

#[test]
fn correlation_needs_overlap_and_detects_sign() {
    let a: Vec<Option<f64>> = (0..14).map(|i| Some((i as f64).sin())).collect();
    let b: Vec<Option<f64>> = a.iter().map(|x| x.map(|v| 2.0 * v + 0.01)).collect();
    let c: Vec<Option<f64>> = a.iter().map(|x| x.map(|v| -v)).collect();
    assert_eq!(correlation(&a, &b), Some(1.0));
    assert_eq!(correlation(&a, &c), Some(-1.0));
    let mut short = a.clone();
    for v in short.iter_mut().take(4) {
        *v = None;
    }
    assert_eq!(correlation(&short, &b), None, "only 10 months in common");
}

#[test]
fn weights_move_to_assets_that_existed_and_shares_sum_to_one() {
    let a = vec![Some(0.02), Some(0.01), Some(-0.01)];
    let b = vec![None, Some(0.03), Some(0.05)];
    let p = weighted(&[(&a, 0.5), (&b, 0.5)], 3);
    assert_eq!(p[0], Some(0.02));
    assert!((p[1].unwrap() - 0.02).abs() < 1e-12);
    // Risk parts add up to 1 when the series cover the same months.
    let x: Vec<Option<f64>> = (0..20)
        .map(|i| Some(((i * 7) % 5) as f64 / 100.0))
        .collect();
    let y: Vec<Option<f64>> = (0..20).map(|i| Some(((i * 3) % 4) as f64 / 50.0)).collect();
    let port = weighted(&[(&x, 0.3), (&y, 0.7)], 20);
    let s = risk_share(0.3, &x, &port).unwrap() + risk_share(0.7, &y, &port).unwrap();
    assert!((s - 1.0).abs() < 1e-3, "{s}");
}

#[test]
fn cdi_monthly_from_cumulative() {
    let m = monthly_from_cumulative(&[Some(0.01), Some(0.0201), None, Some(0.04)]);
    assert!((m[0].unwrap() - 0.01).abs() < 1e-12);
    assert!((m[1].unwrap() - 0.01).abs() < 1e-9);
    assert_eq!(m[2], None);
    assert_eq!(m[3], None);
}
