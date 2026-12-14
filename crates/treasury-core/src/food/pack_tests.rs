use super::*;

#[test]
fn sizes_from_descriptions_and_units() {
    assert_eq!(pack_of("ARROZ TIPO1 EXEMPLO 5KG"), Some((5.0, "kg")));
    assert_eq!(pack_of("CAFE TORRADO 500G"), Some((0.5, "kg")));
    assert_eq!(pack_of("REFRI LT 350ML"), Some((0.35, "l")));
    assert_eq!(pack_of("AGUA MINERAL 1,5L"), Some((1.5, "l")));
    assert_eq!(pack_of("LEITE UHT 6X1L"), Some((6.0, "l")));
    assert_eq!(pack_of("OVOS BRANCOS C/12"), Some((12.0, "un")));
    assert_eq!(pack_of("ALFACE CRESPA"), None);
    // Scale item: the receipt's quantity is already in kg.
    assert_eq!(
        base_of("BANANA PRATA", Some("0,535"), Some("KG")),
        Some((0.535, "kg"))
    );
    // Two 5 kg packages.
    assert_eq!(
        base_of("ARROZ 5KG", Some("2"), Some("UN")),
        Some((10.0, "kg"))
    );
    assert_eq!(
        base_of("ALFACE CRESPA", Some("1"), Some("UN")),
        Some((1.0, "un"))
    );
    assert_eq!(base_price(2_490, 5.0), Some(498));
    // US measures: stored in kg and L.
    let near = |got: Option<(f64, BaseUnit)>, want: f64, unit: &str| {
        let (q, u) = got.unwrap();
        assert!((q - want).abs() < 1e-6 && u == unit, "{q} {u}");
    };
    near(pack_of("GROUND BEEF 80/20 2 LB"), 0.907_184_74, "kg");
    near(pack_of("CHEDDAR CHEESE 8 OZ"), 0.226_796_185, "kg");
    near(pack_of("WHOLE MILK 1 GAL"), 3.785_411_784, "l");
    near(pack_of("SODA 12 FL OZ 6 PK"), 6.0 * 12.0 * L_PER_FLOZ, "l");
    near(pack_of("ORANGE JUICE 52 FL. OZ"), 52.0 * L_PER_FLOZ, "l");
    near(pack_of("GV WHL MLK GAL"), L_PER_GAL, "l");
    near(pack_of("2% MILK HALF GAL"), L_PER_GAL / 2.0, "l");
    assert_eq!(pack_of("LARGE EGGS 12 CT"), Some((12.0, "un")));
    assert_eq!(pack_of("EGGS GRADE A DOZEN"), Some((12.0, "un")));
    assert_eq!(pack_of("PAPER TOWELS PACK OF 6"), Some((6.0, "un")));
    // Variable weight in pounds ("2.31 lb @ 3.99/lb").
    near(
        base_of("BANANAS", Some("2.31"), Some("lb")),
        2.31 * KG_PER_LB,
        "kg",
    );
    assert_eq!(qty_text(0.535), "0.535");
    assert_eq!(qty_text(5.0), "5");
}
