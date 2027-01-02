//! Monthly settlement between members (docs/household-settlement.md), through the dispatcher:
//! what is a house expense, who paid, the three ways to split, the transfers that settle and the
//! balance accumulated since the start month. Invented data only.

use serde_json::{Value, json};

use crate::api::Api;
use crate::paths::TreasuryPaths;

struct Env {
    _dir: tempfile::TempDir,
    api: Api,
    ana: String,
    beto: String,
    ana_acc: String,
    beto_acc: String,
    joint: String,
    rent: String,
    groceries: String,
    restaurants: String,
}

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana", "Beto"]}),
    )
    .unwrap();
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
    let account = |name: &str, holders: Vec<&String>| {
        id(&api
            .call(
                "accounts.create",
                json!({"name": name, "kind": "checking", "opening_date": "2026-01-01", "member_ids": holders}),
            )
            .unwrap())
    };
    let ana_acc = account("Conta Ana Tamarindo", vec![&ana]);
    let beto_acc = account("Conta Beto Tamarindo", vec![&beto]);
    let joint = account("Conta Conjunta Tamarindo", vec![&ana, &beto]);
    let cats = api
        .call("categories.list", json!({"kind": "expense"}))
        .unwrap();
    let cat = |path: &str| {
        cats.as_array()
            .unwrap()
            .iter()
            .find(|c| c["path"] == path)
            .map(id)
            .unwrap_or_else(|| panic!("{path}"))
    };
    let (rent, groceries, restaurants) = (
        cat("Moradia › Aluguel"),
        cat("Alimentação › Mercado"),
        cat("Alimentação › Restaurantes"),
    );
    Env {
        _dir: dir,
        api,
        ana,
        beto,
        ana_acc,
        beto_acc,
        joint,
        rent,
        groceries,
        restaurants,
    }
}

impl Env {
    fn expense(
        &self,
        account: &str,
        date: &str,
        amount: i64,
        category: &str,
        what: &str,
    ) -> String {
        id(&self
            .api
            .call(
                "transactions.create",
                json!({"account_id": account, "date": date, "amount": -amount,
                       "description": what, "category_id": category}),
            )
            .unwrap())
    }

    fn income(&self, account: &str, date: &str, amount: i64) {
        self.api
            .call(
                "transactions.create",
                json!({"account_id": account, "date": date, "amount": amount, "description": "Salário"}),
            )
            .unwrap();
    }

    fn transfer(&self, from: &str, to: &str, date: &str, amount: i64) -> String {
        self.api
            .call(
                "transactions.create_transfer",
                json!({"from_account_id": from, "to_account_id": to, "date": date, "amount": amount}),
            )
            .unwrap()["transfer_id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn configure(&self, extra: Value) -> Value {
        let mut a = json!({
            "participants": [self.ana, self.beto],
            "mode": "equal",
            "start_month": "2026-09",
            "category_ids": [self.rent, self.groceries],
        });
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        self.api.call("household.settlement_configure", a).unwrap()
    }

    fn month(&self, month: &str) -> Value {
        self.api
            .call("household.settlement", json!({"month": month}))
            .unwrap()
    }

    fn member<'a>(&self, s: &'a Value, who: &str) -> &'a Value {
        s["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["member_id"] == who)
            .unwrap()
    }

