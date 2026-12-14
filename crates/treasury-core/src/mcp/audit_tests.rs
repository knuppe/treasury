use super::*;

#[test]
fn params_are_summarized() {
    let long = "x".repeat(300);
    let ids: Vec<String> = (0..25).map(|i| format!("id{i}")).collect();
    let s = summarize_params(&json!({"text": long, "account_ids": ids, "limit": 10}));
    assert_eq!(s["limit"], 10);
    assert!(s["text"].as_str().unwrap().ends_with('…'));
    assert!(s["text"].as_str().unwrap().chars().count() <= MAX_STRING + 1);
    let arr = s["account_ids"].as_array().unwrap();
    assert_eq!(arr.len(), MAX_ARRAY + 1);
    assert_eq!(arr.last().unwrap(), "+15 itens");
    assert_eq!(summarize_params(&Value::Null), json!({}));
    let deep = json!({"a": {"b": {"c": {"d": 1}}}});
    assert_eq!(summarize_params(&deep)["a"]["b"]["c"], "{1 campos}");
}
