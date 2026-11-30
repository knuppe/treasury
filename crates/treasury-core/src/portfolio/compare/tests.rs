use super::*;

fn fixed(cdi: f64) -> RateAssumptions {
    let a = |v: f64| RateAssumption {
        value: v,
        source: "user".into(),
        date: None,
    };
    RateAssumptions {
        cdi: a(cdi),
        selic: a(cdi + 0.001),
        ipca: a(0.045),
        tr: a(0.0),
    }
}

fn offer(kind: FixedIncomeKind, index: OfferIndex, rate: f64, months: u32) -> FixedIncomeOffer {
    FixedIncomeOffer {
        label: None,
        kind,
        index,
        rate,
        end: None,
        months: Some(months),
        ir_exempt: None,
        custody: None,
    }
}

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

#[test]
fn cdb_pays_regressive_ir_and_lci_is_exempt() {
    let a = fixed(0.14);
    let start = d("2026-11-03");
    let cdb = evaluate(
        &offer(FixedIncomeKind::Cdb, OfferIndex::CdiPct, 100.0, 24),
        1_000_000,
        start,
        &a,
    )
    .unwrap();
    assert_eq!(cdb.ir_rate, 0.15, "more than 720 days");
    assert_eq!(cdb.iof, 0);
    assert!(cdb.ir > 0);
    assert_eq!(cdb.net, cdb.gross - cdb.ir);
    assert_eq!(cdb.fgc, Some(true));
    let lci = evaluate(
        &offer(FixedIncomeKind::Lci, OfferIndex::CdiPct, 90.0, 24),
        1_000_000,
        start,
        &a,
    )
    .unwrap();
    assert!(lci.ir_exempt);
    assert_eq!(lci.ir, 0);
    assert_eq!(lci.net, lci.gross);
    // Equivalence: a CDB must pay more than 90% ÷ (1 − 15%) (not linear), but above
    // 100% of the CDI, and the CDB at that rate gives the same net as the LCI.
    let eq = lci.taxable_equivalent_pct_cdi.unwrap();
    assert!(eq > 100.0 && eq < 106.0, "{eq}");
    let du = lci.business_days;
    let days = lci.calendar_days;
    let back = net_at_pct_cdi(eq, false, 1_000_000, du, days, &a);
    assert!((back - lci.net).abs() < 200, "{back} × {}", lci.net);
    // And the CDB at 100% is worth an exempt one at less than 90% of the CDI.
    let ex = cdb.exempt_equivalent_pct_cdi.unwrap();
    assert!(ex > 80.0 && ex < 90.0, "{ex}");
    assert!((cdb.taxable_equivalent_pct_cdi.unwrap() - 100.0).abs() < 0.2);
}

#[test]
fn short_redemption_pays_iof() {
    let a = fixed(0.14);
    let mut o = offer(FixedIncomeKind::Cdb, OfferIndex::CdiPct, 100.0, 1);
    o.months = None;
    o.end = Some("2026-11-13".into());
    let r = evaluate(&o, 1_000_000, d("2026-11-03"), &a).unwrap();
    assert_eq!(r.calendar_days, 10);
    assert!(r.iof > 0);
    assert_eq!(r.ir_rate, 0.225);
    assert_eq!(r.notes.len(), 1);
}

#[test]
fn treasury_pays_custody_and_selic_has_the_exemption() {
    let a = fixed(0.14);
    let start = d("2026-11-03");
    let small = evaluate(
        &offer(
            FixedIncomeKind::TesouroSelic,
            OfferIndex::SelicPlus,
            0.0,
            12,
        ),
        500_000,
        start,
        &a,
    )
    .unwrap();
    assert_eq!(small.custody, 0, "up to R$ 10 thousand in Tesouro Selic");
    let pre = evaluate(
        &offer(
            FixedIncomeKind::TesouroPrefixado,
            OfferIndex::Prefixed,
            13.0,
            12,
        ),
        1_000_000,
        start,
        &a,
    )
    .unwrap();
    // 0.20% per year on the average value (~R$ 10,650) for one year ≈ R$ 21.
    assert!((2_000..2_300).contains(&pre.custody), "{}", pre.custody);
    assert_eq!(pre.fgc, Some(false));
    assert_eq!(pre.net, pre.gross - pre.ir - pre.custody);
}

