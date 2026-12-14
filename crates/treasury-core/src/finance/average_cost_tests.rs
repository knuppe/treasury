use super::*;
use rust_decimal_macros::dec;

#[test]
fn average_price_with_fees_and_partial_sale() {
    let mut p = Position::default();
    p.apply(&PositionEvent::Buy {
        qty: dec!(100),
        price: dec!(10),
        fees: dec!(5),
    })
    .unwrap();
    p.apply(&PositionEvent::Buy {
        qty: dec!(100),
        price: dec!(12),
        fees: dec!(5),
    })
    .unwrap();
    assert_eq!(p.avg_price().unwrap(), dec!(11.05)); // (1005 + 1205) / 200
    let r = p
        .apply(&PositionEvent::Sell {
            qty: dec!(50),
            price: dec!(15),
            fees: dec!(2),
        })
        .unwrap();
    assert_eq!(r, dec!(195.50)); // 750 − 2 − 552,50
    assert_eq!(
        p.avg_price().unwrap(),
        dec!(11.05),
        "a sale does not change the average"
    );
    assert_eq!(p.qty, dec!(150));
}

#[test]
fn split_keeps_cost_and_invariant() {
    let mut p = Position::default();
    p.apply(&PositionEvent::Buy {
        qty: dec!(10),
        price: dec!(30),
        fees: dec!(0),
    })
    .unwrap();
    let cost = p.cost;
    p.apply(&PositionEvent::Split { factor: dec!(3) }).unwrap();
    assert_eq!(p.qty, dec!(30));
    assert_eq!(p.cost, cost);
    assert_eq!(p.avg_price().unwrap(), dec!(10));
    p.apply(&PositionEvent::Split { factor: dec!(0.1) })
        .unwrap(); // reverse split 10:1
    assert_eq!(p.qty, dec!(3));
    assert_eq!(p.avg_price().unwrap(), dec!(100));
}

#[test]
fn bonus_and_full_sale_and_errors() {
    let mut p = Position::default();
    p.apply(&PositionEvent::Buy {
        qty: dec!(100),
        price: dec!(20),
        fees: dec!(0),
    })
    .unwrap();
    p.apply(&PositionEvent::Bonus {
        qty: dec!(10),
        unit_cost: dec!(5),
    })
    .unwrap();
    assert_eq!(p.cost, dec!(2050));
    assert!(
        p.apply(&PositionEvent::Sell {
            qty: dec!(111),
            price: dec!(1),
            fees: dec!(0)
        })
        .is_err()
    );
    let r = p
        .apply(&PositionEvent::Sell {
            qty: dec!(110),
            price: dec!(25),
            fees: dec!(0),
        })
        .unwrap();
    assert_eq!(r, dec!(700));
    assert_eq!(p.cost, dec!(0));
    assert!(p.avg_price().is_none());
    assert!(
        p.apply(&PositionEvent::Buy {
            qty: dec!(0),
            price: dec!(1),
            fees: dec!(0)
        })
        .is_err()
    );
}
