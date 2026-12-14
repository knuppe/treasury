use super::*;

fn result(id: &str, len: usize) -> Block {
    Block::ToolResult {
        id: id.into(),
        name: "query_transactions".into(),
        content: "x".repeat(len),
        is_error: false,
    }
}

#[test]
fn long_tool_loops_drop_old_results_to_their_summary() {
    let mut msgs: Vec<Msg> = (0..10)
        .map(|i| Msg {
            role: Role::User,
            blocks: vec![result(&format!("t{i}"), 20_000)],
            raw: None,
        })
        .collect();
    let summaries: HashMap<String, String> = (0..10)
        .map(|i| (format!("t{i}"), format!("{i} lançamentos")))
        .collect();
    // 200 thousand characters: prunes the 4 oldest, keeps the last 6.
    assert!(compact_tool_results(&mut msgs, &summaries));
    let content = |i: usize| match &msgs[i].blocks[0] {
        Block::ToolResult { content, .. } => content.clone(),
        _ => unreachable!(),
    };
    assert!(content(0).contains("summary: 0 lançamentos"));
    assert!(content(3).starts_with("[result already read"));
    assert_eq!(content(4).len(), 20_000);
    // Below the ceiling: nothing changes (the start stays stable for the cache).
    assert!(!compact_tool_results(&mut msgs, &summaries));
}
