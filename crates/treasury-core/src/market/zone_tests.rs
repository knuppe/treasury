use super::*;
use chrono::{DateTime, Utc};

fn utc(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

fn hours(zone: &str, at: &str) -> f64 {
    let z: Zone = zone.parse().unwrap();
    let off = utc(at).with_timezone(&z).offset().fix().local_minus_utc();
    f64::from(off) / 3600.0
}

/// One second before and at the instant of each 2026 change.
fn around(zone: &str, change: &str, before: f64, after: f64) {
    let t = utc(change);
    let z: Zone = zone.parse().unwrap();
    let off =
        |d: DateTime<Utc>| f64::from(d.with_timezone(&z).offset().fix().local_minus_utc()) / 3600.0;
    assert_eq!(
        off(t - Duration::seconds(1)),
        before,
        "{zone} before {change}"
    );
    assert_eq!(off(t), after, "{zone} at {change}");
}

#[test]
fn transitions_of_2026() {
    around("America/New_York", "2026-03-08T07:00:00Z", -5.0, -4.0);
    around("America/New_York", "2026-11-01T06:00:00Z", -4.0, -5.0);
    around("America/St_Johns", "2026-03-08T05:30:00Z", -3.5, -2.5);
    around("Europe/London", "2026-03-29T01:00:00Z", 0.0, 1.0);
    around("Europe/London", "2026-10-25T01:00:00Z", 1.0, 0.0);
    around("Europe/Helsinki", "2026-03-29T01:00:00Z", 2.0, 3.0);
    around("Atlantic/Azores", "2026-10-25T01:00:00Z", 0.0, -1.0);
    around("America/Santiago", "2026-04-05T03:00:00Z", -3.0, -4.0);
    around("America/Santiago", "2026-09-06T04:00:00Z", -4.0, -3.0);
    around("Australia/Sydney", "2026-04-04T16:00:00Z", 11.0, 10.0);
    around("Australia/Sydney", "2026-10-03T16:00:00Z", 10.0, 11.0);
    around("Australia/Adelaide", "2026-10-03T16:30:00Z", 9.5, 10.5);
    around("Pacific/Auckland", "2026-04-04T14:00:00Z", 13.0, 12.0);
    around("Pacific/Auckland", "2026-09-26T14:00:00Z", 12.0, 13.0);
    around("Asia/Jerusalem", "2026-03-27T00:00:00Z", 2.0, 3.0);
    around("Asia/Jerusalem", "2026-10-24T23:00:00Z", 3.0, 2.0);
    around("Africa/Cairo", "2026-04-23T22:00:00Z", 2.0, 3.0);
    around("Africa/Cairo", "2026-10-29T21:00:00Z", 3.0, 2.0);
    around("Asia/Beirut", "2026-03-28T22:00:00Z", 2.0, 3.0);
    around("Asia/Beirut", "2026-10-24T21:00:00Z", 3.0, 2.0);
}

#[test]
fn fixed_zones() {
    assert_eq!(hours("America/Sao_Paulo", "2026-01-15T12:00:00Z"), -3.0);
    assert_eq!(hours("America/Sao_Paulo", "2026-07-15T12:00:00Z"), -3.0);
    assert_eq!(hours("Asia/Kolkata", "2026-07-15T12:00:00Z"), 5.5);
    assert_eq!(hours("Asia/Kathmandu", "2026-07-15T12:00:00Z"), 5.75);
    assert_eq!(hours("UTC", "2026-07-15T12:00:00Z"), 0.0);
    assert!("Mars/Olympus".parse::<Zone>().is_err());
    assert!("america/sao_paulo".parse::<Zone>().is_err());
}

#[test]
fn local_times_that_skip_or_repeat() {
    let ny: Zone = "America/New_York".parse().unwrap();
    let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
    // 02:30 does not exist on the day the clock jumps.
    assert!(matches!(
        ny.from_local_datetime(&at("2026-03-08 02:30")),
        MappedLocalTime::None
    ));
    // 01:30 happens twice on the day the clock goes back; the first one is the summer one.
    let MappedLocalTime::Ambiguous(a, b) = ny.from_local_datetime(&at("2026-11-01 01:30")) else {
        panic!("repeated hour");
    };
    assert_eq!(a.with_timezone(&Utc), utc("2026-11-01T05:30:00Z"));
    assert_eq!(b.with_timezone(&Utc), utc("2026-11-01T06:30:00Z"));
    let open = ny
        .from_local_datetime(&at("2026-07-01 09:30"))
        .single()
        .unwrap();
    assert_eq!(open.with_timezone(&Utc), utc("2026-07-01T13:30:00Z"));
}

#[test]
fn names_are_unique() {
    let mut names: Vec<&str> = ZONES.iter().map(|z| z.name).collect();
    names.sort();
    let n = names.len();
    names.dedup();
    assert_eq!(n, names.len());
}
