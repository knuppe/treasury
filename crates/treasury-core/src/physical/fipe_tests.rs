use super::*;

const BRANDS: &str = r#"[{"codigo":"1","nome":"Acura"},{"codigo":"59","nome":"VW - VolksWagen"}]"#;
const MODELS: &str = r#"{"modelos":[{"codigo":5940,"nome":"AMAROK High.CD 2.0 16V TDI 4x4 Dies. Aut"}],"anos":[{"codigo":"2014-3","nome":"2014 Diesel"}]}"#;
const YEARS: &str =
    r#"[{"codigo":"2022-3","nome":"2022 Diesel"},{"codigo":"2014-3","nome":"2014 Diesel"}]"#;
const QUOTE: &str = r#"{"TipoVeiculo":1,"Valor":"R$ 84.753,00","Marca":"VW - VolksWagen","Modelo":"AMAROK High.CD 2.0 16V TDI 4x4 Dies. Aut","AnoModelo":2014,"Combustivel":"Diesel","CodigoFipe":"005340-6","MesReferencia":"outubro de 2026","SiglaCombustivel":"D"}"#;

#[test]
fn parses_recorded_responses() {
    let b = parse_options(BRANDS).unwrap();
    assert_eq!(
        b[1],
        FipeOption {
            code: "59".into(),
            name: "VW - VolksWagen".into()
        }
    );
    let m = parse_options(MODELS).unwrap();
    assert_eq!(m[0].code, "5940", "numeric code becomes text");
    assert_eq!(parse_options(YEARS).unwrap()[1].code, "2014-3");
    let q = parse_quote(QUOTE).unwrap();
    assert_eq!(q.value, 8_475_300);
    assert_eq!(q.fipe_code, "005340-6");
    assert_eq!(q.model_year, 2014);
    assert_eq!(q.reference_month, "outubro de 2026");
    assert!(parse_quote(r#"{"error":"Nenhum veículo encontrado"}"#).is_err());
    assert!(parse_quote("<html>").is_err());
}

#[test]
fn urls_are_built_from_safe_codes() {
    let a = FipeOptionsArgs {
        vehicle_type: FipeVehicleType::Carros,
        brand_code: Some("59".into()),
        model_code: Some("5940".into()),
    };
    assert_eq!(
        options_url(&a).unwrap(),
        "https://parallelum.com.br/fipe/api/v1/carros/marcas/59/modelos/5940/anos"
    );
    assert_eq!(
        quote_url(FipeVehicleType::Motos, "80", "123", "2020-1").unwrap(),
        "https://parallelum.com.br/fipe/api/v1/motos/marcas/80/modelos/123/anos/2020-1"
    );
    assert!(quote_url(FipeVehicleType::Carros, "../x", "1", "1").is_err());
}

#[test]
#[ignore = "rede: consulta a API pública da FIPE"]
fn live_quote() {
    let q = fetch_quote(FipeVehicleType::Carros, "59", "5940", "2014-3").unwrap();
    assert!(q.value > 0 && !q.fipe_code.is_empty(), "{q:?}");
    let years = fetch_options(&FipeOptionsArgs {
        vehicle_type: FipeVehicleType::Carros,
        brand_code: Some("59".into()),
        model_code: Some("5940".into()),
    })
    .unwrap();
    assert!(!years.is_empty());
}
