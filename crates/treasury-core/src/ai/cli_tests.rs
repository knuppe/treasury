use super::*;

fn vars(model: &str) -> HashMap<&'static str, String> {
    HashMap::from([
        ("prompt", "Qual o saldo? \"aspas\" {model}".to_string()),
        ("mcp_config", "/tmp/x/mcp.json".to_string()),
        ("model", model.to_string()),
        ("workdir", "/tmp/w".to_string()),
    ])
}

#[test]
fn expands_without_shell_and_drops_empty_groups() {
    let argv = expand(super::super::engine::CLAUDE_CODE_TEMPLATE, &vars("")).unwrap();
    assert_eq!(argv[0], "claude");
    assert_eq!(argv[1], "-p");
    assert_eq!(
        argv[2], "Qual o saldo? \"aspas\" {model}",
        "prompt is a single argument and is not expanded again"
    );
    assert!(!argv.contains(&"--model".to_string()));
    assert!(argv.contains(&"mcp__treasury__*".to_string()));
    assert!(argv.contains(&"--strict-mcp-config".to_string()));
    let argv = expand(super::super::engine::CLAUDE_CODE_TEMPLATE, &vars("sonnet")).unwrap();
    let i = argv.iter().position(|a| a == "--model").unwrap();
    assert_eq!(argv[i + 1], "sonnet");
    let codex = expand(super::super::engine::CODEX_TEMPLATE, &vars("")).unwrap();
    assert!(codex.contains(&"read-only".to_string()));
    assert!(codex.contains(&"mcp_servers.treasury=/tmp/x/mcp.json".to_string()));
    assert!(split_template("a \"b").is_err());
    assert!(split_template("a [b").is_err());
}

#[test]
fn parses_claude_stream_json() {
    let a = parse_stream_json(
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Olá"},{"type":"tool_use","name":"mcp__treasury__get_dashboard","input":{}}]}}"#,
    );
    assert_eq!(a, vec![CliEvent::Text("Olá".into())]);
    let r = parse_stream_json(
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Fim","usage":{"input_tokens":10,"output_tokens":5}}"#,
    );
    assert_eq!(
        r,
        vec![
            CliEvent::Usage(Tokens {
                input: 10,
                output: 5,
                cached: 0,
                cache_write: 0
            }),
            CliEvent::Final {
                text: "Fim".into(),
                is_error: false
            }
        ]
    );
    assert!(parse_stream_json("não é json").is_empty());
}

