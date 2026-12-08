//! E-invoice export: UBL 2.1 following Peppol BIS Billing 3.0 (EN 16931).
//!
//! See `docs/e-invoice.md` for the field mapping and code lists.

use base64::Engine;
use rust_decimal::Decimal;

use crate::error::{Error, Result};
use crate::resolve::{Party, REVERSE_CHARGE, ResolvedInvoice};

const CUSTOMIZATION_ID: &str =
    "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0";
const PROFILE_ID: &str = "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0";
/// EAS / ICD scheme for a Dutch Chamber of Commerce (KvK) number.
const SCHEME_NL_COC: &str = "0106";
/// EAS scheme for a Dutch VAT number.
const SCHEME_NL_VAT: &str = "9944";

pub struct Attachment<'a> {
    pub filename: &'a str,
    pub mime_code: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Default)]
pub struct UblOptions<'a> {
    /// Payment instructions (`PaymentTerms/Note`), e.g. from the template's locale.
    pub payment_terms: Option<String>,
    /// Text for the reverse-charge exemption reason, e.g. "BTW verlegd".
    pub reverse_charge_reason: Option<String>,
    /// Usually the invoice PDF, embedded as base64.
    pub attachment: Option<Attachment<'a>>,
}

/// Writes the invoice as UBL 2.1 XML.
pub fn to_xml(inv: &ResolvedInvoice, opts: &UblOptions) -> Result<String> {
    let reference = inv.reference.as_deref().ok_or_else(|| {
        Error::invalid(format!(
            "invoice {}: the e-invoice needs a buyer reference; set `reference` (purchase order number) in the quote or invoice",
            inv.number
        ))
    })?;
    let cur = [("currencyID", inv.currency.as_str())];

    let mut x = Xml::default();
    x.raw("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    x.raw(concat!(
        "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"\n",
        "         xmlns:cac=\"urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2\"\n",
        "         xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\">\n",
    ));
    x.depth = 1;
    x.leaf("cbc:CustomizationID", &[], CUSTOMIZATION_ID);
    x.leaf("cbc:ProfileID", &[], PROFILE_ID);
    x.leaf("cbc:ID", &[], &inv.number);
    x.leaf("cbc:IssueDate", &[], &inv.date.to_string());
    x.leaf("cbc:DueDate", &[], &inv.due_date.to_string());
    x.leaf("cbc:InvoiceTypeCode", &[], "380");
    let note: Vec<&str> = [inv.notes.as_deref(), inv.terms.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    if !note.is_empty() {
        x.leaf("cbc:Note", &[], &note.join("\n"));
    }
    x.leaf("cbc:DocumentCurrencyCode", &[], &inv.currency);
    x.leaf("cbc:BuyerReference", &[], reference);

    if let Some(a) = &opts.attachment {
        x.open("cac:AdditionalDocumentReference", &[]);
        x.leaf("cbc:ID", &[], &inv.number);
        x.open("cac:Attachment", &[]);
        let data = base64::engine::general_purpose::STANDARD.encode(a.bytes);
        x.leaf(
            "cbc:EmbeddedDocumentBinaryObject",
            &[("mimeCode", a.mime_code), ("filename", a.filename)],
            &data,
        );
        x.close("cac:Attachment");
        x.close("cac:AdditionalDocumentReference");
    }

    x.open("cac:AccountingSupplierParty", &[]);
    party(&mut x, &inv.seller, false)?;
    x.close("cac:AccountingSupplierParty");
    x.open("cac:AccountingCustomerParty", &[]);
    party(&mut x, &inv.customer, true)?;
    x.close("cac:AccountingCustomerParty");

    if let Some(iban) = &inv.seller.iban {
        x.open("cac:PaymentMeans", &[]);
        x.leaf(
            "cbc:PaymentMeansCode",
            &[("name", "SEPA credit transfer")],
            "58",
        );
        x.leaf("cbc:PaymentID", &[], &inv.number);
        x.open("cac:PayeeFinancialAccount", &[]);
        x.leaf("cbc:ID", &[], &compact(iban));
        if let Some(bic) = &inv.seller.bic {
            x.open("cac:FinancialInstitutionBranch", &[]);
            x.leaf("cbc:ID", &[], bic);
            x.close("cac:FinancialInstitutionBranch");
        }
        x.close("cac:PayeeFinancialAccount");
        x.close("cac:PaymentMeans");
    }
    if let Some(terms) = &opts.payment_terms {
        x.open("cac:PaymentTerms", &[]);
        x.leaf("cbc:Note", &[], terms);
        x.close("cac:PaymentTerms");
    }

    x.open("cac:TaxTotal", &[]);
    x.leaf("cbc:TaxAmount", &cur, &amount(inv.vat_total));
    for v in &inv.vat_breakdown {
        x.open("cac:TaxSubtotal", &[]);
        x.leaf("cbc:TaxableAmount", &cur, &amount(v.base));
        x.leaf("cbc:TaxAmount", &cur, &amount(v.amount));
        x.open("cac:TaxCategory", &[]);
        x.leaf("cbc:ID", &[], &v.code);
        x.leaf("cbc:Percent", &[], &v.rate.normalize().to_string());
        if v.category == REVERSE_CHARGE {
            x.leaf("cbc:TaxExemptionReasonCode", &[], "VATEX-EU-AE");
            let reason = opts
                .reverse_charge_reason
                .as_deref()
                .unwrap_or("Reverse charge");
            x.leaf("cbc:TaxExemptionReason", &[], reason);
        }
        tax_scheme(&mut x);
        x.close("cac:TaxCategory");
        x.close("cac:TaxSubtotal");
    }
    x.close("cac:TaxTotal");

    x.open("cac:LegalMonetaryTotal", &[]);
    x.leaf("cbc:LineExtensionAmount", &cur, &amount(inv.net));
    x.leaf("cbc:TaxExclusiveAmount", &cur, &amount(inv.net));
    x.leaf("cbc:TaxInclusiveAmount", &cur, &amount(inv.total));
    x.leaf("cbc:PayableAmount", &cur, &amount(inv.total));
    x.close("cac:LegalMonetaryTotal");

    for (i, l) in inv.lines.iter().enumerate() {
        let code = l.unit_code.as_deref().ok_or_else(|| {
            Error::invalid(format!(
                "line {}: unit {:?} has no UN/ECE code; set `unit_code` on the service or line",
                i + 1,
                l.unit
            ))
        })?;
        x.open("cac:InvoiceLine", &[]);
        x.leaf("cbc:ID", &[], &(i + 1).to_string());
        x.leaf(
            "cbc:InvoicedQuantity",
            &[("unitCode", code)],
            &l.quantity.normalize().to_string(),
        );
        x.leaf("cbc:LineExtensionAmount", &cur, &amount(l.amount));
        if l.period_from.is_some() || l.period_to.is_some() {
            x.open("cac:InvoicePeriod", &[]);
            if let Some(d) = l.period_from {
                x.leaf("cbc:StartDate", &[], &d.to_string());
            }
            if let Some(d) = l.period_to {
                x.leaf("cbc:EndDate", &[], &d.to_string());
            }
            x.close("cac:InvoicePeriod");
        }
        x.open("cac:Item", &[]);
        if let Some(d) = &l.details {
            x.leaf("cbc:Description", &[], d);
        }
        x.leaf("cbc:Name", &[], &l.description);
        if let Some(s) = &l.service {
            x.open("cac:SellersItemIdentification", &[]);
            x.leaf("cbc:ID", &[], s);
            x.close("cac:SellersItemIdentification");
        }
        x.open("cac:ClassifiedTaxCategory", &[]);
        x.leaf("cbc:ID", &[], &l.vat_code);
        x.leaf("cbc:Percent", &[], &l.vat_rate.normalize().to_string());
        tax_scheme(&mut x);
        x.close("cac:ClassifiedTaxCategory");
        x.close("cac:Item");
        x.open("cac:Price", &[]);
        x.leaf("cbc:PriceAmount", &cur, &price(l.unit_price));
        x.close("cac:Price");
        x.close("cac:InvoiceLine");
    }

    x.depth = 0;
    x.raw("</Invoice>\n");
    Ok(x.out)
}

