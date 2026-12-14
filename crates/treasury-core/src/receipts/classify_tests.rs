use super::*;

#[test]
fn common_receipt_lines() {
    let g = |d: &str| classify(d).0;
    assert_eq!(
        classify("ARROZ TIO JOAO T1 5KG"),
        (ItemGroup::Mercearia, Some("Arroz"))
    );
    assert_eq!(g("FEIJAO CARIOCA KICALDO 1KG"), ItemGroup::Mercearia);
    assert_eq!(g("BANANA PRATA KG"), ItemGroup::Hortifruti);
    assert_eq!(g("ALFACE CRESPA UN"), ItemGroup::Hortifruti);
    assert_eq!(g("CARNE MOIDA PATINHO KG"), ItemGroup::Carnes);
    assert_eq!(g("FILE PEITO FRANGO SADIA 1KG"), ItemGroup::Carnes);
    assert_eq!(g("LEITE INTEGRAL ITALAC 1L"), ItemGroup::Laticinios);
    assert_eq!(
        classify("LEITE COND MOCOCA 395G"),
        (ItemGroup::DocesLanches, Some("Leite condensado lata"))
    );
    assert_eq!(g("QUEIJO MUSSARELA FATIADO"), ItemGroup::Laticinios);
    assert_eq!(g("PAO FRANCES KG"), ItemGroup::Padaria);
    assert_eq!(classify("PAO DE FORMA PULLMAN").1, Some("Pão de forma"));
    assert_eq!(g("BISC RECHEADO NEGRESCO"), ItemGroup::DocesLanches);
    assert_eq!(g("REFRIG COCA COLA 2L"), ItemGroup::Bebidas);
    assert_eq!(g("AGUA MINERAL S/GAS 1,5L"), ItemGroup::Bebidas);
    assert_eq!(g("AGUA SANITARIA QBOA 2L"), ItemGroup::Limpeza);
    assert_eq!(g("CERV BRAHMA LT 350ML"), ItemGroup::BebidasAlcoolicas);
    assert_eq!(g("DETERG YPE NEUTRO 500ML"), ItemGroup::Limpeza);
    assert_eq!(classify("SAB PO OMO 1KG").1, Some("Sabão em pó"));
    assert_eq!(g("PAPEL HIG NEVE 12 ROLOS"), ItemGroup::Higiene);
    assert_eq!(g("CREME DENTAL COLGATE 90G"), ItemGroup::Higiene);
    assert_eq!(g("FRALDA PAMPERS M 30UN"), ItemGroup::Bebe);
    assert_eq!(g("RACAO PEDIGREE 1KG"), ItemGroup::Pet);
    assert_eq!(g("DIPIRONA 500MG 10 COMP"), ItemGroup::Farmacia);
    assert_eq!(g("PILHA DURACELL AA"), ItemGroup::Casa);
    assert_eq!(g("XYZ 123"), ItemGroup::Outros);
    // Clothing with "manga" (sleeve) is not a fruit (Renner receipt).
    assert_eq!(
        classify("CAMISETA MASC MANGA CURTA ESTAMPADA"),
        (ItemGroup::Vestuario, Some("Camisa/Camiseta"))
    );
    assert_eq!(classify("BERMUDA SARJA MASC").1, Some("Bermuda"));
    assert_eq!(classify("BLUSA MANGA LONGA FEM").1, Some("Roupas"));
    assert_eq!(classify("TENIS CASUAL ADULTO").1, Some("Tênis Nacional"));
    assert_eq!(classify("MANGA PALMER KG").1, Some("Frutas"));
}
