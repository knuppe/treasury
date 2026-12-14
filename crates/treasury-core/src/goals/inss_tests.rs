use super::*;

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

fn input(sex: Sex, birth: &str, contrib: f64, avg: i64) -> Input {
    Input {
        sex,
        birth_date: Some(birth.into()),
        contribution_years: contrib,
        contribution_at_reform: None,
        average_salary: avg,
        contribute_until_age: Some(100),
    }
}

fn rule<'a>(e: &'a Estimate, id: &str) -> &'a Rule {
    e.rules.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn man_by_points_or_progressive_age() {
    // 55-year-old man with 30 years of contribution in Oct/2026, contributing without a
    // break.
    let e = estimate(
        &input(Sex::Male, "1971-10-01", 30.0, 500_000),
        None,
        55,
        d("2026-10-18"),
    )
    .unwrap();
    // Points: 35 years of contribution at 60 (2031): 60 + 35 = 95 < 105 (points ceiling in
    // 2028); needs 105 → age + contribution rise 2 per year: 85 today → 105 in 10
    // years (age 65, 40 years of contribution).
    let pts = rule(&e, "points");
    assert_eq!(pts.eligible_age.map(|a| a.round()), Some(65.0), "{pts:?}");
    // Progressive age: 65 (the minimum age reaches 65 in 2027), on the birthday, with
    // 39 years and 11 months of contribution: 60% + 2% × 19 full years = 98% of the average.
    let prog = rule(&e, "progressive_age");
    assert_eq!(prog.eligible_date.as_deref(), Some("2036-10-01"));
    assert_eq!(prog.monthly_at_eligibility, Some(490_000));
    // 100% toll: age 60 and 35 + what was missing (35 − ~23 = ~12) → 47 of
    // contribution, at ~72: after the others.
    assert!(rule(&e, "toll_100").eligible_age.unwrap() > 65.0);
    assert!(e.rules.iter().all(|r| r.id != "permanent"));
    assert_eq!(e.start_age, Some(65));
    // At 65 there are still days left until 40 full years of contribution.
    assert_eq!(e.monthly, Some(490_000));
}

#[test]
fn woman_close_to_retiring_gets_toll_100() {
    // Woman born in 1968 with 29 years of contribution at the reform (1 was missing): 100%
    // toll at 57 with 31 of contribution, 100% of the average.
    let mut i = input(Sex::Female, "1968-03-10", 35.9, 400_000);
    i.contribution_at_reform = Some(29.0);
    let e = estimate(&i, None, 50, d("2026-10-18")).unwrap();
    let t = rule(&e, "toll_100");
    assert!(t.eligible_date.as_deref().unwrap() <= "2026-10-18", "{t:?}");
    assert_eq!(t.monthly_at_eligibility, Some(400_000));
    // 50% toll: 1 year was missing (< 2): 30 + 0.5 → already met; benefit not calculated.
    let t50 = rule(&e, "toll_50");
    assert!(t50.eligible_date.is_some());
    assert!(t50.monthly_at_eligibility.is_none());
}

#[test]
fn newcomer_uses_the_permanent_rule_and_the_floor_and_ceiling() {
    // Started in 2020: only the permanent rule; 62 years old and 15 of contribution (woman).
    let mut i = input(Sex::Female, "1990-01-01", 6.0, 100_000);
    i.contribution_at_reform = Some(0.0);
    i.contribute_until_age = Some(65);
    let e = estimate(&i, None, 62, d("2026-10-18")).unwrap();
    assert_eq!(e.rules.len(), 1);
    let p = rule(&e, "permanent");
    assert_eq!(p.eligible_age.map(|a| a.round()), Some(62.0));
    // 60% of R$ 1,000 is below the minimum: pays the minimum.
    assert_eq!(p.monthly_at_eligibility, Some(TABLE.min_wage));
    // Average above the ceiling: capped.
    let mut rich = i.clone();
    rich.average_salary = 3_000_000;
    let e = estimate(&rich, None, 62, d("2026-10-18")).unwrap();
    assert_eq!(e.average_used, TABLE.ceiling);
    assert!(e.monthly.unwrap() <= TABLE.ceiling);
}

#[test]
fn stopping_early_delays_or_lowers_the_benefit() {
    let mut i = input(Sex::Male, "1981-05-05", 20.0, 600_000);
    i.contribute_until_age = Some(50);
    // Stops at 50 with ~25 of contribution: points and progressive age require 35, not
    // met; what is left is the age transition at 65 (15 of contribution), 60% + 2% × 5.
    let e = estimate(&i, None, 50, d("2026-10-18")).unwrap();
    assert!(rule(&e, "points").eligible_date.is_none());
    assert_eq!(e.chosen.as_deref(), Some("age"));
    assert_eq!(e.start_age, Some(65));
    let coef = rule(&e, "age").coefficient_at_start.unwrap();
    assert!((coef - 0.68).abs() < 1e-9, "{coef}");
}

#[test]
fn transition_rules_of_a_man_who_joined_before_the_reform() {
    // Made-up situation, in the format of the Meu INSS simulation (the rules were checked
    // against a simulation on 21/10/2026): man with 18 years, 7 months and 4 days of
    // contribution today and 11 years, 8 months and 26 days on 13/11/2019, contributing
    // until 65.
    let ymd = |y: f64, m: f64, d: f64| y + (m + d / 30.4375) / 12.0;
    let mut i = input(Sex::Male, "1985-03-10", ymd(18.0, 7.0, 4.0), 500_000);
    i.contribution_at_reform = Some(ymd(11.0, 8.0, 26.0));
    i.contribute_until_age = Some(65);
    let e = estimate(&i, None, 65, d("2026-10-21")).unwrap();
    // The 2026 requirements that INSS shows.
    assert!(
        rule(&e, "points")
            .requirement
            .contains("103 pontos em 2026")
    );
    assert!(
        rule(&e, "progressive_age")
            .requirement
            .contains("64 anos e 6 meses de idade em 2026")
    );
    // 100% toll: 35 + (35 − 11y8m26d) = 58 years and 3 months.
    assert!(
        rule(&e, "toll_100")
            .requirement
            .contains("58 anos e 3 meses"),
        "{}",
        rule(&e, "toll_100").requirement
    );
    // Contributing only until 65, he does not reach 58 years and 3 months; the 50% toll
    // does not apply (he was under 33 at the reform).
    assert!(rule(&e, "toll_100").eligible_date.is_none());
    assert!(rule(&e, "toll_50").eligible_date.is_none());
    // Age transition on the day he turns 65 (not on today's day of the month).
    assert_eq!(rule(&e, "age").eligible_date.as_deref(), Some("2050-03-10"));
    assert_eq!(rule(&e, "age").eligible_age, Some(65.0));
    // 35 of contribution in ~2043 and 105 points (ceiling since 2028) when age +
    // contribution add up to 105: 2 × age − 23.0 = 105, ~64 years.
    let pts = rule(&e, "points");
    let at = pts.eligible_age.unwrap();
    assert!((63.9..=64.1).contains(&at), "{pts:?}");
    // 2026 floor and ceiling.
    assert_eq!(TABLE.min_wage, 162_100);
    assert_eq!(TABLE.ceiling, 847_555);
}

#[test]
fn age_counts_by_the_calendar() {
    assert_eq!(years_between(d("1985-03-10"), d("2050-03-10")), 65.0);
    assert_eq!(years_between(d("1985-03-10"), d("2049-09-10")), 64.5);
    assert!(years_between(d("1985-03-10"), d("2050-03-09")) < 65.0);
}
