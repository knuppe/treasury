use super::*;

#[test]
fn similarity_ignores_numbers_and_accents() {
    assert_eq!(similarity_key("UBER *TRIP 1234 São Paulo"), "uber trip sao");
    assert_eq!(similarity_key("Pão de Açúcar 03/10"), "pao de acucar");
    assert_eq!(similarity_key("1234 5678"), "");
}

#[test]
fn assignments_are_validated() {
    let txns = vec![Uncat {
        id: "t1".into(),
        date: "2026-10-01".into(),
        description: "x".into(),
        amount: -100,
        kind: "expense".into(),
    }];
    let cats = vec![
        Cat {
            id: "c1".into(),
            path: "Mercado".into(),
            kind: "expense".into(),
        },
        Cat {
            id: "c2".into(),
            path: "Salário".into(),
            kind: "income".into(),
        },
    ];
    let m = parse_assignments(
        "Aqui está: [{\"id\":\"t1\",\"category_id\":\"c1\"},{\"id\":\"t9\",\"category_id\":\"c1\"}]",
        &txns,
        &cats,
    );
    assert_eq!(m.get("t1").map(String::as_str), Some("c1"));
    assert_eq!(m.len(), 1);
    let wrong_kind = parse_assignments("[{\"id\":\"t1\",\"category_id\":\"c2\"}]", &txns, &cats);
    assert!(wrong_kind.is_empty());
}

/// The engine-less report goes through the key: in pt-BR the usual text; in English the
/// same numbers in the language's format.
#[test]
fn monthly_report_follows_the_locale() {
    use crate::i18n::Locale;
    let n = json!({
        "month": "2026-09",
        "currency": "BRL",
        "flow": [
            {"income": 500000, "expense": 400000, "net": 100000, "savings_rate": 0.2},
            {"income": 500000, "expense": 450000, "net": 50000, "savings_rate": 0.1}
        ],
        "net_worth_end": 1000000,
        "net_worth_start": 900000,
        "top_spending": [{"label": "Moradia", "amount": 150000}],
        "budget": {"totals": {"planned_expense": 0}, "lines": []},
        "uncategorized_count": 0,
        "goals": [],
        "rebalance": {"lines": [{"class": "stock_br", "label": "Ações", "out_of_band": true,
                                  "current_pct": 45.0, "target_pct": 30.0}]}
    });
    let (body, recs) = deterministic_report(&n);
    assert_eq!(recs.len(), 3, "{recs:?}");
    let pt = alerts::render_parts(&body, Locale::PtBr);
    assert!(pt.starts_with("**Resumo de setembro de 2026**\n"), "{pt}");
    assert!(
        pt.contains(
            "\n\n- Receitas: R$ 5.000,00 · Despesas: R$ 4.500,00 · Saldo: R$ 500,00 · Taxa de poupança: 10,0%\n- Patrimônio líquido: R$ 10.000,00 (+R$ 1.000,00 no mês)\n- Maiores gastos: Moradia R$ 1.500,00\n\n**Recomendações**\n\n1. Carteira fora da alocação-alvo em Ações: 45,0% da carteira para alvo de 30,0%."
        ),
        "{pt}"
    );
    assert!(pt.contains("\n2. Os maiores gastos do mês foram Moradia R$ 1.500,00: vale conferir"));
    assert!(pt.ends_with(
        "\n\n_Análise baseada nos seus dados, não é aconselhamento financeiro profissional._"
    ));
    // No tool name in the text meant for the family.
    assert_eq!(alerts::strip_tool_names(&pt).0, pt);
    let en = alerts::render_parts(&body, Locale::En);
    assert!(en.starts_with("**September 2026 summary**"), "{en}");
    assert!(
        en.contains(
            "- Income: R$5,000.00 · Expenses: R$4,500.00 · Net: R$500.00 · Savings rate: 10.0%"
        ),
        "{en}"
    );
    assert!(
        en.contains("1. Portfolio off its target allocation in Stocks: 45.0%"),
        "{en}"
    );
}