fn party(x: &mut Xml, p: &Party, is_customer: bool) -> Result<()> {
    x.open("cac:Party", &[]);
    let vat = p.vat_id.as_deref().map(compact);
    match (&p.coc, &vat) {
        (Some(coc), _) => x.leaf("cbc:EndpointID", &[("schemeID", SCHEME_NL_COC)], coc),
        (None, Some(v)) if v.starts_with("NL") => {
            x.leaf("cbc:EndpointID", &[("schemeID", SCHEME_NL_VAT)], v)
        }
        _ => {
            return Err(Error::invalid(format!(
                "{}: the e-invoice needs a `coc` number (or a Dutch `vat_id`) as electronic address",
                p.name
            )));
        }
    }
    x.open("cac:PartyName", &[]);
    x.leaf("cbc:Name", &[], &p.name);
    x.close("cac:PartyName");
    if let Some(a) = &p.address {
        x.open("cac:PostalAddress", &[]);
        x.leaf("cbc:StreetName", &[], &a.street);
        x.leaf("cbc:CityName", &[], &a.city);
        x.leaf("cbc:PostalZone", &[], &a.postal_code);
        x.open("cac:Country", &[]);
        x.leaf("cbc:IdentificationCode", &[], &a.country);
        x.close("cac:Country");
        x.close("cac:PostalAddress");
    }
    if let Some(v) = &vat {
        x.open("cac:PartyTaxScheme", &[]);
        x.leaf("cbc:CompanyID", &[], v);
        tax_scheme(x);
        x.close("cac:PartyTaxScheme");
    }
    x.open("cac:PartyLegalEntity", &[]);
    x.leaf("cbc:RegistrationName", &[], &p.name);
    if let Some(coc) = &p.coc {
        x.leaf("cbc:CompanyID", &[("schemeID", SCHEME_NL_COC)], coc);
    }
    x.close("cac:PartyLegalEntity");
    let name = if is_customer { p.attn.as_deref() } else { None };
    if name.is_some() || p.phone.is_some() || p.email.is_some() {
        x.open("cac:Contact", &[]);
        if let Some(n) = name {
            x.leaf("cbc:Name", &[], n);
        }
        if let Some(t) = &p.phone {
            x.leaf("cbc:Telephone", &[], t);
        }
        if let Some(e) = &p.email {
            x.leaf("cbc:ElectronicMail", &[], e);
        }
        x.close("cac:Contact");
    }
    x.close("cac:Party");
    Ok(())
}

