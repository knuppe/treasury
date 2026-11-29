//! Member inherited from the account (docs/members.md): a transaction without a member in a
//! single-member account gets that member; changing the account's members carries the inherited
//! ones along, not those chosen by hand.

use serde_json::{Value, json};

use crate::api::Api;
use crate::paths::TreasuryPaths;

fn api() -> (tempfile::TempDir, Api) {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana", "Beto"]}),
    )
    .unwrap();
    (dir, api)
}

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}

fn member_of(api: &Api, txn: &str) -> (Option<String>, Option<String>) {
    api.with_session(|s, _| {
        Ok(s.db.conn().query_row(
            "SELECT member_id, member_origin FROM txn WHERE id = ?1",
            [txn],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    })
    .unwrap()
}

#[test]
fn transactions_inherit_the_account_member() {
    let (_d, api) = api();
    let members = api.call("household.list_members", json!({})).unwrap();
    let who = |n: &str| {
        members
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == n)
            .map(id)
            .unwrap()
    };
    let (ana, beto) = (who("Ana"), who("Beto"));
    let acc = id(&api
        .call(
            "accounts.create",
            json!({"name": "Conta da Ana", "kind": "checking", "opening_date": "2026-01-01", "member_ids": [ana]}),
        )
        .unwrap());
    let create = |desc: &str, member: Option<&str>| {
        let mut a =
            json!({"account_id": acc, "date": "2026-10-10", "amount": -1_000, "description": desc});
        if let Some(m) = member {
            a["member_id"] = json!(m);
        }
        id(&api.call("transactions.create", a).unwrap())
    };
    let herdado = create("mercado", None);
    let escolhido = create("presente", Some(&beto));
    let familia = create("conta de luz", None);
    assert_eq!(
        member_of(&api, &herdado),
        (Some(ana.clone()), Some("auto".into()))
    );
    assert_eq!(
        member_of(&api, &escolhido),
        (Some(beto.clone()), Some("manual".into()))
    );
    // "Família" chosen by hand: no member, and the account does not change it anymore.
    api.call(
        "transactions.set_member",
        json!({"ids": [familia], "member_id": null}),
    )
    .unwrap();
    assert_eq!(member_of(&api, &familia), (None, Some("manual".into())));
    // The account becomes Beto's: the inherited one follows; the chosen ones stay.
    api.call("accounts.update", json!({"id": acc, "member_ids": [beto]}))
        .unwrap();
    assert_eq!(
        member_of(&api, &herdado),
        (Some(beto.clone()), Some("auto".into()))
    );
    assert_eq!(member_of(&api, &escolhido).0, Some(beto.clone()));
    assert_eq!(member_of(&api, &familia).0, None);
    // Joint account: the inherited one is left without a member (the family's) and comes back when
    // there is a single member.
    api.call(
        "accounts.update",
        json!({"id": acc, "member_ids": [ana, beto]}),
    )
    .unwrap();
    assert_eq!(member_of(&api, &herdado), (None, None));
    api.call("accounts.update", json!({"id": acc, "member_ids": [ana]}))
        .unwrap();
    assert_eq!(
        member_of(&api, &herdado),
        (Some(ana.clone()), Some("auto".into()))
    );
    // Transaction moved to another account with the inherited member: the new account's.
    let acc2 = id(&api
        .call(
            "accounts.create",
            json!({"name": "Cartão do Beto", "kind": "checking", "opening_date": "2026-01-01", "member_ids": [beto]}),
        )
        .unwrap());
    api.call(
        "transactions.update",
        json!({"id": herdado, "account_id": acc2}),
    )
    .unwrap();
    assert_eq!(member_of(&api, &herdado).0, Some(beto));
}

/// "To solve" asks whose the joint-account transactions are: only those never answered count,
/// an explicit "Family" is an answer, and the item opens the list filtered to them.
#[test]
fn ownerless_joint_transactions_go_to_the_to_solve_list() {
    let (_d, api) = api();
    let members = api.call("household.list_members", json!({})).unwrap();
    let ids: Vec<String> = members.as_array().unwrap().iter().map(id).collect();
    let account = |name: &str, holders: &[String]| {
        id(&api
            .call(
                "accounts.create",
                json!({"name": name, "kind": "checking", "opening_date": "2026-01-01", "member_ids": holders}),
            )
            .unwrap())
    };
    let joint = account("Conta Conjunta Quiri", &ids);
    let nobody = account("Conta Sem Titular Quiri", &[]);
    let own = account("Conta da Ana Quiri", &ids[..1]);
    let create = |acc: &str, desc: &str| {
        id(&api
            .call(
                "transactions.create",
                json!({"account_id": acc, "date": "2026-10-10", "amount": -1_000, "description": desc}),
            )
            .unwrap())
    };
    let a = create(&joint, "feira quiri");
    let b = create(&joint, "farmácia quiri");
    let family = create(&joint, "luz quiri");
    create(&nobody, "gás quiri");
    create(&own, "café quiri");
    api.call(
        "transactions.set_member",
        json!({"ids": [family], "member_id": null}),
    )
    .unwrap();

    let page = api
        .call("transactions.query", json!({"ownerless": true}))
        .unwrap();
    let mut found: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["description"].as_str().unwrap())
        .collect();
    found.sort();
    assert_eq!(found, ["farmácia quiri", "feira quiri", "gás quiri"]);

    let ownerless = |api: &Api| {
        api.call("attention.list", json!({})).unwrap()["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["kind"] == "ownerless")
            .cloned()
    };
    let item = ownerless(&api).expect("item");
    assert_eq!(item["id"], "todo:ownerless");
    assert_eq!(item["count"], 3);
    assert_eq!(
        item["title"],
        "3 lançamentos da conta conjunta sem dono definido"
    );
    assert_eq!(item["route"], "/lancamentos?ownerless=1");

    // Answering through the bulk member action takes them out of the count.
    api.call(
        "transactions.set_member",
        json!({"ids": [a, b], "member_id": ids[1]}),
    )
    .unwrap();
    assert_eq!(ownerless(&api).unwrap()["count"], 1);
    // Dismissable like the other items.
    api.call("attention.dismiss", json!({"id": "todo:ownerless"}))
        .unwrap();
    assert!(ownerless(&api).is_none());
}

/// With one active member there is no one else to choose: no item.
#[test]
fn ownerless_item_needs_two_active_members() {
    let (_d, api) = api();
    let members = api.call("household.list_members", json!({})).unwrap();
    let beto = members
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Beto")
        .map(id)
        .unwrap();
    let acc = id(&api
        .call(
            "accounts.create",
            json!({"name": "Conta Solta Quiri", "kind": "checking", "opening_date": "2026-01-01"}),
        )
        .unwrap());
    api.call(
        "transactions.create",
        json!({"account_id": acc, "date": "2026-10-10", "amount": -1_000, "description": "x"}),
    )
    .unwrap();
    api.call("household.archive_member", json!({"id": beto}))
        .unwrap();
    let list = api.call("attention.list", json!({})).unwrap();
    assert!(
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["kind"] != "ownerless")
    );
}
