use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

fn utc(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

fn db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    (dir, db)
}

#[test]
fn catalog_is_seeded_and_valid() {
    let (_d, db) = db();
    let all = list(db.conn()).unwrap();
    assert!(all.len() >= 40, "{}", all.len());
    assert_eq!(all[0].code, "B3", "Brazil first");
    for e in &all {
        tz(e).unwrap_or_else(|_| panic!("time zone of {}", e.code));
        assert!(
            hhmm(&e.open_time).unwrap() < hhmm(&e.close_time).unwrap(),
            "{}",
            e.code
        );
        assert!(e.builtin);
    }
    let suffixes: Vec<&str> = all
        .iter()
        .map(|e| e.yahoo_suffix.as_str())
        .filter(|s| !s.is_empty())
        .collect();
    let mut dedup = suffixes.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(suffixes.len(), dedup.len(), "unique Yahoo suffixes");
    for (sym, ex) in [
        ("PETR4.SA", "B3"),
        ("VOD.L", "LSE"),
        ("SAP.DE", "XETRA"),
        ("MC.PA", "EPA"),
        ("ASML.AS", "AMS"),
        ("EDP.LS", "ELI"),
        ("SAN.MC", "BME"),
        ("ENI.MI", "MIL"),
        ("NESN.SW", "SIX"),
        ("SHOP.TO", "TSX"),
        ("ABC.V", "TSXV"),
        ("BHP.AX", "ASX"),
        ("7203.T", "TSE"),
        ("0700.HK", "HKEX"),
        ("RELIANCE.NS", "NSE"),
        ("500325.BO", "BSE"),
        ("WALMEX.MX", "BMV"),
        ("GGAL.BA", "BYMA"),
        ("SQM-B.SN", "BCS"),
        ("005930.KS", "KRX"),
        ("2330.TW", "TWSE"),
        ("D05.SI", "SGX"),
        ("NPN.JO", "JSE"),
    ] {
        assert_eq!(
            for_yahoo(db.conn(), sym, None).unwrap().map(|e| e.code),
            Some(ex.to_string()),
            "{sym}"
        );
    }
    assert_eq!(
        for_yahoo(db.conn(), "AAPL", Some("NMS"))
            .unwrap()
            .unwrap()
            .code,
        "NASDAQ"
    );
    assert_eq!(
        for_yahoo(db.conn(), "BRK-B", Some("NYQ"))
            .unwrap()
            .unwrap()
            .code,
        "NYSE"
    );
    assert!(for_yahoo(db.conn(), "XYZ", Some("PNK")).unwrap().is_none());
    assert_eq!(
        resolve(db.conn(), "NYSE Arca").unwrap().unwrap().code,
        "ARCA"
    );
    assert_eq!(resolve(db.conn(), "lse").unwrap().unwrap().code, "LSE");
    let lse = get(db.conn(), "LSE").unwrap().unwrap();
    assert_eq!((lse.currency.as_str(), lse.fx_automatic), ("GBP", true));
    // No PTAX, but with an ECB reference rate (crosses through the euro).
    assert!(get(db.conn(), "HKEX").unwrap().unwrap().fx_automatic);
    // Neither PTAX nor ECB: manual exchange rate.
    assert!(!fx_automatic("TWD") && !fx_automatic("ARS") && fx_automatic("BRL"));
    // Every ECB currency has its series in the catalog.
    for c in ECB_CURRENCIES {
        let id = format!("fx_eur_{}", c.to_ascii_lowercase());
        let n: i64 = db
            .conn()
            .query_row(
                "SELECT count(*) FROM index_series WHERE id = ?1",
                [&id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "{id} missing from the catalog");
    }
}

#[test]
fn yahoo_symbols_round_trip() {
    let (_d, db) = db();
    let c = db.conn();
    let nyse = get(c, "NYSE").unwrap().unwrap();
    let tse = get(c, "TSE").unwrap().unwrap();
    assert_eq!(yahoo_symbol("BRK.B", &nyse), "BRK-B");
    assert_eq!(ticker_from_yahoo("BRK-B", Some(&nyse)), "BRK.B");
    assert_eq!(yahoo_symbol("7203", &tse), "7203.T");
    assert_eq!(ticker_from_yahoo("7203.T", Some(&tse)), "7203");
}

#[test]
fn trading_hours_follow_each_timezone_and_dst() {
    let (_d, db) = db();
    let c = db.conn();
    let nyse = get(c, "NYSE").unwrap().unwrap();
    let lse = get(c, "LSE").unwrap().unwrap();
    let b3 = get(c, "B3").unwrap().unwrap();
    let tse = get(c, "TSE").unwrap().unwrap();
    let asx = get(c, "ASX").unwrap().unwrap();
    let tadawul = get(c, "TADAWUL").unwrap().unwrap();
    // NYSE opens 9:30 in New York: 13:30 UTC in summer (EDT), 14:30 UTC in winter (EST).
    assert_eq!(
        session_at(&nyse, utc("2026-07-15T13:29:00Z")).unwrap(),
        SessionState::Pre
    );
    assert_eq!(
        session_at(&nyse, utc("2026-07-15T13:30:00Z")).unwrap(),
        SessionState::Open
    );
    assert_eq!(
        session_at(&nyse, utc("2026-01-15T14:00:00Z")).unwrap(),
        SessionState::Pre
    );
    assert_eq!(
        session_at(&nyse, utc("2026-01-15T14:30:00Z")).unwrap(),
        SessionState::Open
    );
    assert_eq!(
        session_at(&nyse, utc("2026-01-15T21:00:00Z")).unwrap(),
        SessionState::Post
    );
    // A March week in which only the US changed clocks (3/8/2026; London changes on 3/29):
    // NYSE opens at 13:30 UTC and London keeps opening at 8:00 UTC.
    assert_eq!(
        session_at(&nyse, utc("2026-03-10T13:45:00Z")).unwrap(),
        SessionState::Open
    );
    assert_eq!(
        session_at(&lse, utc("2026-03-10T08:00:00Z")).unwrap(),
        SessionState::Open
    );
    assert_eq!(
        session_at(&lse, utc("2026-03-31T07:30:00Z")).unwrap(),
        SessionState::Open,
        "BST: 8:30 local time"
    );
    assert_eq!(
        session_at(&lse, utc("2026-03-31T15:30:00Z")).unwrap(),
        SessionState::Post,
        "BST: 16:30 local time"
    );
    // B3 (no daylight saving time since 2019): 10:00-18:00 in São Paulo = 13:00-21:00 UTC.
    assert_eq!(
        session_at(&b3, utc("2026-10-14T12:59:00Z")).unwrap(),
        SessionState::Pre
    );
    assert_eq!(
        session_at(&b3, utc("2026-10-14T13:00:00Z")).unwrap(),
        SessionState::Open
    );
    assert_eq!(
        session_at(&b3, utc("2026-10-17T15:00:00Z")).unwrap(),
        SessionState::Closed,
        "Saturday"
    );
    // Tokyo: lunch break 11:30-12:30 local (02:30-03:30 UTC).
    assert_eq!(
        session_at(&tse, utc("2026-10-14T02:45:00Z")).unwrap(),
        SessionState::Lunch
    );
    assert_eq!(
        session_at(&tse, utc("2026-10-14T03:45:00Z")).unwrap(),
        SessionState::Open
    );
    // Monday in Tokyo is still Sunday in Brazil: the weekday is the exchange's local one.
    assert_eq!(
        session_at(&tse, utc("2026-10-19T00:30:00Z")).unwrap(),
        SessionState::Open
    );
    // Sydney on daylight saving time (AEDT, +11) since 10/4/2026: 10:00 local = 23:00 UTC
    // the day before.
    assert_eq!(
        session_at(&asx, utc("2026-10-13T23:05:00Z")).unwrap(),
        SessionState::Open
    );
    assert_eq!(
        session_at(&asx, utc("2026-07-14T00:05:00Z")).unwrap(),
        SessionState::Open,
        "AEST, +10"
    );
    assert_eq!(
        session_at(&asx, utc("2026-07-13T23:30:00Z")).unwrap(),
        SessionState::Pre
    );
    // Tadawul: Sunday to Thursday.
    assert_eq!(
        session_at(&tadawul, utc("2026-10-18T08:00:00Z")).unwrap(),
        SessionState::Open,
        "Sunday"
    );
    assert_eq!(
        session_at(&tadawul, utc("2026-10-16T08:00:00Z")).unwrap(),
        SessionState::Closed,
        "Friday"
    );
    // Polling: market open and until 20 min after the close.
    assert!(should_poll(&nyse, utc("2026-01-15T21:15:00Z"), 20).unwrap());
    assert!(!should_poll(&nyse, utc("2026-01-15T21:25:00Z"), 20).unwrap());
    assert!(!should_poll(&tse, utc("2026-10-14T02:45:00Z"), 20).unwrap());
    assert_eq!(
        local_date("Asia/Tokyo", utc("2026-10-18T23:30:00Z")).to_string(),
        "2026-10-19"
    );
    assert_eq!(
        open_at(&nyse, chrono::NaiveDate::from_ymd_opt(2026, 7, 15).unwrap())
            .unwrap()
            .unwrap(),
        utc("2026-07-15T13:30:00Z")
    );
}

#[test]
fn user_exchanges_are_validated_and_protected() {
    let (_d, mut db) = db();
    let input = ExchangeInput {
        code: "pse".into(),
        name: "Philippine Stock Exchange".into(),
        country: "ph".into(),
        currency: "php".into(),
        yahoo_suffix: Some(".ps".into()),
        mic: Some("xphs".into()),
        timezone: "Asia/Manila".into(),
        open_time: "9:30".into(),
        close_time: "15:00".into(),
        lunch_start: Some("12:00".into()),
        lunch_end: Some("13:00".into()),
        trading_days: None,
        aliases: Some(vec!["PHS".into()]),
        notes: None,
    };
    crate::changes::record(db.conn_mut(), &crate::changes::Author::user(), "t", |tx| {
        assert_eq!(save(tx, &input)?, "PSE");
        Ok(())
    })
    .unwrap();
    let e = get(db.conn(), "PSE").unwrap().unwrap();
    assert_eq!(
        (
            e.yahoo_suffix.as_str(),
            e.open_time.as_str(),
            e.currency.as_str()
        ),
        (".PS", "09:30", "PHP")
    );
    assert!(!e.builtin && e.fx_automatic);
    assert_eq!(
        for_yahoo(db.conn(), "JFC.PS", None).unwrap().unwrap().code,
        "PSE"
    );
    let mut try_save = |f: &dyn Fn(&mut ExchangeInput)| {
        let mut i = input.clone();
        f(&mut i);
        crate::changes::record(db.conn_mut(), &crate::changes::Author::user(), "t", |tx| {
            save(tx, &i).map(|_| ())
        })
        .unwrap_err()
    };
    let e = try_save(&|i| i.timezone = "Marte/Olympus".into());
    assert!(e.to_string().contains("fuso"), "{e}");
    let e = try_save(&|i| i.lunch_start = Some("08:00".into()));
    assert!(e.to_string().contains("almoço"), "{e}");
    let e = try_save(&|i| i.trading_days = Some("189".into()));
    assert!(e.to_string().contains("dias"), "{e}");
    let user = crate::changes::Author::user();
    let e = crate::changes::record(db.conn_mut(), &user, "t", |tx| delete(tx, "LSE")).unwrap_err();
    assert_eq!(e.code(), "conflict");
    crate::changes::record(db.conn_mut(), &user, "t", |tx| delete(tx, "pse")).unwrap();
    assert!(get(db.conn(), "PSE").unwrap().is_none());
}
