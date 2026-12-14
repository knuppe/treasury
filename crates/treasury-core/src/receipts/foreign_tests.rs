use serde_json::{Value, json};

use super::*;
use crate::api::Api;
use crate::paths::TreasuryPaths;

fn link(json: &str) -> String {
    format!(
        "https://www.afip.gob.ar/fe/qr/?p={}",
        crate::transactions::b64::encode(json.as_bytes())
    )
}

fn api() -> (tempfile::TempDir, Api) {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new(TreasuryPaths::with_root(dir.path().join(".t")).unwrap()).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "Casa"}),
    )
    .unwrap();
    (dir, api)
}

fn read_qr(api: &Api, url: &str) -> crate::error::Result<Value> {
    api.call("receipts.foreign_qr", json!({ "url": url }))
}

#[test]
fn reads_the_afip_qr_in_a_brazilian_vault() {
    let (_d, api) = api();
    let url = link(
        r#"{"ver":1,"fecha":"2026-10-20","cuit":30712345678,"ptoVta":3,"tipoCmp":6,"nroCmp":12345,"importe":15234.5,"moneda":"PES","ctz":1,"tipoDocRec":99,"nroDocRec":0,"tipoCodAut":"E","codAut":76123456789012}"#,
    );
    assert!(is_foreign(&url));
    let r = read_qr(&api, &url).unwrap();
    assert_eq!(r["country"], "AR");
    assert_eq!(r["date"], "2026-10-20");
    assert_eq!(r["issuer_tax_id"], "30-71234567-8");
    assert_eq!(r["document"], "Factura B");
    assert_eq!(r["number"], "0003-00012345");
    assert_eq!(r["total"], 1_523_450);
    assert_eq!(r["currency"], "ARS");
    assert_eq!(r["credit"], false);
    assert_eq!(r["authorization"], "76123456789012");
    // Without a stored peso exchange rate, the value in reais is left to the person.
    assert!(r["converted"].is_null());
    // With the exchange rate, the value in reais comes out.
    api.call(
        "fx.set",
        json!({"base": "ARS", "quote": "BRL", "date": "2026-10-19", "rate": "0.0055"}),
    )
    .unwrap();
    let r = read_qr(&api, &url).unwrap();
    assert_eq!(r["converted"]["amount"], 8_379, "{r}");
    assert_eq!(r["converted"]["currency"], "BRL");
}

#[test]
fn tolerates_url_encoding_strings_and_dollars() {
    let (_d, api) = api();
    let json = r#"{"ver":1,"fecha":"2026-09-01","cuit":"20123456789","ptoVta":"1","tipoCmp":"8","nroCmp":"7","importe":"99.90","moneda":"DOL","ctz":"980.5"}"#;
    let p = crate::transactions::b64::encode(json.as_bytes()).replace('=', "%3D");
    let r = read_qr(&api, &format!("https://www.afip.gob.ar/fe/qr/?p={p}")).unwrap();
    assert_eq!(r["issuer_tax_id"], "20-12345678-9");
    assert_eq!(r["currency"], "USD");
    assert_eq!(r["total"], 9_990);
    assert_eq!(r["credit"], true, "credit note");
}

#[test]
fn other_links_say_where_they_are_from() {
    let (_d, api) = api();
    assert!(!is_foreign(
        "https://www.sefaz.rs.gov.br/NFCE/NFCE-COM.aspx?p=1"
    ));
    let e = read_qr(&api, "https://www.sii.cl/boleta?x=1").unwrap_err();
    assert!(e.message().contains("www.sii.cl"), "{}", e.message());
    let e = read_qr(&api, "https://www.afip.gob.ar/fe/qr/?p=naoebase64").unwrap_err();
    assert_eq!(e.code(), "invalid");
    // The usual reading, with a link from elsewhere, explains the same.
    let e = api
        .call(
            "receipts.preview",
            json!({"url": "https://www.sii.cl/boleta?x=1"}),
        )
        .unwrap_err();
    assert!(e.message().contains("www.sii.cl"), "{}", e.message());
}

/// The QR of Portuguese invoices (text with fields separated by `*`) and the Spanish VeriFactu
/// one (link with the fields): date, NIF, number and total, without opening any address.
#[test]
fn reads_the_portuguese_and_spanish_qr() {
    let dir = tempfile::tempdir().unwrap();
    let paths = crate::paths::TreasuryPaths::with_root(dir.path().join(".t")).unwrap();
    let api = Api::new(paths).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"], "country": "PT"}),
    )
    .unwrap();
    let pt = "A:500000000*B:999999990*C:PT*D:FS*E:N*F:20261114*G:FS 0012/3456*H:JFXYZ123-3456*I1:PT*I3:10.00*I4:0.60*I7:8.13*I8:1.87*N:2.47*O:20.60*Q:abcd*R:9999";
    assert!(is_foreign(pt));
    let r = api.call("receipts.foreign_qr", json!({"url": pt})).unwrap();
    assert_eq!(r["country"], "PT");
    assert_eq!(r["authority"], "AT");
    assert_eq!(r["date"], "2026-11-14");
    assert_eq!(r["issuer_tax_id"], "500000000");
    assert_eq!(r["tax_id_label"], "NIF");
    assert_eq!(r["document"], "Fatura simplificada");
    assert_eq!(r["number"], "FS 0012/3456");
    assert_eq!(r["total"], 2_060);
    assert_eq!(r["tax"], 247);
    assert_eq!(r["currency"], "EUR");
    assert_eq!(r["authorization"], "JFXYZ123-3456");
    assert!(r["converted"].is_null(), "the family already uses the euro");
    // Credit note and truncated QR.
    let nc = pt.replace("D:FS", "D:NC");
    assert_eq!(
        api.call("receipts.foreign_qr", json!({"url": nc})).unwrap()["credit"],
        true
    );
    assert!(
        api.call(
            "receipts.foreign_qr",
            json!({"url": "A:500000000*B:999999990*F:2026*O:1.00"})
        )
        .is_err()
    );

    let es = "https://www2.agenciatributaria.gob.es/wlpl/TIKE-CONT/ValidarQR?nif=B12345678&numserie=A%2F2026%2F0001&fecha=14-11-2026&importe=121.00";
    assert!(is_foreign(es));
    let r = api.call("receipts.foreign_qr", json!({"url": es})).unwrap();
    assert_eq!(r["country"], "ES");
    assert_eq!(r["authority"], "AEAT");
    assert_eq!(r["date"], "2026-11-14");
    assert_eq!(r["issuer_tax_id"], "B12345678");
    assert_eq!(r["number"], "A/2026/0001");
    assert_eq!(r["total"], 12_100);
    assert!(
        api.call(
            "receipts.foreign_qr",
            json!({"url": "https://www2.agenciatributaria.gob.es/wlpl/TIKE-CONT/ValidarQR?nif=B12345678"})
        )
        .is_err()
    );
}
