use super::*;
use crate::score::config::methodology;

#[test]
fn decay_halves_every_half_life() {
    let m = methodology();
    let d = |s: &str| parse_date(s).unwrap();
    assert!((decay(m, d("2026-01-01"), d("2026-01-01")) - 1.0).abs() < 1e-9);
    let k = decay(m, d("2025-01-01"), d("2026-01-01"));
    assert!((k - 0.5).abs() < 0.01, "{k}");
    let e = ScoreEvent {
        id: "x".into(),
        asset_id: None,
        ticker: Some("X".into()),
        kind: "fraude".into(),
        kind_label: "Fraude".into(),
        title: "t".into(),
        event_date: "2025-01-01".into(),
        severity: Severity::Critical,
        cap: Some(25.0),
        penalty: Some(10.0),
        evidence_url: None,
        source: "user".into(),
        status: EventStatus::Accepted,
        resolved_at: None,
        note: None,
        effective_cap: None,
        effective_penalty: None,
    };
    let (c, p) = effect(m, &e, d("2026-01-01"));
    // A year later (4 quarters = one half-life): cap 25 → ~62.5; penalty 10 → ~5.
    assert!((c.unwrap() - 62.5).abs() < 1.0, "{c:?}");
    assert!((p.unwrap() - 5.0).abs() < 0.2, "{p:?}");
    let pending = ScoreEvent {
        status: EventStatus::Pending,
        ..e
    };
    assert_eq!(effect(m, &pending, d("2026-01-01")), (None, None));
}
