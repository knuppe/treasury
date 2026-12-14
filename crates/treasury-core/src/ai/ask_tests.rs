use super::*;

#[test]
fn parse_is_tolerant_and_check_enforces_the_form() {
    let q = parse(&json!({
        "question": "Qual conta?",
        "options": ["Corrente", {"label": "Poupança", "description": "a do banco B"}, "Corrente"],
        "recommended": "poupança",
    }))
    .unwrap();
    assert_eq!(q.options.len(), 2, "without repeating");
    assert_eq!(q.recommended, Some(1));
    assert!(q.allow_other && !q.multi_select);
    assert!(parse(&json!({"question": "x", "options": ["só uma"]})).is_err());
    assert!(
        parse(&json!({"question": "x", "options": "a, b"}))
            .unwrap_err()
            .contains("Expected")
    );
    let one = |s: &[&str], o: Option<&str>| Answer {
        selected: s.iter().map(|x| x.to_string()).collect(),
        other: o.map(str::to_string),
    };
    assert!(check(&q, &one(&["Corrente"], None)).is_ok());
    assert!(
        check(&q, &one(&["Corrente", "Poupança"], None)).is_err(),
        "single choice"
    );
    assert!(check(&q, &one(&[], Some("A do cartão"))).is_ok());
    assert!(check(&q, &one(&[], None)).is_err());
    assert!(check(&q, &one(&["Outra"], None)).is_err());
    let multi = Question {
        multi_select: true,
        allow_other: false,
        ..q.clone()
    };
    assert!(check(&multi, &one(&["Corrente", "Poupança"], None)).is_ok());
    assert!(
        check(&multi, &one(&[], Some("x"))).is_err(),
        "without Other"
    );
}