#[test]
fn codex_inline_toml_escapes() {
    let dir = tempfile::tempdir().unwrap();
    let t = McpTarget {
        command: Path::new("/Apps/Treasury \"x\"/treasury"),
        home: None,
        token_file: Path::new("/r/t"),
    };
    let off = CliPolicy::default();
    let v = write_mcp_config(Provider::Codex, &t, dir.path(), dir.path(), &off).unwrap();
    assert!(v.starts_with("{command=\"/Apps/Treasury \\\"x\\\"/treasury\""));
    assert!(v.contains("TREASURY_MCP_TOKEN_FILE=\"/r/t\""));
    let p = write_mcp_config(Provider::ClaudeCode, &t, dir.path(), dir.path(), &off).unwrap();
    let cfg: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!(cfg["mcpServers"]["treasury"]["args"], json!(["mcp"]));
    let g = write_mcp_config(Provider::GeminiCli, &t, dir.path(), dir.path(), &off).unwrap();
    assert!(Path::new(&g).ends_with(".gemini/settings.json"));
    // Without computer access, the Gemini CLI does not read files; with access, read-only.
    let cfg: Value = serde_json::from_slice(&std::fs::read(&g).unwrap()).unwrap();
    let excluded: Vec<&str> = cfg["excludeTools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(excluded.contains(&"read_file") && excluded.contains(&"run_shell_command"));
    let on = CliPolicy {
        computer_access: true,
        home: None,
        ..Default::default()
    };
    let g = write_mcp_config(Provider::GeminiCli, &t, dir.path(), dir.path(), &on).unwrap();
    let cfg: Value = serde_json::from_slice(&std::fs::read(&g).unwrap()).unwrap();
    let excluded = cfg["excludeTools"].to_string();
    assert!(!excluded.contains("read_file"), "{excluded}");
    assert!(excluded.contains("run_shell_command") && excluded.contains("write_file"));
}

fn argv(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn value_after<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
    let Some(i) = args.iter().position(|a| a == flag) else {
        return vec![];
    };
    args[i + 1..]
        .iter()
        .take_while(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect()
}

#[test]
fn claude_code_gets_no_native_tools_even_with_an_edited_template() {
    let home = CliPolicy {
        computer_access: false,
        home: Some(PathBuf::from("/Users/ana")),
        ..Default::default()
    };
    // Template edited by the user, allowing everything.
    let edited = argv(&[
        "claude",
        "-p",
        "Pedido",
        "--dangerously-skip-permissions",
        "--allowedTools",
        "Bash",
        "Read",
        "--permission-mode",
        "bypassPermissions",
        "--add-dir=/",
        "--tools",
        "default",
        "--output-format",
        "stream-json",
    ]);
    let out = restrict_argv(Provider::ClaudeCode, edited, &home);
    assert_eq!(&out[..3], &argv(&["claude", "-p", "Pedido"])[..]);
    for gone in [
        "--dangerously-skip-permissions",
        "bypassPermissions",
        "--add-dir=/",
        "default",
        "--permission-mode",
    ] {
        assert!(!out.contains(&gone.to_string()), "{gone} in {out:?}");
    }
    assert_eq!(value_after(&out, "--tools"), vec![""]);
    assert_eq!(
        value_after(&out, "--allowedTools"),
        vec!["mcp__treasury__*"]
    );
    assert!(value_after(&out, "--disallowedTools").contains(&"Bash"));
    assert!(out.contains(&"--strict-mcp-config".to_string()));
    assert!(out.contains(&"stream-json".to_string()));
    assert!(out.contains(&"--no-session-persistence".to_string()));
    assert!(!out.contains(&"--add-dir".to_string()));
    // The default template, expanded, stays the same where it matters.
    let std = expand(super::super::engine::CLAUDE_CODE_TEMPLATE, &vars("")).unwrap();
    let out = restrict_argv(Provider::ClaudeCode, std, &home);
    assert_eq!(out.iter().filter(|a| *a == "--tools").count(), 1);
    assert_eq!(value_after(&out, "--tools"), vec![""]);
    assert_eq!(out[2], "Qual o saldo? \"aspas\" {model}");
}

#[test]
fn computer_access_opt_in_only_adds_read_tools() {
    let on = CliPolicy {
        computer_access: true,
        home: Some(PathBuf::from("/Users/ana")),
        ..Default::default()
    };
    let std = expand(super::super::engine::CLAUDE_CODE_TEMPLATE, &vars("")).unwrap();
    let out = restrict_argv(Provider::ClaudeCode, std, &on);
    assert_eq!(value_after(&out, "--tools"), vec!["Read,Glob,Grep"]);
    assert_eq!(
        value_after(&out, "--allowedTools"),
        vec!["mcp__treasury__*", "Read", "Glob", "Grep"]
    );
    assert_eq!(value_after(&out, "--add-dir"), vec!["/Users/ana"]);
    assert!(value_after(&out, "--disallowedTools").contains(&"Bash"));
    // Gemini: reads the home folder; Codex stays read-only.
    let g = restrict_argv(
        Provider::GeminiCli,
        argv(&["gemini", "--yolo", "-p", "oi"]),
        &on,
    );
    // The allowed-MCPs list comes back even if it is not in the template (Treasury only).
    assert_eq!(
        g,
        argv(&[
            "gemini",
            "--include-directories",
            "/Users/ana",
            "--allowed-mcp-server-names",
            "treasury",
            "-p",
            "oi"
        ])
    );
    let c = restrict_argv(
        Provider::Codex,
        argv(&[
            "codex",
            "exec",
            "--dangerously-bypass-approvals-and-sandbox",
            "--sandbox",
            "danger-full-access",
            "oi",
        ]),
        &on,
    );
    assert_eq!(c, argv(&["codex", "exec", "--sandbox", "read-only", "oi"]));
    // Without access granted, Codex has no shell or reading of images from disk.
    let off = CliPolicy {
        computer_access: false,
        home: Some(PathBuf::from("/Users/ana")),
        ..Default::default()
    };
    let c = restrict_argv(Provider::Codex, argv(&["codex", "exec", "oi"]), &off);
    assert_eq!(
        c,
        argv(&[
            "codex",
            "-c",
            "features.shell_tool=false",
            "-c",
            "tools.view_image=false",
            "exec",
            "--sandbox",
            "read-only",
            "oi"
        ])
    );
    // Unknown CLIs: the template belongs to the user.
    let custom = argv(&["minha-cli", "--yolo", "{prompt}"]);
    assert_eq!(
        restrict_argv(Provider::CustomCli, custom.clone(), &on),
        custom
    );
}

#[test]
fn the_prompt_never_goes_on_the_command_line() {
    let dir = tempfile::tempdir().unwrap();
    let prompt = "Saldo da conta 1234: R$ 9.999,00";
    let none: &[super::super::agent::CliImage] = &[];
    // Claude Code with stream-json: input message on standard input.
    let mut a = argv(&["claude", "-p", prompt, "--output-format", "stream-json"]);
    let stdin = send_prompt(Provider::ClaudeCode, &mut a, prompt, none, dir.path())
        .unwrap()
        .unwrap();
    assert!(!a.iter().any(|x| x == prompt));
    assert_eq!(&a[1..3], &argv(&["--input-format", "stream-json"])[..]);
    assert!(String::from_utf8(stdin).unwrap().contains("R$ 9.999,00"));
    // Without stream-json: the plain text on standard input.
    let mut a = argv(&["claude", "-p", prompt]);
    let stdin = send_prompt(Provider::ClaudeCode, &mut a, prompt, none, dir.path())
        .unwrap()
        .unwrap();
    assert_eq!(a, argv(&["claude", "-p"]));
    assert_eq!(stdin, prompt.as_bytes());
    // Codex: `-` and standard input.
    let mut a = argv(&["codex", "exec", "--sandbox", "read-only", prompt]);
    let stdin = send_prompt(Provider::Codex, &mut a, prompt, none, dir.path())
        .unwrap()
        .unwrap();
    assert_eq!(a.last().unwrap(), "-");
    assert_eq!(stdin, prompt.as_bytes());
    // Gemini: the request on standard input and only a reminder in -p.
    let mut a = argv(&["gemini", "-p", prompt]);
    let stdin = send_prompt(Provider::GeminiCli, &mut a, prompt, none, dir.path())
        .unwrap()
        .unwrap();
    assert_eq!(a, argv(&["gemini", "-p", GEMINI_STDIN_PROMPT]));
    assert!(stdin.starts_with(prompt.as_bytes()));
    // Grok: 0600 file in the job's private directory.
    let mut a = argv(&["grok", "--trust", "-p", prompt]);
    assert!(
        send_prompt(Provider::GrokCli, &mut a, prompt, none, dir.path())
            .unwrap()
            .is_none()
    );
    assert_eq!(&a[..3], &argv(&["grok", "--trust", "--prompt-file"])[..]);
    assert_eq!(std::fs::read_to_string(&a[3]).unwrap(), prompt);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&a[3]).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn stream_json_reasoning_and_native_tools() {
    let a = parse_stream_json(
        r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"Ver contas"},{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"/Users/ana/x.pdf"}},{"type":"tool_use","id":"t2","name":"mcp__treasury__list_accounts","input":{}}]}}"#,
    );
    assert_eq!(
        a,
        vec![
            CliEvent::Reasoning("Ver contas".into()),
            CliEvent::ToolUse {
                id: "t1".into(),
                name: "Read".into(),
                args: "{\"file_path\":\"/Users/ana/x.pdf\"}".into(),
            },
        ]
    );
    let r = parse_stream_json(
        r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"segredo do arquivo","is_error":false},{"type":"tool_result","tool_use_id":"t3","content":"Permission denied","is_error":true}]}}"#,
    );
    assert_eq!(
        r,
        vec![
            CliEvent::ToolResult {
                id: "t1".into(),
                is_error: false,
                summary: "concluída".into(),
            },
            CliEvent::ToolResult {
                id: "t3".into(),
                is_error: true,
                summary: "Permission denied".into(),
            },
        ]
    );
}