    /// September: what each one paid, with the exceptions chosen by hand.
    fn september(&self) {
        self.expense(&self.ana_acc, "2026-09-05", 200_000, &self.rent, "Aluguel");
        self.expense(
            &self.beto_acc,
            "2026-09-10",
            40_000,
            &self.groceries,
            "Mercado Jaçanã",
        );
        // Joint account: the house paid, outside the split.
        self.expense(
            &self.joint,
            "2026-09-12",
            30_000,
            &self.groceries,
            "Mercado Jaçanã",
        );
        // Another category: personal.
        self.expense(
            &self.ana_acc,
            "2026-09-14",
            10_000,
            &self.restaurants,
            "Jantar",
        );
        // "Family" chosen by hand on another category: the house's, paid by Beto.
        let pizza = self.expense(
            &self.beto_acc,
            "2026-09-15",
            8_000,
            &self.restaurants,
            "Pizza da casa",
        );
        self.api
            .call(
                "transactions.set_member",
                json!({"ids": [pizza], "member_id": null}),
            )
            .unwrap();
        // A member chosen by hand on a house category: personal.
        let own = self.expense(
            &self.ana_acc,
            "2026-09-16",
            5_000,
            &self.groceries,
            "Lanche",
        );
        self.api
            .call(
                "transactions.set_member",
                json!({"ids": [own], "member_id": self.ana}),
            )
            .unwrap();
    }
}

#[test]
fn categories_start_out_of_the_house_and_carry_the_flag() {
    let e = env();
    let cats = e.api.call("categories.list", json!({})).unwrap();
    assert!(
        cats.as_array()
            .unwrap()
            .iter()
            .all(|c| c["shared"] == false)
    );
    let c = e
        .api
        .call(
            "categories.update",
            json!({"id": e.restaurants, "shared": true}),
        )
        .unwrap();
    assert_eq!(c["shared"], true);
    // A new subcategory follows its parent.
    let parent = c["parent_id"].as_str().unwrap().to_string();
    e.api
        .call("categories.update", json!({"id": parent, "shared": true}))
        .unwrap();
    let sub = e
        .api
        .call(
            "categories.create",
            json!({"name": "Feira Jaçanã", "kind": "expense", "parent_id": parent}),
        )
        .unwrap();
    assert_eq!(sub["shared"], true);
    // Income categories cannot be the house's.
    let income = e
        .api
        .call("categories.list", json!({"kind": "income"}))
        .unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        e.api
            .call("categories.update", json!({"id": income, "shared": true}))
            .is_err()
    );
}

