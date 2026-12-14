use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

#[test]
fn brl_to_usd_with_spread_iof_and_fee() {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    let acc = |name: &str, kind: &str, ccy: &str| {
        api.call(
            "accounts.create",
            json!({"name": name, "kind": kind, "currency": ccy, "opening_date": "2026-01-01"}),
        )
        .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let brl = acc("Itaú", "checking", "BRL");
    let usd = acc("Avenue", "foreign", "USD");
    let args = json!({"from_account_id": brl, "to_account_id": usd, "date": "2026-10-10",
                      "amount_to": 100_000, "reference_rate": "5,40", "spread_pct": "1",
                      "iof_pct": "1,1", "fee": 1_500, "reference_source": "bcb_ptax"});
    let q = api.call("fx.exchange_quote", args.clone()).unwrap();
    // US$ 1,000 × 5.454 = R$ 5,454.00; IOF 1.1% = R$ 59.99; fee R$ 15.
    assert_eq!(q["rate"], "5.454");
    assert_eq!(q["amount_from"], 545_400);
    assert_eq!(q["iof_amount"], 5_999);
    assert_eq!(q["total_from"], 545_400 + 5_999 + 1_500);
    assert_eq!(q["vet"], "5.52899");
    let op = api.call("fx.exchange", args).unwrap();
    assert_eq!(op["amount_to"], 100_000);
    let list = api.call("fx.operations", json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    // The amount + IOF + fee went out; US$ 1,000 came in.
    let b = api.call("accounts.get", json!({"id": brl})).unwrap();
    assert_eq!(b["balance"], -(545_400 + 5_999 + 1_500));
    let u = api.call("accounts.get", json!({"id": usd})).unwrap();
    assert_eq!(u["balance"], 100_000);
    // Same currency is a transfer, not an exchange.
    assert!(
        api.call(
            "fx.exchange_quote",
            json!({"from_account_id": brl, "to_account_id": brl, "date": "2026-10-10",
                   "amount_from": 1, "rate": "1"})
        )
        .is_err()
    );
    let p = super::parse_bulletins(
        r#"{"value":[{"cotacaoCompra":5.2,"cotacaoVenda":5.21,"dataHoraCotacao":"2026-10-16 10:10:11.5","tipoBoletim":"Abertura"},
                         {"cotacaoCompra":5.3,"cotacaoVenda":5.31,"dataHoraCotacao":"2026-10-16 11:09:00.1","tipoBoletim":"Intermediário"}]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!(p.1, "Intermediário");
    assert_eq!(p.3.to_string(), "5.31");
}
