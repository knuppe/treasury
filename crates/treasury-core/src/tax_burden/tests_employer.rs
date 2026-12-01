//! Employer charges on a CLT salary (docs/brazil/employer-charges.md): the worked examples of
//! the plan to the cent, the rules by profile and by year, the base in order of preference, and
//! the promise that none of it changes the taxes the family paid. All data is made up.

use rusqlite::params;

use super::employer::{
    self, EmployerKind, EmployerLine, EmployerProfile, EmployerRegime, amount_of, charges,
};
use super::{AmountTriple, EstimateArgs};
use crate::ids::{Id, new_id};
use crate::income::employer::{EmployerInput, set};
use crate::reports::fixture::{self, TestDb, account, member, new_db, write};
use crate::time::now_utc;

/// R$ 5,000.00 a month, the whole of 2026, 13th and vacation taken: 12 × 5,000.00 + 5,000.00
/// + 1,666.67.
const BASE: i64 = 6_666_667;
const THIRTEENTH: i64 = 500_000;

fn company(regime: EmployerRegime, sector: &str) -> EmployerProfile {
    EmployerProfile {
        kind: Some(EmployerKind::Company),
        regime: Some(regime),
        sector: Some(sector.into()),
        ..Default::default()
    }
}

fn line<'a>(lines: &'a [EmployerLine], key: &str) -> &'a EmployerLine {
    lines
        .iter()
        .find(|l| l.key == key)
        .unwrap_or_else(|| panic!("line {key} in {lines:?}"))
}

fn same(v: i64) -> AmountTriple {
    AmountTriple::same(v)
}

fn public(lines: &[EmployerLine]) -> AmountTriple {
    let mut t = AmountTriple::default();
    for l in lines.iter().filter(|l| l.group == "public") {
        t.add(l.amount);
    }
    t
}

fn worker(lines: &[EmployerLine]) -> i64 {
    lines
        .iter()
        .filter(|l| l.group == "worker")
        .map(|l| l.amount.probable)
        .sum()
}

#[test]
fn rounding_is_half_up_to_the_cent() {
    // 2.5% of R$ 66,666.67 is 1,666.66675: a float product would land below the half.
    assert_eq!(amount_of(BASE, 2.5), 166_667);
    assert_eq!(amount_of(BASE, 0.5), 33_333);
    assert_eq!(amount_of(BASE, 6.0), 400_000);
    assert_eq!(amount_of(0, 20.0), 0);
}

#[test]
fn example_a_supermarket_medium_or_large() {
    let l = charges(
        &company(EmployerRegime::General, "commerce"),
        BASE,
        THIRTEENTH,
        "2026-06",
    );
    assert_eq!(line(&l, "cpp").amount, same(1_333_333));
    let rat = line(&l, "rat").amount;
    assert_eq!(
        (rat.conservative, rat.probable, rat.high),
        (33_333, 133_333, 400_000)
    );
    assert_eq!(line(&l, "education").amount, same(166_667));
    assert_eq!(line(&l, "incra").amount, same(13_333));
    assert_eq!(line(&l, "senac").amount, same(66_667));
    assert_eq!(line(&l, "sesc").amount, same(100_000));
    assert_eq!(line(&l, "sebrae").amount, same(40_000));
    let third: i64 = ["education", "incra", "senac", "sesc", "sebrae"]
        .iter()
        .map(|k| line(&l, k).amount.probable)
        .sum();
    assert_eq!(third, 386_667);
    let p = public(&l);
    assert_eq!(
        (p.conservative, p.probable, p.high),
        (1_753_333, 1_853_333, 2_120_000)
    );
    assert_eq!(worker(&l), 533_333);
    assert!(
        employer::unattributed(&company(EmployerRegime::General, "commerce"), "2026-06").is_empty()
    );
}

#[test]
fn example_b_shop_in_simples_nacional() {
    let p = company(EmployerRegime::Simples, "commerce");
    let l = charges(&p, BASE, THIRTEENTH, "2026-06");
    assert_eq!(public(&l), AmountTriple::default());
    assert_eq!(worker(&l), 533_333);
    assert_eq!(employer::unattributed(&p, "2026-06"), ["simples_revenue"]);
}

