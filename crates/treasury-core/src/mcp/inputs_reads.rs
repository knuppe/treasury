//! Entradas das leituras que a interface já mostrava e o MCP ainda não lia (D18; auditoria da
//! visão de 17/11/2026): IR anual e DARFs, informes de rendimentos, contas de aposentadoria,
//! simulações de dívida, Consumo e algumas leituras menores.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::inputs::{
    DATE_PATTERN, MONTH_PATTERN, ToolInput, check_date, check_month, check_non_empty, to_object,
    tx, tx_args, tx_campo,
};

fn check_year(year: i32) -> Result<(), String> {
    if (2000..=2100).contains(&year) {
        Ok(())
    } else {
        Err(tx("mcp-valida-ano"))
    }
}

fn check_not_negative(field: &str, v: i64) -> Result<(), String> {
    if v < 0 {
        return Err(tx_campo("mcp-valida-nao-negativo", field));
    }
    Ok(())
}

fn check_limit(limit: Option<i64>) -> Result<(), String> {
    if let Some(l) = limit
        && !(1..=200).contains(&l)
    {
        return Err(tx_args(
            "mcp-valida-faixa",
            &[
                ("campo", "limit".to_string().into()),
                ("min", 1.into()),
                ("max", 200.into()),
            ],
        ));
    }
    Ok(())
}

/// Corta a lista em `limit` (padrão `default`) e diz quantas havia.
fn cap(value: Value, limit: Option<i64>, default: i64) -> Value {
    let Value::Array(mut items) = value else {
        return value;
    };
    let total = items.len();
    items.truncate(limit.unwrap_or(default).clamp(1, 200) as usize);
    json!({ "items": items, "total": total, "truncated": total > limit.unwrap_or(default) as usize })
}

// ---------------------------------------------------------------------------
// IR (Brasil)

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnnualTaxDraftInput {
    /// Calendar year of the income (the return is filed the following year), e.g. 2025.
    pub year: i32,
    /// Member (CPF) whose return to draft (see `list_members`); default: the whole family.
    pub member_id: Option<String>,
}

