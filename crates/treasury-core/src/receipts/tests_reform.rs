//! Receipts under Brazil's consumption tax reform: the invoice XML itemizes CBS, IBS and the
//! Imposto Seletivo per item (official layout, `imposto/IBSCBS` and `imposto/IS`), and from
//! 2027 on those taxes are charged on top of the item value.

use base64::Engine as _;
use serde_json::{Value, json};

use super::nfce;
use crate::api::Api;
use crate::paths::TreasuryPaths;

/// One `det` of the XML: item value, NCM, classification, CBS, IBS (state share) and, for a
/// good under the Imposto Seletivo, that tax.
#[allow(clippy::too_many_arguments)]
fn det(
    n: u32,
    name: &str,
    value: &str,
    ncm: &str,
    class: &str,
    cbs: &str,
    ibs: &str,
    selective: Option<&str>,
) -> String {
    let is = selective.map_or(String::new(), |v| {
        format!(
            "<IS><CSTIS>000</CSTIS><cClassTribIS>000001</cClassTribIS><vBCIS>{value}</vBCIS>\
             <pIS>4.2000</pIS><vIS>{v}</vIS></IS>"
        )
    });
    format!(
        "<det nItem=\"{n}\"><prod><cProd>{n}00</cProd><cEAN>SEM GTIN</cEAN><xProd>{name}</xProd>\
         <NCM>{ncm}</NCM><uCom>UN</uCom><qCom>1.0000</qCom><vUnCom>{value}</vUnCom>\
         <vProd>{value}</vProd></prod><imposto>{is}<IBSCBS><CST>{cst}</CST>\
         <cClassTrib>{class}</cClassTrib><gIBSCBS><vBC>{value}</vBC>\
         <gIBSUF><pIBSUF>0.0500</pIBSUF><vIBSUF>{ibs}</vIBSUF></gIBSUF>\
         <gIBSMun><pIBSMun>0.0500</pIBSMun><vIBSMun>0.00</vIBSMun></gIBSMun><vIBS>{ibs}</vIBS>\
         <gCBS><pCBS>11.2000</pCBS><vCBS>{cbs}</vCBS></gCBS></gIBSCBS></IBSCBS></imposto></det>",
        cst = &class[..3],
    )
}

/// A market invoice: rice (basic basket, zero rate), toothpaste (60% reduction), beer
/// (standard rate plus Imposto Seletivo) and washing powder (standard rate). `with_taxes` is
/// the `vNFTot` (the total with the taxes charged on top), `refund` the cashback discount.
pub(crate) fn xml(
    date: &str,
    with_taxes: Option<&str>,
    refund: Option<&str>,
    buyer: bool,
) -> String {
    let items = [
        det(
            1,
            "ARROZ TIPO 1 5KG",
            "25.90",
            "10063021",
            "200003",
            "0.00",
            "0.00",
            None,
        ),
        det(
            2,
            "CREME DENTAL 90G",
            "10.00",
            "33061000",
            "200035",
            "0.45",
            "0.00",
            None,
        ),
        det(
            3,
            "CERVEJA LATA 350ML",
            "20.00",
            "22030000",
            "000001",
            "2.33",
            "0.02",
            Some("0.84"),
        ),
        det(
            4,
            "SABAO EM PO 1KG",
            "30.00",
            "34025000",
            "000001",
            "3.36",
            "0.03",
            None,
        ),
    ]
    .concat();
    let dest = if buyer {
        "<dest><CPF>12345678909</CPF></dest>"
    } else {
        ""
    };
    let total = with_taxes.map_or(String::new(), |v| format!("<vNFTot>{v}</vNFTot>"));
    let dev = refund.map_or(String::new(), |v| format!("<vDevTrib>{v}</vDevTrib>"));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <nfeProc xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\"><NFe>\
         <infNFe Id=\"NFe35270312345678000199650010000012341000012342\" versao=\"4.00\">\
         <ide><cUF>35</cUF><mod>65</mod><dhEmi>{date}T10:21:05-03:00</dhEmi></ide>\
         <emit><CNPJ>12345678000199</CNPJ><xNome>MERCADO EXEMPLO LTDA</xNome></emit>{dest}{items}\
         <total><ICMSTot><vProd>85.90</vProd><vDesc>0.00</vDesc><vNF>85.90</vNF></ICMSTot>\
         <ISTot><vIS>0.84</vIS></ISTot><IBSCBSTot><vBCIBSCBS>86.74</vBCIBSCBS>\
         <gIBS><gIBSUF><vDif>0.00</vDif><vDevTrib>0.00</vDevTrib><vIBSUF>0.05</vIBSUF></gIBSUF>\
         <gIBSMun><vDif>0.00</vDif><vDevTrib>0.00</vDevTrib><vIBSMun>0.00</vIBSMun></gIBSMun>\
         <vIBS>0.05</vIBS></gIBS><gCBS><vDif>0.00</vDif>{dev}<vCBS>6.14</vCBS></gCBS></IBSCBSTot>\
         {total}</total></infNFe></NFe></nfeProc>"
    )
}

