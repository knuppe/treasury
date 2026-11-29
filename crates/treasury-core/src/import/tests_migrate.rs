//! History brought from another app (docs/migration-from-another-app.md). Invented accounts,
//! merchants and amounts only.

use std::io::{Cursor, Write};

use base64::Engine as _;

use super::migrate::*;
use super::testutil::TestEnv;
use super::{CsvMapping, RowStatus};
use crate::accounts::AccountKind;
use crate::categories::CategoryKind;
use crate::changes;

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn detect_of(name: &str, bytes: &[u8]) -> MigrateDetect {
    detect(&MigrateDetectArgs {
        filename: name.into(),
        content_base64: b64(bytes),
        encoding: None,
        country: Some("BR".into()),
    })
    .unwrap()
}

fn source(name: &str, bytes: &[u8]) -> MigrateSourceArgs {
    let mapping = detect_of(name, bytes).mapping;
    MigrateSourceArgs {
        filename: name.into(),
        content_base64: b64(bytes),
        mapping,
    }
}

fn plan_of(env: &mut TestEnv, src: &MigrateSourceArgs) -> MigratePlan {
    plan(
        env.ctx().conn(),
        &MigratePlanArgs {
            source: src.clone(),
        },
    )
    .unwrap()
}

fn create(name: &str, kind: AccountKind) -> MigrateAccountChoice {
    MigrateAccountChoice {
        name: name.into(),
        action: MigrateAccountAction::Create {
            name: name.into(),
            kind,
            currency: None,
            closing_day: (kind == AccountKind::CreditCard).then_some(5),
            due_day: (kind == AccountKind::CreditCard).then_some(12),
        },
    }
}

fn preview_of(
    env: &mut TestEnv,
    src: &MigrateSourceArgs,
    choices: MigrateChoices,
) -> MigratePreview {
    preview(
        &mut env.ctx(),
        &MigratePreviewArgs {
            source: src.clone(),
            choices,
        },
    )
    .unwrap()
}

fn commit_of(env: &mut TestEnv, p: &MigratePreview) -> MigrateResult {
    commit(
        &mut env.ctx(),
        &MigrateCommitArgs {
            token: p.token.clone(),
            include_possible_duplicates: None,
            skip_transfers: None,
        },
    )
    .unwrap()
}

/// Two accounts, categories with parent and child, a transfer between the accounts and an
/// income.
const FILE: &str = "\
Data;Conta;Categoria;Descrição;Valor;Tags;Notas;Tipo
05/09/2026;Conta Lumen;Alimentação > Mercado;Quitanda Orvalho;-82,40;casa;;Despesa
06/09/2026;Conta Lumen;Bichos Quartzo;Ração Zéfiro;-120,00;;pacote grande;Despesa
07/09/2026;Conta Lumen;Salário;Firma Altaneira;5.000,00;;;Receita
08/09/2026;Conta Lumen;;Para a reserva;-300,00;;;Transferência
08/09/2026;Reserva Nimbo;;Da conta;300,00;;;Transferência
09/09/2026;Reserva Nimbo;Bichos Quartzo;Banho Zéfiro;-45,00;;;Despesa
";

