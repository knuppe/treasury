//! DeCripto file in the Receita Federal's layout (docs/brazil/crypto.md).
//!
//! The source is the "Manual de Orientação do Leiaute da DeCripto", version 1.01 (Ato
//! Declaratório Executivo Copes 02/2025). A person files one of two layouts, and a month may
//! need both:
//!
//! - section 5, operations through a service provider abroad: every record ends with the
//!   provider's name, internet address and country;
//! - section 6, operations with no provider (the person's own wallet): every record ends with
//!   the identification of the other party, which for a decentralized platform is the type 8,
//!   the country BR and the platform's name.
//!
//! Neither layout has an opening or a closing record for the person: the file is only the
//! operation records (0110 purchase, 0120 sale, 0210 swap, 0350 transfer in, 0450 transfer
//! out, 0650 transfer to a wallet with no provider). The text is UTF-8, fields are separated by
//! "|", lines end in CR LF, dates are DDMMAAAA and decimals use a comma with no thousands
//! separator (manual, sections 2.2 and 2.3).
//!
//! The file is built from the month's list of [`super::decripto`]. What the app does not hold
//! is never invented: an operation whose record cannot be completed is left out and returned
//! with the reason, so the person types it into the Coleta Nacional system. The app does not
//! validate the file against that system.

use std::collections::BTreeMap;
use std::io::Write;

use rusqlite::{Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::CryptoPlace;
use super::decripto::{self, DecriptoKind, DecriptoOperation, DecriptoRule};
use super::engine;
use crate::error::{Error, Result};
use crate::i18n::{args, t, t_args};
use crate::ids::Id;
use crate::paths::TreasuryPaths;

/// Version of the layout manual the records follow.
pub const LAYOUT_VERSION: &str = "1.01";
/// Setting with what the file needs to know about each account: account id → [`Stored`].
pub const PROVIDERS_SETTING: &str = "tax.decripto_providers";

/// Field sizes of the manual (characters; for numbers the comma counts).
const PROVIDER_NAME_MAX: usize = 60;
const URL_MAX: usize = 80;
const PARTY_NAME_MAX: usize = 80;
const SYMBOL_MAX: usize = 10;
const VALUE_MAX: usize = 15;
const FEES_MAX: usize = 10;
const QUANTITY_MAX: usize = 26;
const QUANTITY_PLACES: u32 = 10;

/// `TipoAvaliacaoAlternativa` 2: value given by a company or site that publishes quotes. It is
/// the criterion of the operations with no price paid (transfers and quantities received),
/// which the app values by the day's market quote.
const VALUATION_QUOTE: &str = "2";

/// What the person recorded for an account, as stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Stored {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    platform: Option<String>,
}

/// What the file needs from an account outside a Brazilian provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoProvider {
    pub account_id: Id,
    pub account: String,
    pub place: CryptoPlace,
    /// Provider abroad: its name (what was recorded, otherwise the account's institution or
    /// the account's name).
    pub name: String,
    /// Provider abroad: its internet address (what was recorded, otherwise the institution's).
    pub url: Option<String>,
    /// Provider abroad: two-letter code of the country of its tax domicile.
    pub country: Option<String>,
    /// Own wallet: the decentralized platform the operations of this account go through.
    pub platform: Option<String>,
    /// The account has what its layout asks for: name, address and country abroad; the
    /// platform in an own wallet.
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetDecriptoProviderArgs {
    pub account_id: Id,
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub url: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub country: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub platform: Option<String>,
}

/// The two layouts a person files (manual, sections 5 and 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DecriptoLayout {
    /// Section 5: operations through a service provider abroad.
    ProviderAbroad,
    /// Section 6: operations with no service provider.
    NoProvider,
}

impl DecriptoLayout {
    fn file_name(self, month: &str) -> String {
        match self {
            DecriptoLayout::ProviderAbroad => format!("decripto-{month}-prestadora-exterior.txt"),
            DecriptoLayout::NoProvider => format!("decripto-{month}-sem-prestadora.txt"),
        }
    }
}

/// One file ready to be saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoFile {
    pub layout: DecriptoLayout,
    /// Suggested name.
    pub file_name: String,
    /// The whole text (UTF-8, lines ended by CR LF).
    pub content: String,
    /// Records written.
    #[ts(type = "number")]
    pub lines: i64,
}

