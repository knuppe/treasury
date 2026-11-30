use serde_json::json;

use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

fn db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    (dir, db)
}

fn var(key: &str, value: Option<&str>, secret: bool) -> VarInput {
    VarInput {
        key: key.into(),
        value: value.map(str::to_string),
        secret,
    }
}

fn input(command: &str, args: Vec<String>, env: Vec<VarInput>) -> ServerInput {
    ServerInput {
        id: None,
        name: "celular".into(),
        label: "Celular".into(),
        transport: Transport::Stdio,
        command: Some(command.into()),
        args,
        url: None,
        env,
        headers: vec![],
        enabled: true,
        auto_approve: false,
    }
}

#[test]
fn secrets_stay_in_the_secret_table_and_never_come_back() {
    let (_d, db) = db();
    let (c, k) = (db.conn(), db.key());
    let s = save(
        c,
        k,
        &input(
            "npx",
            vec!["-y".into(), "servidor-exemplo".into()],
            vec![
                var("FAKE_TOKEN", Some("tok-exemplo-1234"), true),
                var("MODO", Some("teste"), false),
            ],
        ),
    )
    .unwrap();
    let raw: String = c
        .query_row(
            "SELECT env FROM ai_mcp_server WHERE id = ?1",
            [&s.id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!raw.contains("tok-exemplo-1234"), "{raw}");
    let token = s.env.iter().find(|v| v.key == "FAKE_TOKEN").unwrap();
    assert!(token.secret && token.set && token.value.is_none());
    assert_eq!(token.hint.as_deref(), Some("…1234"));
    assert!(
        !serde_json::to_string(&list(c, k).unwrap())
            .unwrap()
            .contains("tok-exemplo-1234")
    );
    // Editing without the value keeps the secret; the resolved one has the value to connect.
    let mut edit = input("npx", vec![], vec![var("FAKE_TOKEN", None, true)]);
    edit.id = Some(s.id.clone());
    let s2 = save(c, k, &edit).unwrap();
    let r = resolve(c, k, &s2).unwrap();
    assert_eq!(r.env[0].1.as_str(), "tok-exemplo-1234");
    // A new secret without a value is rejected; so are a repeated name and "treasury".
    let mut bad = input("npx", vec![], vec![var("OUTRO", None, true)]);
    bad.id = Some(s.id.clone());
    assert!(save(c, k, &bad).is_err());
    let mut dup = input("x", vec![], vec![]);
    dup.label = "Outro".into();
    assert!(save(c, k, &dup).is_err(), "repeated name");
    dup.name = "treasury".into();
    assert!(save(c, k, &dup).is_err());
    let mut http = input("", vec![], vec![]);
    http.name = "remoto".into();
    http.transport = Transport::Http;
    http.url = Some("http://exemplo.com/mcp".into());
    assert!(save(c, k, &http).is_err(), "http only on localhost");
    http.url = Some("https://exemplo.com/mcp".into());
    http.headers = vec![var("Authorization", Some("Bearer tok-exemplo-9999"), true)];
    assert!(save(c, k, &http).is_ok());
    // Deleting takes the secrets along.
    delete(c, k, &s.id).unwrap();
    let n: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM secret WHERE id LIKE ?1",
            [format!("mcp_extra:{}:%", s.id)],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0);
}