fn api(country: &str) -> (tempfile::TempDir, Api) {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = Api::new(paths).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"],
               "country": country}),
    )
    .unwrap();
    (dir, api)
}

pub(crate) fn file(xml: &str) -> Value {
    json!({"files": [{"filename": "nota.xml",
        "content_base64": base64::engine::general_purpose::STANDARD.encode(xml)}]})
}

#[test]
fn the_xml_itemizes_the_reform_taxes_per_item_and_in_the_totals() {
    let p = nfce::parse_xml(&xml("2027-03-10", Some("92.93"), None, true));
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    assert_eq!(
        (p.cbs_total, p.ibs_total, p.selective_total),
        (Some(614), Some(5), Some(84))
    );
    assert_eq!(p.tax_refund, None);
    assert_eq!(p.buyer_identified, Some(true));
    let rice = &p.items[0];
    assert_eq!(rice.ncm.as_deref(), Some("10063021"));
    assert_eq!(rice.tax_class.as_deref(), Some("200003"));
    assert_eq!(
        (rice.cbs, rice.ibs, rice.selective),
        (Some(0), Some(0), None)
    );
    let beer = &p.items[2];
    assert_eq!(
        (beer.cbs, beer.ibs, beer.selective),
        (Some(233), Some(2), Some(84))
    );
    // From 2027 on the taxes come on top: the buyer pays `vNFTot`, and each item's total is
    // its value plus its own taxes.
    assert_eq!(p.paid, 9_293);
    assert_eq!(p.items_total, 9_293);
    assert_eq!(
        p.items.iter().map(|i| i.total).collect::<Vec<_>>(),
        [2_590, 1_045, 2_319, 3_339]
    );
    assert_eq!(p.tax_total, None);
}

#[test]
fn the_2026_test_year_keeps_the_item_values_and_only_records_the_amounts() {
    // In 2026 the amounts were informative: nothing was charged on top.
    let p = nfce::parse_xml(&xml("2026-08-10", Some("92.93"), None, false));
    assert_eq!((p.cbs_total, p.ibs_total), (Some(614), Some(5)));
    assert_eq!((p.paid, p.items_total), (8_590, 8_590));
    assert_eq!(p.items[2].total, 2_000);
    assert_eq!(p.buyer_identified, Some(false));
    // Without the total with taxes, nothing is added either.
    let p = nfce::parse_xml(&xml("2027-03-10", None, None, true));
    assert_eq!((p.paid, p.items[2].total), (8_590, 2_000));
    // The cashback given as a discount on the invoice.
    let p = nfce::parse_xml(&xml("2027-03-10", Some("92.93"), Some("1.23"), true));
    assert_eq!(p.tax_refund, Some(123));
    // An invoice from before the reform has none of it.
    let old = nfce::parse_xml(super::tests::XML);
    assert_eq!(
        (
            old.cbs_total,
            old.ibs_total,
            old.selective_total,
            old.tax_refund
        ),
        (None, None, None, None)
    );
    assert_eq!(old.buyer_identified, Some(true));
    assert_eq!(old.items[0].ncm, None);
}

