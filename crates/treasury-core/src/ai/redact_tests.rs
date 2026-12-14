use super::*;

#[test]
fn masks_sensitive_data_and_keeps_amounts() {
    let src = "Titular: Ana, CPF 123.456.789-09, e-mail ana@exemplo.com, tel (11) 98765-4321.\n\
               Agência 1234 Conta 56789-0 · Cartão 4111 1111 1111 1111 · CNPJ 12.345.678/0001-95\n\
               Compra PADARIA R$ 1.234,56 em 14/10/2026; protocolo 2026101400012345";
    let (out, n) = redact(src);
    assert!(!out.contains("123.456.789-09"), "{out}");
    assert!(out.contains("[CPF]"));
    assert!(out.contains("[e-mail]") && out.contains("[telefone]"));
    assert!(out.contains("[cartão final 1111]"));
    assert!(out.contains("[CNPJ]"));
    assert!(
        out.contains("Agência [final 34]") && out.contains("Conta [final 90]"),
        "{out}"
    );
    assert!(
        out.contains("R$ 1.234,56") && out.contains("14/10/2026"),
        "amounts and dates are kept"
    );
    assert!(n >= 6);
    // A number that fails the Luhn check is not treated as a card.
    let (o2, _) = redact("Pedido 1234567890123");
    assert!(o2.contains("1234567890123"));
}