#[test]
fn example_c_software_company_with_payroll_relief() {
    let p = EmployerProfile {
        payroll_relief: Some(true),
        ..company(EmployerRegime::General, "technology")
    };
    let l = charges(&p, BASE, THIRTEENTH, "2026-06");
    // 10% on the base without the 13th: 61,666.67 × 10%.
    assert_eq!(line(&l, "cpp").amount, same(616_667));
    assert_eq!(line(&l, "cpp").rate.probable, 10.0);
    let rat = line(&l, "rat").amount;
    assert_eq!(
        (rat.conservative, rat.probable, rat.high),
        (33_333, 133_333, 400_000)
    );
    assert_eq!(public(&l).probable, 1_136_667);
    assert_eq!(worker(&l), 533_333);
    assert_eq!(employer::unattributed(&p, "2026-06"), ["relief_revenue"]);
}

#[test]
fn example_d_domestic_worker() {
    let p = EmployerProfile {
        kind: Some(EmployerKind::Household),
        ..Default::default()
    };
    // R$ 2,000.00 a month: 12 × 2,000.00 + 2,000.00 + 666.67.
    let l = charges(&p, 2_666_667, 200_000, "2026-06");
    assert_eq!(line(&l, "cpp").amount, same(213_333));
    assert_eq!(line(&l, "rat").amount, same(21_333));
    assert_eq!(line(&l, "fgts").amount, same(213_333));
    assert_eq!(line(&l, "fgts_compensation").amount, same(85_333));
    assert_eq!(line(&l, "fgts_compensation").group, "worker");
    assert_eq!(public(&l).probable + worker(&l), 533_332);
    assert_eq!(worker(&l), 298_666);
}

#[test]
fn payroll_relief_follows_the_year_and_skips_the_13th_from_2025_to_2027() {
    let p = EmployerProfile {
        payroll_relief: Some(true),
        ..company(EmployerRegime::General, "technology")
    };
    let cpp = |month: &str| {
        line(&charges(&p, BASE, THIRTEENTH, month), "cpp")
            .amount
            .probable
    };
    assert_eq!(cpp("2024-06"), 0);
    // 5%, 10% and 15% of 61,666.67 (without the 13th).
    assert_eq!(cpp("2025-06"), 308_333);
    assert_eq!(cpp("2026-06"), 616_667);
    assert_eq!(cpp("2027-06"), 925_000);
    // 2028: the general 20%, 13th included.
    assert_eq!(cpp("2028-06"), 1_333_333);
    assert!(employer::unattributed(&p, "2028-06").is_empty());
    // The relief only exists in its sectors.
    let shop = EmployerProfile {
        payroll_relief: Some(true),
        ..company(EmployerRegime::General, "commerce")
    };
    assert_eq!(
        line(&charges(&shop, BASE, THIRTEENTH, "2026-06"), "cpp")
            .amount
            .probable,
        1_333_333
    );
    // Not answered: the conservative scenario uses it, the other two the general rule.
    let unknown = company(EmployerRegime::General, "technology");
    let c = line(&charges(&unknown, BASE, THIRTEENTH, "2026-06"), "cpp").amount;
    assert_eq!(
        (c.conservative, c.probable, c.high),
        (616_667, 1_333_333, 1_333_333)
    );
}

