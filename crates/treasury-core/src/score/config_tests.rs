use super::*;

#[test]
fn embedded_methodology_is_valid() {
    let m = Methodology::parse().expect("valid");
    assert_eq!(m.version, METHODOLOGY_VERSION);
    assert!(m.profiles.contains_key("equity_br/default"));
    assert!(m.profiles.contains_key("equity_br/banks"));
    assert!(m.profiles.contains_key("reit/tijolo"));
    // The file's order is preserved.
    let p = &m.profiles["equity_br/default"];
    assert_eq!(p.dimensions.0[0].0, "rentabilidade");
    assert_eq!(p.dimensions.0[0].1.metrics.0[0].0, "roic");
}

#[test]
fn bands_follow_the_spec() {
    let m = methodology();
    assert_eq!(m.band(100.0).label, "Robusto");
    assert_eq!(m.band(75.0).label, "Robusto");
    assert_eq!(m.band(74.4).label, "Saudável");
    assert_eq!(m.band(60.0).label, "Saudável");
    assert_eq!(m.band(59.0).label, "Atenção");
    assert_eq!(m.band(40.0).label, "Atenção");
    assert_eq!(m.band(39.4).label, "Risco");
    assert_eq!(m.band(0.0).label, "Risco");
}

#[test]
fn profile_anchor_overrides_catalog() {
    let m = methodology();
    let u = &m.profiles["equity_br/utilities"];
    let d = &m.profiles["equity_br/default"];
    assert_ne!(
        m.anchor(u, "net_debt_ebitda"),
        m.anchor(d, "net_debt_ebitda")
    );
    assert_eq!(m.anchor(d, "roe"), m.metrics["roe"].anchor.as_slice());
}
/// The methodology texts that apply outside Brazil come out in the app's language; the pt-BR of
/// the catalog repeats the methodology, and what exists only here keeps its text.
#[test]
fn methodology_texts_follow_the_app_language() {
    use crate::i18n::{Locale, catalog_keys, set_current, t};
    let m = methodology();
    const PREFIX: &str = "nucleo-metodologia-";
    let keys: Vec<&String> = catalog_keys(Locale::PtBr)
        .iter()
        .filter(|k| k.starts_with(PREFIX))
        .collect();
    assert!(keys.len() > 200, "{}", keys.len());
    set_current(Locale::PtBr);
    for key in keys {
        let (kind, id) = key[PREFIX.len()..].split_once('-').unwrap();
        let source = match kind {
            "metrica" => m.metrics.get(id).map(|d| d.label.clone()),
            "formula" => m.metrics.get(id).map(|d| d.formula.clone()),
            "indisponivel" => m.metrics.get(id).and_then(|d| d.unavailable.clone()),
            "dimensao" => m.dimensions.get(id).cloned(),
            "classe" => m.classes.get(id).cloned(),
            "flag" => m.flags.get(id).map(|f| f.label.clone()),
            "evento" => m.events.kinds.get(id).map(|k| k.label.clone()),
            "perfil" => m
                .profiles
                .iter()
                .find(|(k, _)| k.replace('/', "-") == id)
                .map(|(_, p)| p.label.clone()),
            "segmento" => m.class_segments.iter().find_map(|(class, cs)| {
                cs.segments
                    .iter()
                    .find(|(k, _)| format!("{class}-{k}") == id)
                    .map(|(_, s)| s.label.clone())
            }),
            _ => None,
        };
        assert_eq!(source, Some(t(key)), "{key}");
    }
    set_current(Locale::En);
    assert_eq!(m.metric_label("net_margin"), "Net margin");
    assert_eq!(
        m.metric_formula("current_ratio"),
        "Current assets ÷ current liabilities"
    );
    assert_eq!(
        m.profile_label("equity_intl/tech"),
        "Stocks outside Brazil: technology"
    );
    assert_eq!(
        m.segment_label("etf", "exterior", "x"),
        "Listed outside Brazil"
    );
    assert_eq!(m.class_label("crypto"), "Crypto assets");
    assert_eq!(
        m.flag_label("negative_equity"),
        "Negative shareholders' equity"
    );
    assert_eq!(m.event_label("litigio"), "Material litigation");
    let intl = &m.profiles["equity_intl/default"];
    assert_eq!(m.dimension_label(intl, "rentabilidade"), "Profitability");
    // Brazil only: the methodology text, in Portuguese.
    assert_eq!(m.profile_label("reit/tijolo"), "FII de tijolo");
    assert_eq!(m.class_label("reit"), "Fundos imobiliários");
    assert_eq!(m.flag_label("late_filing"), m.flags["late_filing"].label);
    let banks = &m.profiles["equity_br/banks"];
    assert_eq!(m.dimension_label(banks, "solvencia"), "Capital e liquidez");
    set_current(Locale::Es);
    assert_eq!(m.metric_label("pb"), "P/VL");
    set_current(Locale::PtBr);
}
