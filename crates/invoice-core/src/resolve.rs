//! Resolves an invoice and the data it refers to into a [`ResolvedInvoice`]:
//! one document in which every value is final. Templates and the e-invoice
//! export only read it; they never calculate or look anything up.

use std::collections::BTreeMap;

use chrono::{Days, NaiveDate};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::model::{Address, Customer, CustomerRef, Invoice, LineFields, Quote, Seller};
use crate::store::Store;

pub const REVERSE_CHARGE: &str = "reverse_charge";
const DEFAULT_DUE_DAYS: u32 = 30;
const DEFAULT_CURRENCY: &str = "EUR";

#[derive(Debug, Clone, Serialize)]
pub struct ResolvedInvoice {
    pub number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installment: Option<u32>,
    pub date: NaiveDate,
    pub due_date: NaiveDate,
    pub currency: String,
    /// Customer's purchase order number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms: Option<String>,
    pub seller: Party,
    pub customer: Party,
    pub lines: Vec<Line>,
    /// One entry per VAT category, in display order.
    pub vat_breakdown: Vec<VatSubtotal>,
    pub net: Decimal,
    pub vat_total: Decimal,
    pub total: Decimal,
}

#[derive(Debug, Clone, Serialize)]
pub struct Party {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<Address>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vat_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iban: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bic: Option<String>,
    /// Logo path relative to the data directory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_from: Option<NaiveDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_to: Option<NaiveDate>,
    pub quantity: Decimal,
    /// Unit key (`hour`, `piece`, ...) or free text.
    pub unit: String,
    /// UN/ECE Rec 20 code; `None` for a free-text unit without `unit_code`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_code: Option<String>,
    pub unit_price: Decimal,
    /// `quantity * unit_price`, rounded to cents.
    pub amount: Decimal,
    /// VAT category name, e.g. `high` or `reverse_charge`.
    pub vat: String,
    /// UNCL 5305 code: `S`, `Z`, `E` or `AE`.
    pub vat_code: String,
    pub vat_rate: Decimal,
}

#[derive(Debug, Clone, Serialize)]
pub struct VatSubtotal {
    pub category: String,
    pub code: String,
    pub rate: Decimal,
    /// Sum of the line amounts in this category.
    pub base: Decimal,
    pub amount: Decimal,
}

/// UN/ECE Rec 20 code for a built-in unit key.
pub fn unit_code(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "hour" => "HUR",
        "day" => "DAY",
        "month" => "MON",
        "piece" => "C62",
        "km" => "KMT",
        _ => return None,
    })
}

/// UNCL 5305 VAT category code.
fn vat_code(category: &str, rate: Decimal) -> &'static str {
    match category {
        REVERSE_CHARGE => "AE",
        "exempt" => "E",
        _ if rate.is_zero() => "Z",
        _ => "S",
    }
}

/// Rounds to cents and always keeps two decimals (0 -> 0.00).
fn round_cents(d: Decimal) -> Decimal {
    let mut r = d.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    r.rescale(2);
    r
}

