//! Cálculos puros da renda fixa: prazo e duration, liquidez, volatilidade, curva do Tesouro,
//! taxa em % do CDI, spread, cobertura do FGC e nome do emissor para comparar. Taxas em
//! fração ao ano (0,0684 = 6,84% a.a.); dinheiro em `Decimal`, `f64` só para razões.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;

use crate::assets::Liquidity;
use crate::research::to_f64;

/// Dias úteis por ano (convenção do CDI e do Tesouro).
const BUSINESS_DAYS: f64 = 252.0;
const DAYS_PER_YEAR: f64 = 365.25;

/// Anos entre duas datas (dias corridos ÷ 365,25).
pub fn years_between(from: NaiveDate, to: NaiveDate) -> f64 {
    (to - from).num_days() as f64 / DAYS_PER_YEAR
}

/// Duration de Macaulay (anos) de fluxos (data, valor) descontados à taxa anual `y`; só os
/// fluxos depois de `today`.
pub fn macaulay(today: NaiveDate, flows: &[(NaiveDate, f64)], y: f64) -> Option<f64> {
    let (mut pv, mut tpv) = (0.0, 0.0);
    for (d, cf) in flows.iter().filter(|(d, _)| *d > today) {
        let t = years_between(today, *d);
        let v = cf / (1.0 + y).powf(t);
        pv += v;
        tpv += t * v;
    }
    (pv > 0.0).then(|| tpv / pv)
}

/// Mesmo dia `months` meses antes (último dia do mês quando não existe).
fn months_before(d: NaiveDate, months: i32) -> NaiveDate {
    crate::time::add_months(d, -months)
}

/// Título com cupom semestral (`coupon` anual, ex.: 6% no IPCA+ com juros) até o vencimento.
pub fn coupon_duration(today: NaiveDate, maturity: NaiveDate, coupon: f64, y: f64) -> Option<f64> {
    let c = (1.0 + coupon).sqrt() - 1.0;
    let mut flows = vec![(maturity, 1.0 + c)];
    let mut k = 1;
    loop {
        let d = months_before(maturity, 6 * k);
        if d <= today {
            break;
        }
        flows.push((d, c));
        k += 1;
    }
    macaulay(today, &flows, y)
}

/// Título que paga `n` parcelas mensais iguais terminando no vencimento (Renda+, Educa+).
pub fn annuity_duration(today: NaiveDate, maturity: NaiveDate, n: u32, y: f64) -> Option<f64> {
    let flows: Vec<(NaiveDate, f64)> = (0..n as i32)
        .map(|k| (months_before(maturity, k), 1.0))
        .collect();
    macaulay(today, &flows, y)
}

/// Dias até o dinheiro estar disponível: liquidez diária = 1 dia (liquidação); carência e
/// vencimento contam os dias que faltam.
pub fn liquidity_days(
    liquidity: Liquidity,
    grace: Option<NaiveDate>,
    maturity: Option<NaiveDate>,
    today: NaiveDate,
) -> Option<f64> {
    let until = |d: NaiveDate| ((d - today).num_days().max(0) as f64).max(1.0);
    match liquidity {
        Liquidity::Daily => Some(1.0),
        Liquidity::AfterGrace => match grace {
            Some(g) => Some(until(g)),
            None => maturity.map(until),
        },
        Liquidity::AtMaturity => maturity.map(until),
    }
}

/// Volatilidade anualizada dos retornos logarítmicos diários (pelo menos 20 retornos).
pub fn annualized_volatility(prices: &[f64]) -> Option<f64> {
    let r: Vec<f64> = prices
        .windows(2)
        .filter(|w| w[0] > 0.0 && w[1] > 0.0)
        .map(|w| (w[1] / w[0]).ln())
        .collect();
    if r.len() < 20 {
        return None;
    }
    let n = r.len() as f64;
    let mean = r.iter().sum::<f64>() / n;
    let var = r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    Some(var.sqrt() * BUSINESS_DAYS.sqrt())
}

/// Taxa da curva no prazo (anos), interpolada linearmente entre os vértices e constante
/// fora deles. `points` em qualquer ordem.
pub fn curve_rate(points: &[(f64, f64)], years: f64) -> Option<f64> {
    let mut p: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|(t, r)| t.is_finite() && r.is_finite())
        .collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (first, last) = (p.first()?, p.last()?);
    if years <= first.0 {
        return Some(first.1);
    }
    if years >= last.0 {
        return Some(last.1);
    }
    let w = p.windows(2).find(|w| years <= w[1].0)?;
    let ((x0, y0), (x1, y1)) = (w[0], w[1]);
    Some(if x1 == x0 {
        y1
    } else {
        y0 + (y1 - y0) * (years - x0) / (x1 - x0)
    })
}

