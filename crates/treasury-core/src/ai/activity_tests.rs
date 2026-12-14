use super::*;

fn ev(seq: u64, secs: u32, event: JobEventKind) -> JobEvent {
    JobEvent {
        seq,
        at: format!("2026-10-15T12:00:{secs:02}.000Z"),
        event,
    }
}

fn text(t: &str) -> JobEventKind {
    JobEventKind::Text { delta: t.into() }
}

fn call(name: &str) -> JobEventKind {
    JobEventKind::ToolCall {
        name: name.into(),
        summary: "{\"month\":\"2026-10\"}".into(),
    }
}

fn result(name: &str, ok: bool) -> JobEventKind {
    JobEventKind::ToolResult {
        name: name.into(),
        ok,
        summary: if ok { "3 contas." } else { "Não encontrado." }.into(),
    }
}

#[test]
fn narration_before_tools_goes_to_reasoning_and_answer_is_the_last_text() {
    let events = vec![
        ev(
            1,
            0,
            JobEventKind::Reasoning {
                delta: "Preciso das ".into(),
            },
        ),
        ev(
            2,
            1,
            JobEventKind::Reasoning {
                delta: "contas.".into(),
            },
        ),
        ev(3, 2, text("Vou consultar ")),
        ev(4, 2, text("as contas.")),
        ev(5, 3, call("list_accounts")),
        ev(6, 4, result("list_accounts", true)),
        ev(7, 5, text("\n\n")),
        ev(8, 6, call("get_account_balance")),
        ev(9, 7, result("get_account_balance", false)),
        ev(10, 12, text("Vocês têm ")),
        ev(11, 13, text("3 contas.")),
        ev(
            12,
            14,
            JobEventKind::Proposal {
                proposal_id: "p1".into(),
                tool: "create_rule".into(),
                command: "rules.create".into(),
            },
        ),
    ];
    let p = split(&events);
    assert_eq!(p.answer, "Vocês têm 3 contas.");
    assert_eq!(
        p.reasoning,
        "Preciso das contas.\n\nVou consultar as contas."
    );
    assert_eq!(p.reasoning_ms, Some(12_000));
    assert_eq!(p.tools.len(), 2);
    assert_eq!(p.tools[0].args, "{\"month\":\"2026-10\"}");
    assert!(p.tools[0].ok && p.tools[0].summary == "3 contas.");
    assert!(!p.tools[1].ok && p.tools[1].summary == "Não encontrado.");
    assert_eq!(p.proposals, vec!["p1".to_string()]);
}

#[test]
fn plain_answer_has_no_activity_and_engines_without_reasoning_still_work() {
    let p = split(&[ev(1, 0, text("Oi")), ev(2, 1, text("!"))]);
    assert_eq!(p.answer, "Oi!");
    assert_eq!(p.reasoning, "");
    assert_eq!(p.reasoning_ms, None);
    assert!(p.tools.is_empty());
    assert_eq!(split(&[]), ReplyParts::default());
}

#[test]
fn last_narration_becomes_answer_when_nothing_follows_the_tools() {
    let p = split(&[
        ev(1, 0, text("Primeiro passo.")),
        ev(2, 1, call("a")),
        ev(3, 2, text("Anotei o caminho.")),
        ev(4, 3, call("remember_procedure")),
        ev(5, 4, result("remember_procedure", true)),
    ]);
    assert_eq!(p.answer, "Anotei o caminho.");
    assert_eq!(p.reasoning, "Primeiro passo.");
    assert_eq!(p.reasoning_ms, Some(4_000));
}

#[test]
fn fallback_discards_partial_text_of_the_failed_engine() {
    let p = split(&[
        ev(1, 0, text("Resposta pela metade")),
        ev(
            2,
            1,
            JobEventKind::Fallback {
                engine_id: "e1".into(),
                engine_name: "A".into(),
                reason: "rede".into(),
            },
        ),
        ev(3, 2, text("Resposta completa.")),
    ]);
    assert_eq!(p.answer, "Resposta completa.");
    assert_eq!(p.reasoning, "");
}

#[test]
fn reasoning_is_capped() {
    let long = "x".repeat(MAX_REASONING + 50);
    let p = split(&[
        ev(1, 0, JobEventKind::Reasoning { delta: long }),
        ev(2, 1, text("ok")),
    ]);
    assert_eq!(p.reasoning.chars().count(), MAX_REASONING);
    assert!(p.reasoning.ends_with('…'));
}
