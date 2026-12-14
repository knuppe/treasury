use super::*;
use serde_json::json;

#[test]
fn only_the_official_link_and_text_in_parts() {
    assert!(official_link(
        "https://www.rad.cvm.gov.br/ENET/frmDownloadDocumento.aspx?Tela=ext&numProtocolo=1"
    ));
    assert!(!official_link("http://www.rad.cvm.gov.br/x"));
    assert!(!official_link("https://rad.cvm.gov.br.exemplo.invalid/x"));
    let (html, ocr) =
        extract(b"<html><body><p>Fato   relevante</p>\n\n\n<p>Texto</p></body></html>").unwrap();
    assert!(!ocr);
    assert!(html.contains("Fato relevante") && html.contains("Texto"));
    let text = "a".repeat(1200);
    let (p, next, total) = chunk(&text, 0, 500);
    assert_eq!((p.len(), next, total), (500, Some(500), 1200));
    let (p, next, _) = chunk(&text, 1000, 500);
    assert_eq!((p.len(), next), (200, None));
}

#[test]
fn reads_a_captured_document_for_the_agent() {
    let dir = tempfile::tempdir().unwrap();
    let api = crate::api::Api::new_unlocked_process(
        crate::paths::TreasuryPaths::with_root(dir.path().join(".t")).unwrap(),
    )
    .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    api.with_session(|s, _| {
        s.db.conn().execute(
            "INSERT INTO corporate_document (id, issuer_id, company_name, category, subject, delivered_at, link, source, fetched_at)
                 VALUES ('doc-1', '00000000000100', 'EXEMPLO ENERGIA S.A.', 'Fato Relevante', 'Aprovação de dividendos', '2026-10-26',
                         'https://www.rad.cvm.gov.br/ENET/frmDownloadDocumento.aspx?numProtocolo=1', 'cvm_ipe', 'x')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    remember("doc-1", &format!("Fato relevante.\n{}", "x".repeat(30_000)));
    let r = api
        .call(
            "research.document_read",
            json!({"id": "doc-1", "limit": 1000}),
        )
        .unwrap();
    assert_eq!(r["category"], "Fato Relevante");
    assert!(r["text"].as_str().unwrap().starts_with("Fato relevante."));
    assert_eq!(r["next_offset"], 1000);
    assert_eq!(r["total_chars"], 30_016);
    // The agent (read access) also reads.
    let ai = crate::api::Actor::Mcp {
        client: "agente".into(),
        read_only: true,
    };
    let r = api
        .call_as(
            &ai,
            "research.document_read",
            json!({"id": "doc-1", "offset": 30_000}),
        )
        .unwrap();
    assert!(r["next_offset"].is_null());
    assert!(
        api.call("research.document_read", json!({"id": "nao-existe"}))
            .is_err()
    );
}
