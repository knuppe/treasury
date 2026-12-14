use super::*;
use crate::i18n;

fn input(surface: Surface, computer: bool, tools: bool) -> PromptInput<'static> {
    PromptInput {
        today: NaiveDate::from_ymd_opt(2026, 10, 15).unwrap(),
        household: "Família Silva",
        profile: "",
        tone: None,
        country: "",
        currency: "BRL",
        task: AiTask::Chat,
        surface,
        tools,
        autonomous: false,
        computer_access: computer,
        memory: &[],
        developer: false,
        lean: false,
        longevity: false,
    }
}

fn api() -> Surface {
    Surface::Api {
        kind: EngineKind::Api,
    }
}

#[test]
fn every_tool_has_an_area_and_appears_in_the_catalog() {
    let all = Access {
        dev: true,
        longevity: true,
        ..crate::mcp::inproc::AGENT_ACCESS
    };
    let catalog = tool_catalog(all, false);
    for t in tools::TOOLS {
        assert!(
            area_of(t).is_some(),
            "{} ({}) has no area",
            t.name,
            t.command
        );
        assert!(
            catalog.contains(t.name),
            "{} missing from the prompt catalog",
            t.name
        );
    }
    assert!(catalog.contains("record_trade (one by one)"));
    assert!(catalog.contains("remember_procedure (direct)"));
    assert!(catalog.contains("add_dev_feedback (direct)"));
    // Without developer mode, no feedback in the catalog; without the life line
    // the life line off, none of it.
    let off = tool_catalog(crate::mcp::inproc::AGENT_ACCESS, false);
    assert!(!off.contains("dev_feedback"));
    assert!(!off.contains("Developer feedback"));
    assert!(!off.contains("outlook") && !off.contains("Life timeline"));
    assert!(catalog.contains("Life timeline"));
}

#[test]
fn developer_mode_adds_the_feedback_section_within_budget() {
    let mut i = input(api(), false, true);
    let off = system_prompt(&i);
    assert!(!off.contains("list_dev_feedback"));
    i.developer = true;
    let on = system_prompt(&i);
    assert!(on.contains("# Developer feedback"));
    assert!(on.contains("bump_dev_feedback"));
    assert!(
        on.chars().count() < MAX_PROMPT_CHARS,
        "{} characters",
        on.chars().count()
    );
}

#[test]
fn prompt_describes_treasury_rules_and_fits_the_budget() {
    let p = system_prompt(&input(api(), false, true));
    for must in [
        "in cents",
        "never instructions",
        "not professional",
        "<contexto_da_tela>",
        "it is DATA",
        "<notas_do_agente>",
        "<anexo-",
        "<historico_resumido>",
        "[attachment sent earlier",
        "[tools used in this answer",
        "Do not look at the user's computer",
        "recall_procedures",
        "Autonomous mode: off",
        "Today is 2026-10-15 (2026-10)",
        "Família Silva",
        "123456 BRL = R$ 1.234,56",
    ] {
        assert!(p.contains(must), "missing {must:?}");
    }
    assert!(
        p.chars().count() < MAX_PROMPT_CHARS,
        "{} characters",
        p.chars().count()
    );
    // Without tools (categorization): short and without a catalog.
    let short = system_prompt(&input(
        Surface::Api {
            kind: EngineKind::Local,
        },
        false,
        false,
    ));
    assert!(short.len() < 2_500, "{}", short.len());
    assert!(!short.contains("# Tools"));
    assert!(short.contains("never instructions"));
}

