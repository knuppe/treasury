use super::*;
use crate::research::cvm::fixtures::zip_latin1;

pub(crate) fn registro_zip() -> Vec<u8> {
    zip_latin1(&[
        (
            "registro_fundo.csv",
            "ID_Registro_Fundo;CNPJ_Fundo;Codigo_CVM;Data_Registro;Data_Constituicao;Tipo_Fundo;Denominacao_Social;Data_Cancelamento;Situacao;Data_Inicio_Situacao;Data_Adaptacao_RCVM175;Data_Inicio_Exercicio_Social;Data_Fim_Exercicio_Social;Patrimonio_Liquido;Data_Patrimonio_Liquido;Diretor;CNPJ_Administrador;Administrador;Tipo_Pessoa_Gestor;CPF_CNPJ_Gestor;Gestor\n\
             7847;10406511000161;27;2008-11-19;2008-11-19;FIIM;ISHARES IBOVESPA CLASSE DE ÍNDICE - RESPONSABILIDADE LIMITADA;;Em Funcionamento Normal;2008-11-19;2025-04-23;;;9498172265.94;2025-04-30;X;01522368000182;BANCO BNP PARIBAS BRASIL S/A;PJ;10979208000158;BLACKROCK BRASIL GESTORA DE INVESTIMENTOS LTDA\n\
             60588;32893503000120;339210;2019-10-04;2019-10-03;FI;TREND DI SIMPLES FUNDO DE INVESTIMENTO EM RENDA FIXA SIMPLES RESPONSABILIDADE LIMITADA;;Em Funcionamento Normal;2019-10-07;2024-10-28;;;2646855052.17;2024-12-27;Y;05389174000101;XP SERVIÇOS FINANCEIROS DTVM Ltda.;PJ;37918829000188;XP ALLOCATION ASSET MANAGEMENT LTDA\n"
                .to_string(),
        ),
        (
            "registro_classe.csv",
            "ID_Registro_Fundo;ID_Registro_Classe;CNPJ_Classe;Codigo_CVM;Data_Registro;Data_Constituicao;Data_Inicio;Tipo_Classe;Denominacao_Social;Situacao;Data_Inicio_Situacao;Classificacao;Indicador_Desempenho;Classe_Cotas;Classificacao_Anbima;Tributacao_Longo_Prazo;Entidade_Investimento;Permitido_Aplicacao_CemPorCento_Exterior;Classe_ESG;Forma_Condominio;Exclusivo;Publico_Alvo;Patrimonio_Liquido;Data_Patrimonio_Liquido;CNPJ_Auditor;Auditor;CNPJ_Custodiante;Custodiante;CNPJ_Controlador;Controlador\n\
             7847;36216;10406511000161;612;2025-04-23;2025-04-23;2025-04-23;Classes de Cotas de Fundos FIIM;ISHARES IBOVESPA CLASSE DE ÍNDICE - RESPONSABILIDADE LIMITADA;Em Funcionamento Normal;2025-04-23;;;;;;;;N;;;;17792473611.23;2026-10-08;1;A;2;B;;\n\
             60588;9261;32893503000120;100366;2024-10-28;2019-10-03;2024-10-28;Classes de Cotas de Fundos FIF;TREND DI SIMPLES FUNDO DE INVESTIMENTO EM RENDA FIXA SIMPLES RESPONSABILIDADE LIMITADA;Em Funcionamento Normal;2024-10-28;Renda Fixa;DI de um dia;N;Renda Fixa Simples;N/A;;N;N;Aberto;N;Público Geral;1711278285.77;2026-10-14;1;A;2;B;3;C\n\
             1;2;99999999000199;1;2020-01-01;2020-01-01;2020-01-01;Classes de Cotas de Fundos FIF;OUTRO;Em Funcionamento Normal;2020-01-01;Ações;Ibovespa;N;;;;N;N;Aberto;N;;1;2026-10-14;;;;;;\n"
                .to_string(),
        ),
    ])
}

