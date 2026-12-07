# E-invoice (UBL) output

Next to the PDF, an invoice can be exported as an electronic invoice: an XML file
that accounting software can import without retyping.

## Format

**UBL 2.1 following Peppol BIS Billing 3.0**, the European norm EN 16931 in UBL syntax.

| Layer | What |
|---|---|
| EN 16931 | European norm: which information an e-invoice contains |
| UBL 2.1 | the XML syntax (OASIS) |
| Peppol BIS Billing 3.0 | extra rules and code lists on top of UBL; widely accepted |
| NLCIUS (SI-UBL 2.0) | Dutch rules, required for invoices to the Dutch government |

Following Peppol BIS does **not** require registering anywhere. The XML is just a file
you can send along with the PDF. Peppol is also a delivery network, which you only need
when a customer requires delivery through it; that is out of scope for now.

The PDF is embedded in the XML as `AdditionalDocumentReference` (base64), so the
customer gets both in one file.

Expected output for the examples: [`examples/expected/`](../examples/expected/).
XML schemas: [`schemas/ubl-2.1/`](../schemas/ubl-2.1/). Links to the specifications: [References](#references).

## Field mapping

| Our data | UBL element | Notes |
|---|---|---|
| invoice number | `cbc:ID`, `cac:PaymentMeans/cbc:PaymentID` | |
| `date`, due date | `cbc:IssueDate`, `cbc:DueDate` | |
| `currency` | `cbc:DocumentCurrencyCode`, `currencyID` | default `EUR` |
| `reference` (PO number) | `cbc:BuyerReference` | Peppol requires a buyer reference or order reference |
| `notes`, `terms` | `cbc:Note` | Peppol allows one note; joined with a newline |
| payment text (locale) | `cac:PaymentTerms/cbc:Note` | |
| seller / customer `name` | `cac:PartyName/cbc:Name`, `cac:PartyLegalEntity/cbc:RegistrationName` | |
| `address.street`, `postal_code`, `city`, `country` | `cac:PostalAddress` | country as ISO 3166-1 alpha-2 |
| `coc` (KvK) | `cbc:EndpointID schemeID="0106"`, `cac:PartyLegalEntity/cbc:CompanyID schemeID="0106"` | 0106 = Dutch Chamber of Commerce |
| `vat_id` | `cac:PartyTaxScheme/cbc:CompanyID` | |
| `attn` | customer `cac:Contact/cbc:Name` | |
| `phone`, `email` | `cac:Contact/cbc:Telephone`, `cbc:ElectronicMail` | |
| `iban`, `bic` | `cac:PayeeFinancialAccount` | IBAN without spaces; payment means `58` (SEPA credit transfer) |
| line `description` | `cac:Item/cbc:Name` | |
| line `details` | `cac:Item/cbc:Description` | |
| line `service` | `cac:Item/cac:SellersItemIdentification/cbc:ID` | |
| `period_from`, `period_to` | `cac:InvoiceLine/cac:InvoicePeriod` | |
| `quantity`, `unit` | `cbc:InvoicedQuantity unitCode="..."` | see units |
| `unit_price` | `cac:Price/cbc:PriceAmount` | |

## Units (UN/ECE Recommendation 20)

| `unit` | Code |
|---|---|
| `hour` | `HUR` |
| `day` | `DAY` |
| `month` | `MON` |
| `piece` | `C62` |
| `km` | `KMT` |

A unit that is not in this list needs an explicit `unit_code` on the service or line.

## VAT categories (UNCL 5305)

| `vat` | Code | Percent | On the invoice |
|---|---|---|---|
| `high` | `S` | rate from `[vat]` (21) | "21,00% BTW" |
| `low` | `S` | rate from `[vat]` (9) | "9,00% BTW" |
| `reverse_charge` | `AE` | 0 | "BTW verlegd"; exemption reason code `VATEX-EU-AE` |

Possible later additions: `Z` (zero rated), `K` (intra-community supply), `G` (export
outside the EU), `E` (exempt).

## Validation

Two levels:

1. **Structure (XSD).** The UBL 2.1 schemas are in [`schemas/ubl-2.1/`](../schemas/ubl-2.1/):

   ```sh
   xmllint --nonet --noout --schema schemas/ubl-2.1/maindoc/UBL-Invoice-2.1.xsd examples/expected/vb-26.001.1.xml
   ```

   Both example files validate.

2. **Business rules (schematron).** Mandatory fields, code lists and the EN 16931 calculation
   rules (line amounts, VAT per category and rate, totals rounded to two decimals). These are
   checked with the official Peppol BIS 3.0 and EN 16931 validation artifacts (see below);
   this will run in CI.

## References

**UBL 2.1 (OASIS)**
- [UBL 2.1 specification](https://docs.oasis-open.org/ubl/os-UBL-2.1/UBL-2.1.html)
- [UBL 2.1 release package with all schemas](https://docs.oasis-open.org/ubl/os-UBL-2.1/UBL-2.1.zip)

**Peppol BIS Billing 3.0**
- [Specification](https://docs.peppol.eu/poacc/billing/3.0/)
- [UBL Invoice syntax tree](https://docs.peppol.eu/poacc/billing/3.0/syntax/ubl-invoice/tree/): every element, cardinality and the business term (BT-nn) it carries
- [Peppol business rules](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/)
- [Validation artifacts (schematron), OpenPEPPOL on GitHub](https://github.com/OpenPEPPOL/peppol-bis-invoice-3)

**EN 16931**
- [European Commission: eInvoicing and EN 16931](https://ec.europa.eu/digital-building-blocks/sites/display/DIGITAL/eInvoicing)
- [EN 16931 validation artifacts (schematron), CEN/TC 434 on GitHub](https://github.com/ConnectingEurope/eInvoicing-EN16931)

**Netherlands (NLCIUS / SI-UBL 2.0)**
- [Nederlandse Peppol Autoriteit](https://www.peppolautoriteit.nl/)
- [SI-UBL 2.0 / NLCIUS validation artifacts on GitHub](https://github.com/peppolautoriteit-nl/validation)

**Code lists** (Peppol BIS 3.0)
- [All code lists](https://docs.peppol.eu/poacc/billing/3.0/codelist/)
- [Units of measure, UN/ECE Rec 20](https://docs.peppol.eu/poacc/billing/3.0/codelist/UNECERec20/) (`HUR`, `DAY`, `C62`, ...)
- [VAT category codes, UNCL 5305](https://docs.peppol.eu/poacc/billing/3.0/codelist/UNCL5305/) (`S`, `AE`, ...)
- [VAT exemption reason codes, VATEX](https://docs.peppol.eu/poacc/billing/3.0/codelist/vatex/) (`VATEX-EU-AE`)
- [Payment means codes, UNCL 4461](https://docs.peppol.eu/poacc/billing/3.0/codelist/UNCL4461/) (`58` = SEPA credit transfer)
- [Electronic address schemes, EAS](https://docs.peppol.eu/poacc/billing/3.0/codelist/eas/) (`0106` = Dutch Chamber of Commerce, for `EndpointID`)
- [Identifier schemes, ICD](https://docs.peppol.eu/poacc/billing/3.0/codelist/ICD/) (`0106` for `PartyLegalEntity/CompanyID`)
