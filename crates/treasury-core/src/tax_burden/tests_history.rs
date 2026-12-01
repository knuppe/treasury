//! The year-by-year series, the same period of last year, today's money and the list of rule
//! changes (docs/tax-evolution.md). Dates follow the real today: the current year is partial.

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde_json::{Value, json};

use super::changes::rule_changes;
use super::dataset;
use super::history::{TaxHistoryArgs, history};
use crate::api::Api;
use crate::paths::TreasuryPaths;
use crate::time::{fmt_date, today_local};

fn api_in(country: &str) -> (tempfile::TempDir, Api, String) {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"],
               "country": country}),
    )
    .unwrap();
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Conta", "kind": "checking", "opening_date": "2015-01-01"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    (dir, api, acc)
}

fn cat(api: &Api, name: &str) -> String {
    api.call("categories.list", json!({}))
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("category {name}"))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn txn(api: &Api, acc: &str, category: &str, cents: i64, date: &str) {
    api.call(
        "transactions.create",
        json!({"account_id": acc, "date": date, "amount": cents, "description": category,
               "category_id": cat(api, category)}),
    )
    .unwrap();
}

fn i(v: &Value, ptr: &str) -> i64 {
    v.pointer(ptr)
        .and_then(Value::as_i64)
        .unwrap_or_else(|| panic!("{ptr} in {v}"))
}

fn year() -> i32 {
    today_local().year()
}

#[test]
fn the_series_has_every_year_from_the_first_with_data_and_keeps_gaps() {
    let (_d, api, acc) = api_in("BR");
    let y = year();
    txn(&api, &acc, "Mercado", -100_000, &format!("{}-03-10", y - 3));
    txn(&api, &acc, "Mercado", -120_000, &format!("{}-03-10", y - 1));
    txn(&api, &acc, "Mercado", -50_000, &format!("{y}-01-01"));
    let h = api.call("tax_burden.history", json!({})).unwrap();
    let years: Vec<(i64, bool, bool)> = h["years"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["year"].as_i64().unwrap(),
                x["has_data"].as_bool().unwrap(),
                x["partial"].as_bool().unwrap(),
            )
        })
        .collect();
    let y = y as i64;
    assert_eq!(
        years,
        [
            (y - 3, true, false),
            (y - 2, false, false),
            (y - 1, true, false),
            (y, true, true)
        ]
    );
    // Each year is the ordinary estimate of that year.
    for (k, x) in h["years"].as_array().unwrap().iter().enumerate() {
        if !x["has_data"].as_bool().unwrap() {
            assert_eq!(i(x, "/totals/probable"), 0, "{k}");
            continue;
        }
        let e = api
            .call("tax_burden.estimate", json!({"year": x["year"]}))
            .unwrap();
        assert_eq!(x["totals"], e["totals"]);
        assert_eq!(x["share_of_income"], e["share_of_income"]);
        assert_eq!(x["data_version"], e["dataset"]["version"]);
    }
    assert_eq!(h["years"][3]["to"], fmt_date(today_local()));
    // The consumption percentages are the same every year: said once.
    let notes = h["notes"].as_array().unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n.as_str().unwrap().contains("mesmos percentuais")),
        "{notes:?}"
    );
    // Fewer years asked: the window starts later.
    let h = api.call("tax_burden.history", json!({"years": 2})).unwrap();
    assert_eq!(h["years"][0]["year"], y - 1);
    assert!(
        api.call("tax_burden.history", json!({"years": 11}))
            .is_err()
    );
    // An empty vault has no series and no comparison.
    let (_e, empty, _) = api_in("BR");
    let h = empty.call("tax_burden.history", json!({})).unwrap();
    assert!(h["years"].as_array().unwrap().is_empty() && h["same_period"].is_null());
}

#[test]
fn this_year_is_compared_with_the_same_period_of_last_year() {
    let (_d, api, acc) = api_in("BR");
    let today = today_local();
    let y = today.year();
    txn(&api, &acc, "Mercado", -100_000, &format!("{}-01-01", y - 1));
    // After the same day last year: out of the comparison, in the whole year.
    let later = NaiveDate::from_ymd_opt(y - 1, 12, 31).unwrap();
    txn(&api, &acc, "Mercado", -300_000, &fmt_date(later));
    txn(&api, &acc, "Mercado", -80_000, &format!("{y}-01-01"));
    let h = api.call("tax_burden.history", json!({})).unwrap();
    let sp = &h["same_period"];
    let same_day = NaiveDate::from_ymd_opt(y - 1, today.month(), today.day())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(y - 1, today.month(), 28).unwrap());
    assert_eq!(sp["previous"]["to"], fmt_date(same_day));
    assert_eq!(sp["current"]["to"], fmt_date(today));
    let cut = api
        .call(
            "tax_burden.estimate",
            json!({"year": y - 1, "to": fmt_date(same_day)}),
        )
        .unwrap();
    assert_eq!(sp["previous"]["totals"], cut["totals"]);
    let whole = &h["years"][0];
    if same_day < later {
        assert!(i(sp, "/previous/totals/probable") < i(whole, "/totals/probable"));
    }
    // The limit must fall inside the year.
    assert!(
        api.call(
            "tax_burden.estimate",
            json!({"year": y - 1, "to": format!("{y}-01-01")})
        )
        .is_err()
    );
}

