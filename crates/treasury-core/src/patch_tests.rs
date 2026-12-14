#[derive(serde::Deserialize)]
struct P {
    #[serde(default, deserialize_with = "super::double")]
    color: Option<Option<String>>,
}

#[test]
fn distinguishes_missing_and_null() {
    let a: P = serde_json::from_str("{}").unwrap();
    let b: P = serde_json::from_str(r#"{"color": null}"#).unwrap();
    let c: P = serde_json::from_str(r#"{"color": "x"}"#).unwrap();
    assert_eq!(a.color, None);
    assert_eq!(b.color, Some(None));
    assert_eq!(c.color, Some(Some("x".into())));
}
