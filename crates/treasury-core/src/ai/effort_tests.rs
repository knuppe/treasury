use super::*;

#[test]
fn maps_effort_per_engine() {
    assert!(supported(Provider::Anthropic, "claude-sonnet-4-5"));
    assert!(!supported(Provider::Anthropic, "claude-3-5-haiku-latest"));
    assert_eq!(
        anthropic_budget(Effort::High, "claude-opus-5-5"),
        Some(16_384)
    );
    assert_eq!(anthropic_budget(Effort::Low, "claude-opus-5-5"), None);
    assert_eq!(
        openai_fields(Provider::Openai, "gpt-5-mini", Effort::Max),
        Some(("reasoning_effort", json!("high")))
    );
    assert_eq!(
        openai_fields(Provider::Openai, "gpt-4o", Effort::High),
        None
    );
    assert_eq!(
        openai_fields(Provider::Xai, "grok-3-mini", Effort::Medium),
        Some(("reasoning_effort", json!("high")))
    );
    assert_eq!(openai_fields(Provider::Xai, "grok-4", Effort::High), None);
    assert_eq!(
        openai_fields(Provider::Openrouter, "x/y", Effort::Low),
        Some(("reasoning", json!({"effort": "low"})))
    );
    assert_eq!(gemini_budget("gemini-2.5-flash", Effort::Max), Some(24_576));
    assert_eq!(gemini_budget("gemini-2.5-pro", Effort::Max), Some(32_768));
    assert_eq!(gemini_budget("gemini-2.0-flash", Effort::High), None);
    assert_eq!(
        cli_args(Provider::ClaudeCode, Effort::Max),
        vec!["--effort", "max"]
    );
    assert_eq!(
        cli_args(Provider::GrokCli, Effort::Low),
        vec!["--reasoning-effort", "low"]
    );
    assert_eq!(
        cli_args(Provider::Codex, Effort::High),
        vec!["-c", "model_reasoning_effort=high"]
    );
    assert!(cli_args(Provider::GeminiCli, Effort::High).is_empty());
    assert!(cli_args(Provider::ClaudeCode, Effort::Default).is_empty());
    assert!(!supported(Provider::Ollama, "qwen3"));
}
