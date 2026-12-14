use super::*;

fn ents() -> Vec<Entity> {
    vec![
        Entity {
            kind: "account",
            id: "acc-nu".into(),
            label: "Nubank".into(),
            keys: vec!["nubank".into()],
        },
        Entity {
            kind: "asset",
            id: "a-itsa".into(),
            label: "Itaúsa".into(),
            keys: vec!["itausa".into(), "itsa4".into()],
        },
        Entity {
            kind: "member",
            id: "m-ana".into(),
            label: "Ana".into(),
            keys: vec!["ana".into()],
        },
    ]
}

#[test]
fn links_find_entities_and_topics_as_whole_words() {
    let l = links_in(
        "A Ana paga a fatura do Nubank dia 10; ITSA4 fica fora do IR (isenção).",
        &ents(),
    );
    let ids: Vec<&str> = l.iter().map(|x| x.id.as_str()).collect();
    assert!(ids.contains(&"acc-nu"));
    assert!(ids.contains(&"a-itsa"));
    assert!(ids.contains(&"m-ana"));
    assert!(ids.contains(&"card"), "invoice → card: {ids:?}");
    assert!(ids.contains(&"tax"));
    // "Ana" does not match inside "banana"; "ir" does not match inside "irmã".
    let l = links_in("banana para a irmã", &ents());
    assert!(l.is_empty(), "{l:?}");
}

#[test]
fn score_prefers_shared_entities_over_loose_words() {
    let ask: HashSet<(String, String)> = [("account".to_string(), "acc-nu".to_string())].into();
    let words_ask: HashSet<String> = ["fatura".to_string()].into();
    let link = |id: &str| Link {
        kind: "account".into(),
        id: id.into(),
        label: id.into(),
    };
    let a = score(
        "pagar fatura do cartão",
        &[link("acc-nu")],
        &ask,
        &words_ask,
    );
    let b = score(
        "pagar fatura da outra conta",
        &[link("acc-x")],
        &ask,
        &words_ask,
    );
    assert!(a > b, "{a} {b}");
    assert_eq!(b, 1);
}
