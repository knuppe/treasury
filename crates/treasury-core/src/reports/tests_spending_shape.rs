//! Fixed, variable, can be cut (`reports.spending_shape`) over the reference scenario (see
//! `fixture`), plus a recurring rent, a recurring club, a detected subscription on the card, a
//! private pension booked as an expense (Future group), a contribution and a paid contract
//! installment.

use chrono::NaiveDate;
use rusqlite::params;

use super::fixture::{
    Reference, TestDb, cat, expense, fx_rate, new_db, seed_reference, transfer, write,
};
use super::member::MemberScope;
use super::spending_shape::{SpendingShape, SpendingShapeArgs, spending_shape};
use crate::budget::Basis;
use crate::ids::new_id;
use crate::time::now_utc;
use crate::transactions::{SplitInput, TxnKind, TxnStatus, replace_splits};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 21).unwrap()
}

fn shape(t: &TestDb, month: &str, basis: Basis, member: Option<&str>) -> SpendingShape {
    spending_shape(
        t.db.conn(),
        &SpendingShapeArgs {
            month: Some(month.into()),
            basis: Some(basis),
            member_id: member.map(str::to_string),
        },
        today(),
    )
    .unwrap()
}

/// The month's expenses as the dashboard reports them.
fn dashboard_expense(t: &TestDb, month: &str, basis: Basis, member: Option<&str>) -> i64 {
    let scope = member.map(|m| MemberScope::load(t.db.conn(), m).unwrap());
    super::dashboard_scoped(t.db.conn(), Some(month), Some(basis), scope.as_ref())
        .unwrap()
        .flow
        .expense
}

fn assert_partition(s: &SpendingShape, expected: i64) {
    assert_eq!(s.fixed + s.variable + s.can_cut, s.expense, "{s:?}");
    assert_eq!(s.expense, expected, "{s:?}");
    assert!(s.fixed_can_cut <= s.fixed, "{s:?}");
}

fn recurrence(tx: &rusqlite::Transaction<'_>, account: &str, description: &str) -> String {
    let id = new_id();
    tx.execute(
        "INSERT INTO recurrence (id, description, account_id, amount, currency, kind, rrule,
                                 start_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, -100, 'BRL', 'expense', 'FREQ=MONTHLY;BYMONTHDAY=3', '2026-01-03',
                 ?4, ?4)",
        params![id, description, account, now_utc()],
    )
    .unwrap();
    id
}

fn scenario() -> (TestDb, Reference) {
    let mut t = new_db();
    let r = seed_reference(&mut t.db);
    write(&mut t.db, |tx| {
        let c = |p: &str| cat(tx, p);
        // October rent tied to a recurrence: fixed, essential.
        let rent = recurrence(tx, &r.checking, "Aluguel");
        tx.execute(
            "UPDATE txn SET recurrence_id = ?1 WHERE description = 'Aluguel outubro'",
            [&rent],
        )?;
        // A recurring club in a non-essential category: fixed, "of which can be cut".
        let club = recurrence(tx, &r.checking, "Clube do Livro Tamarindo");
        let id = expense(
            tx,
            &r.checking,
            "2026-10-03",
            -4_500,
            Some(&c("Assinaturas › Software e apps")),
            Some(&r.carlos),
            "Clube do Livro Tamarindo",
        );
        tx.execute(
            "UPDATE txn SET recurrence_id = ?1 WHERE id = ?2",
            params![club, id],
        )?;
        // A subscription with no recurrence, found by the detection (monthly on the card).
        for date in ["2026-08-12", "2026-09-12", "2026-10-12"] {
            expense(
                tx,
                &r.card,
                date,
                -3_990,
                Some(&c("Assinaturas › Streaming")),
                Some(&r.ana),
                "Cineclube Aurora",
            );
        }
        // Future group used on an expense: in the month flow, variable (not recurring).
        expense(
            tx,
            &r.checking,
            "2026-10-15",
            -20_000,
            Some(&c("Poupança e investimentos › Previdência privada")),
            Some(&r.carlos),
            "Previdência Quaresmeira",
        );
        // A contribution is not an expense in the month flow: it stays out.
        let broker = super::fixture::account(tx, "Corretora", "brokerage", "BRL", 0, "2026-01-01");
        transfer(
            tx,
            &r.checking,
            &broker,
            "2026-10-07",
            50_000,
            TxnKind::Investment,
            TxnStatus::Cleared,
        );
        // A paid contract installment, booked in a non-essential category: fixed, debt.
        let paid = expense(
            tx,
            &r.checking,
            "2026-10-09",
            -30_000,
            Some(&c("Outras despesas")),
            Some(&r.carlos),
            "Parcela consignado Ipê",
        );
        let loan = new_id();
        tx.execute(
            "INSERT INTO loan (id, name, principal, annual_rate, system, contract_date,
                               first_due_date, term_months, created_at, updated_at)
             VALUES (?1, 'Consignado Ipê', 1000000, '10', 'price', '2026-01-01', '2026-02-09',
                     36, ?2, ?2)",
            params![loan, now_utc()],
        )?;
        tx.execute(
            "INSERT INTO loan_installment (id, loan_id, number, due_date, amortization, interest,
                                           total, balance_after, status, paid_date, paid_amount,
                                           txn_id, created_at, updated_at)
             VALUES (?1, ?2, 9, '2026-10-09', 25000, 5000, 30000, 800000, 'paid', '2026-10-09',
                     30000, ?3, ?4, ?4)",
            params![new_id(), loan, paid, now_utc()],
        )?;
        Ok(())
    });
    (t, r)
}