#[test]
fn columns_are_recognised_by_header_in_three_languages() {
    let pt = detect_of(
        "a.csv",
        "Data;Conta;Categoria;Subcategoria;Descrição;Valor;Tags;Observação;Tipo;Membro\n\
         05/09/2026;Conta Lumen;Casa;Luz;Conta de luz;-80,00;fixo;x;Despesa;Ana\n"
            .as_bytes(),
    );
    let m = &pt.mapping;
    assert!(pt.recognized);
    assert_eq!(m.date_column, "0");
    assert_eq!(m.account_column.as_deref(), Some("1"));
    assert_eq!(m.category_column.as_deref(), Some("2"));
    assert_eq!(m.subcategory_column.as_deref(), Some("3"));
    assert_eq!(m.description_column, "4");
    assert_eq!(m.amount_column.as_deref(), Some("5"));
    assert_eq!(m.tags_column.as_deref(), Some("6"));
    assert_eq!(m.notes_column.as_deref(), Some("7"));
    assert_eq!(m.kind_column.as_deref(), Some("8"));
    assert_eq!(m.member_column.as_deref(), Some("9"));
    assert!(m.decimal_comma);

    let en = detect_of(
        "b.csv",
        "Date,Description,Category,Amount,Account,Notes,Type,Labels\n\
         2026-09-05,Corner Shop,Groceries,-12.50,Lumen Checking,,Expense,home\n"
            .as_bytes(),
    );
    let m = &en.mapping;
    assert_eq!(m.date_column, "0");
    assert_eq!(m.description_column, "1");
    assert_eq!(m.category_column.as_deref(), Some("2"));
    assert_eq!(m.amount_column.as_deref(), Some("3"));
    assert_eq!(m.account_column.as_deref(), Some("4"));
    assert_eq!(m.notes_column.as_deref(), Some("5"));
    assert_eq!(m.kind_column.as_deref(), Some("6"));
    assert_eq!(m.tags_column.as_deref(), Some("7"));
    assert!(!m.decimal_comma);

    let es = detect_of(
        "c.csv",
        "Fecha;Cuenta;Categoría;Concepto;Importe;Etiquetas;Miembro\n\
         05/09/2026;Cuenta Nimbo;Comida;Tienda Brisa;-12,50;casa;Ana\n"
            .as_bytes(),
    );
    let m = &es.mapping;
    assert_eq!(m.date_column, "0");
    assert_eq!(m.account_column.as_deref(), Some("1"));
    assert_eq!(m.category_column.as_deref(), Some("2"));
    assert_eq!(m.description_column, "3");
    assert_eq!(m.amount_column.as_deref(), Some("4"));
    assert_eq!(m.tags_column.as_deref(), Some("5"));
    assert_eq!(m.member_column.as_deref(), Some("6"));

    // Separate in and out columns.
    let io = detect_of(
        "d.csv",
        "Data;Descrição;Entrada;Saída;Conta\n05/09/2026;Quitanda;;12,50;Conta Lumen\n".as_bytes(),
    );
    assert_eq!(io.mapping.credit_column.as_deref(), Some("2"));
    assert_eq!(io.mapping.debit_column.as_deref(), Some("3"));
    assert_eq!(io.mapping.account_column.as_deref(), Some("4"));
}

#[test]
fn plan_matches_accounts_and_categories_by_normalised_name() {
    let mut env = TestEnv::new();
    let lumen = env.add_account("conta lúmen", "checking");
    let src = source("hist.csv", FILE.as_bytes());
    let p = plan_of(&mut env, &src);
    assert_eq!(p.row_count, 6);
    assert_eq!(p.accounts.len(), 2);
    let a = &p.accounts[0];
    assert_eq!(a.name, "Conta Lumen");
    assert_eq!(a.account_id.as_deref(), Some(lumen.as_str()));
    assert_eq!((a.rows, a.total), (4, -8_240 - 12_000 + 500_000 - 30_000));
    assert_eq!(a.first_date.as_deref(), Some("2026-09-05"));
    let b = &p.accounts[1];
    assert_eq!(b.name, "Reserva Nimbo");
    assert_eq!(b.account_id, None);

    let by_key = |k: &str| p.categories.iter().find(|c| c.key == k).unwrap();
    let mercado = by_key("Alimentação > Mercado");
    assert_eq!(mercado.parent.as_deref(), Some("Alimentação"));
    assert_eq!(mercado.kind, CategoryKind::Expense);
    assert_eq!(mercado.category_id, Some(env.category("Mercado")));
    let salario = by_key("Salário");
    assert_eq!(salario.kind, CategoryKind::Income);
    assert_eq!(salario.category_id, Some(env.category("Salário")));
    let pets = by_key("Bichos Quartzo");
    assert_eq!((pets.rows, pets.total), (2, -16_500));
    assert_eq!(pets.category_id, None);
}