#[test]
fn simples_anexo_iv_mei_charity_public_body_and_rural() {
    // Construction in Simples (Anexo IV): CPP and RAT outside it, still without third parties.
    let build = company(EmployerRegime::Simples, "construction");
    let l = charges(&build, BASE, THIRTEENTH, "2026-06");
    assert_eq!(line(&l, "cpp").amount, same(1_333_333));
    assert!(l.iter().any(|x| x.key == "rat"));
    assert!(!l.iter().any(|x| x.key == "education"));
    assert!(employer::unattributed(&build, "2026-06").is_empty());
    // A law firm by its CNAE (6911-7/01), whatever the sector answered.
    let law = EmployerProfile {
        cnae: Some("6911701".into()),
        ..company(EmployerRegime::Simples, "services")
    };
    let l = charges(&law, BASE, THIRTEENTH, "2026-06");
    assert_eq!(line(&l, "cpp").amount.probable, 1_333_333);
    // MEI: 3% and the FGTS.
    let mei = EmployerProfile {
        kind: Some(EmployerKind::Company),
        regime: Some(EmployerRegime::Mei),
        ..Default::default()
    };
    let l = charges(&mei, BASE, THIRTEENTH, "2026-06");
    assert_eq!(line(&l, "cpp").amount, same(200_000));
    assert_eq!(l.len(), 2);
    // Charity with the exemption: only the FGTS.
    let charity = EmployerProfile {
        kind: Some(EmployerKind::Charity),
        ..Default::default()
    };
    let l = charges(&charity, BASE, THIRTEENTH, "2026-06");
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].key, "fgts");
    // Government body: 20%, RAT 2% (CNAE 8411-6/00) times the FAP, no third parties.
    let public_body = EmployerProfile {
        kind: Some(EmployerKind::Public),
        ..Default::default()
    };
    let l = charges(&public_body, BASE, THIRTEENTH, "2026-06");
    assert_eq!(line(&l, "cpp").amount.probable, 1_333_333);
    assert_eq!(line(&l, "rat").rate.probable, 2.0);
    assert_eq!(public(&l).probable, 1_333_333 + 133_333);
    // Rural producer: 2.7% of third parties and the FGTS; the rest is on production.
    let rural = EmployerProfile {
        kind: Some(EmployerKind::Rural),
        ..Default::default()
    };
    let l = charges(&rural, BASE, THIRTEENTH, "2026-06");
    assert_eq!(public(&l).probable, 166_667 + 13_333);
    assert!(!l.iter().any(|x| x.key == "cpp"));
    assert_eq!(
        employer::unattributed(&rural, "2026-06"),
        ["rural_production"]
    );
    // Banks pay 2.5% more.
    let bank = company(EmployerRegime::General, "bank");
    let l = charges(&bank, BASE, THIRTEENTH, "2026-06");
    assert_eq!(line(&l, "cpp_surcharge").amount.probable, 166_667);
    assert_eq!(line(&l, "rat").rate.probable, 3.0);
}

fn profiles() -> Vec<EmployerProfile> {
    let mut out = vec![EmployerProfile::default()];
    for kind in [
        EmployerKind::Household,
        EmployerKind::Charity,
        EmployerKind::Public,
        EmployerKind::Rural,
    ] {
        out.push(EmployerProfile {
            kind: Some(kind),
            ..Default::default()
        });
    }
    for regime in [
        EmployerRegime::General,
        EmployerRegime::Simples,
        EmployerRegime::Mei,
    ] {
        for s in employer::data()
            .sectors
            .iter()
            .map(|s| s.key.clone())
            .chain(["other".into()])
        {
            for relief in [None, Some(true), Some(false)] {
                out.push(EmployerProfile {
                    payroll_relief: relief,
                    ..company(regime, &s)
                });
            }
        }
        out.push(EmployerProfile {
            kind: Some(EmployerKind::Company),
            regime: Some(regime),
            ..Default::default()
        });
    }
    out
}

#[test]
fn conservative_is_never_above_likely_nor_likely_above_high() {
    for p in profiles() {
        for month in ["2023-06", "2025-06", "2026-06", "2027-06", "2028-06"] {
            for l in charges(&p, BASE, THIRTEENTH, month) {
                let a = l.amount;
                assert!(
                    a.conservative <= a.probable && a.probable <= a.high,
                    "{p:?} {month} {}: {a:?}",
                    l.key
                );
                assert!(
                    l.rate.conservative >= 0.0 && l.rate.high < 100.0,
                    "{}",
                    l.key
                );
            }
        }
    }
}

