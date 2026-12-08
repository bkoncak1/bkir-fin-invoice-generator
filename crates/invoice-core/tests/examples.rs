//! End-to-end tests on the example data in `examples/`.

use std::path::{Path, PathBuf};

use invoice_core::model::Invoice;
use invoice_core::ubl::{self, UblOptions};
use invoice_core::{Error, FileStore, ResolvedInvoice, resolve};
use rust_decimal::Decimal;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn load(name: &str) -> ResolvedInvoice {
    let store = FileStore::new(examples());
    let invoice = store.invoice(Path::new(name)).unwrap();
    resolve(&store, &invoice).unwrap()
}

fn parse_invoice(toml_text: &str) -> Invoice {
    toml::from_str(toml_text).unwrap()
}

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}

#[test]
fn resolves_mixed_units_and_vat_rates() {
    let inv = load("vb-26.001.1");
    assert_eq!(inv.number, "VB 26.001.1");
    assert_eq!(inv.due_date.to_string(), "2026-12-09");
    assert_eq!(
        inv.customer.attn.as_deref(),
        Some("P. de Vries"),
        "quote contact wins"
    );
    assert_eq!(
        inv.lines[0].description, "Inzet consultant te Utrecht",
        "agreed text wins"
    );
    assert_eq!(inv.lines[0].unit_price, d("105.00"), "agreed rate wins");
    assert_eq!(inv.lines[2].unit_code.as_deref(), Some("C62"));
    let vat: Vec<_> = inv
        .vat_breakdown
        .iter()
        .map(|v| (v.category.as_str(), v.base, v.amount))
        .collect();
    assert_eq!(
        vat,
        [
            ("high", d("3225.00"), d("677.25")),
            ("low", d("45.00"), d("4.05"))
        ]
    );
    assert_eq!(
        (inv.net, inv.vat_total, inv.total),
        (d("3270.00"), d("681.30"), d("3951.30"))
    );
}

#[test]
fn invoice_level_reverse_charge_overrides_service_category() {
    let inv = load("vb-26.001.2");
    assert_eq!(inv.lines[0].vat, "reverse_charge");
    assert_eq!(inv.lines[0].vat_code, "AE");
    assert_eq!(inv.lines[0].unit_code.as_deref(), Some("DAY"));
    assert_eq!((inv.vat_total, inv.total), (Decimal::ZERO, d("2520.00")));
    assert_eq!(
        inv.vat_total.to_string(),
        "0.00",
        "amounts always have two decimals"
    );
}

fn expected_xml(name: &str) -> String {
    let text =
        std::fs::read_to_string(examples().join("expected").join(format!("{name}.xml"))).unwrap();
    // drop the explanatory comment after the XML declaration
    let start = text.find("<!--").unwrap();
    let end = text.find("-->").unwrap() + "-->\n".len();
    format!("{}{}", &text[..start], &text[end..])
}

fn xml(name: &str, due: &str) -> String {
    let inv = load(name);
    let opts = UblOptions {
        payment_terms: Some(format!(
            "Deze factuur gaarne betalen vóór {due}. Bij betaling s.v.p. factuurnummer vermelden."
        )),
        reverse_charge_reason: Some("BTW verlegd".to_owned()),
        attachment: None,
    };
    ubl::to_xml(&inv, &opts).unwrap()
}

#[test]
fn ubl_matches_expected_mixed() {
    assert_eq!(
        xml("vb-26.001.1", "9 december 2026"),
        expected_xml("vb-26.001.1")
    );
}

#[test]
fn ubl_matches_expected_reverse_charge() {
    assert_eq!(
        xml("vb-26.001.2", "6 januari 2027"),
        expected_xml("vb-26.001.2")
    );
}

#[test]
fn ubl_embeds_attachment() {
    let inv = load("vb-26.001.1");
    let opts = UblOptions {
        attachment: Some(ubl::Attachment {
            filename: "invoice.pdf",
            mime_code: "application/pdf",
            bytes: b"%PDF",
        }),
        ..Default::default()
    };
    let out = ubl::to_xml(&inv, &opts).unwrap();
    assert!(out.contains(
        r#"<cbc:EmbeddedDocumentBinaryObject mimeCode="application/pdf" filename="invoice.pdf">JVBERg==</cbc:EmbeddedDocumentBinaryObject>"#
    ));
}

fn resolve_text(toml_text: &str) -> Result<ResolvedInvoice, Error> {
    let store = FileStore::new(examples());
    resolve(&store, &parse_invoice(toml_text))
}

#[test]
fn unknown_vat_category_is_rejected() {
    let err = resolve_text(
        "quote = \"VB 26.001\"\ninstallment = 9\ndate = 2026-12-07\n[[lines]]\nservice = \"consultant\"\nquantity = 1\nvat = \"middel\"\n",
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("unknown vat category \"middel\""),
        "{err}"
    );
}

#[test]
fn missing_unit_is_rejected() {
    let err = resolve_text(
        "quote = \"VB 26.001\"\ninstallment = 9\ndate = 2026-12-07\n[[lines]]\ndescription = \"Los\"\nquantity = 1\nunit_price = \"10\"\n",
    )
    .unwrap_err();
    assert!(err.to_string().contains("missing `unit`"), "{err}");
}

#[test]
fn unknown_field_is_rejected() {
    let err =
        toml::from_str::<Invoice>("number = \"X\"\ndate = 2026-12-07\nquantiy = 1\n").unwrap_err();
    assert!(err.to_string().contains("unknown field `quantiy`"), "{err}");
}

#[test]
fn rounding_is_half_away_from_zero() {
    let inv = resolve_text(
        "quote = \"VB 26.001\"\ninstallment = 9\ndate = 2026-12-07\n[[lines]]\ndescription = \"x\"\nquantity = \"0.5\"\nunit = \"hour\"\nunit_price = \"0.05\"\n",
    )
    .unwrap();
    // 0.025 -> 0.03; VAT 21% of 0.03 = 0.0063 -> 0.01
    assert_eq!((inv.net, inv.vat_total), (d("0.03"), d("0.01")));
}