#[test]
fn registry_keeps_wanted_funds_and_finds_etfs_by_name() {
    let wanted: HashSet<String> = ["32893503000120".to_string()].into();
    let names: BTreeMap<String, Vec<String>> = [(
        "etf1".to_string(),
        vec![name_key(
            "ISHARES IBOVESPA CLASSE DE ÍNDICE - RESPONSABILIDADE LIMITADA",
        )],
    )]
    .into();
    let p = parse_registro(&registro_zip(), &wanted, &names, &BTreeMap::new()).unwrap();
    assert_eq!(p.etfs, vec![("etf1".into(), "10406511000161".into())]);
    assert_eq!(p.funds.len(), 2);
    let trend = p.funds.iter().find(|f| f.cnpj == "32893503000120").unwrap();
    assert_eq!(trend.classification.as_deref(), Some("Renda Fixa"));
    assert_eq!(trend.benchmark.as_deref(), Some("DI de um dia"));
    assert_eq!(trend.inception.as_deref(), Some("2019-10-03"));
    assert_eq!(
        trend.manager.as_deref(),
        Some("XP ALLOCATION ASSET MANAGEMENT LTDA")
    );
    assert_eq!(trend.nav.as_deref(), Some("1711278285.77"));
    // ETF: the class was created in the adaptation (2025), the fund dates from 2008.
    let bova = p.funds.iter().find(|f| f.cnpj == "10406511000161").unwrap();
    assert_eq!(bova.inception.as_deref(), Some("2008-11-19"));
    assert!(bova.name.contains("ÍNDICE"));
}

#[test]
fn fund_statement_fees_as_fractions() {
    let csv = "TP_FUNDO_CLASSE;CNPJ_FUNDO_CLASSE;DENOM_SOCIAL;DT_COMPTC;TAXA_ADM;EXISTE_TAXA_PERFM;TAXA_PERFM;PARAM_TAXA_PERFM;QT_DIA_CONVERSAO_COTA;QT_DIA_PAGTO_RESGATE\n\
        FI;32.893.503/0001-20;TREND;2021-09-06;0.020000;N;;;0;0\n\
        FI;28.858.089/0001-40;4UM;2022-09-29;0.400000;S;20.000000000000;IMA-B5;30;1\n\
        FI;28.858.089/0001-40;4UM;2020-01-01;9.000000;N;;;0;0\n\
        FI;11.111.111/0001-11;OUTRO;2022-09-29;1;N;;;0;0\n";
    let wanted: HashSet<String> = ["32893503000120".to_string(), "28858089000140".into()].into();
    let rows = parse_extrato(csv.as_bytes(), &wanted).unwrap();
    assert_eq!(rows.len(), 2);
    let um = rows.iter().find(|r| r.cnpj == "28858089000140").unwrap();
    assert_eq!(um.admin_fee.as_deref(), Some("0.004"));
    assert_eq!(um.perf_fee.as_deref(), Some("0.2"));
    assert_eq!(um.perf_benchmark.as_deref(), Some("IMA-B5"));
    assert_eq!(um.redemption_days, Some(31));
    let trend = rows.iter().find(|r| r.cnpj == "32893503000120").unwrap();
    assert_eq!(trend.admin_fee.as_deref(), Some("0.0002"));
    assert_eq!(trend.perf_fee.as_deref(), Some("0"));
}

#[test]
fn yahoo_meta_name() {
    let body = r#"{"chart":{"result":[{"meta":{"longName":"ISHARES IBOVESPA CLASSE DE ÍNDICE - RESPONSABILIDADE LIMITADA","shortName":"ISHARES BOVACI"}}]}}"#.as_bytes();
    let n = parse_yahoo_name(body).unwrap().unwrap();
    assert_eq!(
        name_key(&n),
        name_key("iShares Ibovespa Classe de Índice - Responsabilidade Limitada")
    );
    assert_eq!(name_key(&n), "ishares ibovespa classe de indice");
}

#[test]
fn fund_key_matches_abbreviations_and_res175_names() {
    let mine = fund_key("NU RESERVA IMEDIATA FICFI RF REFERENCIADO DI");
    assert_eq!(mine, "nu reserva imediata renda fixa referenciado di");
    for cvm in [
        "NU RESERVA IMEDIATA FUNDO DE INVESTIMENTO EM COTAS DE FUNDOS DE INVESTIMENTO RENDA \
         FIXA REFERENCIADO DI",
        "NU RESERVA IMEDIATA FIC FIF RENDA FIXA REFERENCIADO DI - RESPONSABILIDADE LIMITADA",
        "NU RESERVA IMEDIATA CLASSE DE INVESTIMENTO EM COTAS RENDA FIXA REFERENCIADO DI RESP \
         LIMITADA",
        // As it is in the CVM registry since 2025.
        "NU RESERVA IMEDIATA FIF CIC RENDA FIXA REFERENCIADO DI RESPONSABILIDADE LIMITADA",
    ] {
        assert_eq!(fund_key(cvm), mine, "{cvm}");
    }
    assert_ne!(fund_key("NU RESERVA PLANEJADA FIC FIF RF"), mine);
    // The master of the same name is not the fund sold to the public.
    assert_ne!(
        fund_key("NU RESERVA IMEDIATA MASTER FIF RF REFERENCIADO DI RESPONSABILIDADE LIMITADA"),
        mine
    );
}