#[test]
fn the_page_totals_lines_of_the_new_taxes_are_read_only_when_they_open_the_line() {
    let text = "MERCADO EXEMPLO LTDA\nCNPJ: 12.345.678/0001-99\n\
        ARROZ TIPO 1 5KG (Código: 100) Qtde.:1 UN: UN Vl. Unit.: 25,90 Vl. Total 25,90\n\
        Valor total R$ 25,90\nValor a pagar R$: 25,90\n\
        Valor total da CBS R$ 1,23\nIBS R$ 0,02\nImposto Seletivo R$ 0,84\n\
        Emissão: 10/03/2027 10:21:05";
    let p = nfce::parse_text(text);
    assert_eq!(
        (p.cbs_total, p.ibs_total, p.selective_total),
        (Some(123), Some(2), Some(84))
    );
    // A store or a product with the letters in the name is not a total.
    let p = nfce::parse_text(&text.replace("Valor total da CBS R$ 1,23", "LOJAS CBS 1,23"));
    assert_eq!(p.cbs_total, None);
}

#[test]
fn a_stored_receipt_carries_the_itemized_taxes_and_each_items_treatment() {
    let (_d, api) = api("BR");
    let r = api
        .call(
            "receipts.import",
            file(&xml("2027-03-10", Some("92.93"), None, true)),
        )
        .unwrap();
    assert_eq!(
        (r["cbs"].clone(), r["ibs"].clone(), r["selective"].clone()),
        (json!(614), json!(5), json!(84))
    );
    assert_eq!(r["buyer_identified"], true);
    assert_eq!(r["paid"], 9_293);
    assert_eq!(r["tax_added"], 0);
    assert_eq!(r["tax_printed"], false);
    let items = r["items"].as_array().unwrap();
    // Rice: the classification on the invoice says basic basket, zero rate.
    assert_eq!(items[0]["treatment"]["low"], "zero");
    assert_eq!(items[0]["treatment"]["origin"], "document");
    assert_eq!(items[0]["treatment"]["annex"], "I");
    assert_eq!(items[1]["treatment"]["low"], "reduced_60");
    // Beer: standard rate, Imposto Seletivo, no cashback.
    assert_eq!(items[2]["treatment"]["low"], "standard");
    assert_eq!(items[2]["treatment"]["selective"], "all");
    assert_eq!(items[2]["treatment"]["cashback"], "none");
    assert_eq!(items[3]["treatment"]["cashback"], "other");
    // No printed approximate total: each item's tax is what the invoice itemizes plus the
    // estimate of what stays embedded (ICMS and import tax of the item's group).
    for it in items {
        assert_eq!(it["tax_origin"], "itemized", "{it}");
        let itemized = it["cbs"].as_i64().unwrap_or(0)
            + it["ibs"].as_i64().unwrap_or(0)
            + it["selective"].as_i64().unwrap_or(0);
        assert!(it["tax"].as_i64().unwrap() >= itemized, "{it}");
    }
    // Rice (basic foods): no CBS, 4.59% of 25.90 still embedded.
    assert_eq!(items[0]["tax"], 119);
    let sum: i64 = items.iter().map(|i| i["tax"].as_i64().unwrap()).sum();
    assert_eq!(r["tax"], sum);
    // The list brings the same totals; re-reading keeps them.
    let again = api.call("receipts.get", json!({"id": r["id"]})).unwrap();
    assert_eq!(again["cbs"], 614);
    assert_eq!(again["items"][2]["ncm"], "22030000");
    assert_eq!(again["items"][2]["tax_class"], "000001");
}

#[test]
fn a_printed_approximate_total_still_wins_over_the_itemized_taxes() {
    let (_d, api) = api("BR");
    let with_printed = xml("2027-03-10", Some("92.93"), None, true).replace(
        "<vNF>85.90</vNF>",
        "<vNF>85.90</vNF><vTotTrib>20.00</vTotTrib>",
    );
    let r = api.call("receipts.import", file(&with_printed)).unwrap();
    assert_eq!(r["tax"], 2_000);
    assert_eq!(r["tax_printed"], true);
    assert_eq!(r["cbs"], 614);
    let items = r["items"].as_array().unwrap();
    assert!(items.iter().all(|i| i["tax_origin"] == "nfce"));
    assert_eq!(
        items
            .iter()
            .map(|i| i["tax"].as_i64().unwrap())
            .sum::<i64>(),
        2_000
    );
}

