# invoice-generator

Open source invoice generator: invoice data in TOML, layout in a [Typst](https://typst.app) template, output as PDF
and as an e-invoice (UBL 2.1 / Peppol BIS 3.0 XML). One binary, no other tools needed; runs on Windows, macOS and
Linux.

<p align="center"><img src="docs/example.png" alt="Example invoice" width="480"></p>

## Why

For my first assignment as a developer, it took me three months to produce an invoice. I wanted to be in control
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

## Documentation

| | |
|---|---|
| [Getting started](docs/getting-started.md) | install, set up your company, add a customer, a quote and an invoice, issue it |
| [Reference](docs/reference.md) | every file, field, default and command |
| [Design decisions](docs/design.md) | why files instead of a database, why Typst, why invoices are frozen, ... |
| [E-invoice](docs/e-invoice.md) | the UBL / Peppol BIS 3.0 format, field mapping and specifications |
| [Architecture](docs/architecture.png) | diagram of the crates and data flow ([draw.io source](docs/architecture.drawio)) |

## Quick start

Requires [Rust](https://rustup.rs) to build (release binaries will follow). Try it on the fictitious example data:

```sh
git clone https://github.com/bkoncak1/bkir-fin-invoice-generator
cd bkir-fin-invoice-generator
cargo install --path crates/invoice-cli            # installs `invoice`

invoice --data examples check vb-26.001.1 vb-26.001.2
invoice --data examples render vb-26.001.1 --xml   # out/VB 26.001.1.pdf + .xml
```

To set up your own company, customers and invoices, follow [getting started](docs/getting-started.md).

| Command | Does |
|---|---|
| `check <invoice>...` | resolve, validate and build the e-invoice XML without writing anything |
| `render <invoice>` | draft PDF in `out/`; `--xml` also writes the e-invoice, `--png` writes previews |
| `issue <invoice>` | final PDF, e-invoice XML (PDF embedded) and JSON snapshot in `<data>/issued/<number>/`; an issued number is never overwritten |
| `resolve <invoice>` | print the resolved invoice as JSON, exactly as the template receives it |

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

| File | Contains |
|---|---|
| `seller.toml` | your company details, logo, VAT rates, invoice number pattern |
| `services.toml` | service catalog: description, unit, unit price, VAT category |
| `customers/<id>.toml` | a customer: name, address, CoC number, VAT ID, contact, payment term |
| `quotes/<id>.toml` | a quote/agreement: customer, contact, purchase order number, terms, agreed rates |
| `invoices/<number>.toml` | an invoice: quote, installment number, date and lines |

Values are resolved from general to specific; the more specific one wins. An invoice line only needs a service and
a quantity; the rest comes from the quote and the catalog. Every field: [reference](docs/reference.md).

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
| `docs/` | documentation, architecture diagram and example invoice |
| `schemas/ubl-2.1/` | OASIS UBL 2.1 XSD schemas for validating the e-invoice XML |
| `private/` | your own details and invoices, listed in `.gitignore` |


## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

Copyright stays with the author. You may use, copy, modify and redistribute the code under the terms of either
license.

### No warranty

This software is provided "as is", without warranty of any kind, as stated in both licenses. You are responsible
for the invoices you send: check every invoice before issuing it, including amounts, VAT rates and categories, and
whether it meets the legal requirements that apply to you. The author is not liable for incorrect invoices, tax
assessments, fines or any other damage resulting from the use of this software. This software and its documentation
are not tax or legal advice.

### Contributions

This project is open source, but not open contribution: pull requests are not accepted. Issues with bug reports,
questions and suggestions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).
