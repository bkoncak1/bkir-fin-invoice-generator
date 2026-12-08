# invoice-generator

Open source invoice generator: invoice data in TOML, layout in a [Typst](https://typst.app) template, output as PDF
and as an e-invoice (UBL 2.1 / Peppol BIS 3.0 XML). One binary, no other tools needed; runs on Windows, macOS and
Linux.

<p align="center"><img src="docs/example.png" alt="Example invoice" width="480"></p>

## Why

For my first assignment as a developer, it took me three months to produce the invoice. I want to be in control
of my own invoices, without buying a software package just to generate them. This tool is the result, and it is
my first creation.

Its predecessor was written in Python. This project rebuilds it in Rust, as a way to learn Rust and to compare the
two, developed together with [Claude](https://claude.com/claude-code).

The principles:

- **Your data, your files.** Seller, customers, quotes and invoices are plain TOML files you can read, edit and keep
  in version control. Nothing is stored online.
- **Correct by construction.** Totals, VAT per category and rounding are calculated once, in one place, and tested.
  An issued invoice is frozen and can never be overwritten.
- **Looks like your own invoice.** The layout is a Typst template with a separate theme, so you can make it match
  the invoice you already send.
- **Ready for e-invoicing.** Every invoice can also be exported as a standard UBL XML file with the PDF embedded,
  which accounting software can read directly.

## Features

- PDF invoices from a template, pixel-for-pixel reproducible
- Service catalog with units (hours, days, pieces, ...) and VAT categories (high, low, reverse charge)
- Customers and quotes in separate files; invoice numbers derived from quote and installment (`VB 26.001.3`)
- E-invoice XML (UBL 2.1 / Peppol BIS 3.0), valid against the OASIS schemas
- Validation before issuing: missing VAT IDs, addresses or due dates are caught early
- Single self-contained binary: template and fonts are embedded

Architecture: [`docs/architecture.drawio`](docs/architecture.drawio) · E-invoice format: [`docs/e-invoice.md`](docs/e-invoice.md)

![Architecture](docs/architecture.png)

## Quick start

Requires [Rust](https://rustup.rs) to build (release binaries will follow).

```sh
cargo install --path crates/invoice-cli      # installs `invoice`

invoice --data examples check vb-26.001.1 vb-26.001.2
invoice --data examples render vb-26.001.1 --xml   # out/VB 26.001.1.pdf + .xml
invoice --data examples issue vb-26.001.1          # examples/issued/VB 26.001.1/
```

Or without installing: `cargo run -p invoice-cli -- --data examples render vb-26.001.1`.

| Command | Does |
|---|---|
| `check <invoice>...` | resolve, validate and build the e-invoice XML without writing anything |
| `render <invoice>` | draft PDF in `out/`; `--xml` also writes the e-invoice, `--png` writes previews |
| `issue <invoice>` | final PDF, e-invoice XML (PDF embedded) and JSON snapshot in `<data>/issued/<number>/`; an issued number is never overwritten |
| `resolve <invoice>` | print the resolved invoice as JSON, exactly as the template receives it |

`<invoice>` is a path or a name in `<data>/invoices/`. The data directory comes from `--data`, the `INVOICE_DATA`
environment variable, or the current directory. A `theme.toml` in the data directory (or `--theme <file>`)
overrides values of the template's theme.

The default theme uses Verdana (installed by default on Windows and macOS); without it, a built-in font is used.

### Working on the template

The template only lays out a resolved invoice. To edit it with live preview using the
[Typst CLI](https://github.com/typst/typst):

```sh
invoice --data examples resolve vb-26.001.1 > examples/invoice.json
typst watch --root . --input data=/examples/invoice.json --input assets=/examples \
  templates/classic/invoice.typ preview.pdf
```

## Data model

Data is resolved from general to specific; the more specific value wins.

| File | Contains |
|---|---|
| `seller.toml` | your company details, logo (path relative to the data directory), VAT rates, invoice number pattern |
| `services.toml` | service catalog: description, unit, unit price, VAT category |
| `customers/<id>.toml` | a customer: name, structured address, CoC number, VAT ID, default contact, payment term |
| `quotes/<id>.toml` | a quote/agreement: customer id, contact, purchase order number, terms, agreed rates |
| `invoices/<number>.toml` | an invoice: quote id, installment number, date and lines |

The invoice number is built from the quote id and the installment number with the pattern
`invoice_number = "{quote}.{installment}"`: quote `VB 26.001`, installment `3` gives `VB 26.001.3`.
An invoice line refers to a service (`service = "p1-incident"`) and only needs a quantity; any field can be
overridden per quote or per line. A quote refers to a customer (`customer = "klant-bv"`) and can set its own contact
person (`attn`) per agreement. `customer`, `quote` and `services` are optional: an invoice can also contain everything
itself, with an inline `[customer]` table.

Every line has a **quantity** and a **unit**. Units are keys into the locale (`hour`, `day`, `piece`, `month`, `km`),
so the invoice shows the right word in singular or plural (`1 uur`, `24 uren`); any other text is printed as-is.

Every line has a **VAT category**: `high`, `low` or `reverse_charge` (rates in `[vat]` in `seller.toml`, Dutch
defaults 21% and 9%). The category comes from, most specific first: the line, the invoice, the quote or the customer
(e.g. `vat = "reverse_charge"` for a customer), the service, and finally `high`. Reverse charge prints "BTW verlegd" and
requires the customer's VAT ID. With mixed categories, each line shows its category.

## Structure

| Path | Contents |
|---|---|
| `crates/invoice-core/` | data model, resolution, VAT calculation, UBL export (library) |
| `crates/invoice-render/` | Typst as a library: PDF and PNG output (library) |
| `crates/invoice-cli/` | the `invoice` command |
| `templates/classic/invoice.typ` | layout; embedded in the binary |
| `templates/classic/theme.toml` | style: colors, font, margins, options |
| `templates/classic/locale/` | labels and number/date notation per language |
| `examples/` | example seller, services, customer, quote and invoices with fictitious details |
| `examples/expected/` | expected e-invoice XML for the example invoices |
| `docs/` | architecture diagram, example invoice and e-invoice documentation |
| `schemas/ubl-2.1/` | OASIS UBL 2.1 XSD schemas for validating the e-invoice XML |
| `private/` | your own details and invoices, listed in `.gitignore` |

## Status

Working: the `invoice` CLI with `check`, `render`, `issue` and `resolve`, the classic template and Dutch
locale. Planned: release binaries and CI on Windows, macOS and Linux, Peppol/EN 16931 rule validation, an English
locale, an overview of issued invoices and hour budgets, and later a website with a template configurator.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you,
as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
