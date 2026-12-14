//! Reference values: the study behind the simulator (December 2026), run with the Banco
//! Central's June 2026 averages. The study used a flat 15% tax inside the return, which here is
//! the exempt mode with the net rate typed.

use chrono::Datelike;
use serde_json::json;

use super::*;
use crate::api::Api;
use crate::paths::TreasuryPaths;

/// Average real-estate group: 217 months, 21.19% of fee plus 2% of reserve fund.
fn real_estate() -> ConsortiumArgs {
    ConsortiumArgs {
        segment: ConsortiumSegment::RealEstate,
        price: 20_000_000,
        months: Some(217),
        admin_fee: Some(0.2119),
        reserve_fund: Some(0.02),
        index_rate: Some(0.0664),
        invest_rate: Some(0.0935 * 0.85),
        tax: ConsortiumTax::Exempt,
        ..ConsortiumArgs::default()
    }
}

fn car() -> ConsortiumArgs {
    ConsortiumArgs {
        segment: ConsortiumSegment::Car,
        price: 7_500_000,
        months: Some(90),
        admin_fee: Some(0.1516),
        reserve_fund: Some(0.02),
        index_rate: Some(0.0495),
        invest_rate: Some(0.0935 * 0.85),
        tax: ConsortiumTax::Exempt,
        ..ConsortiumArgs::default()
    }
}

fn motorcycle() -> ConsortiumArgs {
    ConsortiumArgs {
        segment: ConsortiumSegment::Motorcycle,
        price: 2_000_000,
        months: Some(64),
        admin_fee: Some(0.2107),
        reserve_fund: Some(0.02),
        index_rate: Some(0.0495),
        invest_rate: Some(0.0935 * 0.85),
        tax: ConsortiumTax::Exempt,
        ..ConsortiumArgs::default()
    }
}

