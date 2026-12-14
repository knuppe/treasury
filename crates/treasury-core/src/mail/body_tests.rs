use super::*;

#[test]
fn purchase_and_pix_notices() {
    let d = read(
        "Olá! Compra de R$ 45,90 APROVADA em PADARIA PAO QUENTE no cartão final 1234 em 18/10/2026 às 10:21.",
        Some(2026),
    )
    .unwrap();
    assert_eq!(d.kind, DraftKind::Purchase);
    assert_eq!(d.amount, -4_590);
    assert_eq!(d.description, "PADARIA PAO QUENTE");
    assert_eq!(d.card_last4.as_deref(), Some("1234"));
    assert_eq!(d.date.as_deref(), Some("2026-10-18"));

    let d = read(
        "Você fez uma compra de R$ 1.234,56 em MAGAZINE EXEMPLO",
        Some(2026),
    )
    .unwrap();
    assert_eq!(d.amount, -123_456);
    assert_eq!(d.description, "MAGAZINE EXEMPLO");

    let p = read(
        "Você recebeu um Pix de R$ 100,00 de Maria Souza em 19/10.",
        Some(2026),
    )
    .unwrap();
    assert_eq!(p.kind, DraftKind::PixIn);
    assert_eq!(p.amount, 10_000);
    assert_eq!(p.description, "Pix recebido de Maria Souza");
    assert_eq!(p.date.as_deref(), Some("2026-10-19"));

    let o = read("Pix enviado: R$ 50,00 para João Lima.", Some(2026)).unwrap();
    assert_eq!((o.kind, o.amount), (DraftKind::PixOut, -5_000));
    assert_eq!(o.description, "Pix para João Lima");

    assert!(read("Sua fatura de R$ 900,00 está disponível", Some(2026)).is_none());
}

#[test]
fn user_template() {
    let t = BodyTemplate {
        pattern: r"Débito de (?P<valor>R\$\s*[\d.,]+) - (?P<descricao>[^\n]+)".into(),
        direction: None,
        account_id: Some("acc".into()),
    };
    validate_template(&t).unwrap();
    let d = read_template(
        &t,
        "Aviso: Débito de R$ 89,90 - CONTA DE LUZ\nem 05/10/2026",
        Some(2026),
    )
    .unwrap();
    assert_eq!((d.amount, d.description.as_str()), (-8_990, "CONTA DE LUZ"));
    assert_eq!(d.date.as_deref(), Some("2026-10-05"));
    assert!(
        validate_template(&BodyTemplate {
            pattern: "sem grupo".into(),
            ..Default::default()
        })
        .is_err()
    );
}