#[test]
fn the_subcategory_column_makes_a_parent_and_a_child() {
    let mut env = TestEnv::new();
    let src = source(
        "sub.csv",
        "Data;Categoria;Subcategoria;Descrição;Valor\n\
         05/09/2026;Hobbies Quartzo;Pintura;Loja Ocre;-50,00\n\
         06/09/2026;Hobbies Quartzo;Pintura;Loja Ocre;-20,00\n\
         07/09/2026;Hobbies Quartzo;;Clube Ocre;-10,00\n"
            .as_bytes(),
    );
    let p = plan_of(&mut env, &src);
    assert_eq!(p.accounts.len(), 1);
    assert_eq!(p.accounts[0].name, "");
    let keys: Vec<&str> = p.categories.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["Hobbies Quartzo > Pintura", "Hobbies Quartzo"]);
    let conta = env.add_account("Conta Ocre", "checking");
    let pv = preview_of(
        &mut env,
        &src,
        MigrateChoices {
            accounts: vec![MigrateAccountChoice {
                name: String::new(),
                action: MigrateAccountAction::Existing {
                    account_id: conta.clone(),
                },
            }],
            categories: vec![],
        },
    );
    assert_eq!(pv.categories_to_create, 2);
    let r = commit_of(&mut env, &pv);
    assert_eq!(r.categories_created, 2);
    // One parent "Hobbies Quartzo" with the child "Pintura", not two parents.
    assert_eq!(
        env.count("SELECT count(*) FROM category WHERE name = 'Hobbies Quartzo'"),
        1
    );
    let child_parent: String = env
        .db
        .conn()
        .query_row(
            "SELECT p.name FROM category c JOIN category p ON p.id = c.parent_id WHERE c.name = 'Pintura'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(child_parent, "Hobbies Quartzo");
    assert_eq!(
        env.count(
            "SELECT count(*) FROM txn t JOIN category c ON c.id = t.category_id WHERE c.name = 'Pintura'"
        ),
        2
    );
}

