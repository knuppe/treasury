//! Employer profile of a CLT job (Brazil; docs/brazil/employer-charges.md): the three plain
//! questions (who the employer is, its size, what it does) and the optional details (CNAE,
//! payroll relief, FAP), all with "I don't know" (`NULL`). The Taxes screen uses it to estimate
//! what the employer paid because of the job (`tax_burden::employer`).

use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{IncomeSourceKind, get_source};
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::ids::Id;
use crate::tax_burden::employer::{
    self, EmployerKind, EmployerProfile, cnae_digits, is_sector, rat_of_cnae,
};
use crate::time::now_utc;

/// A sector of the third question and whether the payroll relief exists in it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmployerSectorOption {
    pub key: String,
    pub relief_possible: bool,
}

/// The employer profile of a job, with what the dialog needs around it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmployerView {
    pub source_id: Id,
    pub source_name: String,
    pub employer: Option<String>,
    pub employer_cnpj: Option<String>,
    pub profile: EmployerProfile,
    /// `complete`, `sector_missing` or `regime_missing`.
    pub profile_state: String,
    /// Last change of the profile; `null` when never answered.
    pub updated_at: Option<String>,
    /// The company's registration, when a lookup already brought it (`cnpj.lookup`).
    pub cnpj_info: Option<crate::cnpj::CnpjInfo>,
    /// The profile that registration suggests.
    pub suggestion: Option<crate::cnpj::EmployerSuggestion>,
    pub cnpj_origin: Option<String>,
    pub sectors: Vec<EmployerSectorOption>,
}

/// The whole profile of a job (replaces the saved one; `null` = "I don't know").
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmployerInput {
    pub source_id: Id,
    #[serde(flatten)]
    pub profile: EmployerProfile,
}

/// Brazil and a CLT job: the only place the profile exists.
fn ensure(conn: &Connection, source_id: &str) -> Result<super::IncomeSource> {
    if !crate::country::is_brazil(conn) {
        return Err(Error::invalid(t("nucleo-empregador-erro-brasil")));
    }
    let s = get_source(conn, source_id)?;
    if s.kind != IncomeSourceKind::Clt {
        return Err(Error::invalid(t("nucleo-empregador-erro-clt")));
    }
    Ok(s)
}

pub fn sectors() -> Vec<EmployerSectorOption> {
    employer::data()
        .sectors
        .iter()
        .map(|s| EmployerSectorOption {
            key: s.key.clone(),
            relief_possible: s.relief_possible,
        })
        .chain(std::iter::once(EmployerSectorOption {
            key: "other".into(),
            relief_possible: false,
        }))
        .collect()
}

pub fn view(conn: &Connection, source_id: &str) -> Result<EmployerView> {
    let s = ensure(conn, source_id)?;
    let (profile, updated_at) = match employer::profile_of(conn, source_id)? {
        Some((p, u)) => (p, Some(u)),
        None => (EmployerProfile::default(), None),
    };
    let info = match s
        .employer_cnpj
        .as_deref()
        .and_then(|c| crate::cnpj::normalize(c).ok())
    {
        Some(c) => crate::cnpj::stored(conn, &c)?,
        None => None,
    };
    Ok(EmployerView {
        source_id: s.id,
        source_name: s.name,
        employer: s.employer,
        employer_cnpj: s.employer_cnpj,
        profile_state: profile.state().into(),
        profile,
        updated_at,
        suggestion: info.as_ref().map(crate::cnpj::suggest),
        cnpj_origin: info.as_ref().map(crate::cnpj::origin),
        cnpj_info: info,
        sectors: sectors(),
    })
}

/// Checks and normalizes a profile: the sector is a key of the list, the CNAE has 7 digits and
/// exists in Anexo V, the FAP is between 0.5 and 2.0. Size, sector and payroll relief only
/// apply to a company.
pub fn clean(p: &EmployerProfile) -> Result<EmployerProfile> {
    let mut p = p.clone();
    if p.kind != Some(EmployerKind::Company) {
        p.regime = None;
        p.sector = None;
        p.payroll_relief = None;
    }
    if let Some(s) = &p.sector {
        let s = s.trim().to_string();
        if !is_sector(&s) {
            return Err(Error::invalid(t_args(
                "nucleo-empregador-erro-setor",
                &args(&[("setor", s.into())]),
            )));
        }
        p.sector = Some(s);
    }
    p.cnae = p
        .cnae
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_string);
    if let Some(c) = &p.cnae {
        let d = cnae_digits(c);
        if d.len() != 7 || rat_of_cnae(&d).is_none() {
            return Err(Error::invalid(t_args(
                "nucleo-empregador-erro-cnae",
                &args(&[("cnae", c.clone().into())]),
            )));
        }
        p.cnae = Some(d);
    }
    if let Some(f) = p.fap {
        let d = employer::data();
        if !f.is_finite() || f < d.fap.min || f > d.fap.max {
            return Err(Error::invalid(t("nucleo-empregador-erro-fap")));
        }
        p.fap = Some((f * 10_000.0).round() / 10_000.0);
    }
    Ok(p)
}

pub fn set(tx: &Transaction<'_>, i: &EmployerInput) -> Result<()> {
    ensure(tx, &i.source_id)?;
    let p = clean(&i.profile)?;
    if p.is_empty() {
        tx.execute(
            "DELETE FROM income_employer WHERE source_id = ?1",
            [&i.source_id],
        )?;
        return Ok(());
    }
    tx.execute(
        "INSERT INTO income_employer (source_id, kind, regime, sector, cnae, payroll_relief, fap,
                                      updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (source_id) DO UPDATE SET kind = ?2, regime = ?3, sector = ?4, cnae = ?5,
                payroll_relief = ?6, fap = ?7, updated_at = ?8",
        params![
            i.source_id,
            p.kind.map(EmployerKind::as_str),
            p.regime.map(employer::EmployerRegime::as_str),
            p.sector,
            p.cnae,
            p.payroll_relief,
            p.fap.map(|f| format!("{f:.4}")),
            now_utc()
        ],
    )?;
    Ok(())
}