fn tax_scheme(x: &mut Xml) {
    x.open("cac:TaxScheme", &[]);
    x.leaf("cbc:ID", &[], "VAT");
    x.close("cac:TaxScheme");
}

/// Removes spaces and dots: "NL 8635.12.884.B.01" -> "NL863512884B01".
fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect()
}

/// Monetary amount with exactly two decimals.
fn amount(d: Decimal) -> String {
    format!("{:.2}", d)
}

/// Unit price: at least two decimals, more if the price has them.
fn price(d: Decimal) -> String {
    let n = d.normalize();
    if n.scale() < 2 {
        format!("{:.2}", n)
    } else {
        n.to_string()
    }
}

/// Minimal indenting XML writer; output is deterministic so it can be
/// compared with the expected files in `examples/expected/`.
#[derive(Default)]
struct Xml {
    out: String,
    depth: usize,
}

impl Xml {
    fn raw(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn start(&mut self, tag: &str, attrs: &[(&str, &str)]) {
        for _ in 0..self.depth {
            self.out.push_str("  ");
        }
        self.out.push('<');
        self.out.push_str(tag);
        for (k, v) in attrs {
            self.out.push_str(&format!(" {k}=\"{}\"", escape(v, true)));
        }
        self.out.push('>');
    }

    fn open(&mut self, tag: &str, attrs: &[(&str, &str)]) {
        self.start(tag, attrs);
        self.out.push('\n');
        self.depth += 1;
    }

    fn close(&mut self, tag: &str) {
        self.depth -= 1;
        for _ in 0..self.depth {
            self.out.push_str("  ");
        }
        self.out.push_str(&format!("</{tag}>\n"));
    }

    fn leaf(&mut self, tag: &str, attrs: &[(&str, &str)], text: &str) {
        self.start(tag, attrs);
        self.out.push_str(&escape(text, false));
        self.out.push_str(&format!("</{tag}>\n"));
    }
}

fn escape(s: &str, attr: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}
