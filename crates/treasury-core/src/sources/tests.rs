use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn toggles_are_remembered_and_checked() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    // All start on, except those that depend on the person (Open Food Facts).
    assert!(
        list(c)
            .unwrap()
            .iter()
            .all(|s| s.enabled != OPT_IN.contains(&s.id))
    );
    set(
        c,
        &SourceToggleArgs {
            id: SourceId::OpenFoodFacts,
            enabled: true,
        },
    )
    .unwrap();
    assert!(enabled(c, SourceId::OpenFoodFacts));
    let all = list(c).unwrap();
    let country = |id| all.iter().find(|s| s.id == id).unwrap().country.as_str();
    assert_eq!(country(SourceId::B3), "BR");
    assert_eq!(country(SourceId::Sec), "US");
    assert_eq!(country(SourceId::Yahoo), "INT");
    set(
        c,
        &SourceToggleArgs {
            id: SourceId::Fundamentus,
            enabled: false,
        },
    )
    .unwrap();
    assert!(!enabled(c, SourceId::Fundamentus));
    assert!(enabled(c, SourceId::Yahoo));
    let e = ensure_enabled(c, SourceId::Fundamentus).unwrap_err();
    assert!(e.to_string().contains("Fundamentus"), "{e}");
    set(
        c,
        &SourceToggleArgs {
            id: SourceId::Fundamentus,
            enabled: true,
        },
    )
    .unwrap();
    assert!(enabled(c, SourceId::Fundamentus));
}

#[test]
fn names_and_uses_follow_the_locale() {
    use crate::i18n::{Locale, has_key, set_current};
    for id in SourceId::ALL {
        for l in [Locale::PtBr, Locale::En, Locale::Es] {
            assert!(has_key(l, &id.name_key()), "{l:?}: {}", id.name_key());
            assert!(
                has_key(l, &format!("nucleo-fontes-{}-uso", id.key())),
                "{l:?}: {}",
                id.key()
            );
            assert!(has_key(l, &id.terms_key()), "{l:?}: {}", id.terms_key());
        }
    }
    // The notices the source requires word for word do not change with the language.
    assert!(SourceId::Fred.terms().contains("not endorsed or certified"));
    assert!(
        SourceId::Boe
            .terms()
            .contains("SONIA and/or SONIA Compounded Index")
    );
    assert!(
        SourceId::NyFed
            .terms()
            .contains("Terms of Use posted at newyorkfed.org")
    );
    assert!(
        SourceId::Ons
            .terms()
            .contains("Open Government Licence v3.0")
    );
    assert_eq!(SourceId::WorldBank.name(), "Banco Mundial");
    set_current(Locale::En);
    assert_eq!(SourceId::WorldBank.name(), "World Bank");
    assert_eq!(SourceId::Yahoo.name(), "Yahoo Finance");
    assert!(SourceId::Ecb.used_for().contains("Euro area"));
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    set_enabled(db.conn(), SourceId::Oecd, false).unwrap();
    let e = ensure_enabled(db.conn(), SourceId::Oecd).unwrap_err();
    assert_eq!(
        e.message(),
        "the OECD source is turned off in Settings › Data sources"
    );
    set_current(Locale::PtBr);
}

#[test]
fn network_failures_keep_the_source_on_and_become_a_feedback() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    let day = |d: u32| NaiveDate::from_ymd_opt(2026, 10, d).unwrap();
    let err: std::result::Result<(), String> =
        Err("io: Connection reset by peer (os error 54)".into());
    for d in 1..=3 {
        assert!(!record_result(c, SourceId::Tesouro, &err, day(d)).unwrap());
    }
    // Stays on, without the disabled-source alert, and with a feedback to investigate.
    assert!(enabled(c, SourceId::Tesouro));
    let count = |sql: &str| -> i64 { c.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(
        count("SELECT count(*) FROM alert WHERE kind = 'source_disabled'"),
        0
    );
    assert_eq!(
        count("SELECT count(*) FROM dev_feedback WHERE status = 'aberto'"),
        1
    );
    // A new day of failure reinforces the same one; the same day again, no.
    record_result(c, SourceId::Tesouro, &err, day(4)).unwrap();
    record_result(c, SourceId::Tesouro, &err, day(4)).unwrap();
    assert_eq!(count("SELECT count(*) FROM dev_feedback"), 1);
    assert_eq!(count("SELECT bumps FROM dev_feedback"), 1);
    // The collection came back: the feedback closes by itself.
    record_result(c, SourceId::Tesouro, &Ok(()), day(5)).unwrap();
    assert_eq!(
        count("SELECT count(*) FROM dev_feedback WHERE status = 'resolvido'"),
        1
    );
    // Data error (new layout) turns it off and also becomes feedback.
    let bad: std::result::Result<(), String> = Err("layout novo: coluna PU sumiu".into());
    for d in 6..=8 {
        record_result(c, SourceId::Tesouro, &bad, day(d)).unwrap();
    }
    assert!(!enabled(c, SourceId::Tesouro));
    assert_eq!(
        count("SELECT count(*) FROM dev_feedback WHERE status = 'aberto'"),
        1
    );
}

#[test]
fn transient_errors_are_network_and_overload() {
    for e in [
        "io: Connection reset by peer (os error 54)",
        "timed out reading response",
        "Erro HTTP 429 no Tesouro Transparente",
        "status 503",
        "failed to lookup address information",
    ] {
        assert!(is_transient(e), "{e}");
    }
    for e in [
        "layout novo: coluna PU sumiu",
        "CSV sem a coluna Data Base",
        "4290 linhas",
    ] {
        assert!(!is_transient(e), "{e}");
    }
}

#[test]
fn three_failing_days_disable_with_alert_and_success_resets() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    let day = |d: u32| NaiveDate::from_ymd_opt(2026, 10, d).unwrap();
    let err: std::result::Result<(), String> = Err("layout novo: coluna PU sumiu".into());
    // Several failures on the same day count as one; a success resets.
    record_result(c, SourceId::Tesouro, &err, day(1)).unwrap();
    record_result(c, SourceId::Tesouro, &err, day(1)).unwrap();
    record_result(c, SourceId::Tesouro, &Ok(()), day(2)).unwrap();
    assert!(list(c).unwrap().iter().all(|s| s.health.is_none()));
    assert!(!record_result(c, SourceId::Tesouro, &err, day(3)).unwrap());
    assert!(!record_result(c, SourceId::Tesouro, &err, day(4)).unwrap());
    let info = list(c).unwrap();
    let t = info.iter().find(|s| s.id == SourceId::Tesouro).unwrap();
    assert_eq!(t.health.as_ref().unwrap().failing_days, 2);
    assert!(t.enabled);
    assert!(record_result(c, SourceId::Tesouro, &err, day(5)).unwrap());
    assert!(!enabled(c, SourceId::Tesouro));
    let alerts: i64 = c
        .query_row(
            "SELECT count(*) FROM alert WHERE kind = 'source_disabled'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(alerts, 1);
    let t = list(c)
        .unwrap()
        .into_iter()
        .find(|s| s.id == SourceId::Tesouro)
        .unwrap();
    assert!(t.health.unwrap().auto_disabled);
    // Turned on again: starts from zero.
    set(
        c,
        &SourceToggleArgs {
            id: SourceId::Tesouro,
            enabled: true,
        },
    )
    .unwrap();
    let t = list(c)
        .unwrap()
        .into_iter()
        .find(|s| s.id == SourceId::Tesouro)
        .unwrap();
    assert!(t.enabled && t.health.is_none());
}
