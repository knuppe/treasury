use super::*;

#[test]
fn every_playbook_is_findable_and_names_real_tools() {
    let tools: Vec<&str> = crate::mcp::tools::TOOLS.iter().map(|t| t.name).collect();
    for p in PLAYBOOKS {
        assert_eq!(find(p.topic).unwrap().title, p.title);
        // Every tool quoted in backticks exists.
        for part in p.body.split('`').skip(1).step_by(2) {
            if part.contains('_')
                && part.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                && (part.starts_with("import_")
                    || part.starts_with("preview_")
                    || part.starts_with("list_")
                    || part.starts_with("create_")
                    || part.starts_with("record_")
                    || part.starts_with("remember_")
                    || part.starts_with("recall_"))
            {
                assert!(
                    tools.contains(&part),
                    "{}: tool {part} does not exist",
                    p.topic
                );
            }
        }
    }
    assert!(find("INVESTMENTS").is_some());
    assert_eq!(find("Holerite").unwrap().topic, "payslip");
    assert_eq!(find("payslip").unwrap().topic, "payslip");
    assert_eq!(find("Previdência").unwrap().topic, "pension");
    assert_eq!(find("PGBL").unwrap().topic, "pension");
    assert_eq!(find("FGTS").unwrap().topic, "fgts");
    assert!(find("nada").is_none());
    assert!(index().contains("`discovery`"));
}