#[test]
fn a_cut_period_leaves_the_yearly_income_statement_and_later_payslips_out() {
    let (_d, api, acc) = api_in("BR");
    let y = year() - 1;
    txn(&api, &acc, "Mercado", -10_000, &format!("{y}-01-05"));
    api.call(
        "tax_burden.save_income_report",
        json!({"year": y, "payer": "Empresa X", "gross": 6_000_000, "social_security": 600_000,
               "income_tax": 900_000}),
    )
    .unwrap();
    let whole = api.call("tax_burden.estimate", json!({"year": y})).unwrap();
    assert_eq!(whole["payroll"][0]["origin"], "reported");
    let cut = api
        .call(
            "tax_burden.estimate",
            json!({"year": y, "to": format!("{y}-06-30")}),
        )
        .unwrap();
    assert!(cut["payroll"].as_array().unwrap().is_empty(), "{cut}");
    assert_eq!(cut["to"], format!("{y}-06-30"));
}

#[test]
fn todays_money_uses_the_inflation_from_the_middle_of_each_year() {
    let (_d, api, acc) = api_in("BR");
    let today = today_local();
    let y = today.year();
    txn(
        &api,
        &acc,
        "Mercado",
        -1_000_000,
        &format!("{}-03-10", y - 1),
    );
    txn(
        &api,
        &acc,
        "Salário",
        2_000_000,
        &format!("{}-03-05", y - 1),
    );
    // Without the index, the amounts stay nominal and a note says so.
    let h = api
        .call("tax_burden.history", json!({"real": true}))
        .unwrap();
    assert!(h["years"][0]["inflation_factor"].is_null());
    assert!(h["real_as_of"].is_null());
    assert!(
        h["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n.as_str().unwrap().contains("Sem dado de inflação"))
    );
    // 0.5% a month from January of last year to this month.
    let mut vals = vec![];
    let mut d = NaiveDate::from_ymd_opt(y - 1, 1, 1).unwrap();
    while d <= today {
        vals.push((d, Decimal::new(5, 1), false));
        d = crate::time::add_months(d, 1);
    }
    api.with_session(|s, _| crate::indices::upsert_values(s.db.conn(), "ipca", &vals, "teste"))
        .unwrap();
    let nominal = api.call("tax_burden.history", json!({})).unwrap();
    let real = api
        .call("tax_burden.history", json!({"real": true}))
        .unwrap();
    assert_eq!(real["real_as_of"], fmt_date(today));
    let (n, r) = (&nominal["years"][0], &real["years"][0]);
    // From 2 July of last year (the middle) to today, by hand: the months between are whole,
    // the two ends pro rata by the days.
    let mid = NaiveDate::from_ymd_opt(y - 1, 7, 2).unwrap();
    let mut factor = 1.0f64;
    let mut day = mid;
    while day < today {
        let first = day.with_day(1).unwrap();
        let next = crate::time::add_months(first, 1);
        let end = next.min(today);
        let dim = (next - first).num_days() as f64;
        let days = (end - day).num_days() as f64;
        factor *= 1.005f64.powf(days / dim);
        day = end;
    }
    let got = r["inflation_factor"].as_f64().unwrap();
    assert!((got - factor).abs() < 1e-9, "{got} ≠ {factor}");
    let scaled = |v: i64| (v as f64 * got).round() as i64;
    assert_eq!(i(r, "/totals/probable"), scaled(i(n, "/totals/probable")));
    assert_eq!(i(r, "/income_base"), scaled(i(n, "/income_base")));
    assert_eq!(r["share_of_income"], n["share_of_income"]);
    // The same through the index module.
    let f = api
        .with_session(|s, _| {
            crate::indices::deflator_factor(s.db.conn(), crate::indices::Deflator::Ipca, mid, today)
        })
        .unwrap()
        .unwrap();
    assert!((f.factor.to_f64().unwrap() - got).abs() < 1e-9);
}

#[test]
fn rule_changes_come_from_the_dated_payroll_tables() {
    let br = dataset::get("BR").unwrap();
    let all = rule_changes(&br, None, "2023-01", "2026-12");
    let has = |date: &str, area: &str, key: &str, from: Option<f64>, to: Option<f64>| {
        all.iter().any(|c| {
            c.date == date && c.area == area && c.key == key && c.from == from && c.to == to
        })
    };
    // 2023-01 is the oldest table: nothing to compare it with.
    assert!(all.iter().all(|c| c.date.as_str() > "2023-01"));
    assert!(has(
        "2023-05",
        "income_tax",
        "exempt_up_to",
        Some(190_398.0),
        Some(211_200.0)
    ));
    assert!(has(
        "2023-05",
        "income_tax",
        "simplified_discount",
        Some(0.0),
        Some(52_800.0)
    ));
    assert!(has(
        "2023-05",
        "social_security",
        "first_band",
        Some(130_200.0),
        Some(132_000.0)
    ));
    assert!(has(
        "2024-01",
        "social_security",
        "ceiling",
        Some(750_749.0),
        Some(778_602.0)
    ));
    assert!(has(
        "2024-02",
        "income_tax",
        "exempt_up_to",
        Some(211_200.0),
        Some(225_920.0)
    ));
    assert!(has(
        "2025-01",
        "social_security",
        "ceiling",
        Some(778_602.0),
        Some(815_741.0)
    ));
    assert!(has(
        "2025-05",
        "income_tax",
        "simplified_discount",
        Some(56_480.0),
        Some(60_720.0)
    ));
    assert!(has(
        "2026-01",
        "income_tax",
        "reduction_added",
        Some(500_000.0),
        Some(735_000.0)
    ));
    assert!(has(
        "2026-01",
        "social_security",
        "ceiling",
        Some(815_741.0),
        Some(847_555.0)
    ));
    // Only the deductions changed with the exempt limit: no "brackets" line.
    assert!(!all.iter().any(|c| c.key == "brackets"), "{all:#?}");
    // Each area keeps its own act; every line has a sentence and sources.
    let ir_2024 = all
        .iter()
        .find(|c| c.date == "2024-02" && c.key == "exempt_up_to")
        .unwrap();
    assert_eq!(ir_2024.legal_basis, "Lei 14.848/2024");
    let ss_2024 = all
        .iter()
        .find(|c| c.date == "2024-01" && c.key == "ceiling")
        .unwrap();
    assert!(
        ss_2024.legal_basis.contains("2/2024"),
        "{}",
        ss_2024.legal_basis
    );
    for c in &all {
        assert!(
            !c.text.is_empty() && !c.text.starts_with("Mudança de regra"),
            "{c:?}"
        );
        assert!(!c.source_ids.is_empty());
        // Payroll lines cite the country's data; employer lines cite the employer data.
        let known = |id: &String| {
            br.sources.iter().any(|s| &s.id == id)
                || crate::tax_burden::employer::data()
                    .sources
                    .iter()
                    .any(|s| &s.id == id)
        };
        assert!(c.source_ids.iter().all(known), "{c:?}");
    }
    // The payroll relief of the employer data shows as dated changes (Brazil).
    let relief: Vec<&str> = all
        .iter()
        .filter(|c| c.area == "employer")
        .map(|c| c.date.as_str())
        .collect();
    assert_eq!(relief, ["2025-01", "2026-01"], "{all:?}");
    assert!(
        all.iter()
            .filter(|c| c.area == "employer")
            .all(|c| c.text.contains("desoneração")),
        "{all:?}"
    );
    assert!(ir_2024.text.contains("R$ 2.259,20"), "{}", ir_2024.text);
    // The window filters by the month the new rule starts.
    let w = rule_changes(&br, None, "2025-01", "2025-12");
    assert!(w.iter().all(|c| c.date.starts_with("2025")) && !w.is_empty());
}

#[test]
fn the_series_works_outside_brazil_with_the_country_data() {
    let (_d, api, acc) = api_in("US");
    let y = year();
    txn(&api, &acc, "Mercado", -100_000, &format!("{}-03-10", y - 1));
    txn(&api, &acc, "Mercado", -100_000, &format!("{y}-01-01"));
    let h = api.call("tax_burden.history", json!({})).unwrap();
    assert_eq!(h["country"], "US");
    assert_eq!(h["years"].as_array().unwrap().len(), 2);
    assert!(h["same_period"].is_object());
    // No Brazilian rule in the list.
    for c in h["rule_changes"].as_array().unwrap() {
        assert!(!c["legal_basis"].as_str().unwrap().contains("Lei "), "{c}");
    }
    let rendered = h.to_string();
    assert!(
        !rendered.contains("INSS") && !rendered.contains("IPCA"),
        "{rendered}"
    );
}

#[test]
fn salary_before_the_oldest_table_gets_a_note_instead_of_a_silent_zero() {
    let (_d, api, acc) = api_in("BR");
    txn(&api, &acc, "Salário", 300_000, "2022-05-05");
    txn(&api, &acc, "Salário", 300_000, "2022-06-05");
    let e = api
        .call("tax_burden.estimate", json!({"year": 2022}))
        .unwrap();
    let notes: Vec<&str> = e["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("2 meses de salário") && n.contains("01/2023")),
        "{notes:?}"
    );
    // From 2023 on, the old tables estimate IR and INSS.
    txn(&api, &acc, "Salário", 300_000, "2023-06-05");
    let e = api
        .call("tax_burden.estimate", json!({"year": 2023}))
        .unwrap();
    assert!(i(&e, "/payroll/0/social_security") > 0);
    // The series says once that the oldest years have no table.
    let h = api
        .with_session(|s, _| history(s.db.conn(), &TaxHistoryArgs::default()))
        .unwrap();
    assert_eq!(h.payroll_rules_from.as_deref(), Some("2023-01"));
    let old = h.years.iter().find(|y| y.year == 2022).unwrap();
    assert!(old.before_payroll_rules);
    assert!(
        h.notes.iter().any(|n| n.starts_with("Antes de 01/2023")),
        "{:?}",
        h.notes
    );
}

/// Time of the series with ten years on a large demo vault (run on request:
/// `cargo test -p treasury-core history_time -- --ignored --nocapture`). The demo makes three
/// years; its income and expenses are copied three, six and nine years back.
#[test]
#[ignore]
fn history_time_with_ten_years_on_a_demo_vault() {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vaults.new_demo",
        json!({"name": "demo", "household_name": "Família Demo", "password": "senha-mestra-forte",
               "profile": {
                   "months": 36,
                   "adults": [{"name": "Ana", "income": 900_000},
                              {"name": "Bruno", "income": 600_000, "variable": true}],
                   "children": ["Clara"], "bank": "Itaú", "card_limit": 1_500_000,
                   "other_income": 150_000, "housing": "rent", "housing_amount": 350_000,
                   "condo": 80_000, "utilities": 60_000, "groceries": 180_000,
                   "transport": "car", "transport_amount": 90_000, "school_per_child": 150_000,
                   "health": 120_000, "leisure": 100_000, "subscriptions": 9_000,
                   "shopping": 60_000, "reserve": 3_000_000, "reserve_monthly": 50_000,
                   "stocks": 2_000_000, "fiis": 1_500_000, "fixed_income": 1_000_000,
                   "invest_monthly": 100_000, "pension": 800_000, "pension_monthly": 50_000,
                   "car_installment": 120_000, "car_installments_left": 24,
                   "level": "avancado", "seed": 7}}),
    )
    .unwrap();
    let n: i64 = api
        .with_session(|s, _| {
            let c = s.db.conn();
            for back in [3, 6, 9] {
                c.execute(
                    &format!(
                        "INSERT INTO txn (id, account_id, date, amount, currency, kind, status,
                                          description, category_id, member_id, created_at, updated_at)
                         SELECT lower(hex(randomblob(16))), account_id, date(date, '-{back} years'),
                                amount, currency, kind, status, description, category_id,
                                member_id, created_at, updated_at
                           FROM txn WHERE kind IN ('income', 'expense') AND status <> 'planned'
                            AND date >= date('now', '-3 years')"
                    ),
                    [],
                )?;
            }
            Ok(c.query_row("SELECT count(*) FROM txn", [], |r| r.get(0))?)
        })
        .unwrap();
    let t = std::time::Instant::now();
    let h = api.call("tax_burden.history", json!({})).unwrap();
    let nominal = t.elapsed();
    let t = std::time::Instant::now();
    api.call("tax_burden.history", json!({"real": true}))
        .unwrap();
    let real = t.elapsed();
    let t = std::time::Instant::now();
    api.call("tax_burden.estimate", json!({})).unwrap();
    let one = t.elapsed();
    eprintln!(
        "{n} transactions, {} years: history {nominal:?}, with real {real:?}; one estimate {one:?}",
        h["years"].as_array().unwrap().len()
    );
}