#[test]
fn grok_gets_treasury_mcp_and_denies_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let t = McpTarget {
        command: Path::new("/Applications/Treasury.app/Contents/MacOS/treasury"),
        home: None,
        token_file: Path::new("/tmp/x/token"),
    };
    let off = CliPolicy {
        user_mcps: vec!["github".into(), "treasury".into()],
        ..Default::default()
    };
    let p = write_mcp_config(Provider::GrokCli, &t, dir.path(), dir.path(), &off).unwrap();
    assert!(Path::new(&p).ends_with(".grok/config.toml"));
    let cfg: toml::Table = std::fs::read_to_string(&p).unwrap().parse().unwrap();
    let srv = &cfg["mcp_servers"]["treasury"];
    assert_eq!(srv["args"].as_array().unwrap()[0].as_str(), Some("mcp"));
    assert!(srv["env"].get(crate::mcp::TOKEN_FILE_ENV).is_some());

    let template = super::super::engine::GROK_CLI_TEMPLATE;
    let mut vars = HashMap::new();
    vars.insert("prompt", "oi".to_string());
    vars.insert("model", String::new());
    let mut argv0 = expand(template, &vars).unwrap();
    argv0.push("--always-approve".into());
    let out = restrict_argv(Provider::GrokCli, argv0, &off);
    assert!(out.contains(&"--trust".to_string()));
    assert!(!out.contains(&"--always-approve".to_string()));
    assert_eq!(value_after(&out, "--allow"), vec!["MCPTool(treasury__*)"]);
    let denied: Vec<&String> = out
        .windows(2)
        .filter(|w| w[0] == "--deny")
        .map(|w| &w[1])
        .collect();
    assert!(denied.iter().any(|d| *d == "Bash"));
    assert!(denied.iter().any(|d| *d == "MCPTool(github__*)"));
    assert!(!denied.iter().any(|d| d.contains("treasury")));
    // With the computer unlocked, reading comes back.
    let on = CliPolicy {
        computer_access: true,
        ..Default::default()
    };
    let out = restrict_argv(Provider::GrokCli, argv(&["grok", "-p", "oi"]), &on);
    assert!(!out.windows(2).any(|w| w[0] == "--deny" && w[1] == "Read"));
    assert_eq!(cli_env(Provider::GrokCli).len(), 2);
}