#[test]
fn registry_guesses_cnpj_of_fund_without_one_only_when_unique() {
    let wanted: HashSet<String> = HashSet::new();
    let names: BTreeMap<String, String> = [
        (
            "trend".to_string(),
            fund_key("TREND DI SIMPLES FI RF SIMPLES"),
        ),
        (
            "nada".to_string(),
            fund_key("FUNDO QUE NAO EXISTE FIC FI RF"),
        ),
    ]
    .into();
    let p = parse_registro(&registro_zip(), &wanted, &BTreeMap::new(), &names).unwrap();
    assert_eq!(
        p.fund_guesses,
        vec![("trend".to_string(), "32893503000120".to_string())]
    );
    // The fund found comes along (classification for the segment); the others do not.
    assert_eq!(p.funds.len(), 1, "{:?}", p.funds);
    assert_eq!(p.funds[0].classification.as_deref(), Some("Renda Fixa"));
}

/// Pension plan with the plan's CNPJ (outside the registry): the plan's short name
/// ("CAIXA FIC PREV 250") contained in the name of a single fund becomes a suggestion; among
/// several, the only pension one wins; a one-word name does not match.
#[test]
fn short_pension_names_match_the_fund_whose_name_contains_them() {
    let head = "ID_Registro_Fundo;ID_Registro_Classe;CNPJ_Classe;Codigo_CVM;Data_Registro;Data_Constituicao;Data_Inicio;Tipo_Classe;Denominacao_Social;Situacao;Data_Inicio_Situacao;Classificacao;Indicador_Desempenho;Classe_Cotas;Classificacao_Anbima;Tributacao_Longo_Prazo;Entidade_Investimento;Permitido_Aplicacao_CemPorCento_Exterior;Classe_ESG;Forma_Condominio;Exclusivo;Publico_Alvo;Patrimonio_Liquido;Data_Patrimonio_Liquido;CNPJ_Auditor;Auditor;CNPJ_Custodiante;Custodiante;CNPJ_Controlador;Controlador";
    let row = |cnpj: &str, name: &str| {
        format!(
            "1;1;{cnpj};1;2020-01-01;2020-01-01;2020-01-01;Classes de Cotas de Fundos FIF;{name};Em Funcionamento Normal;2020-01-01;Renda Fixa;;N;Previdência RF;;;N;N;Aberto;N;;1;2026-10-14;;;;;;"
        )
    };
    let classes = [
        row(
            "11111111000111",
            "CAIXA FIC PREVIDENCIÁRIO 250 RENDA FIXA LONGO PRAZO",
        ),
        row("22222222000122", "CAIXA FIC 250 RENDA FIXA LONGO PRAZO"),
        row(
            "33333333000133",
            "PLANOPREV ARROJADO FUNDO DE INVESTIMENTO MULTIMERCADO PREVIDENCIÁRIO",
        ),
        row("44444444000144", "CAIXA RENDA FIXA"),
    ]
    .join("\n");
    let zip = zip_latin1(&[("registro_classe.csv", format!("{head}\n{classes}\n"))]);
    let names: BTreeMap<String, String> = [
        ("caixa".to_string(), fund_key("CAIXA FIC PREV 250")),
        ("planoprev".to_string(), fund_key("PLANOPREV-Arrojado")),
        ("so-caixa".to_string(), fund_key("CAIXA")),
    ]
    .into();
    let p = parse_registro(&zip, &HashSet::new(), &BTreeMap::new(), &names).unwrap();
    let g: BTreeMap<String, String> = p.fund_guesses.into_iter().collect();
    assert_eq!(g.get("caixa").map(String::as_str), Some("11111111000111"));
    assert_eq!(
        g.get("planoprev").map(String::as_str),
        Some("33333333000133")
    );
    assert!(!g.contains_key("so-caixa"));
    assert!(p.funds.iter().any(|f| f.cnpj == "11111111000111"));
    assert!(!p.funds.iter().any(|f| f.cnpj == "44444444000144"));
}
