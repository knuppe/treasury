use super::*;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}
fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}
fn acq(date: &str, qty: &str, cost: &str) -> Move {
    Move::Acq {
        date: d(date),
        qty: dec(qty),
        cost: dec(cost),
    }
}
fn sell(date: &str, qty: &str, id: usize) -> Move {
    Move::Disp {
        date: d(date),
        qty: dec(qty),
        id,
    }
}

#[test]
fn fifo_takes_the_oldest_lots_first() {
    let moves = vec![
        acq("2024-01-10", "100", "1000"),
        acq("2024-06-10", "100", "2000"),
        sell("2025-01-10", "150", 0),
        sell("2025-02-10", "50", 1),
    ];
    let m = match_lots(CostMethod::Fifo, &moves);
    // 100 from the first (1.000) + 50 from the second (1.000).
    assert_eq!(m[&0].cost, dec("2000"));
    assert_eq!(
        m[&0].out,
        vec![
            (d("2024-01-10"), dec("1000")),
            (d("2024-06-10"), dec("1000"))
        ]
    );
    assert_eq!(m[&1].cost, dec("1000"));
}

#[test]
fn fifo_follows_splits_and_capital_returns() {
    let moves = vec![
        acq("2024-01-10", "10", "1000"),
        // Split 1 for 2: 20 shares, same cost.
        Move::Scale {
            qty: dec("2"),
            cost: Decimal::ONE,
        },
        acq("2024-03-10", "10", "600"),
        // 10% amortization of the cost.
        Move::Scale {
            qty: Decimal::ONE,
            cost: dec("0.9"),
        },
        sell("2024-06-10", "25", 0),
    ];
    let m = match_lots(CostMethod::Fifo, &moves);
    // 20 shares from the first (900) + 5 from the second (270).
    assert_eq!(m[&0].cost, dec("1170"));
}

#[test]
fn uk_matches_same_day_then_thirty_days_then_the_pool() {
    let moves = vec![
        acq("2024-01-10", "100", "1000"), // pool: 10 per share
        acq("2024-02-01", "100", "3000"), // pool: 20 per share → average 20
        sell("2024-03-01", "50", 0),      // 10 same day, 30 from 30 days, 10 pool
        acq("2024-03-01", "10", "500"),   // same day: 50 per share
        acq("2024-03-15", "30", "1200"),  // 30 days: 40 per share
        acq("2024-05-01", "10", "100"),   // outside the 30 days: goes to the pool
        sell("2024-06-01", "20", 1),
    ];
    let m = match_lots(CostMethod::UkPool, &moves);
    // 500 + 1.200 + 10 pool shares at 20 = 200.
    assert_eq!(m[&0].cost, dec("1900"));
    // The 30-day purchase counts as being on the sale date.
    assert!(m[&0].out.contains(&(d("2024-03-01"), dec("1200"))));
    // Pool afterwards: 190 shares at 20 (3.800) + 10 at 10 (100) = 200 shares, 3.900 → 19,5.
    assert_eq!(m[&1].cost, dec("390"));
}

#[test]
fn average_is_left_to_the_portfolio() {
    let moves = vec![acq("2024-01-10", "1", "1"), sell("2024-02-10", "1", 0)];
    assert!(match_lots(CostMethod::Average, &moves).is_empty());
}
