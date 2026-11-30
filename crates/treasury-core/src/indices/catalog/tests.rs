use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn catalog_covers_countries_and_defaults_to_brazil() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    assert_eq!(reference_country(c).unwrap(), ("BR".into(), true));
    let br = profile(c, "BR").unwrap().unwrap();
    assert_eq!(br.inflation.len(), 1);
    assert_eq!(br.inflation[0].id, "ipca");
    assert_eq!(br.fx_provider, "bcb_ptax");
    assert_eq!(
        inflation_series(c).unwrap(),
        vec![("ipca".into(), "monthly_rate".into())]
    );

    let cat = catalog(c).unwrap();
    assert!(cat.countries.len() >= 60, "{}", cat.countries.len());
    // Every country has at least one inflation; every catalog series has a known source.
    for p in &cat.countries {
        assert!(!p.inflation.is_empty(), "{} has no inflation", p.country);
        for s in p.inflation.iter().chain(&p.rates).chain(&p.fx) {
            assert!(s.provider.is_some(), "{}: source {}", s.id, s.source);
        }
    }
    let pt = profile(c, "PT").unwrap().unwrap();
    assert_eq!(pt.inflation[0].id, "hicp_pt");
    assert_eq!(pt.inflation[1].id, "wb_cpi_pt");
    assert_eq!(pt.rates[0].id, "estr");
    assert!(pt.fx.iter().any(|s| s.id == "fx_eur_usd"));
    let us = profile(c, "US").unwrap().unwrap();
    assert_eq!(
        us.inflation
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec!["us_cpi", "cpi_us_oecd", "wb_cpi_us"]
    );

    assert_eq!(set_reference_country(c, Some("pt")).unwrap(), "PT");
    assert_eq!(reference_country(c).unwrap(), ("PT".into(), false));
    let scope = sync_scope(c).unwrap();
    assert!(scope.contains(&"hicp_pt".to_string()));
    assert!(scope.contains(&"estr".to_string()));
    assert!(!scope.contains(&"cpi_jp".to_string()));
    assert!(set_reference_country(c, Some("XX")).is_err());
    assert_eq!(set_reference_country(c, None).unwrap(), "BR");
    assert!(
        sync_scope(c)
            .unwrap()
            .iter()
            // `ipca_g8`: education inflation (college goal, V148).
            .all(|s| ["ipca", "cdi", "selic_meta", "ipca_g8"].contains(&s.as_str()))
    );
    assert_eq!(default_country_for_currency("EUR"), "EA");
}

#[test]
fn country_names_and_notes_follow_the_locale() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    // In pt-BR, the name and the note are the ones stored in the catalog.
    let stored: (String, Option<String>) = c
        .query_row(
            "SELECT name, notes FROM country_profile WHERE country = 'NZ'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let nz = profile(c, "NZ").unwrap().unwrap();
    assert_eq!((nz.name, nz.notes), stored);
    assert_eq!(profile(c, "EA").unwrap().unwrap().name, "Zona do euro");
    crate::i18n::set_current(crate::i18n::Locale::En);
    let nz = profile(c, "NZ").unwrap().unwrap();
    assert_eq!(nz.name, "New Zealand");
    assert!(
        nz.notes
            .unwrap()
            .starts_with("Annual inflation from the World Bank")
    );
    let cat = catalog(c).unwrap();
    let names: Vec<&str> = cat.countries.iter().map(|p| p.name.as_str()).collect();
    assert!(
        names.contains(&"Germany") && names.contains(&"Euro area"),
        "{names:?}"
    );
    let mut sorted = names.clone();
    sorted.sort_by_key(|n| crate::import::text::fold(n));
    assert_eq!(names, sorted);
    crate::i18n::set_current(crate::i18n::Locale::PtBr);
}

#[test]
fn provider_errors_keep_the_portuguese_article() {
    use crate::indices::providers::bad_response;
    assert_eq!(
        bad_response("FRED", "x").message(),
        "resposta da FRED inválida: x"
    );
    assert_eq!(
        bad_response("Eurostat", "x").message(),
        "resposta do Eurostat inválida: x"
    );
    crate::i18n::set_current(crate::i18n::Locale::En);
    assert_eq!(
        bad_response("FRED", "x").message(),
        "invalid response from FRED: x"
    );
    let p = crate::indices::providers::DataProvider::WorldBank.info();
    assert!(p.name.starts_with("World Bank"), "{}", p.name);
    crate::i18n::set_current(crate::i18n::Locale::PtBr);
}
