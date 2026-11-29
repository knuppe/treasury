//! The payee of card rows: the card descriptor cleaned of the acquirer prefix and the country
//! suffix, on every way in, when the row brings no payee of its own. Invented merchants only.

use base64::Engine as _;

use super::tests_noted::{preview_of, row};
use super::testutil::TestEnv;
use super::*;

fn file(account: &str, filename: &str, bytes: &[u8], preset: Option<&str>) -> ImportPreviewArgs {
    ImportPreviewArgs {
        account_id: account.into(),
        filename: filename.into(),
        content_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        format: None,
        csv_mapping: None,
        preset_id: preset.map(str::to_string),
        encoding: None,
        ofx_account: None,
        password: None,
    }
}

fn payees(p: &ImportPreview) -> Vec<Option<&str>> {
    p.rows.iter().map(|r| r.payee.as_deref()).collect()
}

const CARD_OFX: &str = "OFXHEADER:100\nDATA:OFXSGML\nVERSION:102\nENCODING:USASCII\nCHARSET:1252\n\n\
    <OFX><CREDITCARDMSGSRSV1><CCSTMTTRNRS><CCSTMTRS><CURDEF>BRL\n\
    <CCACCTFROM><ACCTID>4321</CCACCTFROM>\n\
    <BANKTRANLIST><DTSTART>20260901<DTEND>20260930\n\
    <STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260910<TRNAMT>-42.70<FITID>p-1\
    <MEMO>IFD*PIZZARIA LUA NOVA BRA</STMTTRN>\n\
    <STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260911<TRNAMT>-18.00<FITID>p-2\
    <MEMO>UBER *TRIP HELP.UBER.COM</STMTTRN>\n\
    <STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260912<TRNAMT>-55.00<FITID>p-3\
    <PAYEE><NAME>Livraria do Arquivo</NAME></PAYEE><MEMO>PAG*LIVRARIA CAIS BRA</STMTTRN>\n\
    <STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20260915<TRNAMT>300.00<FITID>p-4\
    <MEMO>Pagamento recebido</STMTTRN>\n\
    </BANKTRANLIST></CCSTMTRS></CCSTMTTRNRS></CREDITCARDMSGSRSV1></OFX>\n";

#[test]
fn ofx_card_rows_get_the_clean_payee_and_keep_the_files() {
    let mut env = TestEnv::new();
    let card = env.add_card("Cartão Exemplo", 25, 5);
    let p = preview(
        &mut env.ctx(),
        &file(&card, "fatura.ofx", CARD_OFX.as_bytes(), None),
    )
    .unwrap();
    assert_eq!(
        payees(&p),
        vec![
            Some("PIZZARIA LUA NOVA"),
            // "UBER" is the merchant, not an acquirer: nothing to clean, no payee.
            None,
            // The file's payee is never replaced.
            Some("Livraria do Arquivo"),
            // A card payment takes no payee.
            None,
        ],
        "{:?}",
        p.rows
    );
    // Outside a card, the description stays as it is.
    let conta = env.add_account("Conta Exemplo", "checking");
    let p = preview(
        &mut env.ctx(),
        &file(&conta, "conta.ofx", CARD_OFX.as_bytes(), None),
    )
    .unwrap();
    assert_eq!(p.rows[0].payee, None);
}

#[test]
fn csv_and_agent_rows_on_a_card_get_the_clean_payee() {
    let mut env = TestEnv::new();
    let card = env.add_card("Cartão Exemplo", 25, 5);
    let csv = "Quando;O quê;Quanto\n10/09/2026;MP*GRILL DO PORTO BRA;-111,55\n\
               11/09/2026;Feira Livre;-20,00\n";
    let p = preview(
        &mut env.ctx(),
        &file(&card, "cartao.csv", csv.as_bytes(), Some("generico")),
    )
    .unwrap();
    assert_eq!(
        payees(&p),
        vec![Some("GRILL DO PORTO"), None],
        "{:?}",
        p.rows
    );

    let mut with_payee = row("2026-09-12", -3_000, "ZP*BANCA SOL BR", None);
    with_payee.payee = Some("Banca do Sol".into());
    let p = preview_of(
        &mut env,
        &card,
        vec![
            row("2026-09-12", -4_000, "CAPPTA *CAFE AURORA BRA", None),
            with_payee,
        ],
    );
    assert_eq!(payees(&p), vec![Some("CAFE AURORA"), Some("Banca do Sol")]);
    let conta = env.add_account("Conta Exemplo", "checking");
    let p = preview_of(
        &mut env,
        &conta,
        vec![row("2026-09-12", -4_000, "CAPPTA *CAFE AURORA BRA", None)],
    );
    assert_eq!(p.rows[0].payee, None);
}
