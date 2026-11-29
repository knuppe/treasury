//! Quick notes: parsing, drafts from history, commit with undo and the bank statement adopting
//! the noted lines. Invented merchants and amounts only.

use std::time::{Duration, SystemTime};

use chrono::{Days, NaiveDate};

use super::*;
use crate::import::testutil::TestEnv;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn read(text: &str) -> Parsed {
    parse(text, d("2026-11-20"), d("2026-11-29"))
}

#[test]
fn reads_both_formats_decimals_tags_accounts_and_income() {
    let p = read(
        "2026-11-18;12,50;Padoca Girassol\n\
         \n\
         7.90 cafe da esquina #trabalho #Trabalho\n\
         + 150 venda de bolo @carteira\n\
         R$ 1.234,56 geladeira nova #casa\n\
         25/11 30 feira livre\n\
         lanche 8,5\n\
         19/11/2026;+40;reembolso #saude @Conta-Corrente\n",
    );
    assert!(p.unread.is_empty(), "{:?}", p.unread);
    let got: Vec<_> = p
        .lines
        .iter()
        .map(|l| {
            (
                l.line,
                fmt_date(l.date),
                l.amount,
                l.description.as_str(),
                l.tags.clone(),
                l.account.clone(),
            )
        })
        .collect();
    let s = |x: &str| x.to_string();
    assert_eq!(
        got,
        vec![
            (1, s("2026-11-18"), -1_250, "Padoca Girassol", vec![], None),
            (
                3,
                s("2026-11-20"),
                -790,
                "cafe da esquina",
                vec![s("trabalho")],
                None
            ),
            (
                4,
                s("2026-11-20"),
                15_000,
                "venda de bolo",
                vec![],
                Some(s("carteira"))
            ),
            (
                5,
                s("2026-11-20"),
                -123_456,
                "geladeira nova",
                vec![s("casa")],
                None
            ),
            (6, s("2026-11-25"), -3_000, "feira livre", vec![], None),
            (7, s("2026-11-20"), -850, "lanche", vec![], None),
            (
                8,
                s("2026-11-19"),
                4_000,
                "reembolso",
                vec![s("saude")],
                Some(s("Conta-Corrente"))
            ),
        ]
    );
}

#[test]
fn bad_lines_stay_as_unread_with_the_reason() {
    let p = read("comprar pao\n0,00 nada\n12,50\n31/02 9,90 pastel\n12,50 padaria\n");
    assert_eq!(p.lines.len(), 1);
    let lines: Vec<u32> = p.unread.iter().map(|u| u.line).collect();
    assert_eq!(lines, [1, 2, 3, 4]);
    assert_eq!(p.unread[0].text, "comprar pao");
    assert!(p.unread.iter().all(|u| !u.reason.is_empty()));
    // A year typed wrong is not recorded.
    let p = read("2926-11-20;10;mercado\n");
    assert_eq!(p.unread.len(), 1);
}

fn note_item(env: &mut TestEnv, name: &str, text: &str, modified: SystemTime) -> InboxItem {
    inbox::add_file(env.db.conn(), name, text.as_bytes(), Some(modified))
        .unwrap()
        .unwrap()
}

fn source(id: &str) -> QuickNoteSource {
    QuickNoteSource {
        inbox_id: Some(id.into()),
        ..QuickNoteSource::default()
    }
}

fn line(n: u32) -> QuickNoteCommitLine {
    QuickNoteCommitLine {
        line: n,
        account_id: None,
        category_id: None,
    }
}

