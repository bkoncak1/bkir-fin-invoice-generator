//! Input data model: the TOML files a user edits.
//!
//! Data is resolved from general to specific; the more specific value wins:
//! customer and service catalog < quote (agreement) < invoice < line.
//! Every type rejects unknown fields, so a typo in a file is an error instead
//! of a silently ignored value.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// A postal address. `country` is an ISO 3166-1 alpha-2 code.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub street: String,
    pub postal_code: String,
    pub city: String,
    #[serde(default = "default_country")]
    pub country: String,
}

fn default_country() -> String {
    "NL".to_owned()
}

/// Your own company (`seller.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seller {
    pub name: String,
    pub address: Address,
    pub phone: Option<String>,
    pub email: Option<String>,
    /// Chamber of Commerce number (KvK in the Netherlands).
    pub coc: Option<String>,
    pub vat_id: Option<String>,
    pub iban: Option<String>,
    pub bic: Option<String>,
    /// Logo file, relative to the data directory.
    pub logo: Option<String>,
    /// Invoice number pattern with `{quote}` and `{installment}`.
    pub invoice_number: Option<String>,
    /// VAT rate in percent per category, e.g. `high = 21`, `low = 9`.
    #[serde(default)]
    pub vat: BTreeMap<String, Decimal>,
}

/// A customer (`customers/<id>.toml`, or inline in a quote or invoice).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Customer {
    pub id: Option<String>,
    pub name: String,
    /// Default contact person.
    pub attn: Option<String>,
    pub address: Option<Address>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub coc: Option<String>,
    pub vat_id: Option<String>,
    /// Defaults for all agreements with this customer.
    pub vat: Option<String>,
    pub due_days: Option<u32>,
    pub currency: Option<String>,
}

/// Either a reference to a customer file by id, or an inline customer.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum CustomerRef {
    Id(String),
    Inline(Box<Customer>),
}

/// Fields of an invoice line. Used for catalog services, agreed overrides in a
/// quote and the invoice lines themselves; every field is optional so each
/// level only states what it changes.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineFields {
    pub service: Option<String>,
    pub description: Option<String>,
    pub details: Option<String>,
    #[serde(default, with = "crate::toml_date::option")]
    pub period_from: Option<NaiveDate>,
    #[serde(default, with = "crate::toml_date::option")]
    pub period_to: Option<NaiveDate>,
    pub quantity: Option<Decimal>,
    /// Unit key (`hour`, `day`, `piece`, ...) or free text.
    pub unit: Option<String>,
    /// UN/ECE Rec 20 code, needed for units that are not built in.
    pub unit_code: Option<String>,
    pub unit_price: Option<Decimal>,
    /// VAT category: `high`, `low`, `reverse_charge`, or a custom one.
    pub vat: Option<String>,
}

impl LineFields {
    /// Returns `self` with every field that is unset taken from `base`.
    pub fn or(self, base: &LineFields) -> LineFields {
        LineFields {
            service: self.service.or_else(|| base.service.clone()),
            description: self.description.or_else(|| base.description.clone()),
            details: self.details.or_else(|| base.details.clone()),
            period_from: self.period_from.or(base.period_from),
            period_to: self.period_to.or(base.period_to),
            quantity: self.quantity.or(base.quantity),
            unit: self.unit.or_else(|| base.unit.clone()),
            unit_code: self.unit_code.or_else(|| base.unit_code.clone()),
            unit_price: self.unit_price.or(base.unit_price),
            vat: self.vat.or_else(|| base.vat.clone()),
        }
    }
}

/// Service catalog (`services.toml`): service id to its fields.
pub type Services = BTreeMap<String, LineFields>;

/// A quote or agreement (`quotes/<id>.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub id: String,
    pub customer: Option<CustomerRef>,
    /// Contact person for this agreement.
    pub attn: Option<String>,
    /// Customer's purchase order number.
    pub reference: Option<String>,
    pub terms: Option<String>,
    pub currency: Option<String>,
    pub vat: Option<String>,
    pub due_days: Option<u32>,
    /// Agreed rates and texts; override the service catalog.
    #[serde(default)]
    pub services: BTreeMap<String, LineFields>,
}

/// An invoice (`invoices/<number>.toml`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invoice {
    pub quote: Option<String>,
    /// Explicit number; otherwise built from the quote id and installment.
    pub number: Option<String>,
    pub installment: Option<u32>,
    #[serde(with = "crate::toml_date")]
    pub date: NaiveDate,
    #[serde(default, with = "crate::toml_date::option")]
    pub due_date: Option<NaiveDate>,
    pub due_days: Option<u32>,
    pub customer: Option<CustomerRef>,
    pub attn: Option<String>,
    pub reference: Option<String>,
    pub terms: Option<String>,
    pub notes: Option<String>,
    pub currency: Option<String>,
    pub vat: Option<String>,
    #[serde(default)]
    pub lines: Vec<LineFields>,
}
