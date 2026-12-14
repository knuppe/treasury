use super::*;

fn dates(date: &str, c: u32, d: u32) -> (String, String, String, String) {
    let s = statement_dates(parse_date(date).unwrap(), c, d);
    (
        s.reference_month,
        fmt_date(s.period_start),
        fmt_date(s.closing_date),
        fmt_date(s.due_date),
    )
}

#[test]
fn purchase_before_and_after_closing() {
    // Closes on the 3rd, due on the 10th (same month).
    assert_eq!(
        dates("2026-10-02", 3, 10),
        (
            "2026-10".into(),
            "2026-09-04".into(),
            "2026-10-03".into(),
            "2026-10-10".into()
        )
    );
    assert_eq!(dates("2026-10-03", 3, 10).0, "2026-10");
    assert_eq!(
        dates("2026-10-04", 3, 10),
        (
            "2026-11".into(),
            "2026-10-04".into(),
            "2026-11-03".into(),
            "2026-11-10".into()
        )
    );
    // Closes on the 25th, due on the 5th (next month).
    assert_eq!(
        dates("2026-10-20", 25, 5),
        (
            "2026-11".into(),
            "2026-09-26".into(),
            "2026-10-25".into(),
            "2026-11-05".into()
        )
    );
    assert_eq!(dates("2026-12-26", 25, 5).0, "2027-02");
}

#[test]
fn short_months_clamp() {
    // Closes on the 31st: in February it closes on the 28th.
    assert_eq!(
        dates("2026-02-28", 31, 10),
        (
            "2026-03".into(),
            "2026-02-01".into(),
            "2026-02-28".into(),
            "2026-03-10".into()
        )
    );
    assert_eq!(dates("2026-03-01", 31, 10).2, "2026-03-31");
}
