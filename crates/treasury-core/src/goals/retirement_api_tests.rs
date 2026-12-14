use serde_json::json;

use crate::api::Api;
use crate::paths::TreasuryPaths;

fn api() -> (tempfile::TempDir, Api) {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    (dir, api)
}

fn plan(spending: i64) -> serde_json::Value {
    json!({
        "current_age": 45, "retirement_age": 62, "life_expectancy": 90,
        "current_wealth": 80_000_000, "monthly_contribution": 400_000,
        "monthly_spending": spending, "simulations": 300,
        "inss_calc": {"sex": "female", "contribution_years": 22.0,
                      "average_salary": 700_000}
    })
}

#[test]
fn inss_by_the_rules_feeds_the_simulation() {
    let (_d, api) = api();
    let s = api.call("goals.retirement", plan(1_200_000)).unwrap();
    let inss = &s["inss"];
    assert!(inss["monthly"].as_i64().unwrap() > 0, "{inss}");
    assert!(inss["start_age"].as_u64().unwrap() >= 62);
    assert!(
        s["plan"]["inss_monthly"].is_null(),
        "the calculated value does not become the given one"
    );
    assert!(s["required_wealth"].as_i64().unwrap() > 0);
    assert!(
        s["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n.as_str().unwrap().starts_with("INSS calculado"))
    );
    // The given value wins over the calculated one.
    let mut p = plan(1_200_000);
    p["inss_monthly"] = json!(100_000);
    let s = api.call("goals.retirement", p).unwrap();
    assert!(s["inss"].is_null());
    // The standalone tool also calculates.
    let e = api
        .call(
            "goals.inss_estimate",
            json!({"input": {"sex": "male", "contribution_years": 30.0,
                             "average_salary": 500_000},
                   "current_age": 55, "retirement_age": 60}),
        )
        .unwrap();
    assert!(e["rules"].as_array().unwrap().len() >= 4, "{e}");
}

#[test]
fn scenarios_are_saved_listed_and_deleted() {
    let (_d, api) = api();
    let a = api
        .call(
            "goals.retirement_scenario_save",
            json!({"name": "Aos 62", "plan": plan(1_000_000)}),
        )
        .unwrap();
    api.call(
        "goals.retirement_scenario_save",
        json!({"name": "Gastar mais", "plan": plan(2_000_000)}),
    )
    .unwrap();
    // A repeated name is rejected; editing by id is not.
    assert!(
        api.call(
            "goals.retirement_scenario_save",
            json!({"name": "aos 62", "plan": plan(1)}),
        )
        .is_err()
    );
    api.call(
        "goals.retirement_scenario_save",
        json!({"id": a["id"], "name": "Aos 62", "plan": plan(900_000)}),
    )
    .unwrap();
    let list = api.call("goals.retirement_scenarios", json!({})).unwrap();
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["plan"]["monthly_spending"], 900_000);
    assert!(
        list[0]["success"].as_f64().unwrap() >= list[1]["success"].as_f64().unwrap(),
        "spending less gives more chance"
    );
    api.call("goals.retirement_scenario_delete", json!({"id": a["id"]}))
        .unwrap();
    assert_eq!(
        api.call("goals.retirement_scenarios", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn retirement_goal_follows_the_saved_plan() {
    let (_d, api) = api();
    // No saved plan: a clear error.
    assert!(api.call("goals.retirement_link_goal", json!({})).is_err());
    let s = api.call("goals.retirement_save", plan(1_000_000)).unwrap();
    let g = api.call("goals.retirement_link_goal", json!({})).unwrap();
    assert_eq!(g["kind"], "retirement");
    assert_eq!(g["linked_to_plan"], true);
    assert_eq!(g["target_amount"], s["required_wealth"]);
    assert_eq!(g["monthly_contribution"], 400_000);
    assert!(g["target_date"].is_string());
    // Saving the plan with another spending updates the goal's target.
    let s2 = api.call("goals.retirement_save", plan(2_000_000)).unwrap();
    let g2 = api.call("goals.get", json!({"id": g["id"]})).unwrap();
    assert_eq!(g2["target_amount"], s2["required_wealth"]);
    assert!(g2["target_amount"].as_i64() > g["target_amount"].as_i64());
    // Turning it off: the goal stays, without following the plan.
    api.call("goals.retirement_unlink_goal", json!({})).unwrap();
    let g3 = api.call("goals.get", json!({"id": g["id"]})).unwrap();
    assert!(g3.get("linked_to_plan").is_none());
    api.call("goals.retirement_save", plan(1_000_000)).unwrap();
    assert_eq!(
        api.call("goals.get", json!({"id": g["id"]})).unwrap()["target_amount"],
        g2["target_amount"]
    );
}
