use super::*;

fn env(from: &str, subject: &str) -> Envelope {
    Envelope {
        folder: "INBOX".into(),
        from: from.into(),
        subject: subject.into(),
        size: 10_000,
        ..Default::default()
    }
}

fn acc() -> AccountFilter {
    AccountFilter {
        allowed_folders: vec!["INBOX".into(), "Bancos/*".into()],
        blocked_folders: DEFAULT_BLOCKED.iter().map(|s| s.to_string()).collect(),
        family: vec!["ana@gmail.com".into()],
        ..Default::default()
    }
}

fn rule(id: &str, c: RuleConditions, action: RuleAction) -> RuleSpec {
    RuleSpec {
        id: id.into(),
        name: id.into(),
        conditions: c,
        action,
    }
}

#[test]
fn sender_patterns() {
    let fam = vec!["ana@gmail.com".to_string()];
    assert!(sender_matches(
        "faturas@itau.com.br",
        "Faturas@Itau.com.br",
        &fam
    ));
    assert!(sender_matches("itau.com.br", "x@itau.com.br", &fam));
    assert!(!sender_matches("itau.com.br", "x@mail.itau.com.br", &fam));
    assert!(sender_matches("@itau.com.br", "x@itau.com.br", &fam));
    assert!(sender_matches("*.itau.com.br", "x@mail.itau.com.br", &fam));
    assert!(!sender_matches("*.itau.com.br", "x@itau.com.br", &fam));
    assert!(!sender_matches(
        "*.itau.com.br",
        "x@itau.com.br.evil.com",
        &fam
    ));
    assert!(sender_matches(
        "fatura*@*.com.br",
        "fatura-cartao@nubank.com.br",
        &fam
    ));
    assert!(sender_matches(
        "/^nao-?responda@/",
        "naoresponda@banco.com",
        &fam
    ));
    assert!(sender_matches("membros", "ana@gmail.com", &fam));
    assert!(!sender_matches("membros", "bruno@gmail.com", &fam));
}

#[test]
fn order_folders_blocks_rules_and_default() {
    let a = acc();
    let nubank = rule(
        "nubank",
        RuleConditions {
            from: vec!["nubank.com.br".into()],
            subject: SubjectMatch {
                contains: vec!["fatura".into()],
                ..Default::default()
            },
            ..Default::default()
        },
        RuleAction::Review,
    );
    let rules = vec![nubank];
    // Matches (accent- and case-insensitive; without the "Fwd:").
    let mut e = env(
        "todomundo@nubank.com.br",
        &clean_subject("Fwd: Sua FATURA chegou"),
    );
    let d = decide(&a, &rules, &e);
    assert!(d.passed && d.rule_id.as_deref() == Some("nubank"), "{d:?}");
    // Folder blocked by the mark, even with an innocent name.
    e.folder = "Lixo".into();
    e.folder_flags = vec!["\\Trash".into()];
    assert!(!decide(&a, &rules, &e).passed);
    // Subfolder with a wildcard.
    e.folder = "Bancos/Nubank".into();
    e.folder_flags = vec![];
    assert!(decide(&a, &rules, &e).passed);
    // Folder outside the allowed ones.
    e.folder = "Promoções".into();
    assert!(!decide(&a, &rules, &e).passed);
    // No rule: the default ignores; with review, it passes.
    let other = env("loja@exemplo.com", "Promoção");
    assert!(!decide(&a, &rules, &other).passed);
    let mut a2 = acc();
    a2.default_review = true;
    assert!(decide(&a2, &rules, &other).passed);
    // A global block beats the rule.
    let mut a3 = acc();
    a3.block_senders = vec!["*.com.br".into()];
    let e = env("todomundo@x.nubank.com.br", "Sua fatura");
    assert!(!decide(&a3, &rules, &e).passed);
}

#[test]
fn forwarded_mail_matches_the_original_sender() {
    let a = acc();
    let rules = vec![rule(
        "itau",
        RuleConditions {
            from: vec!["itau.com.br".into()],
            ..Default::default()
        },
        RuleAction::Auto,
    )];
    let e = Envelope {
        original_from: Some("faturas@itau.com.br".into()),
        ..env("ana@gmail.com", "Fatura")
    };
    assert!(decide(&a, &rules, &e).passed);
}

#[test]
fn advanced_conditions_and_body() {
    let a = acc();
    let rules = vec![rule(
        "pix",
        RuleConditions {
            advanced: Some(Condition::All {
                of: vec![
                    Condition::Not {
                        cond: Box::new(Condition::SizeAtLeast { kb: 5_000 }),
                    },
                    Condition::BodyContains {
                        terms: vec!["pix recebido".into()],
                    },
                ],
            }),
            ..Default::default()
        },
        RuleAction::Review,
    )];
    let mut e = env("banco@inter.co", "Aviso");
    let d = decide(&a, &rules, &e);
    assert!(d.passed && d.needs_body);
    e.body = Some("Você recebeu um PIX recebido de R$ 10".into());
    let d = decide(&a, &rules, &e);
    assert!(d.passed && !d.needs_body);
    e.body = Some("nada".into());
    assert!(!decide(&a, &rules, &e).passed);
}

#[test]
fn regex_errors_show_where() {
    let e = validate(&RuleConditions {
        subject: SubjectMatch {
            regex: Some("fatura (".into()),
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap_err();
    assert!(
        e.to_string().contains("regex parse error") || e.to_string().contains("inválida"),
        "{e}"
    );
    assert!(compile_regex(&"a".repeat(301)).is_err());
    assert_eq!(clean_subject("RES: ENC: Fwd: Sua fatura"), "Sua fatura");
}

/// The reasons for the decisions come out in the installation's language (the rule name stays).
#[test]
fn decisions_follow_the_language() {
    use crate::i18n::{Locale, set_current};
    set_current(Locale::En);
    let mut a = acc();
    a.block_senders = vec!["spam@x.com".into()];
    let d = decide(&a, &[], &env("spam@x.com", "Oi"));
    assert_eq!(d.reason, "blocked sender: spam@x.com");
    let d = decide(&acc(), &[], &env("faturas@itau.com.br", "Fatura"));
    assert_eq!(d.reason, "no rule matched: account default (ignore)");
    let r = rule(
        "Itaú",
        RuleConditions {
            from: vec!["itau.com.br".into()],
            ..Default::default()
        },
        RuleAction::Ignore,
    );
    let d = decide(&acc(), &[r], &env("faturas@itau.com.br", "Fatura"));
    assert_eq!(d.reason, "rule \"Itaú\": ignore");
    set_current(Locale::PtBr);
}