#[test]
fn user_mcps_stay_off_unless_the_user_allows_them() {
    let dir = tempfile::tempdir().unwrap();
    let t = McpTarget {
        command: Path::new("/Applications/Treasury.app/Contents/MacOS/treasury"),
        home: None,
        token_file: Path::new("/tmp/x/token"),
    };
    let policy = CliPolicy {
        user_mcps: vec!["github".into(), "rea".into(), "treasury".into()],
        allowed_mcps: vec!["rea".into()],
        ..Default::default()
    };
    // Grok: the one not allowed is turned off in the folder (does not even start) and
    // denied; the allowed one is permitted.
    let p = write_mcp_config(Provider::GrokCli, &t, dir.path(), dir.path(), &policy).unwrap();
    let cfg: toml::Table = std::fs::read_to_string(&p).unwrap().parse().unwrap();
    assert_eq!(
        cfg["mcp_servers"]["github"]["enabled"].as_bool(),
        Some(false)
    );
    assert!(cfg["mcp_servers"].get("rea").is_none());
    assert_eq!(
        cfg["mcp_servers"]["treasury"]["enabled"].as_bool(),
        Some(true)
    );
    let out = restrict_argv(Provider::GrokCli, argv(&["grok", "-p", "oi"]), &policy);
    assert!(
        out.windows(2)
            .any(|w| w[0] == "--deny" && w[1] == "MCPTool(github__*)")
    );
    assert!(
        out.windows(2)
            .any(|w| w[0] == "--allow" && w[1] == "MCPTool(rea__*)")
    );
    // Gemini: the allowed list is Treasury's, even with the edited template.
    let g = restrict_argv(
        Provider::GeminiCli,
        argv(&[
            "gemini",
            "--allowed-mcp-server-names",
            "github",
            "rea",
            "-p",
            "oi",
        ]),
        &policy,
    );
    let allowed: Vec<&String> = g
        .windows(2)
        .filter(|w| w[0] == "--allowed-mcp-server-names")
        .map(|w| &w[1])
        .collect();
    assert_eq!(allowed, vec!["treasury", "rea"], "{g:?}");
    assert!(!g.contains(&"github".to_string()));
    // Codex: only the one not allowed is turned off.
    let c = restrict_argv(Provider::Codex, argv(&["codex", "exec", "oi"]), &policy);
    assert!(c.contains(&"mcp_servers.github.enabled=false".to_string()));
    assert!(!c.iter().any(|a| a.contains("mcp_servers.rea")));
    // Claude Code: the allowed one goes into the conversation file and the allowed tools.
    let mut claude = policy.clone();
    claude
        .claude_user_mcps
        .insert("rea".into(), json!({"command": "npx", "args": ["rea"]}));
    let p = write_mcp_config(Provider::ClaudeCode, &t, dir.path(), dir.path(), &claude).unwrap();
    let cfg: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!(cfg["mcpServers"]["rea"]["command"], "npx");
    let out = restrict_argv(Provider::ClaudeCode, argv(&["claude", "-p", "x"]), &claude);
    assert_eq!(
        value_after(&out, "--allowedTools"),
        vec!["mcp__treasury__*", "mcp__rea__*"]
    );
    // With nothing allowed (the default), Claude Code is left with Treasury only.
    let p = write_mcp_config(
        Provider::ClaudeCode,
        &t,
        dir.path(),
        dir.path(),
        &CliPolicy::default(),
    )
    .unwrap();
    let cfg: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!(cfg["mcpServers"].as_object().unwrap().len(), 1);
}