#[test]
fn the_three_parts_add_up_to_the_dashboard_expense() {
    let (t, _) = scenario();
    let s = shape(&t, "2026-10", Basis::Accrual, None);
    // Reference October (4,810.00) + club 45 + subscription 39.90 + pension 200 + installment
    // 300; the contribution stays out.
    assert_partition(&s, dashboard_expense(&t, "2026-10", Basis::Accrual, None));
    assert_eq!(s.expense, 539_490);
    // Rent 3,000 + club 45 + subscription 39.90 + installment 300.
    assert_eq!(s.fixed, 338_490);
    // Club and subscription; the installment is debt even in a non-essential category.
    assert_eq!(s.fixed_can_cut, 8_490);
    // Energy 250 + groceries (split part) 450 + uncategorized 40 + pension 200.
    assert_eq!(s.variable, 94_000);
    // Pet food (split part) 150 + outings 250 (USD) + restaurants 170 (with the refund) + trip
    // 500 (card purchase); JPY without a rate stays out, as in the month flow.
    assert_eq!(s.can_cut, 107_000);
    assert_eq!(s.missing_fx, ["JPY"]);
    let conn = t.db.conn();
    let mut cut = s.can_cut_category_ids.clone();
    cut.sort();
    let mut expected = vec![
        cat(conn, "Pets › Ração"),
        cat(conn, "Lazer › Passeios"),
        cat(conn, "Alimentação › Restaurantes"),
        cat(conn, "Lazer › Viagens"),
    ];
    expected.sort();
    assert_eq!(cut, expected);
    // Current month, family: what is still due (the planned internet bill), beside the total.
    assert_eq!(s.still_to_come, Some(10_000));
    assert_eq!(s.currency, "BRL");
    assert_eq!(s.basis, Basis::Accrual);
}

#[test]
fn cash_basis_follows_the_card_due_date() {
    let (t, _) = scenario();
    let s = shape(&t, "2026-10", Basis::Cash, None);
    assert_partition(&s, dashboard_expense(&t, "2026-10", Basis::Cash, None));
    // The September subscription charge is due on Oct 5; October's moves to November.
    assert_eq!(s.fixed_can_cut, 4_500 + 3_990);
    // The trip leaves for November; the old streaming purchase (one charge only) comes in.
    assert_eq!(s.can_cut, 107_000 - 50_000 + 8_000);
    let nov = shape(&t, "2026-11", Basis::Cash, None);
    assert_partition(&nov, dashboard_expense(&t, "2026-11", Basis::Cash, None));
    assert_eq!(nov.fixed_can_cut, 3_990);
    // Not the current month: nothing "still to come".
    assert_eq!(nov.still_to_come, None);
}

#[test]
fn a_members_view_uses_the_same_slice_as_the_dashboard() {
    let (t, r) = scenario();
    let s = shape(&t, "2026-10", Basis::Accrual, Some(&r.ana));
    assert_partition(
        &s,
        dashboard_expense(&t, "2026-10", Basis::Accrual, Some(&r.ana)),
    );
    // Ana: the subscription, pet food (her split part) and restaurants.
    assert_eq!((s.fixed, s.fixed_can_cut), (3_990, 3_990));
    assert_eq!(s.can_cut, 15_000 + 17_000);
    assert_eq!(s.variable, 0);
    // The bills still due are the family's.
    assert_eq!(s.still_to_come, None);
    let carlos = shape(&t, "2026-10", Basis::Accrual, Some(&r.carlos));
    assert_partition(
        &carlos,
        dashboard_expense(&t, "2026-10", Basis::Accrual, Some(&r.carlos)),
    );
}

#[test]
fn an_empty_month_is_all_zeros() {
    let (t, _) = scenario();
    let s = shape(&t, "2026-03", Basis::Accrual, None);
    assert_partition(&s, dashboard_expense(&t, "2026-03", Basis::Accrual, None));
    assert_eq!(
        (s.expense, s.fixed, s.fixed_can_cut, s.variable, s.can_cut),
        (0, 0, 0, 0, 0)
    );
    assert!(s.can_cut_category_ids.is_empty());
    assert_eq!(s.still_to_come, None);
}

#[test]
fn a_split_in_another_currency_keeps_the_whole_conversion() {
    let (mut t, r) = scenario();
    write(&mut t.db, |tx| {
        // Three parts of one cent: each converts to 5 cents, the whole to 16.
        fx_rate(tx, "USD", "BRL", "2026-10-25", "5.3333");
        let id = expense(tx, &r.usd, "2026-10-26", -3, None, None, "Feira em Boston");
        let part = |category: Option<String>| SplitInput {
            category_id: category,
            member_id: None,
            amount: -1,
            notes: None,
        };
        replace_splits(
            tx,
            &id,
            -3,
            &[
                part(Some(cat(tx, "Lazer › Passeios"))),
                part(Some(cat(tx, "Moradia › Energia"))),
                part(None),
            ],
        )
    });
    let s = shape(&t, "2026-10", Basis::Accrual, None);
    assert_partition(&s, dashboard_expense(&t, "2026-10", Basis::Accrual, None));
    assert_eq!(s.expense, 539_490 + 16);
}
