use super::*;

#[test]
fn curve_interpolates_and_clamps() {
    let pts = &[(0.0, 0.0), (0.1, 60.0), (0.2, 100.0)];
    assert_eq!(curve(-1.0, pts), 0.0);
    assert!((curve(0.05, pts) - 30.0).abs() < 1e-9);
    assert!((curve(0.15, pts) - 80.0).abs() < 1e-9);
    assert_eq!(curve(0.5, pts), 100.0);
}

#[test]
fn bands_cover_the_scale() {
    let b = bands(ISF_BANDS);
    assert_eq!(band_of(&b, 56.7).unwrap().label, "Ok");
    assert_eq!(band_of(&b, 36.4).unwrap().label, "Ruim");
    assert_eq!(band_of(&b, 36.5).unwrap().label, "Muito baixa");
    assert_eq!(band_of(&b, 100.0).unwrap().label, "Ótima");
    for s in 0..=100 {
        assert!(band_of(&b, s as f64).is_some(), "{s}");
        assert!(band_of(&bands(RATIO_BANDS), s as f64).is_some(), "{s}");
    }
}

#[test]
fn weighted_ignores_unknown() {
    assert_eq!(
        weighted(&[(Some(80.0), 0.6), (None, 0.4)]),
        Some((80.0, 0.6))
    );
    assert_eq!(weighted(&[(None, 1.0)]), None);
}