#[test]
fn opencode_gets_only_treasury_mcp_in_its_own_server() {
    let dir = tempfile::tempdir().unwrap();
    let t = McpTarget {
        command: Path::new("/Applications/Treasury.app/Contents/MacOS/treasury"),
        home: None,
        token_file: Path::new("/tmp/x/token"),
    };
    let off = CliPolicy {
        user_mcps: vec!["github".into(), "treasury".into()],
        ..Default::default()
    };
    // 2.x: everything denied except `execute` (Code Mode) and Treasury's tools.
    let c = write_mcp_config(Provider::OpencodeCli, &t, dir.path(), dir.path(), &off).unwrap();
    let cfg: Value = serde_json::from_str(&c).unwrap();
    let perm = &cfg["permission"];
    assert_eq!(perm["*"], "deny");
    assert_eq!(perm["execute"], "allow");
    assert_eq!(perm["treasury*"], "allow");
    assert!(perm.get("read").is_none());
    assert_eq!(cfg["agent"]["build"]["permission"], *perm);
    let srv = &cfg["mcp"]["servers"]["treasury"];
    assert_eq!(srv["command"][1], "mcp");
    assert!(srv["environment"].get(crate::mcp::TOKEN_FILE_ENV).is_some());
    assert_eq!(cfg["mcp"]["servers"]["github"]["disabled"], true);
    assert_eq!(cfg["share"], "disabled");
    // Nothing on disk: the configuration goes through the environment variable.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    let env = config_env(Provider::OpencodeCli, &c);
    assert_eq!(env[0].0, "OPENCODE_CONFIG_CONTENT");
    // With the computer unlocked, only reading comes back.
    let on = CliPolicy {
        computer_access: true,
        ..Default::default()
    };
    let cfg: Value = serde_json::from_str(
        &write_mcp_config(Provider::OpencodeCli, &t, dir.path(), dir.path(), &on).unwrap(),
    )
    .unwrap();
    assert_eq!(cfg["permission"]["read"], "allow");
    assert!(cfg["permission"].get("shell").is_none());
    // 1.x: old MCP format.
    let v1 = CliPolicy {
        opencode_v1: true,
        ..off.clone()
    };
    let cfg: Value = serde_json::from_str(
        &write_mcp_config(Provider::OpencodeCli, &t, dir.path(), dir.path(), &v1).unwrap(),
    )
    .unwrap();
    assert_eq!(cfg["mcp"]["treasury"]["enabled"], true);
    assert_eq!(cfg["mcp"]["github"]["enabled"], false);

    let template = super::super::engine::OPENCODE_CLI_TEMPLATE;
    let mut vars = HashMap::new();
    vars.insert("prompt", "oi".to_string());
    vars.insert("model", "deepseek/deepseek-flash".to_string());
    let mut argv0 = expand(template, &vars).unwrap();
    argv0.extend(argv(&[
        "--auto",
        "--agent",
        "livre",
        "--server=http://x",
        "-f",
        "/etc/hosts",
    ]));
    let out = restrict_argv(Provider::OpencodeCli, argv0.clone(), &off);
    assert_eq!(
        out,
        argv(&[
            "opencode",
            "run",
            "--standalone",
            "--format",
            "json",
            "--model",
            "deepseek/deepseek-flash",
            "oi"
        ])
    );
    let out = restrict_argv(Provider::OpencodeCli, argv0, &v1);
    assert!(!out.contains(&"--standalone".to_string()));
    assert_eq!(value_after(&out, "--format"), vec!["json"]);
    assert_eq!(opencode_major("opencode v2.0.32"), Some(2));
    assert_eq!(opencode_major("1.14.3\n"), Some(1));
}