#[test]
fn changing_the_group_of_an_itemized_item_keeps_what_the_invoice_itemizes() {
    let (_d, api) = api("BR");
    let r = api
        .call(
            "receipts.import",
            file(&xml("2027-03-10", Some("92.93"), None, true)),
        )
        .unwrap();
    let before = r["items"][3]["tax"].as_i64().unwrap();
    let cats = api.call("food.categories", json!({})).unwrap();
    let drinks = cats
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["seed_key"] == "bebidas")
        .unwrap()["id"]
        .clone();
    let r = api
        .call(
            "receipts.update",
            json!({"id": r["id"], "categories": [{"line": 4, "category_id": drinks}]}),
        )
        .unwrap();
    let it = &r["items"][3];
    assert_eq!(it["tax_origin"], "itemized");
    assert_eq!(
        (it["cbs"].clone(), it["ibs"].clone()),
        (json!(336), json!(3))
    );
    // Only the embedded estimate follows the new group.
    assert_ne!(it["tax"].as_i64().unwrap(), before);
    assert!(it["tax"].as_i64().unwrap() >= 339);
}

/// The tax estimate of the year shows what the invoices itemize, as part of the receipts'
/// tax (not on top of it), and how the reform treats each consumption group.
#[test]
fn the_tax_estimate_shows_what_the_invoices_itemize() {
    use chrono::Datelike;
    let (_d, api) = api("BR");
    let year = crate::time::today_local().year();
    // Before 2027 nothing is charged on top: the invoice only records the amounts.
    let date = format!("{year}-01-15");
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Conta", "kind": "checking", "opening_date": "2024-01-01"}),
        )
        .unwrap()["id"]
        .clone();
    let market = api
        .call("categories.list", json!({}))
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Mercado")
        .unwrap()["id"]
        .clone();
    let paid = if year >= 2027 { 9_293 } else { 8_590 };
    let txn = api
        .call(
            "transactions.create",
            json!({"account_id": acc, "date": date, "amount": -paid, "description": "MERCADO",
                   "kind": "expense", "category_id": market}),
        )
        .unwrap()["id"]
        .clone();
    let mut args = file(&xml(&date, Some("92.93"), Some("1.00"), true));
    args["txn_id"] = txn;
    let r = api.call("receipts.import", args).unwrap();
    let e = api
        .call("tax_burden.estimate", json!({"year": year}))
        .unwrap();
    let it = &e["itemized"];
    assert_eq!(it["receipts"], 1);
    assert_eq!(
        (
            it["cbs"].clone(),
            it["ibs"].clone(),
            it["selective"].clone()
        ),
        (json!(614), json!(5), json!(84))
    );
    assert_eq!(it["refund"], 100);
    assert_eq!(it["paid"], paid);
    // The receipt's tax is in the consumption part once; the itemized block adds nothing.
    let receipts = e["consumption"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["origin"] == "receipt")
        .unwrap();
    assert_eq!(receipts["taxes"]["probable"], r["tax"]);
    assert!(r["tax"].as_i64().unwrap() >= 614 + 5 + 84);
}

#[test]
fn outside_brazil_the_estimate_has_no_reform_block() {
    let (_d, api) = api("US");
    let e = api.call("tax_burden.estimate", json!({})).unwrap();
    assert!(e["itemized"].is_null());
    assert!(
        e["consumption"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["treatment"].is_null())
    );
}