/// Why an operation of the list is not in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DecriptoSkipReason {
    /// No value in reais (no exchange rate or quote on the date) or no quantity.
    NoValue,
    /// The crypto asset has no ticker to use as its symbol.
    NoSymbol,
    /// The provider abroad has no name, internet address or country recorded.
    ProviderData,
    /// Own wallet with no decentralized platform recorded: the record needs the identification
    /// of the other party, which the app does not hold.
    Counterparty,
    /// The Brazilian institution on the other side has no CNPJ recorded.
    InstitutionCnpj,
    /// Transfer whose origin or destination the app does not know.
    UnknownParty,
    /// Transfer between two own wallets: the record identifies the holder by CPF, which the
    /// app does not keep.
    OwnWallets,
    /// A value does not fit the size of its field.
    TooLong,
    /// Swap with no record of the crypto received.
    SwapIncomplete,
}

impl DecriptoSkipReason {
    pub fn label(self) -> String {
        t(match self {
            DecriptoSkipReason::NoValue => "nucleo-impostos-decripto-arquivo-fora-valor",
            DecriptoSkipReason::NoSymbol => "nucleo-impostos-decripto-arquivo-fora-simbolo",
            DecriptoSkipReason::ProviderData => "nucleo-impostos-decripto-arquivo-fora-prestadora",
            DecriptoSkipReason::Counterparty => "nucleo-impostos-decripto-arquivo-fora-contraparte",
            DecriptoSkipReason::InstitutionCnpj => "nucleo-impostos-decripto-arquivo-fora-cnpj",
            DecriptoSkipReason::UnknownParty => {
                "nucleo-impostos-decripto-arquivo-fora-desconhecida"
            }
            DecriptoSkipReason::OwnWallets => "nucleo-impostos-decripto-arquivo-fora-carteiras",
            DecriptoSkipReason::TooLong => "nucleo-impostos-decripto-arquivo-fora-tamanho",
            DecriptoSkipReason::SwapIncomplete => "nucleo-impostos-decripto-arquivo-fora-permuta",
        })
    }
}

/// An operation of the month's list left out of the files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoSkipped {
    pub trade_id: Id,
    pub date: String,
    pub kind: DecriptoKind,
    pub kind_label: String,
    pub account: String,
    /// Ticker or name of the crypto asset.
    pub asset: String,
    pub reason: DecriptoSkipReason,
    /// The reason in the installation's language.
    pub reason_label: String,
}

