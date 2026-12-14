use super::*;

fn names(q: &str) -> Vec<&'static str> {
    let all = Access {
        writes: true,
        ..Access::default()
    };
    search(q, all, 5).into_iter().map(|f| f.name).collect()
}

#[test]
fn finds_by_intent_in_portuguese() {
    let loan = names("quitar empréstimo");
    assert!(
        loan[..2].contains(&"simulate_loan_prepayment") && loan[..2].contains(&"plan_debt_payoff"),
        "{loan:?}"
    );
    let reb = names("rebalancear a carteira");
    assert!(reb.contains(&"rebalance_suggestion"), "{reb:?}");
    assert!(
        names("cheque especial")
            .iter()
            .any(|n| n.contains("loan") || n.contains("debt"))
    );
    assert!(names("fluxo de caixa do mês").contains(&"get_monthly_flow"));
    assert!(names("").is_empty());
    assert!(names("de para").is_empty());
}

#[test]
fn only_the_tools_the_client_gets() {
    let read = Access::default();
    let found = search("registrar compra de ação", read, 15);
    assert!(found.iter().all(|f| f.read_only), "{found:?}");
    assert!(found.iter().all(|f| f.name != "record_trade"));
    assert!(
        search(
            "registrar compra de ação",
            Access {
                writes: true,
                ..read
            },
            15
        )
        .iter()
        .any(|f| f.name == "record_trade")
    );
    let usage = &search("quitar empréstimo", read, 1)[0].usage;
    assert!(usage.ends_with('.') && !usage.is_empty(), "{usage}");
}
