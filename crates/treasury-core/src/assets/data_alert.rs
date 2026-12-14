//! Alerta "dados dos ativos para completar": um por episódio. O episódio abre quando as
//! fontes do cofre têm sugestões para campos vazios, conflitos ou atualizações
//! ([`super::enrich::data_gaps`]) e fecha quando não sobra nada (o alerta aberto vira
//! resolvido); o próximo episódio pode alertar de novo. Conferido no `tick` do app a cada
//! [`EVERY_HOURS`] e logo depois de uma consulta às fontes.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ai::alerts::{self, AlertSeverity, AlertStatus, AlertStatusArgs, Msg, NewAlert};
use crate::error::Result;
use crate::time::now_utc;

pub const KIND: &str = "asset_data_gaps";
const SETTING: &str = "assets.data_alert";
pub const EVERY_HOURS: i64 = 6;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct State {
    /// Número do episódio atual (a chave de deduplicação do alerta).
    episode: i64,
    /// Alerta do episódio aberto, se houver.
    alert_id: Option<String>,
    last_check: Option<String>,
}

fn due(s: &State) -> bool {
    s.last_check
        .as_deref()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .is_none_or(|t| {
            (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_hours() >= EVERY_HOURS
        })
}

/// Confere se já passou da hora; banco só de leitura ou sem ativos: nada.
pub fn check_due(conn: &Connection) -> Result<Option<String>> {
    let s: State = crate::settings::get_or(conn, SETTING, State::default())?;
    if !due(&s) {
        return Ok(None);
    }
    check(conn)
}

/// Confere agora: abre o episódio (e cria o alerta) ou fecha. Devolve o alerta criado.
pub fn check(conn: &Connection) -> Result<Option<String>> {
    let mut s: State = crate::settings::get_or(conn, SETTING, State::default())?;
    s.last_check = Some(now_utc());
    let g = super::enrich::data_gaps(conn, &super::enrich::DataGapsArgs::default())?;
    let sum = &g.summary;
    let pending = sum.fill + sum.conflicts + sum.updates;
    let mut created = None;
    if pending == 0 {
        if let Some(id) = s.alert_id.take() {
            alerts::set_status(
                conn,
                &AlertStatusArgs {
                    ids: vec![id],
                    status: AlertStatus::Resolved,
                },
            )
            .ok();
            s.episode += 1;
        }
    } else if s.alert_id.is_none() {
        // Exemplos: até três tickers com sugestão de setor (o caso mais comum).
        let examples: Vec<String> = g
            .assets
            .iter()
            .filter(|a| a.fields.iter().any(|f| f.field == "sector"))
            .chain(g.assets.iter())
            .filter_map(|a| a.ticker.clone().or(Some(a.name.clone())))
            .fold(vec![], |mut v, t| {
                if !v.contains(&t) && v.len() < 3 {
                    v.push(t);
                }
                v
            });
        let assets = g.assets.len() as i64;
        created = alerts::create(
            conn,
            &NewAlert {
                kind: KIND,
                severity: AlertSeverity::Info,
                title: Msg::new("alertas-dados-ativos-titulo").arg("n", pending),
                body: vec![
                    Msg::new("alertas-dados-ativos-corpo")
                        .arg("campos", pending)
                        .arg("ativos", assets)
                        .arg("exemplos", examples.join(", "))
                        .into(),
                    "\n\n".into(),
                    Msg::new("alertas-dados-ativos-onde").into(),
                ],
                source: "dados dos ativos",
                dedupe_key: Some(format!("{KIND}:{}", s.episode)),
                ref_table: None,
                ref_id: None,
                data: json!({
                    "fill": sum.fill, "fill_high": sum.fill_high, "conflicts": sum.conflicts,
                    "updates": sum.updates, "missing_sector": sum.missing_sector, "assets": assets,
                }),
            },
        )?;
        // Já existia (mesma chave): o episódio continua com o alerta antigo.
        s.alert_id = created.clone().or(Some(String::new()));
    }
    crate::settings::set(conn, SETTING, &s)?;
    Ok(created)
}

#[cfg(test)]
#[path = "data_alert_tests.rs"]
mod tests;
