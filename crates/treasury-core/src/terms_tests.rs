use super::*;

#[test]
fn versions_decide_when_to_ask() {
    assert_eq!(evaluate(None, "1.0"), (true, false));
    assert_eq!(evaluate(Some("1.0"), "1.0"), (false, false));
    assert_eq!(
        evaluate(Some("1.0"), "1.1"),
        (false, true),
        "lower: notice only"
    );
    assert_eq!(
        evaluate(Some("1.1"), "2.0"),
        (true, false),
        "higher: new acceptance"
    );
    assert_eq!(evaluate(Some("lixo"), "1.0"), (true, false));
    assert_eq!(
        evaluate(Some("1.9"), "1.10"),
        (false, true),
        "1.10 comes after 1.9"
    );
    assert_eq!(
        evaluate(Some("2.2"), "1.0"),
        (true, false),
        "acceptance of a newer version: asks again"
    );
}

/// docs/terms.pt-BR.md is the source; the app uses the same copy of the pt-BR text, and
/// docs/terms.md (in English) holds the English copy the app shows.
#[test]
fn app_copy_matches_docs() {
    for (doc, app, marker) in [
        (
            include_str!("../../../docs/terms.pt-BR.md"),
            include_str!("../../../locales/conteudo/pt-BR/termos.md"),
            "<!-- texto completo: igual a locales/conteudo/pt-BR/termos.md -->",
        ),
        (
            include_str!("../../../docs/terms.md"),
            include_str!("../../../locales/conteudo/en/termos.md"),
            "<!-- full text: same as locales/conteudo/en/termos.md -->",
        ),
    ] {
        let (_, full) = doc
            .split_once(marker)
            .expect("marker in the terms document");
        assert_eq!(full.trim(), app.trim());
    }
}

#[test]
fn acceptance_is_local_and_versioned() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(".treasury");
    assert!(status(&root).needs_acceptance);
    assert!(accept(&root, "0.9").is_err());
    let s = accept(&root, CURRENT).unwrap();
    assert!(!s.needs_acceptance && !s.updated);
    assert_eq!(s.accepted.unwrap().version, CURRENT);
    assert!(root.join(FILE).exists());
}