/// The files of a month and what stayed out of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoFiles {
    pub month: String,
    pub member_id: Option<Id>,
    /// Version of the Receita's layout manual the files follow.
    pub layout_version: String,
    /// One per layout with records, in layout order.
    pub files: Vec<DecriptoFile>,
    pub skipped: Vec<DecriptoSkipped>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SaveDecriptoFileArgs {
    pub month: String,
    #[serde(default)]
    #[ts(optional)]
    pub member_id: Option<Id>,
    pub layout: DecriptoLayout,
    /// Destination chosen by the person (save dialog).
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DecriptoFileSaved {
    pub path: String,
    #[ts(type = "number")]
    pub bytes: u64,
    #[ts(type = "number")]
    pub lines: i64,
}

// ---------------------------------------------------------------------------
// What each account tells the file

/// Text as a field takes it: no "|" (the separator), no control characters, trimmed.
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c == '|' || c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn cut(text: &str, max: usize) -> String {
    text.chars()
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn filled(text: Option<&str>) -> Option<String> {
    text.map(clean).filter(|s| !s.is_empty())
}

/// Two ASCII letters, upper case: the country code of the SPED table.
fn country_code(text: &str) -> Option<String> {
    let c = text.trim().to_ascii_uppercase();
    (c.len() == 2 && c.chars().all(|ch| ch.is_ascii_uppercase())).then_some(c)
}

fn stored(conn: &Connection) -> Result<BTreeMap<String, Stored>> {
    crate::settings::get_or(conn, PROVIDERS_SETTING, BTreeMap::new())
}

/// The account's name and its institution's name, CNPJ and internet address.
struct AccountParty {
    name: String,
    institution: Option<String>,
    cnpj: Option<String>,
    website: Option<String>,
}

fn account_party(conn: &Connection, account_id: &str) -> Result<Option<AccountParty>> {
    Ok(conn
        .query_row(
            "SELECT a.name, i.name, i.cnpj, i.website
               FROM account a LEFT JOIN institution i ON i.id = a.institution_id
              WHERE a.id = ?1",
            [account_id],
            |r| {
                Ok(AccountParty {
                    name: r.get(0)?,
                    institution: r.get(1)?,
                    cnpj: r.get(2)?,
                    website: r.get(3)?,
                })
            },
        )
        .optional()?)
}

fn provider_view(
    account_id: &str,
    place: CryptoPlace,
    party: &AccountParty,
    s: Option<&Stored>,
) -> DecriptoProvider {
    let name = s
        .and_then(|s| filled(s.name.as_deref()))
        .or_else(|| filled(party.institution.as_deref()))
        .unwrap_or_else(|| clean(&party.name));
    let url = s
        .and_then(|s| filled(s.url.as_deref()))
        .or_else(|| filled(party.website.as_deref()))
        .filter(|u| u.chars().count() <= URL_MAX);
    let country = s.and_then(|s| s.country.as_deref()).and_then(country_code);
    let platform = s.and_then(|s| filled(s.platform.as_deref()));
    let ready = match place {
        CryptoPlace::Abroad => !name.is_empty() && url.is_some() && country.is_some(),
        CryptoPlace::SelfCustody => platform.is_some(),
        CryptoPlace::Brazil => false,
    };
    DecriptoProvider {
        account_id: account_id.to_string(),
        account: party.name.clone(),
        place,
        name,
        url,
        country,
        platform,
        ready,
    }
}

/// The accounts with crypto outside a Brazilian provider and what the file knows about each.
pub fn providers(conn: &Connection) -> Result<Vec<DecriptoProvider>> {
    let saved = stored(conn)?;
    let mut out = vec![];
    for c in engine::crypto_custody(conn)? {
        if !c.has_crypto || c.place == CryptoPlace::Brazil {
            continue;
        }
        let Some(party) = account_party(conn, &c.account_id)? else {
            continue;
        };
        out.push(provider_view(
            &c.account_id,
            c.place,
            &party,
            saved.get(&c.account_id),
        ));
    }
    Ok(out)
}

/// Records what the file needs to know about an account. An empty field goes back to its
/// default; with every field empty the account's entry is removed.
pub fn set_provider(conn: &Connection, a: &SetDecriptoProviderArgs) -> Result<()> {
    let name = filled(a.name.as_deref());
    let url = filled(a.url.as_deref());
    if let Some(u) = &url
        && (u.chars().count() > URL_MAX || u.contains(' '))
    {
        return Err(Error::invalid(t(
            "nucleo-impostos-decripto-arquivo-erro-endereco",
        )));
    }
    let country = match a
        .country
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(c) => Some(
            country_code(c)
                .ok_or_else(|| Error::invalid(t("nucleo-impostos-decripto-arquivo-erro-pais")))?,
        ),
        None => None,
    };
    let entry = Stored {
        name,
        url,
        country,
        platform: filled(a.platform.as_deref()),
    };
    let mut map = stored(conn)?;
    if entry == Stored::default() {
        map.remove(&a.account_id);
    } else {
        map.insert(a.account_id.clone(), entry);
    }
    crate::settings::set(conn, PROVIDERS_SETTING, &map)
}

// ---------------------------------------------------------------------------
// Fields

type Skip = DecriptoSkipReason;

/// `29072026` from `2026-07-29`.
fn date_field(date: &str) -> String {
    let mut parts = date.split('-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(y), Some(m), Some(d)) => format!("{d}{m}{y}"),
        _ => String::new(),
    }
}

/// Reais with two decimals and a comma, no thousands separator: `500874,15`.
fn money_field(cents: i64, max: usize) -> std::result::Result<String, Skip> {
    let text = format!("{},{:02}", cents / 100, cents % 100);
    if text.len() > max {
        return Err(Skip::TooLong);
    }
    Ok(text)
}

/// The operation's value: required and different from zero.
fn value_field(op: &DecriptoOperation) -> std::result::Result<String, Skip> {
    if op.missing_value || op.value <= 0 {
        return Err(Skip::NoValue);
    }
    money_field(op.value, VALUE_MAX)
}

/// Fees are optional: empty when there are none.
fn fees_field(op: &DecriptoOperation) -> std::result::Result<String, Skip> {
    if op.fees <= 0 {
        return Ok(String::new());
    }
    money_field(op.fees, FEES_MAX)
}

/// Quantity with a comma, at least two and at most ten decimals: `90503,5498632`, `7000,00`.
fn quantity_field(text: &str) -> std::result::Result<String, Skip> {
    let q: Decimal = text.parse().map_err(|_| Skip::NoValue)?;
    if q <= Decimal::ZERO {
        return Err(Skip::NoValue);
    }
    let plain = q.round_dp(QUANTITY_PLACES).normalize().to_string();
    let (whole, fraction) = plain.split_once('.').unwrap_or((&plain, ""));
    let out = format!("{whole},{fraction:0<2}");
    if out.len() > QUANTITY_MAX {
        return Err(Skip::TooLong);
    }
    Ok(out)
}

/// The asset's symbol: the ticker before any quote currency (`BTC` from `BTC-USD`).
fn symbol_field(ticker: Option<&str>) -> std::result::Result<String, Skip> {
    let base = ticker
        .unwrap_or_default()
        .split(['-', '/'])
        .next()
        .unwrap_or_default();
    let symbol = clean(base).to_uppercase();
    if symbol.is_empty() {
        return Err(Skip::NoSymbol);
    }
    if symbol.chars().count() > SYMBOL_MAX {
        return Err(Skip::TooLong);
    }
    Ok(symbol)
}

/// The three fields that end every record of section 5: name, internet address, country.
fn provider_fields(p: Option<&DecriptoProvider>) -> std::result::Result<[String; 3], Skip> {
    let p = p.filter(|p| p.place == CryptoPlace::Abroad && p.ready);
    match p.map(|p| (p.name.as_str(), p.url.as_deref(), p.country.as_deref())) {
        Some((name, Some(url), Some(country))) => Ok([
            cut(name, PROVIDER_NAME_MAX),
            url.to_string(),
            country.to_string(),
        ]),
        _ => Err(Skip::ProviderData),
    }
}

/// The other party of a record of section 6.
enum Party {
    /// `TipoNI` 8: a decentralized platform; the country is BR by the manual's rule.
    Platform(String),
    /// `TipoNI` 2: a company identified by CNPJ (a Brazilian institution).
    Company { cnpj: String, name: String },
}

impl Party {
    /// TipoNI, Pais, CPFCNPJ, NI, Nome, Plataforma.
    fn fields(&self) -> [String; 6] {
        match self {
            Party::Platform(name) => [
                "8".into(),
                "BR".into(),
                String::new(),
                String::new(),
                String::new(),
                cut(name, PARTY_NAME_MAX),
            ],
            Party::Company { cnpj, name } => [
                "2".into(),
                "BR".into(),
                cnpj.clone(),
                String::new(),
                cut(name, PARTY_NAME_MAX),
                String::new(),
            ],
        }
    }
}

/// The platform recorded on an own-wallet account.
fn platform_of(p: Option<&DecriptoProvider>) -> std::result::Result<Party, Skip> {
    p.filter(|p| p.place == CryptoPlace::SelfCustody)
        .and_then(|p| p.platform.clone())
        .map(Party::Platform)
        .ok_or(Skip::Counterparty)
}

/// The Brazilian institution of an account, by its CNPJ (14 digits).
fn company_of(party: &AccountParty) -> std::result::Result<Party, Skip> {
    let cnpj: String = party
        .cnpj
        .as_deref()
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    if cnpj.len() != 14 {
        return Err(Skip::InstitutionCnpj);
    }
    let name = filled(party.institution.as_deref()).unwrap_or_else(|| clean(&party.name));
    Ok(Party::Company { cnpj, name })
}

/// The account on the other side of a transfer: the linked row of the opposite side.
fn other_account(conn: &Connection, trade_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT o.account_id FROM trade t JOIN trade o
                 ON o.link_id = t.link_id AND o.id <> t.id AND o.side <> t.side
              WHERE t.id = ?1 AND t.link_id IS NOT NULL
              ORDER BY o.created_at, o.id LIMIT 1",
            [trade_id],
            |r| r.get(0),
        )
        .optional()?)
}