/// Minimal MCP server in Python (stdio), to test the connection end to end. Without
/// `python3` on the machine, the test does not run.
pub(crate) const FAKE_SERVER: &str = r#"
import json, os, sys
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    method, mid = msg.get("method"), msg.get("id")
    if mid is None:
        continue
    if method == "initialize":
        result = {"protocolVersion": msg["params"]["protocolVersion"], "capabilities": {"tools": {}},
                  "serverInfo": {"name": "fake", "version": "1.0"}}
    elif method == "tools/list":
        result = {"tools": [{"name": "echo", "description": "Repete o texto",
                             "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}}}]}
    elif method == "tools/call":
        text = msg["params"].get("arguments", {}).get("text", "")
        result = {"content": [{"type": "text", "text": "eco: " + text + " " + os.environ.get("FAKE_TOKEN", "")}]}
    else:
        result = {}
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": mid, "result": result}) + "\n")
    sys.stdout.flush()
"#;

#[test]
fn stdio_server_round_trip_with_the_secret_in_the_environment() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let (d, db) = db();
    let script = d.path().join("fake_mcp.py");
    std::fs::write(&script, FAKE_SERVER).unwrap();
    let (c, k) = (db.conn(), db.key());
    save(
        c,
        k,
        &input(
            "python3",
            vec![script.to_string_lossy().into_owned()],
            vec![var("FAKE_TOKEN", Some("tok-exemplo-1234"), true)],
        ),
    )
    .unwrap();
    let servers = enabled(c, k).unwrap();
    let t = test(&servers[0]).unwrap();
    assert_eq!(t.server_info.as_deref(), Some("fake 1.0"));
    assert_eq!(t.tools[0].name, "echo");
    let tb = Toolbox::open(&servers);
    let defs = tb.defs();
    assert_eq!(defs[0].name, "celular-echo");
    assert!(defs[0].description.contains("External MCP server"));
    assert!(
        tb.prompt_line(None)
            .contains("each call asks the user first")
    );
    let grok = tb.prompt_line(Some(CliNaming::Grok));
    assert!(grok.contains("`treasury__celular-echo`"), "{grok}");
    assert!(
        tb.prompt_line(Some(CliNaming::Claude))
            .contains("`mcp__treasury__celular-echo`")
    );
    let (session, original) = tb.find("celular-echo").unwrap();
    let (text, err) = session.call(original, json!({"text": "oi"})).unwrap();
    assert!(!err);
    assert_eq!(text, "eco: oi tok-exemplo-1234");
}

#[test]
fn tool_names_are_prefixed_and_clean() {
    assert_eq!(tool_name("celular", "abrir app"), "celular-abrir_app");
    assert_eq!(
        tool_name("celular", "ui__tree"),
        "celular-ui_tree",
        "no `__`, which Grok does not call"
    );
    assert_eq!(tool_name("x", &"a".repeat(100)).chars().count(), 48);
}

#[test]
fn cli_mcps_are_off_by_default_and_listed_by_name() {
    use crate::ai::engine::Provider;
    let (_d, db) = db();
    let c = db.conn();
    assert!(allowed_cli_mcps(c).unwrap().is_empty());
    let found = vec![
        (
            Provider::ClaudeCode,
            vec!["rea".to_string(), "github".to_string()],
        ),
        (Provider::GrokCli, vec!["rea".to_string()]),
    ];
    let set = set_allowed_cli_mcps(c, &["rea".into(), "treasury".into(), " rea ".into()]).unwrap();
    assert_eq!(set, vec!["rea"], "no repeats and without Treasury");
    let list = cli_user_mcps(&found, &allowed_cli_mcps(c).unwrap());
    assert_eq!(list.len(), 2);
    let rea = list.iter().find(|m| m.name == "rea").unwrap();
    assert!(rea.allowed);
    assert_eq!(rea.clis, vec![Provider::ClaudeCode, Provider::GrokCli]);
    assert!(!list.iter().find(|m| m.name == "github").unwrap().allowed);
}

#[test]
fn result_text_keeps_text_and_marks_the_rest() {
    let v = json!({"content": [
        {"type": "text", "text": "ok"},
        {"type": "image", "data": "AAAA", "mimeType": "image/png"}
    ]});
    assert_eq!(result_text(&v), "ok\n[image omitted]");
    let v = json!({"content": [], "structuredContent": {"a": 1}});
    assert_eq!(result_text(&v), "{\"a\":1}");
    let long = json!({"content": [{"type": "text", "text": "x".repeat(MAX_RESULT_CHARS + 10)}]});
    assert!(result_text(&long).ends_with("[truncated]"));
}