#[test]
fn the_fap_makes_the_scenarios_equal_and_the_cnae_fixes_the_rat() {
    let with_fap = EmployerProfile {
        fap: Some(1.5),
        ..company(EmployerRegime::General, "commerce")
    };
    let rat = line(&charges(&with_fap, BASE, THIRTEENTH, "2026-06"), "rat").clone();
    // Likely RAT of commerce (2%) × 1.5.
    assert_eq!(rat.rate.conservative, 3.0);
    assert_eq!(rat.amount, same(200_000));
    let total = public(&charges(&with_fap, BASE, THIRTEENTH, "2026-06"));
    assert_eq!(total.conservative, total.high);
    // A CNAE at 3% (multiple bank) in a sector whose likely RAT is 2%: the RAT is exact, the FAP
    // still varies.
    let cnae = EmployerProfile {
        cnae: Some("6422-1/00".into()),
        ..company(EmployerRegime::General, "commerce")
    };
    let r = line(&charges(&cnae, BASE, THIRTEENTH, "2026-06"), "rat").rate;
    assert_eq!((r.conservative, r.probable, r.high), (1.5, 3.0, 6.0));
    // Sector derived from the CNAE when not answered (Anexo V: 6201-5/01 is software, 1%).
    let derived = EmployerProfile {
        kind: Some(EmployerKind::Company),
        regime: Some(EmployerRegime::General),
        cnae: Some("6201501".into()),
        ..Default::default()
    };
    assert_eq!(derived.state(), "complete");
    assert_eq!(employer::sector_of_cnae("6201501"), Some("technology"));
    assert_eq!(employer::sector_of_cnae("8220200"), Some("technology"));
    assert_eq!(employer::sector_of_cnae("8112500"), Some("association"));
    assert_eq!(employer::sector_of_cnae("6422100"), Some("bank"));
    assert_eq!(employer::sector_of_cnae("6550200"), Some("finance"));
    assert_eq!(employer::rat_of_cnae("6201-5/01"), Some(1));
}

#[test]
fn an_unknown_regime_gives_only_the_fgts_and_a_range_up_to_the_general_rule() {
    for p in [
        EmployerProfile::default(),
        EmployerProfile {
            kind: Some(EmployerKind::Company),
            sector: Some("commerce".into()),
            ..Default::default()
        },
    ] {
        assert_eq!(p.state(), "regime_missing");
        let l = charges(&p, BASE, THIRTEENTH, "2026-06");
        assert_eq!(public(&l), AmountTriple::default());
        assert_eq!(worker(&l), 533_333);
        let (lo, hi) = employer::range_for(&p, BASE, THIRTEENTH, "2026-06");
        assert_eq!(lo, 0);
        let general = public(&charges(
            &EmployerProfile {
                regime: Some(EmployerRegime::General),
                kind: Some(EmployerKind::Company),
                ..p.clone()
            },
            BASE,
            THIRTEENTH,
            "2026-06",
        ));
        assert_eq!(hi, general.probable);
    }
    // Commerce known: the general rule of commerce, likely scenario (example A).
    let shop = EmployerProfile {
        kind: Some(EmployerKind::Company),
        sector: Some("commerce".into()),
        ..Default::default()
    };
    assert_eq!(
        employer::range_for(&shop, BASE, THIRTEENTH, "2026-06").1,
        1_853_333
    );
    // Sector not answered: third parties from 2.7% to 5.8%.
    let other = company(EmployerRegime::General, "other");
    let l = charges(&other, BASE, THIRTEENTH, "2026-06");
    let s = line(&l, "system_s").rate;
    assert_eq!((s.conservative, s.probable, s.high), (0.0, 3.1, 3.1));
    assert_eq!(
        company(EmployerRegime::General, "other").state(),
        "complete"
    );
    assert_eq!(
        EmployerProfile {
            kind: Some(EmployerKind::Company),
            regime: Some(EmployerRegime::General),
            ..Default::default()
        }
        .state(),
        "sector_missing"
    );
}

#[test]
fn no_table_before_2023() {
    assert!(
        charges(
            &company(EmployerRegime::General, "commerce"),
            BASE,
            0,
            "2022-12"
        )
        .is_empty()
    );
}

#[test]
fn the_rate_changes_come_from_the_dated_data() {
    let all = employer::rate_changes("2023-01", "2028-12");
    let relief: Vec<(&str, f64, f64)> = all
        .iter()
        .filter(|c| c.key == "relief_cpp")
        .map(|c| (c.month.as_str(), c.from_rate, c.to_rate))
        .collect();
    assert_eq!(
        relief,
        [
            ("2025-01", 0.0, 5.0),
            ("2026-01", 5.0, 10.0),
            ("2027-01", 10.0, 15.0),
            ("2028-01", 15.0, 20.0)
        ]
    );
    // 2025 → 2026: only the step of January 2026, with its law.
    let one = employer::rate_changes("2025-01", "2026-12");
    assert_eq!(one.len(), 1);
    assert!(one[0].legal_basis.contains("14.973/2024"), "{:?}", one[0]);
    assert!(employer::rate_changes("2023-01", "2024-12").is_empty());
}

