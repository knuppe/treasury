#[test]
fn glued_heading_goes_to_its_own_line() {
    assert_eq!(
        super::tidy_markdown("Vou somar os números.## Fechamento de outubro\n| a | b |"),
        "Vou somar os números.\n\n## Fechamento de outubro\n| a | b |"
    );
    // Title in the right place, hash in the middle of the text and table stay as they are.
    for ok in [
        "Texto.\n\n### Receitas\n",
        "Linguagem C# é citada.",
        "| # | Item |\n|---|---|",
    ] {
        assert_eq!(super::tidy_markdown(ok), ok);
    }
}