fn sim(a: &ConsortiumArgs) -> ConsortiumSimulation {
    run(a, &VaultRates::default()).unwrap()
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn the_plan_is_a_loan_above_the_index_at_the_start_and_savings_below_it_at_the_end() {
    for (args, borrow, save) in [
        (real_estate(), 0.0243, -0.0238),
        (car(), 0.0449, -0.0430),
        (motorcycle(), 0.0856, -0.0788),
    ] {
        let e = sim(&args).equivalent.unwrap();
        assert!(close(e.borrow_first_month, borrow, 0.00006), "{e:?}");
        assert!(close(e.save_last_month, save, 0.00006), "{e:?}");
    }
}

#[test]
fn investing_the_same_installment_buys_in_cash_before_the_group_ends() {
    // (base, index and CDI of the scenario, month of the purchase with 0%, 20% and 30% saved)
    let cases = [
        (real_estate(), 0.0664, 0.0935, [163, 127, 107]),
        (real_estate(), 0.0674, 0.1365, [137, 102, 84]),
        (car(), 0.0495, 0.0935, [70, 55, 47]),
        (car(), 0.0463, 0.1365, [65, 51, 43]),
        (motorcycle(), 0.0495, 0.0935, [50, 40, 33]),
        (motorcycle(), 0.0463, 0.1365, [46, 35, 31]),
    ];
    for (base, index, cdi, months) in cases {
        for (share, expected) in [0.0, 0.2, 0.3].into_iter().zip(months) {
            let a = ConsortiumArgs {
                index_rate: Some(index),
                invest_rate: Some(cdi * 0.85),
                savings: Some((base.price as f64 * share) as i64),
                ..base.clone()
            };
            let s = sim(&a);
            assert_eq!(
                s.race.purchase_month,
                Some(expected),
                "{:?} {index} {cdi} {share}",
                a.segment
            );
            assert_eq!(s.invest.acquired_month, Some(expected));
            assert!(s.invest.price_at_purchase > a.price);
        }
    }
}

#[test]
fn with_rent_the_consortium_only_costs_less_when_the_contemplation_comes_early() {
    // 20% saved, rent of 0.35% of the price a month, financing by SAC in 360 months.
    // (index, CDI, financing rate, last winning month against investing and against financing)
    let cases = [
        (0.0664, 0.0935, 0.0903, Some(55), None),
        (0.0674, 0.1365, 0.1069, Some(43), Some(46)),
        (0.0674, 0.1365, 0.1405, Some(43), Some(107)),
    ];
    for (index, cdi, fin, vs_invest, vs_finance) in cases {
        let s = sim(&ConsortiumArgs {
            index_rate: Some(index),
            invest_rate: Some(cdi * 0.85),
            savings: Some(4_000_000),
            waiting_cost_monthly: Some(70_000),
            fin_rate: Some(fin),
            fin_months: Some(360),
            horizon_months: Some(360),
            ..real_estate()
        });
        assert_eq!(s.vs_invest.last_month, vs_invest, "{index} {cdi}");
        assert_eq!(s.vs_invest.first_month, Some(1));
        let f = s.vs_finance.unwrap();
        assert_eq!(f.last_month, vs_finance, "{fin}");
        assert_eq!(f.first_month, vs_finance.map(|_| 1));
        // The curve says the same thing, month by month.
        let last = vs_invest.unwrap();
        let at = |m: u32| s.curve.iter().find(|p| p.month == m).unwrap();
        assert!(at(last).vs_invest > 0 && at(last + 1).vs_invest <= 0);
        assert_eq!(s.curve.len(), 217);
        assert!(s.vs_invest.draw_odds.unwrap() < 0.10);
    }
}

#[test]
fn without_a_cost_of_waiting_the_month_does_not_matter_and_the_result_says_so() {
    // No bid and no rent: the payments are the same whenever the credit comes.
    let s = sim(&real_estate());
    let first = s.curve[0].cost_today;
    assert!(s.curve.iter().all(|p| (p.cost_today - first).abs() <= 1));
    assert!(s.vs_invest.months == 0 || s.vs_invest.months == 217);
    assert!(
        s.notes
            .iter()
            .any(|n| n == &t("nucleo-consorcio-nota-sem-espera"))
    );
    let with_rent = sim(&ConsortiumArgs {
        waiting_cost_monthly: Some(70_000),
        ..real_estate()
    });
    assert!(with_rent.curve[216].cost_today > with_rent.curve[0].cost_today);
    assert_eq!(with_rent.consortium.waiting_cost, {
        // 108 months of rent before the contemplation in month 109, corrected every year.
        let rent: f64 = (1..=108u32)
            .map(|m| 70_000.0 * 1.0664_f64.powi(((m - 1) / 12) as i32))
            .sum();
        rent.round() as i64
    });
    assert!(
        !with_rent
            .notes
            .iter()
            .any(|n| n == &t("nucleo-consorcio-nota-sem-espera"))
    );
}

#[test]
fn the_installment_is_a_share_of_the_credit_and_follows_the_index() {
    let s = sim(&ConsortiumArgs {
        contemplation_month: Some(217),
        ..real_estate()
    });
    // (1 + 21.19% + 2%) ÷ 217 of R$ 200,000.00
    assert_eq!(s.consortium.first_installment, 113_539);
    assert_eq!(s.consortium.payments, 217);
    // Month 217 is in the 19th year of the plan: 18 corrections.
    let last = 113_539.17_f64 * 1.0664_f64.powi(18);
    assert!((s.consortium.last_installment as f64 - last).abs() < 2.0);
    assert_eq!(s.consortium.acquired_month, Some(217));
    assert_eq!(s.credit_received, s.consortium.price_at_purchase);
    assert_eq!(s.own_top_up, 0);
}

#[test]
fn draw_odds_follow_the_official_share_of_draws() {
    let s = sim(&real_estate());
    assert!(close(s.assumptions.draw_share.value, 0.196, 1e-9));
    assert_eq!(s.assumptions.draw_share.source, "reference");
    let at = |m: u32| s.curve[m as usize - 1].draw_odds;
    // 1 − (1 − k/N)^s, the closed form of the same hazard.
    assert!(close(
        at(108),
        1.0 - (1.0 - 108.0_f64 / 217.0).powf(0.196),
        0.01
    ));
    assert!(at(22) < 0.03);
    assert!(s.curve.windows(2).all(|w| w[1].draw_odds >= w[0].draw_odds));

    // The group's own numbers: 400 quotas waiting, 1 draw and 3 bids a month.
    let own = sim(&ConsortiumArgs {
        active_quotas: Some(400),
        draws_per_month: Some(1.0),
        bids_per_month: Some(3.0),
        ..real_estate()
    });
    assert_eq!(own.assumptions.draw_share.source, "user");
    assert!(close(own.assumptions.draw_share.value, 0.25, 1e-9));
    assert!(close(own.curve[0].draw_odds, 1.0 / 400.0, 1e-9));
    let second = 1.0 - (1.0 - 1.0 / 400.0) * (1.0 - 1.0 / 396.0);
    assert!(close(own.curve[1].draw_odds, second, 1e-9));
    // The line ends in month 100: whoever is still waiting gets the credit then.
    assert!(own.curve[98].draw_odds < 0.75);
    assert!(close(own.curve[99].draw_odds, 1.0, 1e-9));
    assert!(close(s.curve[216].draw_odds, 1.0, 1e-9));
}

#[test]
fn a_free_bid_pays_installments_ahead_and_an_embedded_bid_shrinks_the_credit() {
    let base = ConsortiumArgs {
        contemplation_month: Some(6),
        ..real_estate()
    };
    let none = sim(&base);

    let shorter = sim(&ConsortiumArgs {
        free_bid: Some(0.30),
        ..base.clone()
    });
    assert_eq!(shorter.bid_paid, 6_000_000);
    // 30% of the credit is 52.8 installments of 1.2319/217.
    assert_eq!(shorter.consortium.payments, 217 - 52);
    assert!(shorter.equivalent.is_none());

    let smaller = sim(&ConsortiumArgs {
        free_bid: Some(0.30),
        bid_mode: ConsortiumBidMode::ReduceInstallment,
        ..base.clone()
    });
    assert_eq!(smaller.consortium.payments, 217);
    assert!(smaller.consortium.last_installment < none.consortium.last_installment);

    let embedded = sim(&ConsortiumArgs {
        embedded_bid: Some(0.25),
        ..base.clone()
    });
    assert_eq!(embedded.bid_paid, 0);
    assert_eq!(embedded.credit_received, 15_000_000);
    assert_eq!(embedded.own_top_up, 5_000_000);
    assert!(embedded.consortium.payments < 217);
    assert!(
        embedded
            .notes
            .iter()
            .any(|n| n == &t("nucleo-consorcio-nota-embutido"))
    );
}

#[test]
fn leaving_the_group_returns_only_the_common_fund_share() {
    let s = sim(&ConsortiumArgs {
        exit_month: Some(36),
        exit_penalty: Some(0.10),
        ..real_estate()
    });
    let e = s.exit.unwrap();
    assert!(close(e.paid_pct, 0.2044, 0.00005));
    assert!(close(e.fund_pct, 0.1659, 0.00005));
    assert!(close(e.fees_pct, 0.0385, 0.00005));
    assert!(close(e.refund_pct, 0.1493, 0.00005));
    assert_eq!(e.latest_month, 217);
    // Month 36 is in the third year: two corrections of the credit.
    let credit = 20_000_000.0 * 1.0664_f64.powi(2);
    assert_eq!(e.refund_now, (e.refund_pct * credit).round() as i64);
    assert!(e.refund_at_end > e.refund_now);
    assert!(e.paid > e.refund_now);
}

#[test]
fn the_regressive_table_taxes_the_gain_of_each_deposit_at_the_purchase() {
    let flat = sim(&ConsortiumArgs {
        savings: Some(4_000_000),
        ..real_estate()
    });
    let taxed = sim(&ConsortiumArgs {
        invest_rate: Some(0.0935),
        tax: ConsortiumTax::Regressive,
        savings: Some(4_000_000),
        ..real_estate()
    });
    // Same discount rate: the CDI with 15% of tax.
    assert!(close(
        taxed.assumptions.discount_rate,
        flat.assumptions.discount_rate,
        1e-12
    ));
    // The tax is only due at the purchase, so the money compounds at the gross rate until
    // then: the balance reaches the price a few months before a flat 15% a year would.
    let (a, b) = (
        flat.race.purchase_month.unwrap(),
        taxed.race.purchase_month.unwrap(),
    );
    assert!(b < a && b + 12 > a, "{a} {b}");
    assert!(taxed.invest.cost_today < flat.invest.cost_today);
    assert!(
        taxed
            .notes
            .iter()
            .any(|n| n == &t("nucleo-consorcio-nota-imposto"))
    );

    // A purchase in the first year pays the highest rates of the table.
    let young = ConsortiumArgs {
        price: 2_000_000,
        months: Some(12),
        admin_fee: Some(0.0),
        reserve_fund: Some(0.0),
        index_rate: Some(0.0),
        savings: Some(1_990_000),
        ..real_estate()
    };
    let gross = sim(&ConsortiumArgs {
        invest_rate: Some(0.12),
        ..young.clone()
    });
    let net = sim(&ConsortiumArgs {
        invest_rate: Some(0.12),
        tax: ConsortiumTax::Regressive,
        ..young
    });
    assert!(net.invest.total_paid > gross.invest.total_paid);
}

#[test]
fn financing_by_sac_and_price_from_the_total_yearly_cost() {
    let base = ConsortiumArgs {
        savings: Some(1_500_000),
        fin_rate: Some(0.2632),
        fin_months: Some(48),
        fin_system: ConsortiumFinanceSystem::Price,
        ..car()
    };
    let price = sim(&base).finance.unwrap();
    // R$ 60,000.00 in 48 fixed installments at 26.32% a year.
    let i = 1.2632_f64.powf(1.0 / 12.0) - 1.0;
    let pmt = 6_000_000.0 * i / (1.0 - (1.0 + i).powi(-48));
    assert_eq!(price.first_installment, pmt.round() as i64);
    assert_eq!(price.first_installment, price.last_installment);
    assert_eq!(price.total_paid, (1_500_000.0 + pmt * 48.0).round() as i64);
    assert_eq!(price.acquired_month, Some(0));
    assert_eq!(price.waiting_cost, 0);

    let sac = sim(&ConsortiumArgs {
        fin_system: ConsortiumFinanceSystem::Sac,
        ..base.clone()
    })
    .finance
    .unwrap();
    assert!(sac.first_installment > price.first_installment);
    assert!(sac.last_installment < price.last_installment);
    assert!(sac.total_paid < price.total_paid);

    // Without a rate of its own, the other segment has no financing to compare.
    let other = sim(&ConsortiumArgs {
        segment: ConsortiumSegment::Other,
        ..car()
    });
    assert!(other.finance.is_none() && other.vs_finance.is_none());
    assert!(other.curve.iter().all(|p| p.vs_finance.is_none()));
}

#[test]
fn missing_numbers_come_from_the_official_averages_and_say_so() {
    let s = sim(&ConsortiumArgs {
        segment: ConsortiumSegment::Car,
        price: 7_500_000,
        ..ConsortiumArgs::default()
    });
    let a = &s.assumptions;
    assert_eq!(
        (a.months.value, a.months.source.as_str()),
        (90.0, "reference")
    );
    assert_eq!(a.months.date.as_deref(), Some(REFERENCE_DATE));
    assert_eq!(a.admin_fee.value, 0.1516);
    assert_eq!(a.reserve_fund.source, "default");
    assert_eq!(a.invest_rate.source, "default");
    assert_eq!(a.index_rate.source, "default");
    assert_eq!(a.index_series, None);
    let fin = a.fin_rate.as_ref().unwrap();
    assert_eq!((fin.value, fin.source.as_str()), (0.2632, "reference"));
    assert_eq!(fin.date.as_deref(), Some(FINANCING_DATE));
    assert_eq!(a.fin_months, Some(48));
    assert_eq!(a.horizon_months, 90);
    assert_eq!(s.contemplation_month, 45);

    // The vault's rates come before the fallback, and what the person typed before both.
    let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
    let vault = VaultRates {
        cdi: Some((0.1365, day)),
        cdi_average: None,
        index: Some((0.0463, day)),
    };
    let v = run(
        &ConsortiumArgs {
            segment: ConsortiumSegment::Car,
            price: 7_500_000,
            ..ConsortiumArgs::default()
        },
        &vault,
    )
    .unwrap();
    assert_eq!(v.assumptions.invest_rate.source, "vault");
    assert_eq!(
        v.assumptions.invest_rate.date.as_deref(),
        Some("2026-12-03")
    );
    assert_eq!(v.assumptions.index_rate.value, 0.0463);
    // The screen names the index only when the rate is the vault's.
    assert_eq!(v.assumptions.index_series.as_deref(), Some("ipca"));
    assert!(close(v.assumptions.discount_rate, 0.1365 * 0.85, 1e-12));
    assert!(
        !v.notes
            .contains(&t("nucleo-consorcio-nota-rendimento-medio"))
    );

    // One rate holds for the whole term: with today's CDI above its ten-year average, the
    // average is the default, named as such and explained in the notes.
    let args = ConsortiumArgs {
        segment: ConsortiumSegment::Car,
        price: 7_500_000,
        ..ConsortiumArgs::default()
    };
    let high = VaultRates {
        cdi_average: Some(0.0935),
        ..vault.clone()
    };
    let v = run(&args, &high).unwrap();
    let rate = &v.assumptions.invest_rate;
    assert_eq!(
        (rate.value, rate.source.as_str()),
        (0.0935, "vault_average")
    );
    assert_eq!(rate.date.as_deref(), Some("2026-12-03"));
    assert!(close(v.assumptions.discount_rate, 0.0935 * 0.85, 1e-12));
    assert!(
        v.notes
            .contains(&t("nucleo-consorcio-nota-rendimento-medio"))
    );
    // Today's CDI below the average stays, and so does the number the person typed.
    let low = VaultRates {
        cdi_average: Some(0.15),
        ..vault.clone()
    };
    let v = run(&args, &low).unwrap();
    assert_eq!(v.assumptions.invest_rate.source, "vault");
    assert_eq!(v.assumptions.invest_rate.value, 0.1365);
    let typed = ConsortiumArgs {
        invest_rate: Some(0.12),
        ..args
    };
    let v = run(&typed, &high).unwrap();
    assert_eq!(v.assumptions.invest_rate.source, "user");
}

/// The same daily CDI (% a day) on every business day of the range.
fn seed_cdi(api: &Api, from: chrono::NaiveDate, to: chrono::NaiveDate, daily: &str) {
    use crate::finance::calendar::is_business_day;
    let v: rust_decimal::Decimal = daily.parse().unwrap();
    let mut vals = vec![];
    let mut d = from;
    while d <= to {
        if is_business_day(d) {
            vals.push((d, v, false));
        }
        d = d.succ_opt().unwrap();
    }
    api.with_session(|s, _| crate::indices::upsert_values(s.db.conn(), "cdi", &vals, "teste"))
        .unwrap();
}

#[test]
fn the_default_return_is_the_lower_of_the_cdi_and_its_ten_year_average() {
    let (_d, api) = api();
    let today = crate::time::today_local();
    let simulate = || {
        api.call("debt.consortium_simulate", json!({"price": 20_000_000}))
            .unwrap()["assumptions"]["invest_rate"]
            .clone()
    };
    // No CDI in the vault: the fixed fallback.
    assert_eq!(simulate()["source"], "default");

    // Only the last two years: there is no ten-year average, so today's CDI is the default.
    let recent = add_months(today, -24);
    seed_cdi(&api, recent, today, "0.05");
    let now = simulate();
    assert_eq!(now["source"], "vault");
    let cdi_now = 1.0005f64.powf(252.0) - 1.0;
    assert!(close(now["value"].as_f64().unwrap(), cdi_now, 1e-9));

    // The eight years before that at a lower rate: the average of the ten years is lower than
    // today's CDI and becomes the default; it is the geometric mean, 252 business days a year.
    seed_cdi(
        &api,
        add_months(today, -120),
        recent.pred_opt().unwrap(),
        "0.03",
    );
    let avg = simulate();
    assert_eq!(avg["source"], "vault_average");
    let value = avg["value"].as_f64().unwrap();
    let (low, high) = (1.0003f64.powf(252.0) - 1.0, cdi_now);
    assert!(value > low && value < high, "{value}");
    // About two tenths of the days at the higher rate.
    let expected = (0.8 * 1.0003f64.ln() + 0.2 * 1.0005f64.ln()) * 252.0;
    assert!(close(value, expected.exp() - 1.0, 2e-3), "{value}");
    // A number typed by the person comes before both.
    let typed = api
        .call(
            "debt.consortium_simulate",
            json!({"price": 20_000_000, "invest_rate": 0.2}),
        )
        .unwrap();
    assert_eq!(typed["assumptions"]["invest_rate"]["source"], "user");

    // Higher rates in the past: the average is above today's CDI, which stays.
    seed_cdi(
        &api,
        add_months(today, -120),
        recent.pred_opt().unwrap(),
        "0.07",
    );
    assert_eq!(simulate()["source"], "vault");
}

#[test]
fn the_curve_can_be_thinned_for_the_agent() {
    let s = sim(&ConsortiumArgs {
        curve_step: Some(12),
        contemplation_month: Some(40),
        ..real_estate()
    });
    let months: Vec<u32> = s.curve.iter().map(|p| p.month).collect();
    assert_eq!(months[..5], [1, 12, 24, 36, 40]);
    assert_eq!(*months.last().unwrap(), 217);
    assert_eq!(months.len(), 18 + 3);
}

#[test]
fn out_of_range_numbers_are_refused() {
    let bad = [
        ConsortiumArgs {
            price: 0,
            ..real_estate()
        },
        ConsortiumArgs {
            months: Some(0),
            ..real_estate()
        },
        ConsortiumArgs {
            months: Some(481),
            ..real_estate()
        },
        ConsortiumArgs {
            admin_fee: Some(1.5),
            ..real_estate()
        },
        ConsortiumArgs {
            upfront_fee: Some(0.30),
            ..real_estate()
        },
        ConsortiumArgs {
            free_bid: Some(0.7),
            embedded_bid: Some(0.4),
            ..real_estate()
        },
        ConsortiumArgs {
            contemplation_month: Some(218),
            ..real_estate()
        },
        ConsortiumArgs {
            exit_month: Some(0),
            ..real_estate()
        },
        ConsortiumArgs {
            horizon_months: Some(601),
            ..real_estate()
        },
    ];
    for a in bad {
        assert!(run(&a, &VaultRates::default()).is_err(), "{a:?}");
    }
}

#[test]
fn an_up_front_fee_is_paid_today_and_leaves_the_installments() {
    let plain = sim(&ConsortiumArgs {
        contemplation_month: Some(100),
        ..real_estate()
    });
    let upfront = sim(&ConsortiumArgs {
        upfront_fee: Some(0.02),
        contemplation_month: Some(100),
        ..real_estate()
    });
    assert!(upfront.consortium.first_installment < plain.consortium.first_installment);
    // Paying part of the fee earlier costs more in today's money and the same share of credit.
    assert!(upfront.consortium.cost_today > plain.consortium.cost_today);
    assert!(upfront.consortium.total_paid < plain.consortium.total_paid);
}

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

#[test]
fn the_commands_answer_only_in_a_vault_set_to_brazil() {
    let (_d, api) = api();
    let s = api
        .call(
            "debt.consortium_simulate",
            json!({"segment": "real_estate", "price": 20_000_000, "savings": 4_000_000,
                   "waiting_cost_monthly": 70_000}),
        )
        .unwrap();
    assert_eq!(s["assumptions"]["months"]["value"], 217.0);
    assert_eq!(s["curve"].as_array().unwrap().len(), 217);
    assert!(s["finance"]["cost_today"].as_i64().unwrap() > 0);
    assert!(s["notes"].as_array().unwrap().len() >= 4);

    let r = api.call("debt.consortium_reference", json!({})).unwrap();
    assert_eq!(r["date"], REFERENCE_DATE);
    assert_eq!(r["segments"].as_array().unwrap().len(), 4);
    assert_eq!(r["segments"][0]["admin_fee"], 0.2119);
    assert_eq!(r["segments"][3]["fin_rate"], serde_json::Value::Null);
    assert_eq!(r["family_rent"], serde_json::Value::Null);

    // Rent paid in two of the last three full months: the suggestion is their average.
    let acc = api
        .call(
            "accounts.create",
            json!({"name": "Conta", "kind": "checking", "opening_date": "2025-01-01"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let cats = api.call("categories.list", json!({})).unwrap();
    let rent = cats
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Aluguel")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let first = crate::time::today_local().with_day(1).unwrap();
    for (back, amount) in [(1, -250_000), (2, -230_000), (0, -999_000)] {
        let date = fmt_date(add_months(first, -back) + chrono::Duration::days(4));
        api.call(
            "transactions.create",
            json!({"account_id": acc, "date": date, "amount": amount, "description": "Aluguel",
                   "category_id": rent}),
        )
        .unwrap();
    }
    let r = api.call("debt.consortium_reference", json!({})).unwrap();
    assert_eq!(r["family_rent"], 240_000);

    api.call("country.set", json!({"country": "PT"})).unwrap();
    for (cmd, args) in [
        ("debt.consortium_simulate", json!({"price": 20_000_000})),
        ("debt.consortium_reference", json!({})),
    ] {
        let err = api.call(cmd, args).unwrap_err().to_string();
        assert_eq!(err, t("nucleo-consorcio-erro-so-brasil"));
    }
}