/// Resolves `invoice` using the seller, catalog, customer and quote from `store`.
pub fn resolve(store: &dyn Store, invoice: &Invoice) -> Result<ResolvedInvoice> {
    let seller = store.seller()?;
    let services = store.services()?;

    let quote: Option<Quote> = invoice
        .quote
        .as_deref()
        .map(|id| store.quote(id))
        .transpose()?;

    // Customer: inline, or an id referring to customers/<id>.toml
    let customer_ref = invoice
        .customer
        .clone()
        .or_else(|| quote.as_ref().and_then(|q| q.customer.clone()))
        .ok_or_else(|| Error::invalid("no customer: set `customer` in the quote or the invoice"))?;
    let customer: Customer = match customer_ref {
        CustomerRef::Id(id) => store.customer(&id)?,
        CustomerRef::Inline(c) => *c,
    };

    // Defaults from general to specific: customer < quote < invoice
    let q = quote.as_ref();
    let pick = |inv: &Option<String>, quote: Option<&Option<String>>, cust: &Option<String>| {
        inv.clone()
            .or_else(|| quote.and_then(|o| o.clone()))
            .or_else(|| cust.clone())
    };
    let currency = pick(
        &invoice.currency,
        q.map(|q| &q.currency),
        &customer.currency,
    )
    .unwrap_or_else(|| DEFAULT_CURRENCY.to_owned());
    let doc_vat = pick(&invoice.vat, q.map(|q| &q.vat), &customer.vat);
    let attn = pick(&invoice.attn, q.map(|q| &q.attn), &customer.attn);
    let reference = invoice
        .reference
        .clone()
        .or_else(|| q.and_then(|q| q.reference.clone()));
    let terms = invoice
        .terms
        .clone()
        .or_else(|| q.and_then(|q| q.terms.clone()));
    let due_days = invoice
        .due_days
        .or(q.and_then(|q| q.due_days))
        .or(customer.due_days)
        .unwrap_or(DEFAULT_DUE_DAYS);
    let due_date = match invoice.due_date {
        Some(d) => d,
        None => invoice
            .date
            .checked_add_days(Days::new(due_days.into()))
            .ok_or_else(|| Error::invalid("due date out of range"))?,
    };

    let number = invoice_number(&seller, invoice, q)?;

    // VAT rates: Dutch defaults, overridden or extended by the seller
    let mut rates: BTreeMap<String, Decimal> = [
        ("high".to_owned(), Decimal::from(21)),
        ("low".to_owned(), Decimal::from(9)),
    ]
    .into();
    rates.extend(seller.vat.clone());

    let mut lines = Vec::with_capacity(invoice.lines.len());
    for (i, raw) in invoice.lines.iter().enumerate() {
        lines.push(resolve_line(
            i + 1,
            raw,
            &services,
            q,
            doc_vat.as_deref(),
            &rates,
        )?);
    }
    if lines.is_empty() {
        return Err(Error::invalid(format!("invoice {number} has no lines")));
    }

    let net = round_cents(lines.iter().map(|l| l.amount).sum());
    let vat_breakdown = vat_breakdown(&lines);
    let vat_total = round_cents(vat_breakdown.iter().map(|v| v.amount).sum());

    let resolved = ResolvedInvoice {
        number,
        quote: q.map(|q| q.id.clone()),
        installment: invoice.installment,
        date: invoice.date,
        due_date,
        currency,
        reference,
        notes: invoice.notes.clone(),
        terms,
        seller: seller_party(&seller),
        customer: customer_party(customer, attn),
        lines,
        vat_breakdown,
        net,
        vat_total,
        total: net + vat_total,
    };
    validate(&resolved)?;
    Ok(resolved)
}

fn invoice_number(seller: &Seller, invoice: &Invoice, quote: Option<&Quote>) -> Result<String> {
    if let Some(n) = &invoice.number {
        return Ok(n.clone());
    }
    match (quote, invoice.installment) {
        (Some(q), Some(i)) => Ok(seller
            .invoice_number
            .as_deref()
            .unwrap_or("{quote}.{installment}")
            .replace("{quote}", &q.id)
            .replace("{installment}", &i.to_string())),
        _ => Err(Error::invalid(
            "set `number` in the invoice, or refer to a `quote` and set `installment`",
        )),
    }
}