// ---------------------------------------------------------------------------
// Records

/// A record ready to be written: its layout, its type (which orders the file) and its fields.
struct Record {
    layout: DecriptoLayout,
    code: &'static str,
    fields: Vec<String>,
}

impl Record {
    fn line(&self) -> String {
        format!("{}\r\n", self.fields.join("|"))
    }
}

/// What the builder knows besides the operation itself.
struct Context {
    places: BTreeMap<String, CryptoPlace>,
    providers: BTreeMap<String, DecriptoProvider>,
}

impl Context {
    fn provider(&self, account_id: &str) -> Option<&DecriptoProvider> {
        self.providers.get(account_id)
    }
}

/// `TipoTransferenciaEntrada` of a quantity that came into the account.
fn inbound_code(op: &DecriptoOperation) -> Option<&'static str> {
    match op.kind {
        DecriptoKind::Airdrop => Some("1"),
        DecriptoKind::Staking => Some("2"),
        DecriptoKind::Mining => Some("3"),
        DecriptoKind::TransferFromProvider => Some("5"),
        DecriptoKind::OtherReceipt => Some("8"),
        // From a known wallet: "other"; with no origin recorded: "unknown".
        DecriptoKind::TransferReceived if op.counterpart.is_some() => Some("8"),
        DecriptoKind::TransferReceived => Some("9"),
        _ => None,
    }
}

