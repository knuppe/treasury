use super::*;
use crate::score::config::methodology;

#[test]
fn equity_segments_from_fca_sector_and_layout() {
    let m = methodology();
    let seg = |s: &str| equity_segment(m, Some(s), Some(Layout::Industrial));
    assert_eq!(seg("Energia Elétrica"), "utilities");
    assert_eq!(seg("Emp. Adm. Part. - Energia Elétrica"), "utilities");
    assert_eq!(seg("Saneamento, Serv. Água e Gás"), "utilities");
    assert_eq!(seg("Extração Mineral"), "cyclicals");
    assert_eq!(seg("Petróleo e Gás"), "cyclicals");
    assert_eq!(seg("Comércio (Atacado e Varejo)"), "retail");
    assert_eq!(
        seg("Construção Civil, Mat. Constr. e Decoração"),
        "construction"
    );
    assert_eq!(
        seg("Emp. Adm. Part. - Const. Civil, Mat. Const. e Decoração"),
        "construction"
    );
    assert_eq!(seg("Serviços médicos"), "health");
    assert_eq!(seg("Comunicação e Informática"), "tech");
    assert_eq!(
        seg("Máquinas, Equipamentos, Veículos e Peças"),
        "industrials"
    );
    assert_eq!(seg("Emp. Adm. Part. - Sem Setor Principal"), "default");
    assert_eq!(
        equity_segment(m, Some("Bancos"), Some(Layout::Bank)),
        "banks"
    );
    // The layout wins over the sector (bank holding with a generic sector).
    assert_eq!(
        equity_segment(
            m,
            Some("Emp. Adm. Part. - Sem Setor Principal"),
            Some(Layout::Bank)
        ),
        "banks"
    );
    assert_eq!(
        equity_segment(
            m,
            Some("Seguradoras e Corretoras"),
            Some(Layout::Industrial)
        ),
        "insurance"
    );
    assert_eq!(equity_segment(m, None, None), "default");
    // Bank holding with ordinary company statements (Itaúsa): outside CAMELS.
    assert_eq!(
        seg("Emp. Adm. Part. - Intermediação Financeira"),
        "holdings"
    );
    assert_eq!(seg("Bancos"), "default");
    // With no known layout, the sector applies.
    assert_eq!(
        equity_segment(m, Some("Emp. Adm. Part. - Intermediação Financeira"), None),
        "banks"
    );
}

#[test]
fn reit_segments_from_composition() {
    let m = methodology();
    let c = |cri, fii, re| ReitComposition {
        cri: Some(cri),
        fii: Some(fii),
        real_estate: Some(re),
    };
    assert_eq!(reit_segment(m, c(0.8, 0.0, 0.0)), "papel");
    assert_eq!(reit_segment(m, c(0.1, 0.7, 0.0)), "fof");
    assert_eq!(reit_segment(m, c(0.0, 0.0, 0.9)), "tijolo");
    assert_eq!(reit_segment(m, c(0.3, 0.2, 0.4)), "hibrido");
    assert_eq!(reit_segment(m, ReitComposition::default()), "hibrido");
    assert_eq!(
        reit_subsegment(m, Some("Logística")).as_deref(),
        Some("Logística")
    );
    assert_eq!(reit_subsegment(m, Some("Multicategoria")), None);
}

#[test]
fn classes_map_to_methodology() {
    assert_eq!(class_of(AssetClass::StockBr), "equity_br");
    assert_eq!(class_of(AssetClass::Fii), "reit");
    assert_eq!(class_of(AssetClass::FixedIncome), "fi_bank");
}