#[test]
fn commit_is_one_change_set_and_undo_removes_accounts_and_categories() {
    let mut env = TestEnv::new();
    let src = source("hist.csv", FILE.as_bytes());
    let before_cats = env.count("SELECT count(*) FROM category");
    let pv = preview_of(
        &mut env,
        &src,
        MigrateChoices {
            accounts: vec![
                create("Conta Lumen", AccountKind::Checking),
                create("Reserva Nimbo", AccountKind::Savings),
            ],
            categories: vec![],
        },
    );
    assert_eq!(pv.accounts.len(), 2);
    assert_eq!(pv.accounts_to_create, 2);
    assert_eq!(pv.counts.new, 6);
    assert_eq!(pv.accounts[0].counts.new, 4);
    assert_eq!(pv.transfers.len(), 1);
    let t = &pv.transfers[0];
    assert_eq!((t.amount, t.from_account.as_str()), (30_000, "Conta Lumen"));
    assert_eq!(t.to_account, "Reserva Nimbo");

    let sets_before = env.count("SELECT count(*) FROM change_set");
    let r = commit_of(&mut env, &pv);
    assert_eq!(
        env.count("SELECT count(*) FROM change_set"),
        sets_before + 1
    );
    assert_eq!((r.inserted, r.accounts_created), (6, 2));
    assert_eq!(r.categories_created, 1, "only Bichos Quartzo is new");
    assert_eq!(r.transfers_linked, 1);
    assert_eq!(r.accounts[0].first_date.as_deref(), Some("2026-09-05"));
    assert_eq!(
        env.count("SELECT count(*) FROM txn WHERE transfer_id IS NOT NULL"),
        2
    );
    // The file's kind fixed nothing here; tags and notes came along.
    assert_eq!(
        env.count(
            "SELECT count(*) FROM txn_tag tt JOIN tag g ON g.id = tt.tag_id WHERE g.name = 'casa'"
        ),
        1
    );
    assert_eq!(
        env.count("SELECT count(*) FROM txn WHERE notes = 'pacote grande'"),
        1
    );
    // The new account opens on the first day of its history.
    let opening: String = env
        .db
        .conn()
        .query_row(
            "SELECT opening_date FROM account WHERE name = 'Reserva Nimbo'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(opening, "2026-09-08");

    changes::undo(env.db.conn_mut(), r.change_set_id.as_deref().unwrap()).unwrap();
    assert_eq!(env.count("SELECT count(*) FROM txn"), 0);
    assert_eq!(env.count("SELECT count(*) FROM account"), 0);
    assert_eq!(env.count("SELECT count(*) FROM category"), before_cats);
    assert_eq!(env.count("SELECT count(*) FROM import_batch"), 0);
}

#[test]
fn a_second_run_finds_what_is_already_there() {
    let mut env = TestEnv::new();
    let src = source("hist.csv", FILE.as_bytes());
    let pv = preview_of(
        &mut env,
        &src,
        MigrateChoices {
            accounts: vec![
                create("Conta Lumen", AccountKind::Checking),
                create("Reserva Nimbo", AccountKind::Savings),
            ],
            categories: vec![],
        },
    );
    commit_of(&mut env, &pv);
    // Now both accounts and the new category exist: the plan matches them by itself.
    let p = plan_of(&mut env, &src);
    assert!(p.accounts.iter().all(|a| a.account_id.is_some()));
    assert!(p.categories.iter().all(|c| c.category_id.is_some()));
    let again = preview_of(&mut env, &src, MigrateChoices::default());
    assert!(again.already_imported);
    assert_eq!(again.counts.new, 0);
    assert_eq!(again.counts.possible_duplicate, 6);
    assert_eq!(again.accounts_to_create + again.categories_to_create, 0);
    let r = commit_of(&mut env, &again);
    assert_eq!(r.inserted, 0);
    assert_eq!(env.count("SELECT count(*) FROM txn"), 6);
}

#[test]
fn the_file_category_wins_over_rules_and_none_leaves_it_empty() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Conta Lumen", "checking");
    // A hand-noted transaction is adopted, as in a statement import.
    let noted = env.txn(&conta, "2026-09-06", -12_000, "Ração", None);
    let src = source("hist.csv", FILE.as_bytes());
    let pv = preview_of(
        &mut env,
        &src,
        MigrateChoices {
            accounts: vec![MigrateAccountChoice {
                name: "Reserva Nimbo".into(),
                action: MigrateAccountAction::Skip,
            }],
            categories: vec![MigrateCategoryChoice {
                key: "Salário".into(),
                action: MigrateCategoryAction::None,
            }],
        },
    );
    assert_eq!(pv.accounts.len(), 1);
    let rows = &pv.accounts[0].rows;
    assert_eq!(rows[1].status, RowStatus::AlreadyNoted);
    assert_eq!(rows[1].manual_id.as_deref(), Some(noted.as_str()));
    assert_eq!(rows[0].suggested_category_id, Some(env.category("Mercado")));
    assert_eq!(rows[2].suggested_category_id, None);
    // Without the other account, the transfer has no pair (and stays a transfer leg).
    assert!(pv.transfers.is_empty());
    let r = commit_of(&mut env, &pv);
    assert_eq!((r.inserted, r.manual_matched), (3, 1));
    assert_eq!(env.count("SELECT count(*) FROM account"), 1);
    assert_eq!(
        env.count("SELECT count(*) FROM txn WHERE kind = 'transfer' AND transfer_id IS NULL"),
        1
    );
}

#[test]
fn a_kind_column_fixes_files_with_every_amount_positive() {
    let mut env = TestEnv::new();
    let conta = env.add_account("Conta Lumen", "checking");
    let src = source(
        "pos.csv",
        "Date,Description,Amount,Type\n\
         2026-09-05,Corner Shop,12.50,Expense\n\
         2026-09-06,Payroll Brisk,900.00,Income\n"
            .as_bytes(),
    );
    let pv = preview_of(
        &mut env,
        &src,
        MigrateChoices {
            accounts: vec![MigrateAccountChoice {
                name: String::new(),
                action: MigrateAccountAction::Existing {
                    account_id: conta.clone(),
                },
            }],
            categories: vec![],
        },
    );
    let amounts: Vec<Option<i64>> = pv.accounts[0].rows.iter().map(|r| r.amount).collect();
    assert_eq!(amounts, [Some(-1_250), Some(90_000)]);
}