impl ToolInput for AnnualTaxDraftInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_year(self.year)?;
        to_object(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDarfsInput {
    /// Only DARFs of this calendar year (by the tax period).
    pub year: Option<i32>,
    /// Only this member's DARFs; default: all.
    pub member_id: Option<String>,
}

impl ToolInput for ListDarfsInput {
    fn to_api_args(&self) -> Result<Value, String> {
        if let Some(y) = self.year {
            check_year(y)?;
        }
        to_object(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DarfChargesInput {
    /// DARF id (see `list_darfs`).
    pub id: String,
    /// Payment date `YYYY-MM-DD` (default: today).
    #[schemars(pattern(DATE_PATTERN))]
    pub paid_at: Option<String>,
}

impl ToolInput for DarfChargesInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_non_empty("id", &self.id)?;
        check_date("paid_at", &self.paid_at)?;
        to_object(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CarneLeaoInput {
    /// Month `YYYY-MM` the income was received.
    #[schemars(pattern(MONTH_PATTERN))]
    pub month: String,
    /// Received in the month from individuals and from abroad, in cents (BRL).
    pub income: i64,
    /// Official social security (INSS) paid in the month, in cents.
    pub social_security: Option<i64>,
    /// Number of dependents.
    pub dependents: Option<u32>,
    /// Court-ordered alimony paid in the month, in cents.
    pub alimony: Option<i64>,
    /// Professional expenses (livro-caixa) of the month, in cents.
    pub livro_caixa: Option<i64>,
    /// Tax paid abroad on that income in the month, in cents (offsets the tax due).
    pub foreign_tax: Option<i64>,
}

impl ToolInput for CarneLeaoInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_month("month", &Some(self.month.clone()))?;
        check_not_negative("income", self.income)?;
        for (f, v) in [
            ("social_security", self.social_security),
            ("alimony", self.alimony),
            ("livro_caixa", self.livro_caixa),
            ("foreign_tax", self.foreign_tax),
        ] {
            check_not_negative(f, v.unwrap_or(0))?;
        }
        to_object(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhysicalGainInput {
    /// Physical asset id (see `list_physical_assets`).
    pub asset_id: String,
    /// Sale date `YYYY-MM-DD` (default: the sale recorded on the asset).
    #[schemars(pattern(DATE_PATTERN))]
    pub sale_date: Option<String>,
    /// Sale price in cents (default: the one recorded on the asset).
    pub sale_price: Option<i64>,
    /// Sale costs (brokerage, fees) in cents.
    pub sale_costs: Option<i64>,
    /// The family's only property (exemption up to the legal limit).
    pub only_property: Option<bool>,
    /// Amount reinvested in another home within 180 days, in cents (exemption).
    pub reinvested: Option<i64>,
}

impl ToolInput for PhysicalGainInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_non_empty("asset_id", &self.asset_id)?;
        check_date("sale_date", &self.sale_date)?;
        for (f, v) in [
            ("sale_price", self.sale_price),
            ("sale_costs", self.sale_costs),
            ("reinvested", self.reinvested),
        ] {
            check_not_negative(f, v.unwrap_or(0))?;
        }
        to_object(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IncomeReportsInput {
    /// Calendar year (default: the previous year).
    pub year: Option<i32>,
}

impl ToolInput for IncomeReportsInput {
    fn to_api_args(&self) -> Result<Value, String> {
        if let Some(y) = self.year {
            check_year(y)?;
        }
        to_object(self)
    }
}

// ---------------------------------------------------------------------------
// Dívidas

/// `last`: from the last installments backwards (shortens the contract); `next`: the next
/// installments onwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum AnticipateOrder {
    Last,
    Next,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnticipationInput {
    /// Contract id (see `list_loans`).
    pub loan_id: String,
    /// Payment date `YYYY-MM-DD`.
    #[schemars(pattern(DATE_PATTERN))]
    pub date: String,
    /// How many installments to pay in advance.
    pub count: u32,
    /// Which installments: `last` or `next`.
    pub order: AnticipateOrder,
}

impl ToolInput for AnticipationInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_non_empty("loan_id", &self.loan_id)?;
        check_date("date", &Some(self.date.clone()))?;
        if self.count == 0 {
            return Err(tx_campo("mcp-valida-positivo", "count"));
        }
        to_object(self)
    }
}

/// Amortization system of the new contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum AmortSystem {
    Sac,
    Price,
    Bullet,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PortabilityInput {
    /// Contract id (see `list_loans`).
    pub loan_id: String,
    /// New effective annual rate in percent, as decimal text (e.g. "11.5").
    pub annual_rate: String,
    /// New term in months (default: the remaining term).
    pub term_months: Option<u32>,
    /// Amortization system of the new contract (default: the current one).
    pub system: Option<AmortSystem>,
    /// Portability costs (fees, appraisal), in cents.
    pub costs: Option<i64>,
}

impl ToolInput for PortabilityInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_non_empty("loan_id", &self.loan_id)?;
        if self
            .annual_rate
            .trim()
            .parse::<rust_decimal::Decimal>()
            .is_err()
        {
            return Err(tx_campo("mcp-valida-decimal", "annual_rate"));
        }
        check_not_negative("costs", self.costs.unwrap_or(0))?;
        to_object(self)
    }
}

/// Kind of asset the consórcio buys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum ConsortiumSegmentInput {
    RealEstate,
    Car,
    Motorcycle,
    Other,
}

/// Income tax on the invested money: `regressive` (22.5% to 15% per deposit) or `exempt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum ConsortiumTaxInput {
    Regressive,
    Exempt,
}

/// What a winning free bid does: `reduce_term` or `reduce_installment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum ConsortiumBidModeInput {
    ReduceTerm,
    ReduceInstallment,
}

/// Amortization of the financing: `sac` or `price`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum ConsortiumFinanceSystemInput {
    Sac,
    Price,
}

