use super::*;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn xirr_matches_excel_reference() {
    // Example from the Excel documentation (XIRR = 0.373362535).
    let flows = [
        Flow {
            date: d("2008-01-01"),
            amount: -10000.0,
        },
        Flow {
            date: d("2008-03-01"),
            amount: 2750.0,
        },
        Flow {
            date: d("2008-10-30"),
            amount: 4250.0,
        },
        Flow {
            date: d("2009-02-15"),
            amount: 3250.0,
        },
        Flow {
            date: d("2009-04-01"),
            amount: 2750.0,
        },
    ];
    let r = xirr(&flows).unwrap();
    assert!((r - 0.373362535).abs() < 1e-6, "{r}");
}

#[test]
fn xirr_simple_and_negative() {
    // 1000 → 1100 in exactly 365 days = 10% per year.
    let r = xirr(&[
        Flow {
            date: d("2025-01-01"),
            amount: -1000.0,
        },
        Flow {
            date: d("2026-01-01"),
            amount: 1100.0,
        },
    ])
    .unwrap();
    assert!((r - 0.10).abs() < 1e-9);
    let r = xirr(&[
        Flow {
            date: d("2025-01-01"),
            amount: -1000.0,
        },
        Flow {
            date: d("2026-01-01"),
            amount: 800.0,
        },
    ])
    .unwrap();
    assert!((r + 0.20).abs() < 1e-9);
    assert!(
        xirr(&[Flow {
            date: d("2025-01-01"),
            amount: -1000.0
        }])
        .is_none()
    );
    assert!(
        xirr(&[
            Flow {
                date: d("2025-01-01"),
                amount: 10.0
            },
            Flow {
                date: d("2025-02-01"),
                amount: 10.0
            }
        ])
        .is_none()
    );
}

#[test]
fn twr_neutralizes_flows() {
    // Starts with 1000, rises 10%; contribution of 1000; falls 10%.
    // TWR = 1.1 × 0.9 − 1 = −1%, regardless of the contribution.
    let days = [
        DayValue {
            date: d("2026-01-01"),
            value_end: 1000.0,
            net_flow: 1000.0,
        },
        DayValue {
            date: d("2026-01-02"),
            value_end: 1100.0,
            net_flow: 0.0,
        },
        DayValue {
            date: d("2026-01-03"),
            value_end: 1890.0,
            net_flow: 1000.0,
        },
    ];
    let r = twr(&days).unwrap();
    assert!((r - (1.1 * 0.9 - 1.0)).abs() < 1e-12, "{r}");
    assert!(twr(&[]).is_none());
}

#[test]
fn real_and_annualized() {
    assert!((real_return(0.10, 0.05) - 0.047619047).abs() < 1e-8);
    assert!((annualize(0.21, 730).unwrap() - 0.1).abs() < 1e-3);
    assert!(annualize(0.1, 0).is_none());
}