#[test]
fn savings_follows_the_selic_rule_on_anniversaries() {
    let mut a = fixed(0.14);
    assert!((savings_monthly(0.15, 0.0) - 0.005).abs() < 1e-12);
    let low = savings_monthly(0.08, 0.0);
    assert!((low - 0.7 * (1.08f64.powf(1.0 / 12.0) - 1.0)).abs() < 1e-12);
    a.tr.value = 0.001;
    let mut o = offer(FixedIncomeKind::Poupanca, OfferIndex::Savings, 0.0, 12);
    let r = evaluate(&o, 1_000_000, d("2026-01-10"), &a).unwrap();
    assert_eq!(r.gross, cents(1_000_000.0 * 1.006f64.powi(12)));
    assert!(r.ir_exempt && r.ir == 0);
    // Redemption one day before the 12th anniversary: only 11 months.
    o.months = None;
    o.end = Some("2027-01-09".into());
    let r = evaluate(&o, 1_000_000, d("2026-01-10"), &a).unwrap();
    assert_eq!(r.gross, cents(1_000_000.0 * 1.006f64.powi(11)));
    assert_eq!(r.notes.len(), 1);
}

#[test]
fn rejects_bad_input() {
    let a = fixed(0.14);
    let mut o = offer(FixedIncomeKind::Cdb, OfferIndex::CdiPct, 100.0, 0);
    assert!(evaluate(&o, 1_000_000, d("2026-11-03"), &a).is_err());
    o.months = None;
    o.end = Some("2026-11-01".into());
    assert!(evaluate(&o, 1_000_000, d("2026-11-03"), &a).is_err());
}

#[test]
fn sale_marks_to_market_and_finds_the_breakeven() {
    let dir = tempfile::tempdir().unwrap();
    let db =
        crate::storage::Db::create(&dir.path().join("t.db"), "s", crate::vault::KDF_TEST).unwrap();
    let conn = db.conn();
    // Fixed-rate at 12% bought in Jan 2026 until Jan 2030; sale in Jan 2028 with the market at
    // 10%: interest fell, the price rises above the curve.
    let args = FixedIncomeSaleArgs {
        amount: 1_000_000,
        start: "2026-01-05".into(),
        maturity: "2030-01-02".into(),
        sale_date: Some("2028-01-05".into()),
        index: SaleIndex::Prefixed,
        contracted_rate: 12.0,
        market_rate: 10.0,
        ir_exempt: None,
        ipca: None,
    };
    let s = simulate_sale(conn, &args).unwrap();
    assert!(s.mark_to_market > 0, "{s:?}");
    assert!(s.market_value > s.curve_value);
    assert_eq!(s.sale.net, s.sale.gross - s.sale.ir);
    assert_eq!(
        s.hold.gross,
        cents(
            1_000_000.0
                * 1.12f64.powf(
                    s.business_days_elapsed as f64 / 252.0
                        + s.business_days_remaining as f64 / 252.0
                )
        )
    );
    // With the market at 10%, reinvesting at 10% comes close to breaking even (the IR restarts
    // from zero, the
    // breakeven rate comes out a little above the market rate).
    let be = s.breakeven_rate.unwrap();
    assert!(be > 10.0 && be < 10.6, "{be}");
    // Market equal to the contracted one: price = curve.
    let same = simulate_sale(
        conn,
        &FixedIncomeSaleArgs {
            market_rate: 12.0,
            ..args.clone()
        },
    )
    .unwrap();
    assert!(same.mark_to_market.abs() <= 1);
    // Market above: loses on the sale.
    let up = simulate_sale(
        conn,
        &FixedIncomeSaleArgs {
            market_rate: 14.0,
            ..args.clone()
        },
    )
    .unwrap();
    assert!(up.mark_to_market < 0);
    // Dates out of order.
    let bad = FixedIncomeSaleArgs {
        sale_date: Some("2030-06-01".into()),
        ..args
    };
    assert!(simulate_sale(conn, &bad).is_err());
}
