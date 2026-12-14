use super::*;

#[test]
fn endpoints_need_https_outside_localhost() {
    assert!(validate_endpoint("https://api.anthropic.com").is_ok());
    assert!(validate_endpoint("http://127.0.0.1:11434/v1").is_ok());
    assert!(validate_endpoint("http://localhost:1234/v1").is_ok());
    assert!(validate_endpoint("http://api.exemplo.com/v1").is_err());
    assert!(validate_endpoint("https://user:pw@exemplo.com").is_err());
    assert!(validate_endpoint("ftp://x").is_err());
}

#[test]
fn provider_catalog_is_consistent() {
    for p in ALL_PROVIDERS {
        assert_eq!(Provider::parse(p.as_str()).unwrap(), *p);
        let json = serde_json::to_value(p).unwrap();
        assert_eq!(json, p.as_str());
        if p.kind() == EngineKind::Cli && *p != Provider::CustomCli {
            assert!(p.default_template().unwrap().contains("{prompt}"));
            assert!(p.binary().is_some());
        }
    }
    // Claude Code: strict MCP and only Treasury's tools.
    assert!(CLAUDE_CODE_TEMPLATE.contains("--strict-mcp-config"));
    assert!(CLAUDE_CODE_TEMPLATE.contains("mcp__treasury__*"));
}
