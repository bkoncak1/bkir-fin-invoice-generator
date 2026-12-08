# invoice-generator

Open source invoice generator: invoice data in TOML, layout in a [Typst](https://typst.app) template, output as PDF
and as an e-invoice (UBL 2.1 / Peppol BIS 3.0 XML). One binary, no other tools needed; runs on Windows, macOS and
Linux.

![Architecture](docs/architecture.png)

Architecture: [`docs/architecture.drawio`](docs/architecture.drawio) · E-invoice format: [`docs/e-invoice.md`](docs/e-invoice.md)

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
`invoice_number = "{quote}.{installment}"`: quote `SRSL 26.005`, installment `3` gives `SRSL 26.005.3`.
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
| `docs/` | architecture diagram and e-invoice documentation |
| `schemas/ubl-2.1/` | OASIS UBL 2.1 XSD schemas for validating the e-invoice XML |
| `private/` | your own details and invoices, listed in `.gitignore` |

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you,
as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