/// `TipoTransferenciaSaida` of a quantity that left the account.
fn outbound_code(op: &DecriptoOperation) -> Option<&'static str> {
    match op.kind {
        DecriptoKind::TransferToProvider => Some("1"),
        DecriptoKind::TransferSent => Some("6"),
        _ => None,
    }
}

/// The fields every record starts with after its type and date: operation code, then (for
/// transfers) the transfer type, value and fees.
fn head(
    code: &'static str,
    op: &DecriptoOperation,
    operation: &str,
    transfer_type: Option<&str>,
) -> std::result::Result<Vec<String>, Skip> {
    let mut f = vec![
        code.to_string(),
        date_field(&op.date),
        operation.to_string(),
    ];
    if let Some(t) = transfer_type {
        f.push(t.to_string());
    }
    f.push(value_field(op)?);
    f.push(fees_field(op)?);
    Ok(f)
}

/// The swap's own fields: received symbol and quantity, given symbol and quantity, and the
/// (empty) alternative valuation, since the value is what the swap was recorded at.
fn swap_fields(op: &DecriptoOperation) -> std::result::Result<Vec<String>, Skip> {
    let Some(quantity) = &op.received_quantity else {
        return Err(Skip::SwapIncomplete);
    };
    Ok(vec![
        symbol_field(op.received_ticker.as_deref())?,
        quantity_field(quantity)?,
        symbol_field(op.ticker.as_deref())?,
        quantity_field(&op.quantity)?,
        String::new(),
    ])
}

/// Symbol, quantity and the valuation criterion of a transfer or of a quantity received.
fn moved_fields(op: &DecriptoOperation) -> std::result::Result<Vec<String>, Skip> {
    Ok(vec![
        symbol_field(op.ticker.as_deref())?,
        quantity_field(&op.quantity)?,
        VALUATION_QUOTE.to_string(),
    ])
}

