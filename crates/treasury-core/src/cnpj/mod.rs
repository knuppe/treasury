//! Company lookup by CNPJ (Brazil; docs/brazil/employer-charges.md, docs/data-sources.md).
//!
//! OpenCNPJ (`GET https://api.opencnpj.org/{CNPJ}`) republishes Receita Federal's open CNPJ
//! data as a free API. It is not an official source, and the owner approved it as the one
//! exception to "official sources only" for this: it fills in the employer profile (official
//! name, main CNAE, legal nature, Simples Nacional and MEI options); the rates and laws still
//! come only from official sources.
//!
//! - Only in a Brazilian vault, only on the person's click (`cnpj.lookup`, user actor), never
//!   in the background, never for the agent or the MCP. The request carries only the CNPJ, with
//!   the app's default user agent.
//! - Only the fields below are kept (table `cnpj_info`, a technical cache outside the history):
//!   never the partners, e-mail, phones or the address.
//! - A source with an on/off switch (`SourceId::OpenCnpj`), whose failures count like any other.

pub mod api;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::research::net::{Fetched, Fetcher};
use crate::sources::SourceId;
use crate::tax_burden::employer::{
    self, EmployerKind, EmployerProfile, EmployerRegime, rat_of_cnae, sector_of_cnae,
};

/// What the app keeps of a company's public registration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CnpjInfo {
    /// 14 characters, without the mask (letters allowed in the alphanumeric CNPJ).
    pub cnpj: String,
    pub legal_name: String,
    pub trade_name: Option<String>,
    /// Registration status as published ("Ativa", "Baixada"...).
    pub status: Option<String>,
    /// `true` head office, `false` branch.
    pub head_office: Option<bool>,
    /// Main CNAE subclass, 7 digits.
    pub cnae: Option<String>,
    pub legal_nature_code: Option<String>,
    pub legal_nature: Option<String>,
    pub size: Option<String>,
    pub simples: Option<bool>,
    pub simples_since: Option<String>,
    pub mei: Option<bool>,
    pub mei_since: Option<String>,
    pub municipality: Option<String>,
    pub uf: Option<String>,
    /// Publication date of the open data the answer came from (`YYYY-MM-DD`).
    pub published_at: Option<String>,
    /// Day of the lookup (`YYYY-MM-DD`).
    pub fetched_at: String,
}

/// The employer profile the registration suggests, for the person to confirm or correct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmployerSuggestion {
    pub profile: EmployerProfile,
    /// Points to confirm: `kind_charity` (a non-profit entity, which may or may not have the
    /// exemption), `kind_rural`, `branch` (the CNAE is the establishment's), `inactive` (the
    /// registration is not active).
    pub confirm: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CnpjLookup {
    pub info: CnpjInfo,
    pub suggestion: EmployerSuggestion,
    /// Came from the vault (an earlier lookup), with no request.
    pub cached: bool,
    /// "CNPJ data: Receita Federal (open data), via OpenCNPJ, published on <date>".
    pub origin: String,
}

