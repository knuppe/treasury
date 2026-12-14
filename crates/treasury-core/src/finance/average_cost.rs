//! Preço médio ponderado (regra da Receita Federal): custos de compra (corretagem,
//! emolumentos) entram no custo; vendas realizam resultado contra o preço médio e não
//! alteram o médio; desdobramentos e grupamentos ajustam quantidade e médio sem mudar o
//! custo total; bonificações somam quantidade com o custo atribuído.

use rust_decimal::Decimal;

use crate::error::{Error, Result};
use crate::i18n::t;

#[derive(Debug, Clone, PartialEq)]
pub enum PositionEvent {
    Buy {
        qty: Decimal,
        price: Decimal,
        fees: Decimal,
    },
    Sell {
        qty: Decimal,
        price: Decimal,
        fees: Decimal,
    },
    /// Desdobramento (fator > 1) ou grupamento (fator < 1): nova quantidade = antiga × fator.
    Split { factor: Decimal },
    /// Bonificação em ações, com o custo unitário atribuído pela companhia.
    Bonus { qty: Decimal, unit_cost: Decimal },
    /// Amortização/devolução de capital: reduz o custo total sem mudar a quantidade.
    CapitalReturn { amount: Decimal },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Position {
    pub qty: Decimal,
    /// Custo total (moeda do ativo).
    pub cost: Decimal,
    /// Resultado realizado acumulado.
    pub realized: Decimal,
}

impl Position {
    pub fn avg_price(&self) -> Option<Decimal> {
        (!self.qty.is_zero()).then(|| self.cost / self.qty)
    }

    /// Aplica um evento. Devolve o resultado realizado pelo evento (vendas).
    pub fn apply(&mut self, ev: &PositionEvent) -> Result<Decimal> {
        match ev {
            PositionEvent::Buy { qty, price, fees } => {
                if *qty <= Decimal::ZERO {
                    return Err(Error::invalid(t(
                        "nucleo-planejamento-erro-compra-positiva",
                    )));
                }
                self.qty += qty;
                self.cost += qty * price + fees;
                Ok(Decimal::ZERO)
            }
            PositionEvent::Sell { qty, price, fees } => {
                if *qty <= Decimal::ZERO {
                    return Err(Error::invalid(t("nucleo-planejamento-erro-venda-positiva")));
                }
                if *qty > self.qty {
                    return Err(Error::invalid(t("nucleo-planejamento-erro-venda-maior")));
                }
                let avg = self.cost / self.qty;
                let cost_out = avg * qty;
                let realized = qty * price - fees - cost_out;
                self.qty -= qty;
                self.cost = if self.qty.is_zero() {
                    Decimal::ZERO
                } else {
                    self.cost - cost_out
                };
                self.realized += realized;
                Ok(realized)
            }
            PositionEvent::Split { factor } => {
                if *factor <= Decimal::ZERO {
                    return Err(Error::invalid(t(
                        "nucleo-planejamento-erro-fator-desdobramento",
                    )));
                }
                self.qty *= factor;
                Ok(Decimal::ZERO)
            }
            PositionEvent::Bonus { qty, unit_cost } => {
                self.qty += qty;
                self.cost += qty * unit_cost;
                Ok(Decimal::ZERO)
            }
            PositionEvent::CapitalReturn { amount } => {
                self.cost = (self.cost - amount).max(Decimal::ZERO);
                Ok(Decimal::ZERO)
            }
        }
    }
}

#[cfg(test)]
#[path = "average_cost_tests.rs"]
mod tests;
