use super::*;

fn pdf(text: &str) -> Identification {
    identify(&Doc {
        format: LayoutFormat::Pdf,
        text,
        headers: &[],
    })
}

#[test]
fn identifies_known_layouts_and_refuses_unknown_versions() {
    let cols = include_str!("pension/fixtures/quanta_extrato.txt");
    let glued = include_str!("pension/fixtures/quanta_pdf_extract.txt");
    assert_eq!(pdf(cols).layout.unwrap().id, "pension.quanta.v1-colunas");
    assert_eq!(pdf(glued).layout.unwrap().id, "pension.quanta.v1-colado");
    // Same subject, new layout: recognizes the subject and warns, without a layout.
    let novo = "Extrato Financeiro do Participante\nPlano X\nSaldo de cotas 10,000000";
    let id = pdf(novo);
    assert!(id.layout.is_none());
    assert_eq!(id.subject, Some(LayoutSubject::PensionStatement));
    let err = require(
        &Doc {
            format: LayoutFormat::Pdf,
            text: novo,
            headers: &[],
        },
        LayoutSubject::PensionStatement,
    )
    .unwrap_err();
    assert!(err.to_string().contains("versão nova"), "{err}");
    assert!(err.to_string().contains("Quanta"), "{err}");
    // Another subject.
    let err = require(
        &Doc {
            format: LayoutFormat::Pdf,
            text: "boleto qualquer",
            headers: &[],
        },
        LayoutSubject::PensionStatement,
    )
    .unwrap_err();
    assert!(err.to_string().contains("não reconheci"), "{err}");
    // CSV by the header.
    let headers: Vec<String> = [
        "Data",
        "Hora",
        "Movimentação",
        "Valor",
        "Meio de Pagamento",
        "Saldo",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let csv = identify(&Doc {
        format: LayoutFormat::Csv,
        text: "",
        headers: &headers,
    });
    let l = csv.layout.unwrap();
    assert_eq!(
        (l.id.as_str(), l.subject),
        ("csv.flash", LayoutSubject::BenefitStatement)
    );
    assert!(known(None).len() >= 8);
}

#[test]
fn problems_follow_the_locale() {
    use crate::i18n::{Locale, set_current};
    let novo = "Extrato Financeiro do Participante\nPlano X\nSaldo de cotas 10,000000";
    set_current(Locale::En);
    let id = pdf(novo);
    let note = agent_note(novo).unwrap();
    set_current(Locale::PtBr);
    let problem = id.problem.unwrap();
    assert!(
        problem.starts_with("the file looks like a pension statement, but doesn't match"),
        "{problem}"
    );
    assert!(problem.contains("v1 (2023), text in columns"), "{problem}");
    assert!(note.starts_with("[Warning: the file looks like"), "{note}");
    assert!(
        pdf(novo)
            .problem
            .unwrap()
            .starts_with("o arquivo parece um extrato de previdência")
    );
}
