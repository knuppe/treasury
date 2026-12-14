use serde_json::json;

use super::*;
use crate::ai::conversation::{NewMessage, ToolCallBrief};
use crate::ai::routing::AiTask;
use crate::api::{Actor, Api};
use crate::paths::TreasuryPaths;

const KEY: &str = "sk-proj-AbCdEf0123456789xyzXYZ";

fn setup() -> (tempfile::TempDir, Api, String) {
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    let id = api
        .with_session(|s, _| {
            let c = s.db.conn();
            crate::ai::secret::set(c, s.db.key(), "ai_engine:x", KEY)?;
            let id = crate::ai::conversation::create(c, AiTask::Chat, "Quanto gastei em mercado?")?;
            let none: &[ToolCallBrief] = &[];
            crate::ai::conversation::add(
                c,
                &id,
                &NewMessage {
                    role: "user",
                    content: &format!(
                        "Quanto gastei em mercado? Minha chave é {KEY} e a do Groq gsk_abcdefghijklmnopqrstuvwxyz0123; senha: hunter2222 🙂"
                    ),
                    engine_id: None,
                    engine_name: None,
                    tool_calls: none,
                    proposal_ids: &[],
                    reasoning: None,
                    reasoning_ms: None,
                },
            )?;
            let tools = [ToolCallBrief {
                name: "get_spending".into(),
                args: "{\"month\":\"2026-10\"}".into(),
                summary: "R$ 1.234,56 em Mercado".into(),
                ok: true,
            }];
            crate::ai::conversation::add(
                c,
                &id,
                &NewMessage {
                    role: "assistant",
                    content: "Em outubro você gastou **R$ 1.234,56** em mercado.",
                    engine_id: None,
                    engine_name: Some("Motor de teste"),
                    tool_calls: &tools,
                    proposal_ids: &[],
                    reasoning: Some("pensamento interno"),
                    reasoning_ms: Some(900),
                },
            )?;
            Ok(id)
        })
        .unwrap();
    (dir, api, id)
}

#[test]
fn exports_markdown_and_pdf_without_secrets() {
    let (dir, api, id) = setup();
    let md_path = dir.path().join("conversa.md");
    let r = api
        .call(
            "ai.conversations.export",
            json!({"id": id, "format": "markdown", "path": md_path.display().to_string()}),
        )
        .unwrap();
    let md = std::fs::read_to_string(&md_path).unwrap();
    assert!(md.starts_with("# Quanto gastei em mercado?"), "{md}");
    assert!(
        md.contains("## Você ·") && md.contains("## Agente (Motor de teste) ·"),
        "{md}"
    );
    assert!(md.contains("R$ 1.234,56"), "{md}");
    assert!(
        md.contains("`get_spending`: R$ 1.234,56 em Mercado"),
        "{md}"
    );
    // Secrets out: the one stored in the vault, the key-looking one, the labeled password.
    assert!(
        !md.contains(KEY) && !md.contains("gsk_") && !md.contains("hunter2222"),
        "{md}"
    );
    assert!(md.contains("senha: [segredo]"), "{md}");
    assert_eq!(r["redacted"], 3);
    // Reasoning and tool parameters are not included.
    assert!(
        !md.contains("pensamento interno") && !md.contains("2026-10\""),
        "{md}"
    );

    let pdf_path = dir.path().join("conversa.pdf");
    let r = api
        .call(
            "ai.conversations.export",
            json!({"id": id, "format": "pdf", "path": pdf_path.display().to_string()}),
        )
        .unwrap();
    let bytes = std::fs::read(&pdf_path).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert_eq!(r["pages"], 1);
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains("sk-proj") && !text.contains("hunter2222"));
    assert!(text.contains("Quanto gastei em mercado"));

    // Only the interface exports, and never into Treasury's own folders.
    let mcp = Actor::Mcp {
        client: "agente".into(),
        read_only: false,
    };
    let e = api
        .call_as(
            &mcp,
            "ai.conversations.export",
            json!({"id": id, "format": "markdown", "path": dir.path().join("x.md").display().to_string()}),
        )
        .unwrap_err();
    assert!(matches!(e, crate::Error::Forbidden(_)), "{e}");
    let inside = dir.path().join(".t").join("x.md");
    assert!(
        api.call(
            "ai.conversations.export",
            json!({"id": id, "format": "markdown", "path": inside.display().to_string()}),
        )
        .is_err()
    );
}

#[test]
fn long_words_and_many_lines_paginate() {
    let mut md = String::from("# Título\n\n");
    for i in 0..200 {
        md.push_str(&format!(
            "Linha {i} com um link https://exemplo.com/{}\n\n",
            "a".repeat(150)
        ));
    }
    let (bytes, pages) = pdf(&md, "Título");
    assert!(pages > 3, "{pages}");
    assert!(bytes.starts_with(b"%PDF"));
}