#[test]
fn a_credit_card_needs_its_days_and_a_missing_account_is_an_error() {
    let mut env = TestEnv::new();
    let src = source("hist.csv", FILE.as_bytes());
    let err = preview(
        &mut env.ctx(),
        &MigratePreviewArgs {
            source: src.clone(),
            choices: MigrateChoices::default(),
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("Conta Lumen"), "{err}");
    let mut card = create("Conta Lumen", AccountKind::CreditCard);
    if let MigrateAccountAction::Create {
        closing_day,
        due_day,
        ..
    } = &mut card.action
    {
        *closing_day = None;
        *due_day = None;
    }
    let err = preview(
        &mut env.ctx(),
        &MigratePreviewArgs {
            source: src,
            choices: MigrateChoices {
                accounts: vec![card, create("Reserva Nimbo", AccountKind::Savings)],
                categories: vec![],
            },
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("fechamento"), "{err}");
}

/// A minimal .xlsx with inline strings and numbers.
fn xlsx(rows: &[&[&str]]) -> Vec<u8> {
    let col = |i: usize| (b'A' + i as u8) as char;
    let mut sheet = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (r, cells) in rows.iter().enumerate() {
        sheet.push_str(&format!(r#"<row r="{}">"#, r + 1));
        for (c, v) in cells.iter().enumerate() {
            let at = format!("{}{}", col(c), r + 1);
            if r > 0 && v.parse::<f64>().is_ok() {
                sheet.push_str(&format!(r#"<c r="{at}"><v>{v}</v></c>"#));
            } else {
                sheet.push_str(&format!(
                    r#"<c r="{at}" t="inlineStr"><is><t>{v}</t></is></c>"#
                ));
            }
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    let files = [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_string(),
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_string(),
        ),
        (
            "xl/workbook.xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Lancamentos" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_string(),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_string(),
        ),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        for (name, body) in files {
            z.start_file(name, o).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn a_spreadsheet_takes_the_same_path() {
    let mut env = TestEnv::new();
    let bytes = xlsx(&[
        &["Date", "Account", "Category", "Description", "Amount"],
        &[
            "2026-09-05",
            "Lumen Card",
            "Groceries",
            "Corner Shop",
            "-12.5",
        ],
        &[
            "2026-09-06",
            "Lumen Card",
            "Groceries",
            "Corner Shop",
            "-7.25",
        ],
    ]);
    let d = detect_of("hist.xlsx", &bytes);
    assert_eq!(d.format, MigrateFormat::Xlsx);
    assert_eq!(d.sheet.as_deref(), Some("Lancamentos"));
    assert_eq!(d.row_count, 2);
    assert_eq!(d.mapping.account_column.as_deref(), Some("1"));
    let src = source("hist.xlsx", &bytes);
    let p = plan_of(&mut env, &src);
    assert_eq!(p.accounts[0].name, "Lumen Card");
    assert_eq!(p.accounts[0].kind, AccountKind::CreditCard);
    assert_eq!(p.accounts[0].total, -1_975);
    assert_eq!(p.categories[0].kind, CategoryKind::Expense);
}

#[test]
fn the_balance_check_puts_the_adjustment_on_the_first_day() {
    let mut env = TestEnv::new();
    let src = source("hist.csv", FILE.as_bytes());
    let pv = preview_of(
        &mut env,
        &src,
        MigrateChoices {
            accounts: vec![
                create("Conta Lumen", AccountKind::Checking),
                create("Reserva Nimbo", AccountKind::Savings),
            ],
            categories: vec![],
        },
    );
    let r = commit_of(&mut env, &pv);
    let lumen = &r.accounts[0];
    let today = crate::time::today_local();
    let rec = changes::record(env.db.conn_mut(), &changes::Author::user(), "saldo", |tx| {
        crate::accounts::sync::sync_balance(
            tx,
            &crate::accounts::sync::SyncBalanceArgs {
                account_id: lumen.account_id.clone(),
                date: crate::time::fmt_date(today),
                balance: 500_000,
                note: None,
                reconcile: None,
                adjust_from: lumen.first_date.clone(),
            },
            today,
        )
    })
    .unwrap();
    let (date, amount): (String, i64) = env
        .db
        .conn()
        .query_row(
            "SELECT date, amount FROM txn WHERE kind = 'adjustment'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(date, "2026-09-05");
    assert_eq!(amount, 500_000 - (500_000 - 8_240 - 12_000 - 30_000));
    let s = crate::accounts::sync::get(env.db.conn(), &rec.value).unwrap();
    assert_eq!(s.date, crate::time::fmt_date(today));
    let bal = crate::accounts::balance(
        env.db.conn(),
        &lumen.account_id,
        &crate::time::fmt_date(today),
        false,
    )
    .unwrap();
    assert_eq!(bal, 500_000);
}

/// Preview, commit and undo of 10,000 invented rows in 4 accounts:
/// `cargo test -p treasury-core --lib migrate_ten_thousand -- --ignored --nocapture`.
#[test]
#[ignore]
fn migrate_ten_thousand_rows() {
    use std::fmt::Write as _;
    use std::time::Instant;
    let mut env = TestEnv::new();
    let accounts = [
        "Conta Lumen",
        "Reserva Nimbo",
        "Carteira Ocre",
        "Conta Brisa",
    ];
    let cats = [
        "Alimentação > Mercado",
        "Pets",
        "Hobbies Quartzo > Pintura",
        "Transporte",
        "Salário",
    ];
    let mut csv = String::from("Data;Conta;Categoria;Descrição;Valor\n");
    for i in 0..10_000u32 {
        let day = 1 + (i % 28);
        let month = 1 + (i / 28 % 12);
        let year = 2024 + (i / 336 % 2);
        let cat = cats[(i % 5) as usize];
        let amount = if cat == "Salário" {
            format!("{},00", 3_000 + i % 100)
        } else {
            format!("-{},{:02}", 10 + i % 300, i % 100)
        };
        writeln!(
            csv,
            "{day:02}/{month:02}/{year};{};{cat};Loja Inventada {};{amount}",
            accounts[(i % 4) as usize],
            i % 97
        )
        .unwrap();
    }
    let src = source("grande.csv", csv.as_bytes());
    let t0 = Instant::now();
    let pv = preview_of(
        &mut env,
        &src,
        MigrateChoices {
            accounts: accounts
                .iter()
                .map(|a| create(a, AccountKind::Checking))
                .collect(),
            categories: vec![],
        },
    );
    let preview_t = t0.elapsed();
    assert_eq!(pv.counts.new, 10_000);
    assert!(pv.backup);
    let t1 = Instant::now();
    let r = commit_of(&mut env, &pv);
    let commit_t = t1.elapsed();
    assert_eq!(r.inserted, 10_000);
    assert!(r.backup_id.is_some());
    let t2 = Instant::now();
    changes::undo(env.db.conn_mut(), r.change_set_id.as_deref().unwrap()).unwrap();
    let undo_t = t2.elapsed();
    assert_eq!(env.count("SELECT count(*) FROM txn"), 0);
    println!("preview {preview_t:?} · commit {commit_t:?} · undo {undo_t:?}");
}

#[test]
fn mapping_without_header_falls_back_to_positions() {
    let d = detect_of(
        "x.csv",
        b"05/09/2026;Quitanda;-12,50\n06/09/2026;Feira;-3,00\n",
    );
    let m: &CsvMapping = &d.mapping;
    assert!(!m.has_header);
    assert_eq!(m.account_column, None);
}
