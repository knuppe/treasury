use regex::RegexBuilder;

use super::BUILTIN;

/// The first one that matches (the order is the priority).
fn hits(text: &str) -> Vec<&'static str> {
    BUILTIN
        .iter()
        .filter(|(_, _, _, re)| {
            RegexBuilder::new(re)
                .case_insensitive(true)
                .build()
                .unwrap()
                .is_match(text)
        })
        .map(|(n, ..)| *n)
        .take(1)
        .collect()
}

#[test]
fn common_statement_texts() {
    assert_eq!(
        hits("IFOOD *RESTAURANTE"),
        ["Delivery (iFood, Rappi, Uber Eats…)"]
    );
    assert_eq!(
        hits("UBER *EATS PENDING"),
        ["Delivery (iFood, Rappi, Uber Eats…)"]
    );
    assert_eq!(
        hits("UBER *TRIP HELP.UBER.COM"),
        ["Aplicativos de transporte (Uber, 99…)"]
    );
    assert_eq!(
        hits("NETFLIX.COM"),
        ["Streaming (Netflix, YouTube, Spotify…)"]
    );
    assert_eq!(
        hits("GOOGLE YOUTUBE PREMIUM"),
        ["Streaming (Netflix, YouTube, Spotify…)"]
    );
    assert_eq!(
        hits("DL*GOOGLE YOUTUBE"),
        ["Streaming (Netflix, YouTube, Spotify…)"]
    );
    assert_eq!(
        hits("Spotify P0123"),
        ["Streaming (Netflix, YouTube, Spotify…)"]
    );
    assert_eq!(hits("RAIA DROGASIL S/A"), ["Farmácia"]);
    assert_eq!(hits("AUTO POSTO SAO JORGE"), ["Combustível (postos)"]);
    assert_eq!(hits("TARIFA PACOTE DE SERVICOS"), ["Tarifas bancárias"]);
    assert_eq!(hits("IOF COMPRA INTERNACIONAL"), ["IOF"]);
    assert_eq!(hits("JUROS DO ROTATIVO"), [super::CARD_CHARGES]);
    assert!(hits("MORADIA ALUGUEL").is_empty());
    assert!(hits("PIX RECEBIDO CARLA").is_empty());
    assert!(hits("LIVRARIA CULTURA VIVA").is_empty());
    assert!(hits("PAGAMENTO FATURA").is_empty());
}