#[test]
fn opencode_prompt_goes_by_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let prompt = "Saldo da conta 1234: R$ 9.999,00";
    let none: &[super::super::agent::CliImage] = &[];
    let mut a = argv(&["opencode", "run", "--standalone", prompt]);
    let stdin = send_prompt(Provider::OpencodeCli, &mut a, prompt, none, dir.path())
        .unwrap()
        .unwrap();
    assert_eq!(a, argv(&["opencode", "run", "--standalone"]));
    assert_eq!(stdin, prompt.as_bytes());
}

#[test]
fn parses_opencode_json_events() {
    let text = r#"{"type":"text","part":{"type":"text","text":"Saldo: R$ 10"}}"#;
    assert_eq!(
        parse_opencode_json(text),
        vec![CliEvent::Text("Saldo: R$ 10".into())]
    );
    // `execute` (Code Mode) and Treasury tools: the MCP already reports them.
    let exec = r#"{"type":"tool_use","part":{"tool":"execute","callID":"c1","state":{"status":"completed","input":{"code":"return 1"}}}}"#;
    assert!(parse_opencode_json(exec).is_empty());
    let read = r#"{"type":"tool_use","part":{"tool":"read","callID":"c2","state":{"status":"error","input":{"filePath":"/x"},"error":"negado"}}}"#;
    let ev = parse_opencode_json(read);
    assert!(matches!(&ev[0], CliEvent::ToolUse { name, .. } if name == "read"));
    assert!(
        matches!(&ev[1], CliEvent::ToolResult { is_error: true, summary, .. } if summary == "negado")
    );
    let step = r#"{"type":"step_finish","part":{"tokens":{"input":196,"output":52,"reasoning":78,"cache":{"read":7680,"write":0}}}}"#;
    assert_eq!(
        parse_opencode_json(step),
        vec![CliEvent::Usage(Tokens {
            input: 7876,
            output: 130,
            cached: 7680,
            cache_write: 0
        })]
    );
    let err = r#"{"type":"error","error":{"type":"provider.no-route","message":"Model unavailable: x/y"}}"#;
    assert_eq!(
        parse_opencode_json(err),
        vec![CliEvent::Final {
            text: "Model unavailable: x/y".into(),
            is_error: true
        }]
    );
    assert!(parse_opencode_json("não é json").is_empty());
}

