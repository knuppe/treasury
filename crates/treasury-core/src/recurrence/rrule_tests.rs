use super::*;
use crate::time::{fmt_date, parse_date};

fn d(s: &str) -> NaiveDate {
    parse_date(s).unwrap()
}

fn spec(s: &str) -> RuleSpec {
    parse(s).unwrap()
}

fn dates(v: Vec<NaiveDate>) -> Vec<String> {
    v.into_iter().map(fmt_date).collect()
}

#[test]
fn parses_and_serializes_roundtrip() {
    let s = spec("FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=5");
    assert_eq!(s.freq, Freq::Monthly);
    assert_eq!(s.by_month_day, Some(5));
    assert_eq!(to_rrule(&s), "FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=5");
    let w = spec("rrule:freq=weekly;interval=2;byday=MO,fr;count=10");
    assert_eq!(w.by_day, Some(vec!["MO".into(), "FR".into()]));
    assert_eq!(to_rrule(&w), "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR;COUNT=10");
    assert_eq!(parse(&to_rrule(&w)).unwrap(), w);
    let y = spec("FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=10");
    assert_eq!(
        to_rrule(&y),
        "FREQ=YEARLY;INTERVAL=1;BYMONTH=3;BYMONTHDAY=10"
    );
    // Without an explicit INTERVAL, the canonical form includes INTERVAL=1.
    assert_eq!(to_rrule(&spec("FREQ=DAILY")), "FREQ=DAILY;INTERVAL=1");
}

#[test]
fn rejects_unsupported_parts() {
    for bad in [
        "",
        "INTERVAL=2",
        "FREQ=HOURLY",
        "FREQ=MONTHLY;BYDAY=1MO",
        "FREQ=WEEKLY;BYDAY=-1FR",
        "FREQ=WEEKLY;BYDAY=XX",
        "FREQ=MONTHLY;UNTIL=20261231",
        "FREQ=MONTHLY;BYMONTHDAY=32",
        "FREQ=MONTHLY;BYMONTHDAY=0",
        "FREQ=MONTHLY;BYMONTHDAY=5,20",
        "FREQ=WEEKLY;BYMONTHDAY=5",
        "FREQ=MONTHLY;BYMONTH=3",
        "FREQ=MONTHLY;BYDAY=MO",
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=DAILY;COUNT=0",
        "FREQ=DAILY;INTERVAL=x",
    ] {
        assert!(parse(bad).is_err(), "should reject {bad:?}");
    }
}

#[test]
fn monthly_day_31_becomes_last_day() {
    let s = spec("FREQ=MONTHLY;BYMONTHDAY=31");
    let v = next_n(&s, d("2026-01-31"), None, d("2026-01-01"), 5).unwrap();
    assert_eq!(
        dates(v),
        vec![
            "2026-01-31",
            "2026-02-28",
            "2026-03-31",
            "2026-04-30",
            "2026-05-31"
        ]
    );
    // Leap year.
    let v = next_n(&s, d("2028-02-01"), None, d("2028-02-01"), 1).unwrap();
    assert_eq!(dates(v), vec!["2028-02-29"]);
    // Implicit day from the start date.
    let implicit = spec("FREQ=MONTHLY");
    let v = next_n(&implicit, d("2026-01-30"), None, d("2026-01-01"), 2).unwrap();
    assert_eq!(dates(v), vec!["2026-01-30", "2026-02-28"]);
}

#[test]
fn monthly_start_after_day_skips_to_next_month_and_interval() {
    let s = spec("FREQ=MONTHLY;INTERVAL=2;BYMONTHDAY=5");
    let v = next_n(&s, d("2026-01-10"), None, d("2026-01-01"), 3).unwrap();
    assert_eq!(dates(v), vec!["2026-03-05", "2026-05-05", "2026-07-05"]);
}

#[test]
fn weekly_daily_yearly_count_and_end() {
    let w = spec("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH");
    // 2026-10-14 is a Wednesday.
    let v = next_n(&w, d("2026-10-14"), None, d("2026-10-14"), 4).unwrap();
    assert_eq!(
        dates(v),
        vec!["2026-10-15", "2026-10-26", "2026-10-29", "2026-11-09"]
    );
    let implicit = spec("FREQ=WEEKLY");
    let v = next_n(&implicit, d("2026-10-14"), None, d("2026-10-14"), 2).unwrap();
    assert_eq!(dates(v), vec!["2026-10-14", "2026-10-21"]);

    let weekdays = spec("FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR;COUNT=4");
    let v = next_n(&weekdays, d("2026-10-16"), None, d("2026-10-01"), 10).unwrap();
    assert_eq!(
        dates(v),
        vec!["2026-10-16", "2026-10-19", "2026-10-20", "2026-10-21"]
    );

    let y = spec("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29");
    let v = next_n(&y, d("2027-01-01"), None, d("2027-01-01"), 2).unwrap();
    assert_eq!(dates(v), vec!["2027-02-28", "2028-02-29"]);

    // COUNT counts from the start, even with a later window.
    let c = spec("FREQ=MONTHLY;BYMONTHDAY=1;COUNT=3");
    let v =
        occurrences_between(&c, d("2026-01-01"), None, d("2026-02-15"), d("2027-01-01")).unwrap();
    assert_eq!(dates(v), vec!["2026-03-01"]);
    // End date inclusive.
    let m = spec("FREQ=MONTHLY;BYMONTHDAY=5");
    let v = occurrences_between(
        &m,
        d("2026-01-05"),
        Some(d("2026-03-05")),
        d("2026-01-01"),
        d("2027-01-01"),
    )
    .unwrap();
    assert_eq!(dates(v), vec!["2026-01-05", "2026-02-05", "2026-03-05"]);
}