/// Record of an operation in an account at a provider abroad (manual, section 5).
fn provider_record(cx: &Context, op: &DecriptoOperation) -> std::result::Result<Record, Skip> {
    let tail = provider_fields(cx.provider(&op.account_id))?;
    let (code, mut fields) = match op.kind {
        DecriptoKind::Purchase | DecriptoKind::Sale => {
            let code = if op.kind == DecriptoKind::Purchase {
                "0110"
            } else {
                "0120"
            };
            let mut f = head(code, op, "I", None)?;
            f.push(symbol_field(op.ticker.as_deref())?);
            f.push(quantity_field(&op.quantity)?);
            (code, f)
        }
        DecriptoKind::Swap => {
            let mut f = head("0210", op, "II", None)?;
            f.extend(swap_fields(op)?);
            ("0210", f)
        }
        DecriptoKind::TransferToOwnWallet => {
            let mut f = head("0650", op, "VI", None)?;
            f.extend(moved_fields(op)?);
            ("0650", f)
        }
        _ => {
            let (code, operation, kind) = match (inbound_code(op), outbound_code(op)) {
                (Some(k), _) => ("0350", "III", k),
                (None, Some(k)) => ("0450", "IV", k),
                (None, None) => return Err(Skip::UnknownParty),
            };
            let mut f = head(code, op, operation, Some(kind))?;
            f.extend(moved_fields(op)?);
            (code, f)
        }
    };
    fields.extend(tail);
    Ok(Record {
        layout: DecriptoLayout::ProviderAbroad,
        code,
        fields,
    })
}

/// The account on the other side of a transfer, with its institution.
struct Other {
    account_id: String,
    party: AccountParty,
}

/// Record of an operation in the person's own wallet (manual, section 6), or, for a transfer
/// sent to a provider abroad, the record of its arrival there (section 5).
fn wallet_record(
    cx: &Context,
    op: &DecriptoOperation,
    other: Option<&Other>,
) -> std::result::Result<Record, Skip> {
    let own = cx.provider(&op.account_id);
    let record = |code: &'static str, mut fields: Vec<String>, party: Party| {
        fields.extend(party.fields());
        Record {
            layout: DecriptoLayout::NoProvider,
            code,
            fields,
        }
    };
    match op.kind {
        DecriptoKind::Purchase | DecriptoKind::Sale => {
            let code = if op.kind == DecriptoKind::Purchase {
                "0110"
            } else {
                "0120"
            };
            let party = platform_of(own)?;
            let mut f = head(code, op, "I", None)?;
            f.push(symbol_field(op.ticker.as_deref())?);
            f.push(quantity_field(&op.quantity)?);
            Ok(record(code, f, party))
        }
        DecriptoKind::Swap => {
            let party = platform_of(own)?;
            let mut f = head("0210", op, "II", None)?;
            f.extend(swap_fields(op)?);
            Ok(record("0210", f, party))
        }
        DecriptoKind::Airdrop
        | DecriptoKind::Staking
        | DecriptoKind::Mining
        | DecriptoKind::OtherReceipt => {
            let party = platform_of(own)?;
            let kind = inbound_code(op).ok_or(Skip::UnknownParty)?;
            let mut f = head("0350", op, "III", Some(kind))?;
            f.extend(moved_fields(op)?);
            Ok(record("0350", f, party))
        }
        DecriptoKind::TransferFromProvider | DecriptoKind::TransferToProvider => {
            let other = other.ok_or(Skip::UnknownParty)?;
            let other_place = cx
                .places
                .get(&other.account_id)
                .copied()
                .unwrap_or(CryptoPlace::Brazil);
            let sent = op.kind == DecriptoKind::TransferToProvider;
            if other_place == CryptoPlace::Abroad {
                if !sent {
                    // Received from a provider abroad that is not in this list (another
                    // member's account): the record would need that provider's tax
                    // identification, which the app does not hold.
                    return Err(Skip::Counterparty);
                }
                // What left the wallet arrived at the provider abroad: a transfer into the
                // account there, of the type "other" (it did not come from another provider).
                let tail = provider_fields(cx.provider(&other.account_id))?;
                let mut f = head("0350", op, "III", Some("8"))?;
                f.extend(moved_fields(op)?);
                f.extend(tail);
                return Ok(Record {
                    layout: DecriptoLayout::ProviderAbroad,
                    code: "0350",
                    fields: f,
                });
            }
            let party = company_of(&other.party)?;
            let (code, operation, kind) = if sent {
                ("0450", "IV", "1")
            } else {
                ("0350", "III", "5")
            };
            let mut f = head(code, op, operation, Some(kind))?;
            f.extend(moved_fields(op)?);
            Ok(record(code, f, party))
        }
        DecriptoKind::TransferToOwnWallet => Err(Skip::OwnWallets),
        DecriptoKind::TransferReceived | DecriptoKind::TransferSent => Err(Skip::UnknownParty),
    }
}