#[test]
fn reads_opencode_mcp_names_from_jsonc() {
    let v1 = r#"{
            // comment with "quotes"
            "$schema": "https://opencode.ai/config.json",
            "mcp": { "rea": {"type": "local", "command": ["npx"]}, /* outro */ "github": {"type": "remote", "url": "https://x//y"}, },
        }"#;
    assert_eq!(opencode_mcp_names(v1), vec!["github", "rea"]);
    let v2 = r#"{"mcp": {"servers": {"docs": {"type": "local", "command": ["x"]}}}}"#;
    assert_eq!(opencode_mcp_names(v2), vec!["docs"]);
    assert!(opencode_mcp_names("{").is_empty());
}

#[test]
fn codex_disables_user_mcps_and_claude_skips_user_settings() {
    let pol = CliPolicy {
        user_mcps: vec!["github".into(), "treasury".into(), "nome estranho".into()],
        ..Default::default()
    };
    let out = restrict_argv(
        Provider::Codex,
        argv(&["codex", "exec", "--skip-git-repo-check", "oi"]),
        &pol,
    );
    assert_eq!(
        &out[..3],
        &["codex", "-c", "mcp_servers.github.enabled=false"]
    );
    assert!(
        !out.iter()
            .any(|a| a.contains("treasury.enabled") || a.contains("estranho"))
    );
    assert_eq!(value_after(&out, "--sandbox"), vec!["read-only"]);

    let std = expand(super::super::engine::CLAUDE_CODE_TEMPLATE, &vars("")).unwrap();
    let mut edited = std.clone();
    edited.push("--setting-sources".into());
    edited.push("user,project".into());
    let out = restrict_argv(Provider::ClaudeCode, edited, &CliPolicy::default());
    assert_eq!(value_after(&out, "--setting-sources"), vec!["project"]);
    assert!(out.contains(&"--strict-mcp-config".to_string()));
}

#[test]
fn parses_mcp_servers_from_grok_inspect() {
    let text = "  Plugins (1)\n  └ chrome (user)\n\n  MCP Servers (3)\n  └ treasury (stdio)   config\n  └ chrome-devtools (stdio)  plugin: x\n  └ hearth-prd (stdio) ~/.claude.json [claude] [disabled]\n\n  LSP Servers (None)\n";
    assert_eq!(
        parse_inspect_mcps(text),
        vec!["treasury", "chrome-devtools", "hearth-prd"]
    );
}

#[test]
fn user_mcps_reads_server_names_only() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".grok")).unwrap();
    std::fs::write(
        dir.path().join(".grok/config.toml"),
        "[mcp_servers.github]\ncommand = \"x\"\n[mcp_servers.\"linear\"]\nurl = \"https://l\"\n",
    )
    .unwrap();
    let mut names = grok_config_mcps(Some(dir.path()));
    names.sort();
    assert_eq!(names, vec!["github", "linear"]);
    assert!(grok_config_mcps(Some(&dir.path().join("nada"))).is_empty());
}