#[test]
fn the_embedded_data_carries_its_sources() {
    let d = employer::data();
    let known = |id: &String| d.sources.iter().any(|s| &s.id == id);
    for r in &d.rates {
        assert!(
            !r.source_ids.is_empty() && r.source_ids.iter().all(known),
            "{}",
            r.key
        );
        assert!((0.0..100.0).contains(&r.rate), "{} {}", r.key, r.rate);
        assert!(r.from.as_str() >= "2023-01", "{}", r.key);
    }
    for f in &d.third_parties {
        assert!(f.source_ids.iter().all(known), "{}", f.fpas);
        let sum: f64 = f.lines.iter().map(|l| l.rate).sum();
        assert!(
            (sum - f.total).abs() < 1e-9,
            "FPAS {}: {sum} ≠ {}",
            f.fpas,
            f.total
        );
    }
    for (k, l) in &d.lines {
        assert!(
            !l.source_ids.is_empty() && l.source_ids.iter().all(known),
            "{k}"
        );
    }
    assert!(d.fap.source_ids.iter().all(known) && d.rat.source_ids.iter().all(known));
    for s in &d.sectors {
        assert!(
            d.third_parties.iter().any(|f| f.fpas == s.fpas),
            "{}",
            s.key
        );
        assert!(
            s.rat.low <= s.rat.likely && s.rat.likely <= s.rat.high,
            "{}",
            s.key
        );
    }
    // Anexo V: 1,332 subclasses, each at 1, 2 or 3%.
    assert_eq!(employer::cnae_count(), 1332);
    let mut by_rate = [0; 4];
    for (cnae, rate) in employer::cnae_rates() {
        assert_eq!(cnae.len(), 7, "{cnae}");
        assert!((1..=3).contains(&rate), "{cnae}");
        by_rate[rate as usize] += 1;
    }
    assert_eq!(by_rate[1..], [182, 399, 751]);
    assert!(employer::rat_of_cnae(&d.rat.public_cnae).is_some());
    // Every line has a name and a destination in each language.
    for key in [
        "cpp",
        "cpp-surcharge",
        "rat",
        "education",
        "incra",
        "senai",
        "sesi",
        "senac",
        "sesc",
        "sest",
        "senat",
        "sebrae",
        "system-s",
        "fgts",
        "fgts-compensation",
    ] {
        for l in [
            crate::i18n::Locale::PtBr,
            crate::i18n::Locale::En,
            crate::i18n::Locale::Es,
        ] {
            for what in ["linha", "destino"] {
                let k = format!("nucleo-empregador-{what}-{key}");
                assert!(crate::i18n::has_key(l, &k), "{l:?} {k}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Jobs in a vault

struct Job {
    gross: Option<i64>,
    kind: &'static str,
    start: Option<&'static str>,
    end: Option<&'static str>,
    vacation: Option<u32>,
    variable: bool,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            gross: Some(500_000),
            kind: "clt",
            start: None,
            end: None,
            vacation: Some(7),
            variable: false,
        }
    }
}

fn job(t: &mut TestDb, j: Job) -> Id {
    let m = member(t.db.conn(), "Carlos");
    write(&mut t.db, |tx| {
        let id = new_id();
        tx.execute(
            "INSERT INTO income_source (id, member_id, name, kind, employer, employer_cnpj,
                    gross_monthly, variable, has_thirteenth, vacation_month, start_date, end_date,
                    created_at, updated_at)
             VALUES (?1, ?2, 'Salário', ?3, 'Mercado Exemplo', NULL, ?4, ?5, 1, ?6, ?7, ?8, ?9, ?9)",
            params![id, m, j.kind, j.gross, j.variable, j.vacation, j.start, j.end, now_utc()],
        )?;
        Ok(id)
    })
}

fn slip(t: &mut TestDb, source: &str, month: &str, kind: &str, gross: i64, fgts: Option<i64>) {
    write(&mut t.db, |tx| {
        tx.execute(
            "INSERT INTO payslip (id, source_id, reference_month, kind, gross, net, fgts,
                                  created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, ?7)",
            params![new_id(), source, month, kind, gross, fgts, now_utc()],
        )?;
        Ok(())
    })
}

fn fgts_deposits(t: &mut TestDb, source: &str, deposits: &[(&str, i64)]) {
    write(&mut t.db, |tx| {
        let acc = account(tx, "FGTS Exemplo", "fgts", "BRL", 0, "2020-01-01");
        tx.execute(
            "INSERT INTO fgts_account (account_id, income_source_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?3)",
            params![acc, source, now_utc()],
        )?;
        for (comp, amount) in deposits {
            let txn = new_id();
            tx.execute(
                "INSERT INTO txn (id, account_id, date, amount, currency, kind, created_at,
                                  updated_at)
                 VALUES (?1, ?2, ?3, ?4, 'BRL', 'adjustment', ?5, ?5)",
                params![txn, acc, format!("{comp}-07"), amount, now_utc()],
            )?;
            tx.execute(
                "INSERT INTO fgts_entry (txn_id, account_id, kind, competence, created_at)
                 VALUES (?1, ?2, 'deposit', ?3, ?4)",
                params![txn, acc, comp, now_utc()],
            )?;
        }
        Ok(())
    })
}