/// The Consumption summary of the month says how the items fall under the reform, and the
/// product's price history carries the price without the itemized taxes.
#[test]
fn the_consumption_summary_splits_the_month_by_treatment() {
    let (_d, api) = api("BR");
    let date = crate::time::fmt_date(crate::time::today_local());
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Conta", "kind": "checking", "opening_date": "2024-01-01"}),
        )
        .unwrap()["id"]
        .clone();
    let mut args = file(&xml(&date, None, None, true));
    args["payment"] = json!({"mode": "create", "account_id": acc});
    let r = api.call("receipts.import", args).unwrap();
    let s = api
        .call("food.summary", json!({"month": &date[..7]}))
        .unwrap();
    let reform = &s["reform"];
    // Rice (zero rate), toothpaste (60% reduction), beer and washing powder (standard rate):
    // every treatment comes from the classification written on the invoice.
    assert_eq!(reform["zero"], 2_590);
    assert_eq!(reform["reduced"], 1_000);
    assert_eq!(reform["standard"], 2_000 + 3_000);
    assert_eq!(reform["uncertain"], 0);
    assert_eq!(reform["from_invoice"], 8_590);
    assert_eq!(reform["selective_spent"], 2_000);
    assert_eq!(
        (
            reform["cbs"].clone(),
            reform["ibs"].clone(),
            reform["selective"].clone()
        ),
        (json!(614), json!(5), json!(84))
    );
    // The price history of the beer: what the invoice itemizes and the price without it.
    let beer = r["items"][2]["product_id"].as_str().unwrap();
    let h = api
        .call("food.product_history", json!({"id": beer}))
        .unwrap();
    let point = &h["points"][0];
    assert_eq!(point["itemized"], 233 + 2 + 84);
    let price = point["base_price"].as_i64().unwrap();
    let net = point["net_base_price"].as_i64().unwrap();
    assert_eq!(
        net,
        (price as f64 * (2_000 - 319) as f64 / 2_000.0).round() as i64
    );
    // The treatment of the product follows its latest invoice.
    let t = api
        .call("tax_burden.reform_treatment", json!({"product_id": beer}))
        .unwrap();
    assert_eq!(
        (
            t["low"].clone(),
            t["selective"].clone(),
            t["origin"].clone()
        ),
        (json!("standard"), json!("all"), json!("document"))
    );

    // A typed purchase has no invoice data: the likely range of the category, and what is
    // not a single treatment counts as uncertain.
    let cats = api.call("food.categories", json!({})).unwrap();
    let id = |seed: &str| {
        cats.as_array()
            .unwrap()
            .iter()
            .find(|c| c["seed_key"] == seed)
            .unwrap_or_else(|| panic!("category {seed}"))["id"]
            .clone()
    };
    api.call(
        "food.purchase_save",
        json!({"date": date, "store_name": "Feira",
               "items": [
                   {"description": "Banana", "total": 800, "category_id": id("hortifruti.frutas")},
                   {"description": "Pão de queijo", "total": 1_200, "category_id": id("padaria.paes")}],
               "payment": {"mode": "create", "account_id": acc}}),
    )
    .unwrap();
    let s = api
        .call("food.summary", json!({"month": &date[..7]}))
        .unwrap();
    assert_eq!(s["reform"]["zero"], 2_590 + 800);
    assert_eq!(s["reform"]["uncertain"], 1_200);
    assert_eq!(s["reform"]["from_invoice"], 8_590);
}

#[test]
fn outside_brazil_the_consumption_summary_has_no_reform_block() {
    let (_d, api) = api("US");
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Checking", "kind": "checking", "opening_date": "2024-01-01"}),
        )
        .unwrap()["id"]
        .clone();
    let date = crate::time::fmt_date(crate::time::today_local());
    api.call(
        "food.purchase_save",
        json!({"date": date, "store_name": "Market",
               "items": [{"description": "Banana", "total": 800}],
               "payment": {"mode": "create", "account_id": acc}}),
    )
    .unwrap();
    let s = api
        .call("food.summary", json!({"month": &date[..7]}))
        .unwrap();
    assert!(s["reform"].is_null());
    let r = api.call("receipts.list", json!({})).unwrap();
    let full = api.call("receipts.get", json!({"id": r[0]["id"]})).unwrap();
    assert!(full["items"][0]["treatment"].is_null());
}