/// The files of the month for the member's accounts (all accounts without a member), and the
/// operations of the month's list that could not be written.
pub fn build(conn: &Connection, member_id: Option<&str>, month: &str) -> Result<DecriptoFiles> {
    crate::time::parse_month(month)?;
    if DecriptoRule::for_month(month) != Some(DecriptoRule::In2291) {
        return Err(Error::invalid(t(
            "nucleo-impostos-decripto-arquivo-erro-mes",
        )));
    }
    let list = decripto::month(conn, member_id, month)?;
    let custody = engine::crypto_custody(conn)?;
    let saved = stored(conn)?;
    let mut providers = BTreeMap::new();
    for c in &custody {
        if c.place == CryptoPlace::Brazil {
            continue;
        }
        if let Some(party) = account_party(conn, &c.account_id)? {
            providers.insert(
                c.account_id.clone(),
                provider_view(&c.account_id, c.place, &party, saved.get(&c.account_id)),
            );
        }
    }
    let cx = Context {
        places: custody
            .iter()
            .map(|c| (c.account_id.clone(), c.place))
            .collect(),
        providers,
    };
    let mut records: Vec<(String, Record)> = vec![];
    let mut skipped = vec![];
    for op in &list.operations {
        let built = match op.place {
            CryptoPlace::Abroad => provider_record(&cx, op),
            _ => {
                let other = match other_account(conn, &op.trade_id)? {
                    Some(account_id) => {
                        account_party(conn, &account_id)?.map(|party| Other { account_id, party })
                    }
                    None => None,
                };
                wallet_record(&cx, op, other.as_ref())
            }
        };
        match built {
            Ok(r) => records.push((op.date.clone(), r)),
            Err(reason) => skipped.push(DecriptoSkipped {
                trade_id: op.trade_id.clone(),
                date: op.date.clone(),
                kind: op.kind,
                kind_label: op.kind_label.clone(),
                account: op.account.clone(),
                asset: op.ticker.clone().unwrap_or_else(|| op.asset_name.clone()),
                reason,
                reason_label: reason.label(),
            }),
        }
    }
    // Records in the order of the manual's table (by type), each type by date; the sort is
    // stable, so same-day operations keep the list's order.
    records.sort_by(|(da, a), (db, b)| (a.layout, a.code, da).cmp(&(b.layout, b.code, db)));
    let files = [DecriptoLayout::ProviderAbroad, DecriptoLayout::NoProvider]
        .into_iter()
        .filter_map(|layout| {
            let lines: Vec<String> = records
                .iter()
                .filter(|(_, r)| r.layout == layout)
                .map(|(_, r)| r.line())
                .collect();
            (!lines.is_empty()).then(|| DecriptoFile {
                layout,
                file_name: layout.file_name(month),
                lines: lines.len() as i64,
                content: lines.concat(),
            })
        })
        .collect();
    Ok(DecriptoFiles {
        month: month.to_string(),
        member_id: member_id.map(String::from),
        layout_version: LAYOUT_VERSION.to_string(),
        files,
        skipped,
    })
}

/// Writes one of the month's files to the path the person chose. The file is plain text
/// outside the vault, like every export.
pub fn save(
    conn: &Connection,
    paths: &TreasuryPaths,
    a: &SaveDecriptoFileArgs,
) -> Result<DecriptoFileSaved> {
    let files = build(conn, a.member_id.as_deref(), &a.month)?;
    let file = files
        .files
        .into_iter()
        .find(|f| f.layout == a.layout)
        .ok_or_else(|| {
            Error::invalid(t_args(
                "nucleo-impostos-decripto-arquivo-erro-vazio",
                &args(&[("mes", a.month.clone().into())]),
            ))
        })?;
    let dest = crate::export::check_destination(&a.path, paths)?;
    let bytes = crate::export::write_private(&dest, |w| {
        w.write_all(file.content.as_bytes())?;
        Ok(())
    })?;
    Ok(DecriptoFileSaved {
        path: dest.display().to_string(),
        bytes,
        lines: file.lines,
    })
}

#[cfg(test)]
mod tests;