fn profile(t: &mut TestDb, source: &str, p: EmployerProfile) {
    write(&mut t.db, |tx| {
        set(
            tx,
            &EmployerInput {
                source_id: source.into(),
                profile: p,
            },
        )
    })
}

/// The estimate of 2025 (whatever other fields `EstimateArgs` gains, with their defaults).
fn args_2025() -> EstimateArgs {
    serde_json::from_value(serde_json::json!({"year": 2025})).unwrap()
}

fn year(t: &TestDb, y: i32) -> employer::EmployerCharges {
    employer::estimate(t.db.conn(), &format!("{y}-01-01"), &format!("{y}-12-31"))
        .unwrap()
        .expect("employer block")
}

#[test]
fn the_registered_salary_gives_the_base_of_the_worked_example() {
    let mut t = new_db();
    let id = job(&mut t, Job::default());
    let e = year(&t, 2026);
    let j = &e.jobs[0];
    assert_eq!((j.base, j.base_thirteenth), (BASE, THIRTEENTH));
    assert_eq!(j.base_origin, "registered");
    assert_eq!(j.months, 12);
    assert_eq!(j.profile_state, "regime_missing");
    // Unknown employer: FGTS only, nothing paid to social security, the range in words.
    assert_eq!(e.public_total, AmountTriple::default());
    assert_eq!(e.worker_total, 533_333);
    assert_eq!(e.pending, 1);
    assert_eq!(j.range.map(|r| r.0), Some(0));
    profile(&mut t, &id, company(EmployerRegime::General, "commerce"));
    let e = year(&t, 2026);
    assert_eq!(e.public_total.probable, 1_853_333);
    assert_eq!(e.public_per_100.probable, 27.80);
    assert_eq!(e.worker_per_100, 8.0);
    assert_eq!(e.pending, 0);
    assert!(e.jobs[0].range.is_none());
    assert!(!e.sources.is_empty());
}

#[test]
fn the_base_prefers_the_fgts_statement_then_the_payslips_then_the_salary() {
    let mut t = new_db();
    let id = job(
        &mut t,
        Job {
            vacation: None,
            ..Job::default()
        },
    );
    // Payslips for January and February 2025: the FGTS printed wins over the gross; PLR and the
    // advance stay out.
    slip(&mut t, &id, "2025-01", "monthly", 600_000, Some(40_000));
    slip(&mut t, &id, "2025-02", "monthly", 520_000, None);
    slip(&mut t, &id, "2025-02", "advance", 200_000, None);
    slip(&mut t, &id, "2025-03", "plr", 900_000, None);
    // FGTS statement for January (beats the payslip) and March.
    fgts_deposits(&mut t, &id, &[("2025-01", 44_000), ("2025-03", 40_800)]);
    let j = year(&t, 2025).jobs.remove(0);
    assert_eq!(j.base_origin, "fgts_statement");
    assert!(j.partly_estimated);
    // January 550,000 (deposit ÷ 8%), February 520,000 (gross), March 510,000 (deposit), April to
    // December 500,000 each, the 13th 500,000.
    assert_eq!(j.base, 550_000 + 520_000 + 510_000 + 9 * 500_000 + 500_000);
    assert_eq!(j.months, 12);
    // Every month from the statement: the FGTS line carries the real deposits.
    let mut t = new_db();
    let id = job(
        &mut t,
        Job {
            gross: None,
            ..Job::default()
        },
    );
    fgts_deposits(&mut t, &id, &[("2025-05", 40_000), ("2025-06", 40_001)]);
    let j = year(&t, 2025).jobs.remove(0);
    let f = line(&j.lines, "fgts");
    assert!(!f.estimated);
    assert_eq!(f.amount.probable, 80_001);
    assert_eq!(j.base_origin, "fgts_statement");
    assert!(!j.partly_estimated);
}