#[test]
fn drafts_take_account_and_category_from_history_and_commit_undoes_in_one_go() {
    let mut env = TestEnv::new();
    let banco = env.add_account("Banco Quatrolho", "checking");
    let carteira = env.add_account("Carteira de Bolso", "cash");
    let today = today_local();
    let past = fmt_date(today.checked_sub_days(Days::new(10)).unwrap());
    let cat = env.category("Alimentação");
    let cat_name = "Alimentação";
    env.txn(&banco, &past, -1_100, "Padoca Girassol", Some(&cat));
    let modified = SystemTime::now() - Duration::from_secs(3 * 86_400);
    let file_day = fmt_date(chrono::DateTime::<chrono::Local>::from(modified).date_naive());
    let item = note_item(
        &mut env,
        "gastos.txt",
        "12,50 padoca girassol\n4 bala de goma @carteira #doce\nsem valor aqui\n",
        modified,
    );
    assert_eq!(item.detected_kind, FileKind::QuickNote);
    let p = preview(env.db.conn(), &source(&item.id)).unwrap();
    // Lines without a date take the file's date.
    assert_eq!(p.date, file_day);
    assert_eq!(p.drafts.len(), 2);
    assert_eq!(p.unread.len(), 1);
    let padoca = &p.drafts[0];
    assert_eq!(padoca.account_id.as_deref(), Some(banco.as_str()));
    assert_eq!(padoca.category_id.as_deref(), Some(cat.as_str()));
    assert!(padoca.category_path.as_deref().unwrap().contains(cat_name));
    let bala = &p.drafts[1];
    assert_eq!(bala.account_id.as_deref(), Some(carteira.as_str()));
    assert_eq!(bala.tags, ["doce"]);

    // One by one: the first line only.
    let r = commit(
        &mut env.ctx(),
        &QuickNoteCommitArgs {
            source: source(&item.id),
            lines: vec![line(1)],
            confirm_unread: None,
        },
    )
    .unwrap();
    assert_eq!((r.created.len(), r.remaining), (1, 1));
    assert_eq!(r.item.as_ref().unwrap().status, InboxStatus::Pending);
    // The same line again is not written twice.
    let again = commit(
        &mut env.ctx(),
        &QuickNoteCommitArgs {
            source: source(&item.id),
            lines: vec![line(1)],
            confirm_unread: None,
        },
    )
    .unwrap();
    assert!(again.created.is_empty());
    // The rest: an unread line keeps the item until the person confirms.
    let r = commit(
        &mut env.ctx(),
        &QuickNoteCommitArgs {
            source: source(&item.id),
            lines: vec![line(2)],
            confirm_unread: None,
        },
    )
    .unwrap();
    assert_eq!(r.remaining, 0);
    assert_eq!(r.item.as_ref().unwrap().status, InboxStatus::Pending);
    let cs = r.change_set_id.clone().unwrap();
    // Ordinary manual transactions: no import batch, no bank id, the tag by name.
    assert_eq!(
        env.count(
            "SELECT COUNT(*) FROM txn WHERE import_id IS NULL AND external_id IS NULL
               AND description IN ('padoca girassol', 'bala de goma')"
        ),
        2
    );
    assert_eq!(
        env.count(&format!(
            "SELECT COUNT(*) FROM txn WHERE id = '{}' AND account_id = '{carteira}' AND amount = -400",
            r.created[0]
        )),
        1
    );
    // Undo brings the line back as a draft to confirm.
    crate::changes::undo(env.db.conn_mut(), &cs).unwrap();
    let p = preview(env.db.conn(), &source(&item.id)).unwrap();
    assert!(p.drafts[0].launched.is_some());
    assert!(p.drafts[1].launched.is_none());
    // "Record all" with the unread line confirmed closes the item.
    let r = commit(
        &mut env.ctx(),
        &QuickNoteCommitArgs {
            source: source(&item.id),
            lines: vec![line(1), line(2)],
            confirm_unread: Some(true),
        },
    )
    .unwrap();
    assert_eq!(r.created.len(), 1);
    assert_eq!(r.item.unwrap().status, InboxStatus::Imported);
}

#[test]
fn a_line_without_an_account_asks_for_one_and_the_statement_adopts_the_note() {
    let mut env = TestEnv::new();
    let banco = env.add_account("Banco Quatrolho", "checking");
    let item = note_item(
        &mut env,
        "nota.txt",
        "2026-11-27;23,90;Pastelaria Vento Sul @inexistente\n",
        SystemTime::now(),
    );
    let p = preview(env.db.conn(), &source(&item.id)).unwrap();
    assert!(p.drafts[0].account_id.is_none());
    assert!(p.drafts[0].warning.is_some());
    let without = commit(
        &mut env.ctx(),
        &QuickNoteCommitArgs {
            source: source(&item.id),
            lines: vec![line(1)],
            confirm_unread: None,
        },
    );
    assert!(without.is_err());
    let r = commit(
        &mut env.ctx(),
        &QuickNoteCommitArgs {
            source: source(&item.id),
            lines: vec![QuickNoteCommitLine {
                line: 1,
                account_id: Some(banco.clone()),
                category_id: Some(None),
            }],
            confirm_unread: None,
        },
    )
    .unwrap();
    assert_eq!(r.item.unwrap().status, InboxStatus::Imported);
    // Stage 1 of the import: the bank row is the noted transaction.
    let prev = crate::import::tests_noted::preview_of(
        &mut env,
        &banco,
        vec![crate::import::tests_noted::row(
            "2026-11-28",
            -2_390,
            "PAG*PASTELARIA VENTO",
            None,
        )],
    );
    assert_eq!(prev.rows[0].status, crate::import::RowStatus::AlreadyNoted);
    assert_eq!(
        prev.rows[0].manual_id.as_deref(),
        Some(r.created[0].as_str())
    );
}

#[test]
fn a_file_given_directly_uses_the_date_given() {
    let mut env = TestEnv::new();
    env.add_account("Banco Quatrolho", "checking");
    let p = preview(
        env.db.conn(),
        &QuickNoteSource {
            filename: Some("n.txt".into()),
            content_base64: Some(base64::engine::general_purpose::STANDARD.encode("9,90 cafe")),
            date: Some("2026-11-10".into()),
            ..QuickNoteSource::default()
        },
    )
    .unwrap();
    assert_eq!(p.drafts[0].date, "2026-11-10");
    assert!(p.inbox_id.is_none());
}