/// A consórcio proposal against investing the same installments and against financing.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConsortiumInput {
    /// Kind of asset (default `real_estate`): picks the official averages used for what is
    /// left out.
    pub segment: Option<ConsortiumSegmentInput>,
    /// Price of the asset today = the credit, in cents (BRL).
    #[schemars(range(min = 1))]
    pub price: i64,
    /// Group term in months (default: the official average of the segment).
    #[schemars(range(min = 1, max = 480))]
    pub months: Option<u32>,
    /// Administration fee for the whole term, as a fraction (0.2 = 20%; default: the official
    /// average of the segment).
    #[schemars(range(min = 0.0, max = 1.0))]
    pub admin_fee: Option<f64>,
    /// Reserve fund for the whole term, as a fraction (default 0).
    #[schemars(range(min = 0.0, max = 0.5))]
    pub reserve_fund: Option<f64>,
    /// Insurance per month, as a fraction of the current credit (default 0).
    #[schemars(range(min = 0.0, max = 0.05))]
    pub insurance_monthly: Option<f64>,
    /// Part of the administration fee charged up front, as a fraction of the credit.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub upfront_fee: Option<f64>,
    /// Yearly correction of the credit and of the asset's price, as a fraction (default: the
    /// last 12 months of INCC for real estate and of IPCA for the rest).
    #[schemars(range(min = -0.5, max = 3.0))]
    pub index_rate: Option<f64>,
    /// Gross yearly return of the person's own money, as a fraction (default: the vault's CDI
    /// of today, or its ten-year average when that is lower).
    #[schemars(range(min = -0.5, max = 3.0))]
    pub invest_rate: Option<f64>,
    /// Income tax on that return (default `regressive`).
    pub tax: Option<ConsortiumTaxInput>,
    /// Money already saved, in cents: invested from day one and used as the down payment of
    /// the financing.
    #[schemars(range(min = 0))]
    pub savings: Option<i64>,
    /// Contemplation month shown in the consórcio summary (default: half of the term).
    #[schemars(range(min = 1, max = 480))]
    pub contemplation_month: Option<u32>,
    /// Free bid paid in that month, as a fraction of the credit.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub free_bid: Option<f64>,
    /// Embedded bid, as a fraction of the credit (it is taken out of the credit received).
    #[schemars(range(min = 0.0, max = 1.0))]
    pub embedded_bid: Option<f64>,
    /// What the free bid does to the installments left (default `reduce_term`).
    pub bid_mode: Option<ConsortiumBidModeInput>,
    /// Group numbers from the assembly minutes, for the draw odds: quotas not yet
    /// contemplated. Needs `draws_per_month` too.
    #[schemars(range(min = 1))]
    pub active_quotas: Option<u32>,
    /// Contemplations by draw per month in the group.
    #[schemars(range(min = 0.0))]
    pub draws_per_month: Option<f64>,
    /// Contemplations by bid per month in the group.
    #[schemars(range(min = 0.0))]
    pub bids_per_month: Option<f64>,
    /// Total yearly cost of the financing (CET), as a fraction (default: the Banco Central's
    /// average for the segment; none for `other`).
    #[schemars(range(min = 0.0, max = 3.0))]
    pub fin_rate: Option<f64>,
    /// Financing term in months (default 360 for real estate, 48 for cars, 36 for motorcycles).
    #[schemars(range(min = 1, max = 600))]
    pub fin_months: Option<u32>,
    /// Amortization of the financing (default `sac`).
    pub fin_system: Option<ConsortiumFinanceSystemInput>,
    /// Down payment of the financing in cents (default: `savings`).
    #[schemars(range(min = 0))]
    pub fin_down: Option<i64>,
    /// Monthly cost of not having the asset yet (rent), in cents of today. Without it, an
    /// early contemplation has no value in the comparison.
    #[schemars(range(min = 0))]
    pub waiting_cost_monthly: Option<i64>,
    /// Horizon in months (never shorter than the group and the financing).
    #[schemars(range(min = 1, max = 600))]
    pub horizon_months: Option<u32>,
    /// "If I leave in month X": adds the refund estimate.
    #[schemars(range(min = 1, max = 480))]
    pub exit_month: Option<u32>,
    /// Contract penalty on the refund, as a fraction (default 0).
    #[schemars(range(min = 0.0, max = 1.0))]
    pub exit_penalty: Option<f64>,
    /// One point of the curve every N contemplation months (default 12; 1 = every month).
    #[schemars(range(min = 1, max = 480))]
    pub curve_step: Option<u32>,
}

impl ToolInput for ConsortiumInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_not_negative("savings", self.savings.unwrap_or(0))?;
        check_not_negative("fin_down", self.fin_down.unwrap_or(0))?;
        check_not_negative(
            "waiting_cost_monthly",
            self.waiting_cost_monthly.unwrap_or(0),
        )?;
        let mut args = to_object(self)?;
        // The screen draws every month; the agent reads one point a year unless it asks.
        if self.curve_step.is_none() {
            args["curve_step"] = json!(12);
        }
        Ok(args)
    }
}

// ---------------------------------------------------------------------------
// Consumo

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConsumptionSummaryInput {
    /// Month `YYYY-MM` (default: the current month).
    #[schemars(pattern(MONTH_PATTERN))]
    pub month: Option<String>,
    /// Only this member's share (see `list_members`).
    pub member_id: Option<String>,
    /// Detail one segment (root product category id, from a previous call): its classes,
    /// categories and products.
    pub segment_id: Option<String>,
}