#[test]
fn the_13th_is_counted_once() {
    let mut t = new_db();
    let id = job(
        &mut t,
        Job {
            gross: None,
            ..Job::default()
        },
    );
    slip(&mut t, &id, "2025-11", "thirteenth_1", 250_000, None);
    // The second installment carries the whole 13th, the first as a deduction.
    slip(&mut t, &id, "2025-12", "thirteenth_2", 500_000, None);
    let j = year(&t, 2025).jobs.remove(0);
    assert_eq!((j.base, j.base_thirteenth), (500_000, 500_000));
    // Two halves: both count.
    let mut t = new_db();
    let id = job(
        &mut t,
        Job {
            gross: None,
            ..Job::default()
        },
    );
    slip(&mut t, &id, "2025-11", "thirteenth_1", 250_000, None);
    slip(&mut t, &id, "2025-12", "thirteenth_2", 250_000, None);
    assert_eq!(year(&t, 2025).jobs[0].base_thirteenth, 500_000);
}

#[test]
fn a_job_that_starts_or_ends_inside_the_year() {
    let mut t = new_db();
    job(
        &mut t,
        Job {
            start: Some("2026-04-10"),
            vacation: None,
            ..Job::default()
        },
    );
    let j = year(&t, 2026).jobs.remove(0);
    // April to December, and 9/12 of the 13th.
    assert_eq!(j.months, 9);
    assert_eq!(j.base, 9 * 500_000 + 375_000);
    let mut t = new_db();
    job(
        &mut t,
        Job {
            end: Some("2026-03-20"),
            vacation: None,
            ..Job::default()
        },
    );
    let j = year(&t, 2026).jobs.remove(0);
    assert_eq!(j.months, 3);
    assert_eq!(j.base, 3 * 500_000);
    // A job that ended the year before stays out.
    let mut t = new_db();
    job(
        &mut t,
        Job {
            end: Some("2025-06-30"),
            ..Job::default()
        },
    );
    assert!(
        employer::estimate(t.db.conn(), "2026-01-01", "2026-12-31")
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_variable_salary_without_payslips_has_no_base() {
    let mut t = new_db();
    job(
        &mut t,
        Job {
            variable: true,
            ..Job::default()
        },
    );
    let e = year(&t, 2026);
    assert_eq!(e.jobs[0].base_origin, "none");
    assert_eq!(e.jobs[0].base, 0);
    assert!(
        e.notes.iter().any(|n| n.contains("holerite")),
        "{:?}",
        e.notes
    );
}

#[test]
fn only_clt_jobs_and_only_in_a_brazilian_vault() {
    let mut t = new_db();
    job(
        &mut t,
        Job {
            kind: "public_servant",
            ..Job::default()
        },
    );
    assert!(
        employer::estimate(t.db.conn(), "2026-01-01", "2026-12-31")
            .unwrap()
            .is_none()
    );
    let id = job(&mut t, Job::default());
    assert_eq!(year(&t, 2026).jobs.len(), 1);
    // Neither the profile nor the estimate exists outside Brazil.
    t.db.conn()
        .execute("UPDATE household SET country = 'PT'", [])
        .unwrap();
    assert!(
        employer::estimate(t.db.conn(), "2026-01-01", "2026-12-31")
            .unwrap()
            .is_none()
    );
    assert!(crate::income::employer::view(t.db.conn(), &id).is_err());
    let e = super::estimate(t.db.conn(), &args_2025()).unwrap();
    assert!(e.employer.is_none());
}

#[test]
fn the_profile_is_checked_before_it_is_saved() {
    let mut t = new_db();
    let id = job(&mut t, Job::default());
    let mut bad = |p: EmployerProfile| {
        crate::changes::record(
            t.db.conn_mut(),
            &crate::changes::Author::system("teste"),
            "x",
            |tx| {
                set(
                    tx,
                    &EmployerInput {
                        source_id: id.clone(),
                        profile: p,
                    },
                )
            },
        )
        .is_err()
    };
    assert!(bad(company(EmployerRegime::General, "spaceships")));
    assert!(bad(EmployerProfile {
        cnae: Some("1234567".into()),
        ..company(EmployerRegime::General, "commerce")
    }));
    assert!(bad(EmployerProfile {
        cnae: Some("47".into()),
        ..company(EmployerRegime::General, "commerce")
    }));
    assert!(bad(EmployerProfile {
        fap: Some(2.5),
        ..company(EmployerRegime::General, "commerce")
    }));
    // Size and sector only apply to a company; the CNAE is kept as 7 digits.
    profile(
        &mut t,
        &id,
        EmployerProfile {
            kind: Some(EmployerKind::Public),
            regime: Some(EmployerRegime::Simples),
            sector: Some("commerce".into()),
            cnae: Some("8411-6/00".into()),
            fap: Some(1.23456),
            ..Default::default()
        },
    );
    let v = crate::income::employer::view(t.db.conn(), &id).unwrap();
    assert_eq!(v.profile.regime, None);
    assert_eq!(v.profile.sector, None);
    assert_eq!(v.profile.cnae.as_deref(), Some("8411600"));
    assert_eq!(v.profile.fap, Some(1.2346));
    assert!(
        v.sectors
            .iter()
            .any(|s| s.key == "technology" && s.relief_possible)
    );
    // All "I don't know" again: the row goes away.
    profile(&mut t, &id, EmployerProfile::default());
    assert!(employer::profile_of(t.db.conn(), &id).unwrap().is_none());
    // Not for a job that is not CLT.
    let pj = job(
        &mut t,
        Job {
            kind: "pj",
            ..Job::default()
        },
    );
    assert!(crate::income::employer::view(t.db.conn(), &pj).is_err());
}

/// The promise of the plan: the employer block never changes what the family paid.
#[test]
fn the_estimate_of_taxes_paid_is_the_same_with_and_without_the_employer() {
    let mut t = new_db();
    let salary = fixture::cat(t.db.conn(), "Salário");
    let carlos = member(t.db.conn(), "Carlos");
    write(&mut t.db, |tx| {
        let acc = account(tx, "Conta Exemplo", "checking", "BRL", 0, "2024-01-01");
        for m in 1..=12 {
            tx.execute(
                "INSERT INTO txn (id, account_id, date, amount, currency, kind, category_id,
                                  member_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 420000, 'BRL', 'income', ?4, ?5, ?6, ?6)",
                params![
                    new_id(),
                    acc,
                    format!("2025-{m:02}-05"),
                    salary,
                    carlos,
                    now_utc()
                ],
            )?;
        }
        Ok(())
    });
    let before = super::estimate(t.db.conn(), &args_2025()).unwrap();
    assert!(before.employer.is_none());
    let id = job(&mut t, Job::default());
    let without = super::estimate(t.db.conn(), &args_2025()).unwrap();
    profile(
        &mut t,
        &id,
        EmployerProfile {
            payroll_relief: Some(true),
            ..company(EmployerRegime::General, "technology")
        },
    );
    let with = super::estimate(t.db.conn(), &args_2025()).unwrap();
    let e = with.employer.as_ref().expect("employer block");
    assert!(e.public_total.probable > 0 && e.worker_total > 0);
    // (A CLT job changes the family's filing, so the comparison is with the same jobs.)
    let other = &without;
    assert_eq!(with.totals, other.totals);
    assert_eq!(with.income_base, other.income_base);
    assert_eq!(
        serde_json::to_value(&with.parts).unwrap(),
        serde_json::to_value(&other.parts).unwrap()
    );
    assert_eq!(
        serde_json::to_value(with.work_days).unwrap(),
        serde_json::to_value(other.work_days).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&with.destination).unwrap(),
        serde_json::to_value(&other.destination).unwrap()
    );
    assert_eq!(
        serde_json::to_value(with.share_of_income).unwrap(),
        serde_json::to_value(other.share_of_income).unwrap()
    );
}