/// Check digit of a CNPJ (numeric or alphanumeric: each character is its ASCII code minus 48).
fn check_digit(body: &[u8]) -> u8 {
    let weights = [6u32, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    let offset = weights.len() - body.len();
    let sum: u32 = body
        .iter()
        .zip(&weights[offset..])
        .map(|(c, w)| u32::from(c - b'0') * w)
        .sum();
    let r = sum % 11;
    if r < 2 { 0 } else { (11 - r) as u8 }
}

/// The CNPJ without the mask, uppercase, with valid check digits; else a clear error.
pub fn normalize(cnpj: &str) -> Result<String> {
    let c: String = cnpj
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let b = c.as_bytes();
    let ok = b.len() == 14
        && b[..12].iter().all(u8::is_ascii_alphanumeric)
        && b[12..].iter().all(u8::is_ascii_digit)
        && !b.iter().all(|x| *x == b[0])
        && check_digit(&b[..12]) == b[12] - b'0'
        && check_digit(&b[..13]) == b[13] - b'0';
    if ok {
        Ok(c)
    } else {
        Err(Error::invalid(t("nucleo-empregador-erro-cnpj")))
    }
}

pub fn url(cnpj: &str) -> String {
    format!("https://api.opencnpj.org/{cnpj}")
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn flag(v: &Value, key: &str) -> Option<bool> {
    match text(v, key).as_deref() {
        Some("S") | Some("s") => Some(true),
        Some("N") | Some("n") => Some(false),
        _ => None,
    }
}

fn date(v: &Value, key: &str) -> Option<String> {
    text(v, key)
        .filter(|d| d.len() >= 10)
        .map(|d| d[..10].to_string())
}

/// Reads an OpenCNPJ answer (the public schema, `https://api.opencnpj.org/schema`), keeping
/// only the listed fields. `None` when the answer has no legal name (nothing to show).
pub fn parse(body: &[u8], fetched: &str) -> Result<Option<CnpjInfo>> {
    let v: Value = serde_json::from_slice(body)
        .map_err(|_| Error::invalid(t("nucleo-empregador-erro-resposta")))?;
    if !v.is_object() {
        return Err(Error::invalid(t("nucleo-empregador-erro-resposta")));
    }
    let Some(cnpj) = text(&v, "cnpj") else {
        return Err(Error::invalid(t("nucleo-empregador-erro-resposta")));
    };
    let Some(legal_name) = text(&v, "razao_social") else {
        return Ok(None);
    };
    let cnae = text(&v, "cnae_principal")
        .map(|c| employer::cnae_digits(&c))
        .filter(|c| c.len() == 7);
    // The option date stays in the answer after the company leaves the regime (the exclusion
    // date comes next to it): it only means "since" while the option is on.
    let (simples, mei) = (flag(&v, "opcao_simples"), flag(&v, "opcao_mei"));
    let since = |on: Option<bool>, key: &str| date(&v, key).filter(|_| on == Some(true));
    Ok(Some(CnpjInfo {
        cnpj: cnpj.to_ascii_uppercase(),
        legal_name,
        trade_name: text(&v, "nome_fantasia"),
        status: text(&v, "situacao_cadastral"),
        head_office: match text(&v, "matriz_filial")
            .map(|s| s.to_lowercase())
            .as_deref()
        {
            Some("matriz") => Some(true),
            Some("filial") => Some(false),
            _ => None,
        },
        cnae,
        legal_nature_code: text(&v, "codigo_natureza_juridica")
            .map(|c| c.chars().filter(char::is_ascii_digit).collect()),
        legal_nature: text(&v, "natureza_juridica"),
        size: text(&v, "porte_empresa"),
        simples,
        simples_since: since(simples, "data_opcao_simples"),
        mei,
        mei_since: since(mei, "data_opcao_mei"),
        municipality: text(&v, "municipio"),
        uf: text(&v, "uf"),
        published_at: date(&v, "updated_at"),
        fetched_at: fetched.to_string(),
    }))
}

/// The profile the registration suggests. Legal nature (Receita Federal's table): `1xxx`
/// public administration → government body; `4120` rural producer (person) → rural; other
/// `3xxx` (non-profit entities) → charity, to confirm (not every one has the exemption), except
/// the condominium (`3085`) and the notary office (`3034`), which pay like companies; `2xxx`
/// (business entities) → company, with the Simples and MEI options as the size. A company whose
/// main CNAE is in farming (divisions 01 to 03) is suggested as rural, to confirm.
pub fn suggest(info: &CnpjInfo) -> EmployerSuggestion {
    let code = info.legal_nature_code.as_deref().unwrap_or("");
    let farming = info
        .cnae
        .as_deref()
        .is_some_and(|c| matches!(&c[..2], "01" | "02" | "03"));
    let mut confirm = vec![];
    let kind = match code {
        "4120" => Some(EmployerKind::Rural),
        "3085" | "3034" => Some(EmployerKind::Company),
        c if c.starts_with('1') => Some(EmployerKind::Public),
        c if c.starts_with('3') => {
            confirm.push("kind_charity".to_string());
            Some(EmployerKind::Charity)
        }
        c if c.starts_with('2') && farming => {
            confirm.push("kind_rural".to_string());
            Some(EmployerKind::Rural)
        }
        c if c.starts_with('2') => Some(EmployerKind::Company),
        _ => None,
    };
    let regime = match kind {
        Some(EmployerKind::Company) => match (info.mei, info.simples) {
            (Some(true), _) => Some(EmployerRegime::Mei),
            (_, Some(true)) => Some(EmployerRegime::Simples),
            (_, Some(false)) => Some(EmployerRegime::General),
            _ => None,
        },
        _ => None,
    };
    let cnae = info.cnae.clone().filter(|c| rat_of_cnae(c).is_some());
    let sector = match (kind, &cnae) {
        (Some(EmployerKind::Company), Some(c)) => {
            Some(sector_of_cnae(c).unwrap_or("other").to_string())
        }
        _ => None,
    };
    if info.head_office == Some(false) {
        confirm.push("branch".into());
    }
    if info
        .status
        .as_deref()
        .is_some_and(|s| !s.eq_ignore_ascii_case("ativa"))
    {
        confirm.push("inactive".into());
    }
    EmployerSuggestion {
        profile: EmployerProfile {
            kind,
            regime,
            sector,
            cnae,
            payroll_relief: None,
            fap: None,
        },
        confirm,
    }
}

/// "CNPJ data: Receita Federal (open data), via OpenCNPJ, published on <date>".
pub fn origin(info: &CnpjInfo) -> String {
    match &info.published_at {
        Some(d) => {
            let shown = crate::time::parse_date(d)
                .map(|x| crate::i18n::date(crate::i18n::current(), x))
                .unwrap_or_else(|_| d.clone());
            t_args(
                "nucleo-empregador-cnpj-origem",
                &args(&[("data", shown.into())]),
            )
        }
        None => t("nucleo-empregador-cnpj-origem-sem-data"),
    }
}

/// The registration kept in the vault, if a lookup already brought it.
pub fn stored(conn: &Connection, cnpj: &str) -> Result<Option<CnpjInfo>> {
    Ok(conn
        .query_row(
            "SELECT cnpj, legal_name, trade_name, status, head_office, cnae, legal_nature_code,
                    legal_nature, size, simples, simples_since, mei, mei_since, municipality, uf,
                    published_at, fetched_at
               FROM cnpj_info WHERE cnpj = ?1",
            [cnpj],
            |r| {
                Ok(CnpjInfo {
                    cnpj: r.get(0)?,
                    legal_name: r.get(1)?,
                    trade_name: r.get(2)?,
                    status: r.get(3)?,
                    head_office: r.get(4)?,
                    cnae: r.get(5)?,
                    legal_nature_code: r.get(6)?,
                    legal_nature: r.get(7)?,
                    size: r.get(8)?,
                    simples: r.get(9)?,
                    simples_since: r.get(10)?,
                    mei: r.get(11)?,
                    mei_since: r.get(12)?,
                    municipality: r.get(13)?,
                    uf: r.get(14)?,
                    published_at: r.get(15)?,
                    fetched_at: r.get(16)?,
                })
            },
        )
        .optional()?)
}

fn store(conn: &Connection, i: &CnpjInfo) -> Result<()> {
    conn.execute(
        "INSERT INTO cnpj_info (cnpj, legal_name, trade_name, status, head_office, cnae,
                legal_nature_code, legal_nature, size, simples, simples_since, mei, mei_since,
                municipality, uf, published_at, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
         ON CONFLICT (cnpj) DO UPDATE SET legal_name = ?2, trade_name = ?3, status = ?4,
                head_office = ?5, cnae = ?6, legal_nature_code = ?7, legal_nature = ?8, size = ?9,
                simples = ?10, simples_since = ?11, mei = ?12, mei_since = ?13,
                municipality = ?14, uf = ?15, published_at = ?16, fetched_at = ?17",
        params![
            i.cnpj,
            i.legal_name,
            i.trade_name,
            i.status,
            i.head_office,
            i.cnae,
            i.legal_nature_code,
            i.legal_nature,
            i.size,
            i.simples,
            i.simples_since,
            i.mei,
            i.mei_since,
            i.municipality,
            i.uf,
            i.published_at,
            i.fetched_at
        ],
    )?;
    Ok(())
}

fn ensure_brazil(conn: &Connection) -> Result<()> {
    if crate::country::is_brazil(conn) {
        Ok(())
    } else {
        Err(Error::invalid(t("nucleo-empregador-erro-brasil")))
    }
}

fn answer(info: CnpjInfo, cached: bool) -> CnpjLookup {
    CnpjLookup {
        suggestion: suggest(&info),
        origin: origin(&info),
        info,
        cached,
    }
}

/// Looks up a company: the stored registration when there is one (unless `refresh`), else
/// OpenCNPJ, keeping the answer in the vault. Brazil only; the source must be on.
pub fn lookup(
    conn: &Connection,
    cnpj: &str,
    refresh: bool,
    fetcher: &dyn Fetcher,
    today: chrono::NaiveDate,
) -> Result<CnpjLookup> {
    ensure_brazil(conn)?;
    let cnpj = normalize(cnpj)?;
    if !refresh && let Some(i) = stored(conn, &cnpj)? {
        return Ok(answer(i, true));
    }
    crate::sources::ensure_enabled(conn, SourceId::OpenCnpj)?;
    let fetched = crate::time::fmt_date(today);
    let result = fetcher.get(&url(&cnpj), None, "");
    let outcome = match &result {
        Ok(_) => Ok(()),
        Err(e) => Err(e.clone()),
    };
    let parsed = match result {
        Ok(Fetched::Body { bytes, .. }) => parse(&bytes, &fetched),
        Ok(Fetched::NotFound) | Ok(Fetched::NotModified) => Ok(None),
        Err(e) => Err(Error::invalid(t_args(
            "nucleo-empregador-erro-consulta",
            &args(&[("erro", e.into())]),
        ))),
    };
    // A malformed answer is a failure of the source, too.
    let outcome = match (&outcome, &parsed) {
        (Ok(()), Err(e)) => Err(e.message()),
        _ => outcome,
    };
    let _ = crate::sources::record_result(conn, SourceId::OpenCnpj, &outcome, today);
    match parsed? {
        Some(i) if i.cnpj == cnpj => {
            store(conn, &i)?;
            Ok(answer(i, false))
        }
        Some(_) => Err(Error::invalid(t("nucleo-empregador-erro-resposta"))),
        None => Err(Error::not_found(t_args(
            "nucleo-empregador-erro-cnpj-ausente",
            &args(&[("cnpj", crate::research::format_cnpj(&cnpj).into())]),
        ))),
    }
}