impl ToolInput for ConsumptionSummaryInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_month("month", &self.month)?;
        to_object(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListProductsInput {
    /// `true`: food only; `false`: home and hygiene only; absent: all.
    pub food: Option<bool>,
    /// Words of the product name, or a barcode.
    pub query: Option<String>,
    /// Product category id.
    pub category_id: Option<String>,
    /// How many to return (1–200, default 50).
    pub limit: Option<i64>,
}

impl ToolInput for ListProductsInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_limit(self.limit)?;
        Ok(json!({
            "food": self.food,
            "query": self.query,
            "category_id": self.category_id,
        }))
        .map(|mut v| {
            if let Value::Object(m) = &mut v {
                m.retain(|_, x| !x.is_null());
            }
            v
        })
    }

    fn post_process(&self, value: Value) -> Value {
        cap(value, self.limit, 50)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProductHistoryInput {
    /// Product id (see `list_products`).
    pub id: String,
}

impl ToolInput for ProductHistoryInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_non_empty("id", &self.id)?;
        to_object(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPurchasesInput {
    /// Start date `YYYY-MM-DD`.
    #[schemars(pattern(DATE_PATTERN))]
    pub from: Option<String>,
    /// End date `YYYY-MM-DD`.
    #[schemars(pattern(DATE_PATTERN))]
    pub to: Option<String>,
    /// Only purchases of this member (see `list_members`).
    pub member_id: Option<String>,
    /// Store or item words.
    pub query: Option<String>,
    /// Only purchases with items of this segment (root product category id).
    pub segment_id: Option<String>,
    /// How many to return, newest first (1–200, default 30).
    pub limit: Option<i64>,
}

impl ToolInput for ListPurchasesInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_date("from", &self.from)?;
        check_date("to", &self.to)?;
        check_limit(self.limit)?;
        let mut v = json!({
            "from": self.from,
            "to": self.to,
            "member_id": self.member_id,
            "query": self.query,
            "segment_id": self.segment_id,
        });
        if let Value::Object(m) = &mut v {
            m.retain(|_, x| !x.is_null());
        }
        Ok(v)
    }

    fn post_process(&self, value: Value) -> Value {
        cap(value, self.limit, 30)
    }
}

// ---------------------------------------------------------------------------
// Leituras menores

/// `day` (one point per day) or `month` (one point at the end of each month).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum BalanceInterval {
    Day,
    Month,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BalanceHistoryInput {
    /// Account id (see `list_accounts`).
    pub id: String,
    /// Start date `YYYY-MM-DD`.
    #[schemars(pattern(DATE_PATTERN))]
    pub from: String,
    /// End date `YYYY-MM-DD`.
    #[schemars(pattern(DATE_PATTERN))]
    pub to: String,
    /// Default `day`; use `month` for periods over a few months.
    pub interval: Option<BalanceInterval>,
    /// Include planned (future recurring) transactions. Default: no.
    pub include_planned: Option<bool>,
}

impl ToolInput for BalanceHistoryInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_non_empty("id", &self.id)?;
        check_date("from", &Some(self.from.clone()))?;
        check_date("to", &Some(self.to.clone()))?;
        if self.from > self.to {
            return Err(tx_args(
                "mcp-valida-ordem",
                &[
                    ("de", "from".to_string().into()),
                    ("ate", "to".to_string().into()),
                ],
            ));
        }
        to_object(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPayslipsInput {
    /// Only this member's payslips (see `list_members`).
    pub member_id: Option<String>,
    /// Income source id (see `get_income_summary`).
    pub source_id: Option<String>,
}

impl ToolInput for ListPayslipsInput {
    fn to_api_args(&self) -> Result<Value, String> {
        to_object(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FxOperationsInput {
    /// Only operations touching this account.
    pub account_id: Option<String>,
}

impl ToolInput for FxOperationsInput {
    fn to_api_args(&self) -> Result<Value, String> {
        to_object(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CardCommitmentsInput {
    /// Card account id; default: all cards.
    pub account_id: Option<String>,
    /// Months from the current one (default 12, max 120).
    pub months: Option<u32>,
}

impl ToolInput for CardCommitmentsInput {
    fn to_api_args(&self) -> Result<Value, String> {
        if let Some(m) = self.months
            && !(1..=120).contains(&m)
        {
            return Err(tx_args(
                "mcp-valida-faixa",
                &[
                    ("campo", "months".to_string().into()),
                    ("min", 1.into()),
                    ("max", 120.into()),
                ],
            ));
        }
        to_object(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhysicalHistoryInput {
    /// Physical asset id (see `list_physical_assets`).
    pub id: String,
    /// How many months back (default: since the purchase).
    pub months: Option<u32>,
}

impl ToolInput for PhysicalHistoryInput {
    fn to_api_args(&self) -> Result<Value, String> {
        check_non_empty("id", &self.id)?;
        to_object(self)
    }
}