/// Taxa diária equivalente (252 dias úteis).
fn daily(annual: f64) -> f64 {
    (1.0 + annual).powf(1.0 / BUSINESS_DAYS) - 1.0
}

/// Taxa anual expressa em % do CDI (razão das taxas diárias): 1,10 = 110% do CDI.
pub fn pct_of(annual: f64, reference: f64) -> Option<f64> {
    let r = daily(reference);
    (r > 0.0).then(|| daily(annual) / r)
}

/// Equivalente tributado de um rendimento isento: divide por (1 − IR).
pub fn gross_up(x: f64, ir: f64) -> f64 {
    x / (1.0 - ir)
}

/// IPCA+ em nominal com a inflação implícita entre o prefixado e o IPCA+ do mesmo prazo:
/// (1 + real) × (1 + pré) ÷ (1 + real do Tesouro) − 1.
pub fn real_to_nominal(real: f64, pre_ref: f64, real_ref: f64) -> f64 {
    (1.0 + real) * (1.0 + pre_ref) / (1.0 + real_ref) - 1.0
}

/// Juro real: (1 + nominal) ÷ (1 + inflação) − 1.
pub fn real_rate(nominal: f64, inflation: f64) -> f64 {
    (1.0 + nominal) / (1.0 + inflation) - 1.0
}

/// Remuneração anual da poupança (regra de 2012): Selic meta acima do limite → 0,5% a.m. +
/// TR; senão 70% da Selic + TR.
pub fn savings_yield(selic: f64, tr_12m: f64, threshold: f64, monthly: f64, share: f64) -> f64 {
    let base = if selic > threshold {
        (1.0 + monthly).powi(12) - 1.0
    } else {
        share * selic
    };
    (1.0 + base) * (1.0 + tr_12m) - 1.0
}

/// Cobertura do FGC de uma posição.
#[derive(Debug, Clone, PartialEq)]
pub struct FgcOut {
    /// Parte coberta (0–1), ponderada pelo valor da posição de cada titular.
    pub coverage: f64,
    /// Quanto a exposição dos titulares à instituição passa do limite por CPF.
    pub excess: Decimal,
    /// Maior exposição de um titular à instituição.
    pub max_exposure: Decimal,
}

/// Cobertura: para cada titular, min(1, limite ÷ exposição na instituição) × min(1, teto
/// global ÷ soma do que está coberto em todas as instituições), ponderada pela parte da
/// posição que é dele. Sem posição, a cobertura é total (dentro do limite).
pub fn fgc_coverage(
    position: &BTreeMap<String, Decimal>,
    at_institution: &BTreeMap<String, Decimal>,
    covered_total: &BTreeMap<String, Decimal>,
    limit: Decimal,
    global: Decimal,
) -> FgcOut {
    let (mut acc, mut total) = (0.0, 0.0);
    let mut excess = Decimal::ZERO;
    let mut max_exposure = Decimal::ZERO;
    for (who, v) in position {
        let exp = at_institution.get(who).copied().unwrap_or(*v).max(*v);
        max_exposure = max_exposure.max(exp);
        let inst = if exp > limit {
            excess += exp - limit;
            to_f64(limit / exp)
        } else {
            1.0
        };
        let all = covered_total.get(who).copied().unwrap_or(Decimal::ZERO);
        let glob = if all > global {
            to_f64(global / all)
        } else {
            1.0
        };
        let w = to_f64(*v);
        acc += w * inst * glob;
        total += w;
    }
    FgcOut {
        coverage: if total > 0.0 { acc / total } else { 1.0 },
        excess,
        max_exposure,
    }
}

/// Nome do emissor para comparar: normalizado, sem palavras genéricas ("banco", "S.A.",
/// "prudencial"…). Comparação conservadora: só nomes que ficam iguais.
pub fn core_name(s: &str, stopwords: &[String]) -> String {
    crate::research::norm(s)
        .split_whitespace()
        .filter(|w| !stopwords.iter().any(|x| x == w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ano (4 dígitos) no fim de um nome ("Tesouro IPCA+ 2035").
pub fn trailing_year(s: &str) -> Option<i32> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|w| w.len() == 4)
        .filter_map(|w| w.parse::<i32>().ok())
        .rfind(|y| (1990..=2100).contains(y))
}

/// Mês de referência (ano, mês) de uma data.
pub fn ym(d: NaiveDate) -> (i32, u32) {
    (d.year(), d.month())
}

#[cfg(test)]
#[path = "calc_tests.rs"]
mod tests;
