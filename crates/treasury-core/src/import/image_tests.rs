use super::*;

fn k(text: &str, items: usize, total: bool, tier: Tier) -> ImageKind {
    classify(
        &format!(" {} ", crate::import::text::fold(text)),
        items,
        total,
        tier,
    )
}

#[test]
fn caixa_statement_photo_is_a_statement_not_a_proof() {
    let text = include_str!("fixtures/caixa-extrato-periodo.ocr.txt");
    assert_eq!(k(text, 0, false, Tier::Unbalanced), ImageKind::Statement);
}

#[test]
fn classifies_by_the_text_read() {
    assert_eq!(k("", 0, false, Tier::Unbalanced), ImageKind::Unreadable);
    assert_eq!(
        k(
            "Comprovante de transferência\nPix enviado\nValor R$ 50,00\nID da transação E2E",
            1,
            true,
            Tier::Unbalanced
        ),
        ImageKind::PaymentProof
    );
    assert_eq!(
        k(
            "Banco X\nBeneficiário: Escola\nVencimento 10/11/2026\n23790.12345 60000.123456 78901.234567 8 12345678901234",
            0,
            false,
            Tier::Unbalanced
        ),
        ImageKind::Bill
    );
    assert_eq!(
        k(
            "MERCADO BOM PRECO\nDOCUMENTO AUXILIAR DA NOTA FISCAL DE CONSUMIDOR ELETRONICA\nARROZ 5KG 25,90\nTOTAL 25,90",
            1,
            true,
            Tier::Checked
        ),
        ImageKind::Receipt
    );
    // Receipt from another country, no Brazilian words: the sum matched.
    assert_eq!(
        k(
            "CORNER SHOP\nMILK 2.10\nBREAD 3.40\nTOTAL 5.50",
            2,
            true,
            Tier::Balanced
        ),
        ImageKind::Receipt
    );
    assert_eq!(
        k(
            "Contrato de locação\nCláusula primeira",
            0,
            false,
            Tier::Unbalanced
        ),
        ImageKind::Document
    );
}