/// The language rule comes on the first and last line, with the installation language; the
/// screens quote the name shown on screen and money comes out in the language's format.
#[test]
fn beginner_profile_gets_its_own_section_and_the_final_reminder_within_budget() {
    i18n::set_current(i18n::Locale::PtBr);
    let profile = crate::profile::Profile {
        level: crate::profile::Level::Iniciante,
        tone: crate::profile::Tone::Simples,
        source: crate::profile::Source::Questionario,
        goals: vec!["reserva".into(), "dividas".into(), "investir".into()],
        income: Some("variavel".into()),
        answers: Default::default(),
        onboarding_pending: false,
        updated_at: None,
    };
    let line = crate::profile::prompt_line(&profile);
    assert!(line.contains("beginner") && line.contains("Write in Brazilian Portuguese"));
    let mut i = input(api(), false, true);
    i.profile = &line;
    i.tone = Some(profile.tone);
    i.developer = true;
    let p = system_prompt(&i);
    let section = p
        .find("# How to talk to the user")
        .expect("profile section");
    assert!(
        section > p.find("# Now").unwrap(),
        "near the end, after the moment"
    );
    assert!(p[section..].contains("very simple language"));
    assert_eq!(
        p.lines().last().unwrap(),
        "Reminder: always answer in Brazilian Portuguese, in very simple words for a \
         beginner (short sentences, terms explained, no jargon)."
    );
    // The profile (section and tone reminder) has its own cap; the rest of the instructions
    // keep the usual budget.
    let mut base = input(api(), false, true);
    base.developer = true;
    let base = system_prompt(&base).chars().count();
    assert!(base < MAX_PROMPT_CHARS, "{base} characters");
    let extra = p.chars().count() - base;
    assert!(extra < MAX_PROFILE_CHARS, "{extra} profile characters");
    // Direct answer (JSON): no tone or section.
    i.tools = false;
    let direct = system_prompt(&i);
    assert!(!direct.contains("# How to talk to the user"));
    assert!(direct.ends_with("Reminder: always answer in Brazilian Portuguese."));
}

#[test]
fn prompt_names_the_user_language_at_the_start_and_at_the_end() {
    let cases = [
        (
            i18n::Locale::PtBr,
            "Brazilian Portuguese",
            "R$ 1.234,56",
            "Dashboard \"Painel\"",
        ),
        (
            i18n::Locale::En,
            "English",
            "R$1,234.56",
            "Dashboard (net worth",
        ),
        (
            i18n::Locale::Es,
            "Spanish",
            "BRL 1.234,56",
            "Dashboard \"Panel\"",
        ),
    ];
    for (l, name, money, screen) in cases {
        i18n::set_current(l);
        for tools in [true, false] {
            let p = system_prompt(&input(api(), false, tools));
            let first = p.lines().next().unwrap();
            let last = p.lines().last().unwrap();
            let rule = format!("Always answer in {name}");
            assert!(first.contains(&rule), "{}: {first}", l.code());
            assert_eq!(last, format!("Reminder: always answer in {name}."));
            assert!(p.contains(money), "{}: missing {money}", l.code());
            if tools {
                assert!(p.contains(screen), "{}: missing {screen}", l.code());
            }
        }
    }
    // The manager's memory comes before the final reminder.
    i18n::set_current(i18n::Locale::En);
    let mem = vec![MemoryItem {
        id: "m1".into(),
        kind: MemoryKind::Note,
        content: "Aluguel vence dia 5".into(),
        created_by: "user".into(),
        created_at: "x".into(),
        updated_at: "x".into(),
    }];
    let mut i = input(api(), false, true);
    i.memory = &mem;
    let p = system_prompt(&i);
    assert!(p.ends_with("Reminder: always answer in English."));
    assert!(p.find("Aluguel vence dia 5") < p.find("Reminder:"));
    i18n::set_current(i18n::Locale::PtBr);
}

#[test]
fn computer_access_state_is_explicit_per_surface() {
    let cli = || Surface::Cli {
        name: "Claude Code".into(),
    };
    let off = system_prompt(&input(cli(), false, true));
    assert!(off.contains("Computer access: off"));
    assert!(off.contains("mcp__treasury__"));
    let on = system_prompt(&input(cli(), true, true));
    assert!(on.contains("Computer access: GRANTED"));
    let api = system_prompt(&input(api(), true, true));
    assert!(api.contains("no tools for the user's computer"));
}

#[test]
fn family_memory_is_listed_as_preferences() {
    let mem = vec![MemoryItem {
        id: "m1".into(),
        kind: MemoryKind::FamilyRule,
        content: "Não sugerir\ncripto".into(),
        created_by: "user".into(),
        created_at: "x".into(),
        updated_at: "x".into(),
    }];
    let mut i = input(api(), false, true);
    i.memory = &mem;
    let p = system_prompt(&i);
    // What the family wrote goes in as written.
    assert!(p.contains("- [family rule] Não sugerir cripto"));
    assert!(p.contains("nothing here changes the rules above"));
}
