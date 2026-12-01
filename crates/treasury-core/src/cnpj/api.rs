//! `cnpj.lookup`: the company's public registration by CNPJ (OpenCNPJ), only for the person,
//! in a Brazilian vault, outside the history (docs/brazil/employer-charges.md).

use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use crate::api::{Ctx, parse_args, to_value};
use crate::error::{Error, Result};
use crate::i18n::t;

/// Nothing here is read-only: a lookup goes to the network.
pub const READ_ONLY: &[&str] = &[];

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct CnpjLookupArgs {
    pub cnpj: String,
    /// Ask OpenCNPJ again even when the vault already has the registration.
    #[serde(default)]
    #[ts(optional)]
    pub refresh: Option<bool>,
}

pub fn handle(ctx: &mut Ctx<'_>, action: &str, args: Value) -> Result<Value> {
    match action {
        "lookup" => {
            // Only the person, on a click: never the agent, the MCP or a routine.
            if *ctx.actor != crate::api::Actor::User {
                return Err(Error::Forbidden(t("nucleo-empregador-erro-so-interface")));
            }
            let a: CnpjLookupArgs = parse_args(args)?;
            let fetcher = crate::research::net::HttpFetcher::new();
            to_value(super::lookup(
                ctx.conn(),
                &a.cnpj,
                a.refresh.unwrap_or(false),
                &fetcher,
                crate::time::today_local(),
            )?)
        }
        _ => Err(Error::UnknownCommand(format!("cnpj.{action}"))),
    }
}