#[test]
fn human_descriptions_in_portuguese() {
    assert_eq!(
        human(&spec("FREQ=MONTHLY;BYMONTHDAY=5")),
        "todo mês no dia 5"
    );
    assert_eq!(
        human(&spec("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO")),
        "a cada 2 semanas às segundas"
    );
    assert_eq!(
        human(&spec("FREQ=WEEKLY;BYDAY=MO,WE,FR")),
        "toda semana às segundas, quartas e sextas"
    );
    assert_eq!(
        human(&spec("FREQ=WEEKLY;BYDAY=SA,SU")),
        "toda semana aos sábados e domingos"
    );
    assert_eq!(
        human(&spec("FREQ=WEEKLY;BYDAY=FR,SA")),
        "toda semana às sextas e aos sábados"
    );
    assert_eq!(
        human(&spec("FREQ=MONTHLY;BYMONTHDAY=31")),
        "todo mês no último dia"
    );
    assert_eq!(
        human(&spec("FREQ=MONTHLY;INTERVAL=3;BYMONTHDAY=10;COUNT=4")),
        "a cada 3 meses no dia 10, 4 vezes"
    );
    assert_eq!(
        human(&spec("FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=1")),
        "todo ano em 1º de março"
    );
    assert_eq!(
        human(&spec("FREQ=YEARLY;INTERVAL=2;BYMONTH=12;BYMONTHDAY=25")),
        "a cada 2 anos em 25 de dezembro"
    );
    assert_eq!(human(&spec("FREQ=DAILY")), "todo dia");
    assert_eq!(human(&spec("FREQ=DAILY;INTERVAL=3")), "a cada 3 dias");
    assert_eq!(
        human(&spec("FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR")),
        "todo dia útil (segunda a sexta)"
    );
}

#[test]
fn monthly_equivalents() {
    assert_eq!(monthly_equivalent(&spec("FREQ=MONTHLY"), -150000), -150000);
    assert_eq!(
        monthly_equivalent(&spec("FREQ=MONTHLY;INTERVAL=2"), -10001),
        -5001
    );
    // Weekly: 100.00 × 52 ÷ 12 = 433.33
    assert_eq!(
        monthly_equivalent(&spec("FREQ=WEEKLY;BYDAY=MO"), 10000),
        43333
    );
    // Twice a week every 2 weeks: 100 × 2 × 52 ÷ 24 = 433.33
    assert_eq!(
        monthly_equivalent(&spec("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH"), 10000),
        43333
    );
    // Annual: 1,200.00 ÷ 12
    assert_eq!(monthly_equivalent(&spec("FREQ=YEARLY"), -120000), -10000);
    // Daily: 10.00 × 365 ÷ 12 = 304.17
    assert_eq!(monthly_equivalent(&spec("FREQ=DAILY"), 1000), 30417);
}

/// The description comes out in the installation language (day gender is Portuguese-only).
#[test]
fn human_descriptions_follow_the_language() {
    use crate::i18n::{Locale, set_current};
    set_current(Locale::En);
    assert_eq!(
        human(&spec("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO")),
        "every 2 weeks on Mondays"
    );
    assert_eq!(
        human(&spec("FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=1")),
        "every year on March 1"
    );
    assert_eq!(
        human(&spec("FREQ=MONTHLY;INTERVAL=3;BYMONTHDAY=10;COUNT=4")),
        "every 3 months on day 10, 4 times"
    );
    assert_eq!(
        human(&spec("FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR")),
        "every weekday (Monday to Friday)"
    );
    set_current(Locale::Es);
    assert_eq!(
        human(&spec("FREQ=WEEKLY;BYDAY=FR,SA")),
        "todas las semanas los viernes y los sábados"
    );
    assert!(
        parse("FREQ=HOURLY")
            .unwrap_err()
            .message()
            .starts_with("frecuencia no compatible")
    );
    set_current(Locale::PtBr);
    assert_eq!(
        human(&spec("FREQ=WEEKLY;BYDAY=FR,SA")),
        "toda semana às sextas e aos sábados"
    );
}
