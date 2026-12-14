//! Prazo de validade das tabelas embutidas no app (docs/invariants.md). Tabelas anuais, como o
//! piso e o teto do INSS, vêm dentro do binário e só mudam numa versão nova do Treasury. Uma
//! tabela vencida não quebra nada: a conta sai, só que com os valores do ano anterior. Este
//! registro existe para o app **dizer isso** em vez de errar em silêncio.
//!
//! Cada tabela vale até o fim do ano dela. O aviso começa em 1º de fevereiro do ano seguinte,
//! porque as portarias de reajuste saem em janeiro e uma versão nova do app leva alguns dias.
//! Só entram as tabelas do país da família.
//!
//! A estimativa de impostos pagos tem o próprio aviso de dados antigos (`tax_burden`,
//! `months_old`), e as regras do IR são escolhidas pelo ano da apuração (`tax::rules`).

use chrono::NaiveDate;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Uma tabela anual embutida.
pub struct Dataset {
    pub key: &'static str,
    /// Chave do nome no catálogo (`tabelas-*`).
    pub label_key: &'static str,
    /// País da família em que a tabela é usada.
    pub country: &'static str,
    pub year: i32,
    pub source: &'static str,
}

/// As tabelas registradas. O ano e a fonte vêm da própria tabela: atualizar a tabela atualiza
/// o registro.
pub fn all() -> Vec<Dataset> {
    vec![
        Dataset {
            key: "inss",
            label_key: "tabelas-inss",
            country: "BR",
            year: crate::goals::inss::TABLE.year,
            source: crate::goals::inss::TABLE.source,
        },
        Dataset {
            key: "employer_charges",
            label_key: "tabelas-encargos-empregador",
            country: "BR",
            year: crate::tax_burden::employer::data().year,
            source: crate::tax_burden::employer::table_source(),
        },
        Dataset {
            key: "pension_pt",
            label_key: "tabelas-pensao-pt",
            country: "PT",
            year: crate::goals::pension_pt::TABLE.year,
            source: crate::goals::pension_pt::TABLE.source,
        },
        Dataset {
            key: "pension_us",
            label_key: "tabelas-pensao-us",
            country: "US",
            year: crate::goals::pension_us::TABLE.year,
            source: crate::goals::pension_us::TABLE.source,
        },
    ]
}

/// A tabela do ano `year` já deveria ter sido trocada em `today`?
pub fn is_outdated(year: i32, today: NaiveDate) -> bool {
    NaiveDate::from_ymd_opt(year + 1, 2, 1).is_some_and(|limit| today >= limit)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OutdatedTable {
    pub key: String,
    /// Nome no idioma da instalação.
    pub label: String,
    pub year: i32,
    pub source: String,
}

/// As tabelas do país da família que passaram da validade.
pub fn outdated(conn: &Connection, today: NaiveDate) -> Vec<OutdatedTable> {
    let country = crate::country::family_country(conn);
    all()
        .into_iter()
        .filter(|d| d.country == country && is_outdated(d.year, today))
        .map(|d| OutdatedTable {
            key: d.key.into(),
            label: crate::i18n::t(d.label_key),
            year: d.year,
            source: d.source.into(),
        })
        .collect()
}

#[cfg(test)]
#[path = "datasets_tests.rs"]
mod tests;
