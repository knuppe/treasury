use super::*;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn drawdown_and_recovery_by_hand() {
    // 100 → 120 (peak) → 90 (−25%) → 110 → 121 (recovers on 05/01) → 100.
    let pts = vec![
        (d("2026-01-01"), 100.0),
        (d("2026-01-02"), 120.0),
        (d("2026-01-03"), 90.0),
        (d("2026-01-04"), 110.0),
        (d("2026-01-05"), 121.0),
        (d("2026-01-06"), 100.0),
    ];
    let dd = max_drawdown(&pts).unwrap();
    assert!(close(dd.depth, 0.25));
    assert_eq!(dd.peak, d("2026-01-02"));
    assert_eq!(dd.trough, d("2026-01-03"));
    assert_eq!(dd.recovered, Some(d("2026-01-05")));
    assert_eq!(dd.recovery_days, 2);
    // No recovery: days since the peak.
    let dd = max_drawdown(&pts[..4]).unwrap();
    assert_eq!(dd.recovered, None);
    assert_eq!(dd.recovery_days, 2);
    // Series only rising: no drop.
    let up = vec![(d("2026-01-01"), 1.0), (d("2026-01-02"), 1.1)];
    assert_eq!(max_drawdown(&up).unwrap().depth, 0.0);
}

#[test]
fn sharpe_and_sortino_by_hand() {
    // One year (365 days) with 4 returns: +10%, −5%, +10%, −5% → total
    // 1,1 · 0,95 · 1,1 · 0,95 = 1,092025.
    // Constant risk-free rate (level 1): Rf = 0.
    let dates = [
        "2025-01-01",
        "2025-04-02",
        "2025-07-02",
        "2025-10-01",
        "2026-01-01",
    ];
    let lv = [100.0, 110.0, 104.5, 114.95, 109.2025];
    let pts: Vec<Point> = dates.iter().zip(lv).map(|(s, v)| (d(s), v)).collect();
    let rf: Vec<Point> = dates.iter().map(|s| (d(s), 1.0)).collect();
    let r = risk_return(&pts, &rf).unwrap();
    let years = 365.0 / 365.25;
    let ret = 1.092025f64.powf(1.0 / years) - 1.0;
    assert!(close(r.ret, ret), "{}", r.ret);
    assert!(close(r.rf, 0.0));
    // Returns 0,10; −0,05; 0,10; −0,05: mean 0,025, sample deviation √(4·0,075²/3).
    let sd = (4.0 * 0.075f64.powi(2) / 3.0).sqrt();
    let ppy = 4.0 / years;
    assert!(close(r.vol, sd * ppy.sqrt()), "{}", r.vol);
    assert!(close(r.sharpe.unwrap(), ret / (sd * ppy.sqrt())));
    // Downside deviation: √((0,05² + 0,05²)/4) × √ppy.
    let down = (2.0 * 0.0025f64 / 4.0).sqrt() * ppy.sqrt();
    assert!(close(r.sortino.unwrap(), ret / down));
}

#[test]
fn relative_and_tracking() {
    let dates = ["2025-01-01", "2025-07-02", "2026-01-01"];
    let etf: Vec<Point> = dates
        .iter()
        .zip([100.0, 104.0, 109.0])
        .map(|(s, v)| (d(s), v))
        .collect();
    let idx: Vec<Point> = dates
        .iter()
        .zip([1000.0, 1050.0, 1100.0])
        .map(|(s, v)| (d(s), v))
        .collect();
    let r = relative(&etf, &idx).unwrap();
    assert!(close(r.total, 0.09));
    assert!(close(r.bench_total, 0.10));
    // Differences of the returns: 0,04 − 0,05 = −0,01; 109/104 − 1100/1050.
    let d2 = 109.0 / 104.0 - 1100.0 / 1050.0;
    let te = stdev(&[-0.01, d2]).unwrap() * (2.0f64 / (365.0 / 365.25)).sqrt();
    assert!(close(r.tracking_error, te), "{}", r.tracking_error);
}

#[test]
fn consistency_counts_monthly_windows() {
    // Fund yields 1% a month (12 months: +12,68%); benchmark 0,5% a month in the first 12
    // months and 3% after.
    let mut f = vec![];
    let mut b = vec![];
    let (mut lf, mut lb) = (100.0, 100.0);
    for i in 0..=24 {
        let dt = add_months(d("2024-01-31"), i);
        f.push((dt, lf));
        b.push((dt, lb));
        lf *= 1.01;
        lb *= if i < 12 { 1.005 } else { 1.03 };
    }
    // Windows ending from 01/2026 to 01/2025: 13. The fund wins the windows with up to two
    // months at 3% (1,005¹⁰ · 1,03² = 1,1152 < 1,1268; with three, 1,1429): 01–03/2025.
    let (n, wins) = rolling_12m_wins(&f, &b);
    assert_eq!(n, 13);
    assert_eq!(wins, 3);
}

#[test]
fn parity_deviation() {
    let pts: Vec<Point> = [1.0, 0.999, 1.002, 0.97, 1.0]
        .iter()
        .enumerate()
        .map(|(i, v)| (d("2026-01-01") + chrono::Duration::days(i as i64), *v))
        .collect();
    let (max, off, avg) = parity(&pts, 1.0, 0.005).unwrap();
    assert!(close(max, 0.03));
    assert!(close(off, 0.2));
    assert!(close(avg, (0.001 + 0.002 + 0.03) / 5.0));
}

#[test]
fn sampling_keeps_the_last_point() {
    let pts: Vec<Point> = (0..11)
        .map(|i| (d("2026-01-01") + chrono::Duration::days(i), i as f64 + 1.0))
        .collect();
    let w = sample_every(&pts, 5);
    assert_eq!(
        w.iter().map(|p| p.1).collect::<Vec<_>>(),
        vec![1.0, 6.0, 11.0]
    );
}

#[test]
fn cdi_levels_compound_daily() {
    let r = vec![(d("2026-01-02"), 0.05), (d("2026-01-05"), 0.05)];
    let l = level_from_daily_rates(&r);
    assert_eq!(l[0], (d("2026-01-01"), 1.0));
    assert!(close(l[2].1, 1.0005 * 1.0005));
    assert!(close(level_at(&l, d("2026-01-03")).unwrap(), 1.0005));
}
