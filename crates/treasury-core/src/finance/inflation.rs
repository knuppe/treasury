//! Deflação por índices mensais (IPCA, US CPI) ou pela expansão monetária (M2).
//! Dentro do mês, a variação é distribuída de forma geométrica pró-rata pelos dias corridos.

use chrono::{Datelike, NaiveDate};
use rust_decimal::prelude::*;

/// Variação mensal de um índice (ex.: IPCA de out/2026 = 0,56%).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonthlyRate {
    pub year: i32,
    pub month: u32,
    /// Variação no mês, em % (0,56 = 0,56%).
    pub pct: Decimal,
    /// Projeção (Focus) ou repetição do último dado: ainda não oficial.
    pub estimated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Factor {
    pub factor: Decimal,
    pub estimated: bool,
}

fn days_in_month(y: i32, m: u32) -> u32 {
    crate::time::days_in_month(y, m)
}

/// Fator acumulado do índice entre `from` (inclusive) e `to` (exclusive).
/// `None` se faltar algum mês do intervalo na série.
pub fn accumulated_factor(
    series: &[MonthlyRate],
    from: NaiveDate,
    to: NaiveDate,
) -> Option<Factor> {
    if to <= from {
        return Some(Factor {
            factor: Decimal::ONE,
            estimated: false,
        });
    }
    let mut factor = Decimal::ONE;
    let mut estimated = false;
    let (mut y, mut m) = (from.year(), from.month());
    loop {
        let first = NaiveDate::from_ymd_opt(y, m, 1)?;
        if first >= to {
            break;
        }
        let dim = days_in_month(y, m);
        let next = crate::time::add_months(first, 1);
        let start = from.max(first);
        let end = to.min(next);
        let days = (end - start).num_days();
        if days > 0 {
            let rate = series.iter().find(|r| r.year == y && r.month == m)?;
            estimated |= rate.estimated;
            let base = Decimal::ONE + rate.pct / Decimal::ONE_HUNDRED;
            let f = if days as u32 == dim {
                base
            } else {
                super::pow_dec(base, Decimal::from(days) / Decimal::from(dim))
            };
            factor *= f;
        }
        (y, m) = (next.year(), next.month());
    }
    Some(Factor { factor, estimated })
}

/// Fator a partir de um nível (estoque) como o M2: nível(t₁) ÷ nível(t₀), com
/// interpolação geométrica entre fechamentos mensais.
pub fn level_factor(
    levels: &[(NaiveDate, Decimal)],
    from: NaiveDate,
    to: NaiveDate,
) -> Option<Decimal> {
    let at = |d: NaiveDate| -> Option<Decimal> {
        let mut v: Vec<&(NaiveDate, Decimal)> = levels.iter().collect();
        v.sort_by_key(|(dd, _)| *dd);
        let after = v.iter().position(|(dd, _)| *dd >= d)?;
        let (d1, l1) = *v[after];
        if d1 == d || after == 0 {
            return (d1 == d).then_some(l1);
        }
        let (d0, l0) = *v[after - 1];
        let t = Decimal::from((d - d0).num_days()) / Decimal::from((d1 - d0).num_days());
        Some(l0 * super::pow_dec(l1 / l0, t))
    };
    Some(at(to)? / at(from)?)
}

/// Converte um valor de `from` para moeda de `to` (centavos, arredondado).
pub fn adjust(amount_cents: i64, factor: Decimal) -> i64 {
    (Decimal::from(amount_cents) * factor)
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()
        .unwrap_or(i64::MAX)
}

#[cfg(test)]
#[path = "inflation_tests.rs"]
mod tests;