fn resolve_line(
    index: usize,
    raw: &LineFields,
    services: &BTreeMap<String, LineFields>,
    quote: Option<&Quote>,
    doc_vat: Option<&str>,
    rates: &BTreeMap<String, Decimal>,
) -> Result<Line> {
    let name = raw
        .service
        .clone()
        .or_else(|| raw.description.clone())
        .unwrap_or_else(|| format!("#{index}"));

    // catalog < agreed (quote) < line
    let merged = match &raw.service {
        Some(id) => {
            let agreed = quote.and_then(|q| q.services.get(id));
            let catalog = services.get(id);
            if agreed.is_none() && catalog.is_none() {
                return Err(Error::invalid(format!(
                    "line {name}: unknown service {id:?}"
                )));
            }
            let base = agreed
                .cloned()
                .unwrap_or_default()
                .or(&catalog.cloned().unwrap_or_default());
            raw.clone().or(&base)
        }
        None => raw.clone(),
    };

    let missing = |field: &str| Error::invalid(format!("line {name}: missing `{field}`"));
    let description = merged.description.ok_or_else(|| missing("description"))?;
    let quantity = merged.quantity.ok_or_else(|| missing("quantity"))?;
    let unit = merged.unit.ok_or_else(|| missing("unit"))?;
    let unit_price = merged.unit_price.ok_or_else(|| missing("unit_price"))?;

    // VAT category: line < invoice/quote/customer < service < "high"
    let vat = raw
        .vat
        .clone()
        .or_else(|| doc_vat.map(str::to_owned))
        .or(merged.vat)
        .unwrap_or_else(|| "high".to_owned());
    let vat_rate = if vat == REVERSE_CHARGE {
        Decimal::ZERO
    } else {
        *rates.get(&vat).ok_or_else(|| {
            let known: Vec<&str> = rates
                .keys()
                .map(String::as_str)
                .chain([REVERSE_CHARGE])
                .collect();
            Error::invalid(format!(
                "line {name}: unknown vat category {vat:?}, use one of {}",
                known.join(", ")
            ))
        })?
    };

    Ok(Line {
        service: raw.service.clone(),
        description,
        details: merged.details,
        period_from: merged.period_from,
        period_to: merged.period_to,
        unit_code: merged
            .unit_code
            .or_else(|| unit_code(&unit).map(str::to_owned)),
        amount: round_cents(quantity * unit_price),
        vat_code: vat_code(&vat, vat_rate).to_owned(),
        quantity,
        unit,
        unit_price,
        vat,
        vat_rate,
    })
}

/// VAT per category: highest rate first, reverse charge last.
fn vat_breakdown(lines: &[Line]) -> Vec<VatSubtotal> {
    let mut groups: Vec<VatSubtotal> = Vec::new();
    for line in lines {
        match groups.iter_mut().find(|g| g.category == line.vat) {
            Some(g) => g.base += line.amount,
            None => groups.push(VatSubtotal {
                category: line.vat.clone(),
                code: line.vat_code.clone(),
                rate: line.vat_rate,
                base: line.amount,
                amount: Decimal::ZERO,
            }),
        }
    }
    for g in &mut groups {
        g.amount = round_cents(g.base * g.rate / Decimal::ONE_HUNDRED);
    }
    groups.sort_by(|a, b| {
        (a.category == REVERSE_CHARGE)
            .cmp(&(b.category == REVERSE_CHARGE))
            .then(b.rate.cmp(&a.rate))
            .then(a.category.cmp(&b.category))
    });
    groups
}

fn seller_party(s: &Seller) -> Party {
    Party {
        id: None,
        name: s.name.clone(),
        attn: None,
        address: Some(s.address.clone()),
        phone: s.phone.clone(),
        email: s.email.clone(),
        coc: s.coc.clone(),
        vat_id: s.vat_id.clone(),
        iban: s.iban.clone(),
        bic: s.bic.clone(),
        logo: s.logo.clone(),
    }
}

fn customer_party(c: Customer, attn: Option<String>) -> Party {
    Party {
        id: c.id,
        name: c.name,
        attn,
        address: c.address,
        phone: c.phone,
        email: c.email,
        coc: c.coc,
        vat_id: c.vat_id,
        iban: None,
        bic: None,
        logo: None,
    }
}

/// Requirements for a valid Dutch invoice that the data model does not enforce.
fn validate(inv: &ResolvedInvoice) -> Result<()> {
    let mut problems = Vec::new();
    if inv.seller.vat_id.is_none() {
        problems.push("seller.toml: `vat_id` is required on an invoice".to_owned());
    }
    if inv.customer.address.is_none() {
        problems.push(format!(
            "customer {}: `address` is required",
            inv.customer.name
        ));
    }
    if inv.lines.iter().any(|l| l.vat == REVERSE_CHARGE) && inv.customer.vat_id.is_none() {
        problems.push(format!(
            "customer {}: reverse charge requires the customer's `vat_id`",
            inv.customer.name
        ));
    }
    if inv.due_date < inv.date {
        problems.push("due date is before the invoice date".to_owned());
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::invalid(problems.join("\n")))
    }
}
