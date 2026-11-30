use super::*;
use crate::storage::Db;
use crate::vault::KDF_TEST;

#[test]
fn revoked_keys_can_be_deleted_and_leave_after_seven_days() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    let make = |name: &str| {
        create(
            c,
            &McpKeyCreateArgs {
                name: name.into(),
                scopes: vec![],
                expires_days: None,
            },
        )
        .unwrap()
        .info
        .id
    };
    let (ativa, recente, antiga) = (make("Ativa"), make("Recente"), make("Antiga"));
    // An active key cannot be deleted: it must be revoked first.
    assert_eq!(delete(c, &ativa).unwrap_err().code(), "invalid");
    assert_eq!(delete(c, "nao-existe").unwrap_err().code(), "not_found");
    revoke(c, &recente).unwrap();
    revoke(c, &antiga).unwrap();
    c.execute(
        "UPDATE mcp_api_key SET revoked_at = '2000-01-01T00:00:00.000Z' WHERE id = ?1",
        [&antiga],
    )
    .unwrap();
    // Revoked more than 7 days ago it goes away on its own; the recent one stays until someone
    // deletes it.
    assert_eq!(purge_revoked(c).unwrap(), 1);
    let names: Vec<String> = list(c).unwrap().into_iter().map(|k| k.name).collect();
    assert_eq!(names, ["Ativa", "Recente"]);
    delete(c, &recente).unwrap();
    let names: Vec<String> = list(c).unwrap().into_iter().map(|k| k.name).collect();
    assert_eq!(names, ["Ativa"]);
}

#[test]
fn create_verify_revoke_and_expire() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    let c = db.conn();
    let made = create(
        c,
        &McpKeyCreateArgs {
            name: "Agente da corretora".into(),
            scopes: vec![McpScope::Write],
            expires_days: None,
        },
    )
    .unwrap();
    assert!(made.key.starts_with("trsk_"));
    assert_eq!(made.info.scopes, vec![McpScope::Read, McpScope::Write]);
    let stored: String = c
        .query_row("SELECT key_hash FROM mcp_api_key", [], |r| r.get(0))
        .unwrap();
    assert_ne!(stored, made.key, "the key is not stored");
    let g = verify(c, &made.key, true).unwrap().unwrap();
    assert!(g.has(McpScope::Write));
    assert!(list(c).unwrap()[0].last_used_at.is_some());
    assert!(verify(c, "trsk_errada", true).unwrap().is_none());
    assert!(verify(c, "outra-coisa", true).unwrap().is_none());
    revoke(c, &made.info.id).unwrap();
    assert!(verify(c, &made.key, true).unwrap().is_none());
    // Expired.
    let old = create(
        c,
        &McpKeyCreateArgs {
            name: "Temporária".into(),
            scopes: vec![],
            expires_days: Some(1),
        },
    )
    .unwrap();
    c.execute(
        "UPDATE mcp_api_key SET expires_at = '2000-01-01T00:00:00Z' WHERE id = ?1",
        [&old.info.id],
    )
    .unwrap();
    assert!(verify(c, &old.key, true).unwrap().is_none());
    // A scope that no longer exists (browser, V108) does not break the others.
    assert_eq!(
        parse_scopes(r#"["read", "write", "browser"]"#),
        vec![McpScope::Read, McpScope::Write]
    );
    assert_eq!(parse_scopes("lixo"), vec![McpScope::Read]);
}