#[test]
fn the_setup_suggests_the_usual_categories_and_marks_only_the_chosen_ones() {
    let e = env();
    let setup = e.api.call("household.settlement_setup", json!({})).unwrap();
    assert!(setup["config"].is_null());
    assert_eq!(setup["shared_category_ids"], json!([]));
    let suggested: Vec<&str> = setup["suggested_category_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(suggested.contains(&e.rent.as_str()));
    assert!(suggested.contains(&e.groceries.as_str()));
    assert!(!suggested.contains(&e.restaurants.as_str()));
    // Not configured: the report says so.
    assert!(
        e.api
            .call("household.settlement", json!({"month": "2026-09"}))
            .is_err()
    );

    let setup = e.configure(json!({}));
    assert_eq!(setup["config"]["participants"], json!([e.ana, e.beto]));
    let mut marked: Vec<String> = setup["shared_category_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    marked.sort();
    let mut want = vec![e.rent.clone(), e.groceries.clone()];
    want.sort();
    assert_eq!(marked, want);
    // Answering again with other categories unmarks the old ones.
    let setup = e.configure(json!({"category_ids": [e.rent]}));
    assert_eq!(setup["shared_category_ids"], json!([e.rent]));
}

#[test]
fn the_setup_refuses_one_participant_and_percentages_off_100() {
    let e = env();
    let bad = |a: Value| {
        e.api
            .call("household.settlement_configure", a)
            .unwrap_err()
            .to_string()
    };
    assert!(bad(json!({"participants": [e.ana], "mode": "equal"})).contains("pelo menos duas"),);
    assert!(
        bad(json!({"participants": [e.ana, e.beto], "mode": "fixed",
                   "weights": {e.ana.clone(): 60, e.beto.clone(): 30}}))
        .contains("somam 90")
    );
    assert!(e.api.call("household.settlement_setup", json!({})).unwrap()["config"].is_null());
}

#[test]
fn half_and_half_counts_house_expenses_by_who_paid() {
    let e = env();
    e.configure(json!({}));
    e.september();
    let s = e.month("2026-09");
    // Rent 2,000 (Ana) + groceries 400 (Beto) + pizza chosen as "Family" 80 (Beto).
    assert_eq!(s["total"], 248_000);
    assert_eq!(s["outside_total"], 30_000);
    let (ana, beto) = (e.member(&s, &e.ana), e.member(&s, &e.beto));
    assert_eq!(ana["paid"], 200_000);
    assert_eq!(beto["paid"], 48_000);
    assert_eq!(ana["share"], 124_000);
    assert_eq!(beto["share"], 124_000);
    assert_eq!(ana["balance"], 76_000);
    assert_eq!(beto["balance"], -76_000);
    assert_eq!(
        s["debts"],
        json!([{"from_member_id": e.beto, "to_member_id": e.ana, "amount": 76_000,
                "from_account_id": e.beto_acc, "to_account_id": e.ana_acc}])
    );
    // What entered: the four house expenses, the joint one marked as paid by the house.
    let entries = s["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    let pizza = entries
        .iter()
        .find(|x| x["description"] == "Pizza da casa")
        .unwrap();
    assert_eq!(pizza["reason"], "family");
    assert_eq!(pizza["paid_by"], json!(e.beto));
    let joint = entries
        .iter()
        .find(|x| x["account_id"] == json!(e.joint))
        .unwrap();
    assert!(joint["paid_by"].is_null());
    assert!(
        entries
            .iter()
            .all(|x| x["description"] != "Lanche" && x["description"] != "Jantar")
    );
}

#[test]
fn split_by_typed_percentages_or_by_income() {
    let e = env();
    e.september();
    e.configure(json!({"mode": "fixed", "weights": {e.ana.clone(): 70, e.beto.clone(): 30}}));
    let s = e.month("2026-09");
    assert_eq!(e.member(&s, &e.ana)["share"], 173_600);
    assert_eq!(e.member(&s, &e.beto)["share"], 74_400);
    assert_eq!(e.member(&s, &e.ana)["weight"], 0.7);

    // By income: with no income yet, equal parts (and the report says why).
    e.configure(json!({"mode": "income"}));
    let s = e.month("2026-09");
    assert_eq!(s["income_fallback"], true);
    assert_eq!(e.member(&s, &e.ana)["share"], 124_000);
    // Ana earns 6,000 and Beto 2,000 in the 12 months: 75% and 25%.
    e.income(&e.ana_acc, "2026-08-01", 600_000);
    e.income(&e.beto_acc, "2026-08-01", 200_000);
    let s = e.month("2026-09");
    assert_eq!(s["income_fallback"], false);
    assert_eq!(e.member(&s, &e.ana)["share"], 186_000);
    assert_eq!(e.member(&s, &e.beto)["share"], 62_000);
    assert_eq!(e.member(&s, &e.ana)["balance"], 14_000);
    assert_eq!(s["debts"][0]["amount"], 14_000);
}

#[test]
fn transfers_settle_unless_marked_and_the_balance_accumulates() {
    let e = env();
    e.configure(json!({}));
    e.september();
    // October: rent again, and Beto sends Ana two transfers.
    e.expense(&e.ana_acc, "2026-10-05", 200_000, &e.rent, "Aluguel");
    e.transfer(&e.beto_acc, &e.ana_acc, "2026-10-08", 50_000);
    let gift = e.transfer(&e.beto_acc, &e.ana_acc, "2026-10-09", 10_000);
    // A transfer to the joint account is not between two participants.
    e.transfer(&e.beto_acc, &e.joint, "2026-10-10", 7_000);

    let s = e.month("2026-10");
    assert_eq!(s["transfers"].as_array().unwrap().len(), 2);
    // Month: Ana +1,000 from the rent, −600 received.
    assert_eq!(e.member(&s, &e.ana)["balance"], 40_000);
    assert_eq!(e.member(&s, &e.beto)["sent"], 60_000);
    // Since September: 760 + 400.
    assert_eq!(e.member(&s, &e.ana)["accumulated"], 116_000);
    assert_eq!(s["accumulated_debts"][0]["amount"], 116_000);
    assert_eq!(s["accumulated_debts"][0]["from_member_id"], json!(e.beto));

    // The gift is "not a settlement": it stops counting.
    e.api
        .call(
            "household.settlement_transfer",
            json!({"transfer_id": gift, "excluded": true}),
        )
        .unwrap();
    let s = e.month("2026-10");
    assert_eq!(e.member(&s, &e.ana)["balance"], 50_000);
    assert_eq!(e.member(&s, &e.ana)["accumulated"], 126_000);
    let marked = s["transfers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["transfer_id"] == json!(gift))
        .unwrap();
    assert_eq!(marked["counted"], false);
    // Counting it again.
    e.api
        .call(
            "household.settlement_transfer",
            json!({"transfer_id": gift, "excluded": false}),
        )
        .unwrap();
    assert_eq!(e.member(&e.month("2026-10"), &e.ana)["balance"], 40_000);

    // Before the start month nothing accumulates.
    let s = e.month("2026-08");
    assert_eq!(e.member(&s, &e.ana)["accumulated"], 0);
    assert_eq!(s["accumulated_debts"], json!([]));
}

#[test]
fn the_settlement_changes_no_other_number() {
    let e = env();
    e.september();
    let before = e
        .api
        .call(
            "reports.month_flow",
            json!({"from_month": "2026-09", "to_month": "2026-09"}),
        )
        .unwrap();
    e.configure(json!({}));
    let after = e
        .api
        .call(
            "reports.month_flow",
            json!({"from_month": "2026-09", "to_month": "2026-09"}),
        )
        .unwrap();
    assert_eq!(before, after);
}

impl Env {
    fn entry_id(&self, s: &Value, what: &str) -> String {
        s["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["description"] == what && x["paid_by"].is_string())
            .map(|x| x["txn_id"].as_str().unwrap().to_string())
            .unwrap_or_else(|| panic!("{what}"))
    }

    fn choose(&self, args: Value) -> Result<Value, String> {
        self.api
            .call("household.settlement_entry", args)
            .map_err(|e| e.to_string())
    }
}

#[test]
fn a_split_chosen_by_hand_replaces_the_months_split_for_that_expense() {
    let e = env();
    e.configure(json!({}));
    e.september();
    let s = e.month("2026-09");
    let (rent, groceries) = (e.entry_id(&s, "Aluguel"), e.entry_id(&s, "Mercado Jaçanã"));

    // Beto's groceries are all his: the other 2,080 are split in half.
    e.choose(json!({"txn_id": groceries, "amounts": {e.beto.clone(): 40_000}}))
        .unwrap();
    let s = e.month("2026-09");
    assert_eq!(s["total"], 248_000);
    assert_eq!(s["custom_total"], 40_000);
    assert_eq!(e.member(&s, &e.ana)["share"], 104_000);
    assert_eq!(e.member(&s, &e.beto)["share"], 144_000);
    assert_eq!(s["debts"][0]["amount"], 96_000);
    let entry = |s: &Value, id: &str| {
        s["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["txn_id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        entry(&s, &groceries)["shares"],
        json!({e.ana.clone(): 0, e.beto.clone(): 40_000})
    );
    assert!(entry(&s, &rent)["shares"].is_null());

    // Custom amounts on the rent Ana paid: 500 hers, 1,500 Beto's.
    e.choose(json!({"txn_id": rent, "amounts": {e.ana.clone(): 50_000, e.beto.clone(): 150_000}}))
        .unwrap();
    let s = e.month("2026-09");
    assert_eq!(s["custom_total"], 240_000);
    // Only the pizza (80) is left for the month's split.
    assert_eq!(e.member(&s, &e.ana)["share"], 54_000);
    assert_eq!(e.member(&s, &e.beto)["share"], 194_000);
    assert_eq!(e.member(&s, &e.ana)["balance"], 146_000);
    assert_eq!(e.member(&s, &e.ana)["accumulated"], 146_000);

    // Adjusting the setup keeps the choices; the expense changing keeps the proportions.
    e.configure(json!({"mode": "fixed", "weights": {e.ana.clone(): 70, e.beto.clone(): 30}}));
    e.api
        .call(
            "transactions.update",
            json!({"id": rent, "amount": -100_000}),
        )
        .unwrap();
    let s = e.month("2026-09");
    assert_eq!(
        entry(&s, &rent)["shares"],
        json!({e.ana.clone(): 25_000, e.beto.clone(): 75_000})
    );
    assert_eq!(e.member(&s, &e.ana)["share"], 25_000 + 5_600);

    // Back to the month's split.
    e.choose(json!({"txn_id": groceries})).unwrap();
    e.choose(json!({"txn_id": rent, "amounts": null})).unwrap();
    let s = e.month("2026-09");
    assert_eq!(s["custom_total"], 0);
    assert_eq!(e.member(&s, &e.ana)["share"], 103_600);
    let setup = e.api.call("household.settlement_setup", json!({})).unwrap();
    assert_eq!(setup["config"]["custom_splits"], json!([]));
}

#[test]
fn a_split_chosen_by_hand_must_fit_the_house_expense() {
    let e = env();
    e.configure(json!({}));
    e.september();
    let s = e.month("2026-09");
    let rent = e.entry_id(&s, "Aluguel");
    let err = |a: Value| e.choose(a).unwrap_err();
    assert!(
        err(json!({"txn_id": rent, "amounts": {e.ana.clone(): 100_000}}))
            .contains("os valores somam R$ 1.000,00, mas a despesa é de R$ 2.000,00")
    );
    assert!(
        err(json!({"txn_id": rent, "amounts": {e.ana.clone(): 250_000, e.beto.clone(): -50_000}}))
            .contains("negativo")
    );
    let caio = id(&e
        .api
        .call("household.create_member", json!({"name": "Caio"}))
        .unwrap());
    assert!(
        err(json!({"txn_id": rent, "amounts": {e.ana.clone(): 100_000, caio: 100_000}}))
            .contains("Caio não participa")
    );
    // Paid from the joint account: the house paying, outside the split.
    let joint = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["paid_by"].is_null())
        .unwrap()["txn_id"]
        .clone();
    assert!(
        err(json!({"txn_id": joint, "amounts": {e.ana.clone(): 30_000}}))
            .contains("conta conjunta")
    );
    // Not a house expense.
    let dinner = e.expense(&e.ana_acc, "2026-09-20", 6_000, &e.restaurants, "Jantar");
    assert!(
        err(json!({"txn_id": dinner, "amounts": {e.beto.clone(): 6_000}}))
            .contains("não é uma despesa da casa")
    );

    // A split expense: the house part is chosen by its id.
    let both = id(&e
        .api
        .call(
            "transactions.create",
            json!({"account_id": e.ana_acc, "date": "2026-09-21", "amount": -30_000,
                   "description": "Compra dividida", "splits": [
                       {"category_id": e.rent, "amount": -20_000},
                       {"category_id": e.restaurants, "amount": -10_000}]}),
        )
        .unwrap());
    assert!(err(json!({"txn_id": both, "amounts": {e.beto.clone(): 20_000}})).contains("a parte"));
    let part = e.month("2026-09")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["txn_id"] == json!(both))
        .unwrap()["split_id"]
        .clone();
    e.choose(json!({"txn_id": both, "split_id": part, "amounts": {e.beto.clone(): 20_000}}))
        .unwrap();
    assert_eq!(e.month("2026-09")["custom_total"], 20_000);

    // Nothing was stored for the refused ones.
    let setup = e.api.call("household.settlement_setup", json!({})).unwrap();
    assert_eq!(
        setup["config"]["custom_splits"].as_array().unwrap().len(),
        1
    );
}
