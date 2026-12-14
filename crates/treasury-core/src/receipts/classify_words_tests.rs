use super::*;
use crate::import::text::fold;

#[test]
fn english_receipt_lines_with_the_usual_abbreviations() {
    let g = |d: &str| classify(&fold(d), "en");
    assert_eq!(g("GV WHL MLK GAL"), Some(Laticinios));
    assert_eq!(g("ORG BNNS"), Some(Hortifruti));
    assert_eq!(g("GRND BF 80/20 2LB"), Some(Carnes));
    assert_eq!(g("LARGE EGGS 12 CT"), Some(Laticinios));
    assert_eq!(g("WHEAT BREAD"), Some(Padaria));
    assert_eq!(g("HOT DOG BUNS 8CT"), Some(Padaria));
    assert_eq!(g("ICE CREAM VANILLA"), Some(Congelados));
    assert_eq!(g("PEANUT BUTTER CRNCHY"), Some(Mercearia));
    assert_eq!(g("LONG GRAIN RICE 5 LB"), Some(Mercearia));
    assert_eq!(g("COLA 12PK"), Some(Bebidas));
    assert_eq!(g("LAGER BEER 6PK"), Some(BebidasAlcoolicas));
    assert_eq!(g("PAPER TOWELS 6 ROLLS"), Some(Casa));
    assert_eq!(g("TOILET PAPER 12 ROLL"), Some(Higiene));
    assert_eq!(g("DISH SOAP 24 FL OZ"), Some(Limpeza));
    assert_eq!(g("IBUPROFEN 200MG"), Some(Farmacia));
    assert_eq!(g("DOG FOOD 30 LB"), Some(Pet));
    // Bottle deposit and bag fee are money, not a product: Outros.
    assert_eq!(g("BOTTLE DEPOSIT"), Some(Outros));
    assert_eq!(g("BAG FEE"), Some(Outros));
    assert_eq!(g("XYZ 123"), None);
}

#[test]
fn spanish_receipt_lines() {
    let g = |d: &str| classify(&fold(d), "es");
    assert_eq!(g("LECHE ENTERA 1L"), Some(Laticinios));
    assert_eq!(g("PECHUGA DE POLLO"), Some(Carnes));
    assert_eq!(g("PLÁTANO DE CANARIAS"), Some(Hortifruti));
    assert_eq!(g("BARRA DE PAN"), Some(Padaria));
    assert_eq!(g("ACEITE DE OLIVA 1L"), Some(Mercearia));
    assert_eq!(g("CERVEZA LATA 33CL"), Some(BebidasAlcoolicas));
    assert_eq!(g("PAPEL HIGIÉNICO 12 ROLLOS"), Some(Higiene));
    assert_eq!(g("DETERGENTE LÍQUIDO"), Some(Limpeza));
    assert_eq!(g("YERBA MATE 1KG"), Some(Mercearia));
    assert_eq!(classify("leite integral", "fr"), None);
}
