# Getting started

This guide takes you from nothing to an issued invoice: install the tool, set up your company, add a customer, record
a quote and invoice it. It takes about fifteen minutes. All names and numbers below are fictitious.

For every field of every file, see the [reference](reference.md). For why things work the way they do, see
[design decisions](design.md).

## 1. Install

You need [Rust](https://rustup.rs) to build the tool; release binaries will follow.

- **macOS:** install the Xcode command line tools (`xcode-select --install`), then rustup.
- **Windows:** install rustup with the default options; it offers to install the Visual Studio C++ build tools,
  which Rust needs.
- **Linux:** install rustup and a C compiler (`build-essential` or your distribution's equivalent).

Then install the `invoice` command straight from GitHub:

```sh
cargo install --git https://github.com/bkoncak1/bkir-fin-invoice-generator --branch develop invoice-cli
invoice --version
```

Or from a clone, which is handy if you want to change the template:

```sh
git clone https://github.com/bkoncak1/bkir-fin-invoice-generator
cd bkir-fin-invoice-generator
cargo install --path crates/invoice-cli
```

The first build takes a few minutes. The result is a single binary with the template and fallback fonts inside; it
needs nothing else at runtime.

## 2. Create a data directory

All your data lives in one directory of plain text files. Put it anywhere, for example in your documents:

```text
invoices-data/
├── seller.toml          your company
├── services.toml        what you sell (optional)
├── customers/           one file per customer
├── quotes/              one file per quote or agreement
├── invoices/            one file per invoice
└── issued/              written by `invoice issue`; don't edit
```

```sh
mkdir -p invoices-data/customers invoices-data/quotes invoices-data/invoices
cd invoices-data
```

Every command looks for the data in the current directory. From elsewhere, pass `--data <dir>` or set the
`INVOICE_DATA` environment variable (`export INVOICE_DATA=~/invoices-data`, or in PowerShell
`$env:INVOICE_DATA = "$HOME\invoices-data"`).

> **Tip:** these files are your bookkeeping. Keep the directory in a *private* git repository or another backed-up
> place. Never put it in a public repository: it contains your bank account and your customers' details.

## 3. Your company: `seller.toml`

```toml
name = "Studio Noord"
address = { street = "Havenstraat 12", postal_code = "9711 AB", city = "Groningen" }
email = "facturen@studionoord.example"
coc = "12345678"              # KvK number
vat_id = "NL000000000B01"     # BTW-id, required on an invoice
iban = "NL00 BANK 0123 4567 89"
bic = "BANKNL2A"
# logo = "logo.png"           # optional, relative to the data directory
```

Without a logo, the company name is printed as a coloured wordmark. VAT rates default to the Dutch 21% (`high`) and
9% (`low`); see the [reference](reference.md#sellertoml) to change them.

## 4. What you sell: `services.toml`

The service catalog lets an invoice line say *which* service and *how much*, instead of repeating the description,
unit, price and VAT every time.

```toml
[development]
description = "Softwareontwikkeling"
unit = "hour"
unit_price = "95.00"

[workshop]
description = "Workshop (dagdeel)"
unit = "piece"
unit_price = "450.00"
```

- `unit` is one of `hour`, `day`, `month`, `piece` or `km`. The invoice prints it in the right form ("1 uur",
  "32 uren").
- `vat` is `high` (the default), `low` or `reverse_charge`.
- Write prices as strings (`"95.00"`), so they are read as exact decimals.

## 5. A customer: `customers/de-molen.toml`

```toml
id = "de-molen"
name = "Bakkerij De Molen B.V."
attn = "A. de Boer"           # default contact person
address = { street = "Molenweg 3", postal_code = "9700 AA", city = "Groningen" }
coc = "87654321"
vat_id = "NL111111111B01"
due_days = 14                 # payment term for this customer; default 30
```

The `id` is how quotes refer to this customer. Name the file after it.

## 6. A quote: `quotes/sn-26.001.toml`

A quote (or agreement) is what you agreed with the customer. Every invoice for this work refers to it, and inherits
the customer, contact person, purchase order number, terms and agreed rates.

```toml
id = "SN 26.001"
customer = "de-molen"
reference = "PO-1001"         # the customer's purchase order number
terms = "Volgens offerte SN 26.001 van 1 november 2026."

# Agreed for this quote: a lower hourly rate than the catalog
[services.development]
unit_price = "90.00"
```

The `id` is also the start of the invoice numbers: the invoices for this quote become `SN 26.001.1`,
`SN 26.001.2`, and so on. The file name doesn't matter; quotes are found by their `id`.

A `reference` is needed for the e-invoice XML. If the customer has no purchase order number, use any reference you
both recognize, such as the quote id.

## 7. An invoice: `invoices/sn-26.001.1.toml`

```toml
quote = "SN 26.001"
installment = 1               # gives invoice number SN 26.001.1
date = 2026-12-01
notes = "Eerste termijn: 32 van 120 uur."

[[lines]]
service = "development"
details = "Bestelmodule webshop"
period_from = 2026-11-01
period_to = 2026-11-30
quantity = 32

[[lines]]
service = "workshop"
quantity = 1
```

Each line needs a service and a quantity. Everything else comes from the quote and the catalog: the first line
gets the agreed €90.00, not the catalog's €95.00. Any field can be overridden on the line itself, for example
`unit_price = "0.00"` for a free hour. The due date is the invoice date plus the customer's 14 days.

## 8. Check, preview, issue

**Check** works out the invoice and reports problems without writing anything:

```console
$ invoice check sn-26.001.1
ok    SN 26.001.1  Bakkerij De Molen B.V.  net 3330.00  vat 699.30  total 4029.30 EUR
```

It catches mistakes such as a misspelled field, an unknown service, a missing VAT ID for reverse charge, or a due
date before the invoice date.

**Render** a draft to look at. Drafts go to `out/` in the current directory and can be overwritten as often as you
like:

```sh
invoice render sn-26.001.1          # out/SN 26.001.1.pdf
invoice render sn-26.001.1 --xml    # also the e-invoice XML
```

**Issue** the invoice when it is right. Always look at the draft first: the tool calculates, but you are responsible
for what the invoice says.

```console
$ invoice issue sn-26.001.1
issued SN 26.001.1 -> ./issued/SN 26.001.1
```

This writes three files to `issued/SN 26.001.1/`:

| File | What |
|---|---|
| `invoice.pdf` | the invoice to send |
| `invoice.xml` | the e-invoice for the customer's accounting software, with the PDF inside |
| `invoice.json` | a snapshot of every value on the invoice, for your own records |

An invoice number can be issued only once. Running `issue` again for the same number fails, so an invoice you sent
can never be changed by accident. Tax rules don't allow changing a sent invoice: to correct one, you send a
credit invoice and a new invoice with a new number. (Credit invoices are not supported by the tool yet.)

## 9. The next invoice

Next month, copy the invoice file, raise the installment and change the date and lines:

```toml
quote = "SN 26.001"
installment = 2
date = 2027-01-04
# ...
```

## Common situations

**Reverse-charged VAT (BTW verlegd).** For a subcontracting job, or a customer in another EU country, set
`vat = "reverse_charge"` on the invoice, the quote or the customer. The invoice then shows "BTW verlegd" and 0% VAT,
and the customer's `vat_id` becomes required.

**Different contact person per assignment.** Set `attn` in the quote; it overrides the customer's default.

**An invoice without a quote.** Leave out `quote` and `installment`, set `number = "2026-001"` and a `customer`, and
give each line its own `description`, `unit` and `unit_price`.

**Your own look.** Put a `theme.toml` in the data directory with only the values you want to change, for example:

```toml
[colors]
accent = "#8B0000"

[font]
family = ["Arial"]
```

See [`templates/classic/theme.toml`](../templates/classic/theme.toml) for everything you can change.

## When something goes wrong

| Message | Fix |
|---|---|
| `no seller.toml in data directory` | run from the data directory, or pass `--data` / set `INVOICE_DATA` |
| ``unknown field `quantiy` `` | a typo in a field name; the message shows the file and line, and the valid names |
| `line dev: unknown service "dev"` | the line's `service` is not in `services.toml` or the quote |
| ``line …: missing `unit_price` `` | a line without a service needs its own description, unit and price |
| `the e-invoice needs a buyer reference` | set `reference` in the quote or invoice |
| `reverse charge requires the customer's vat_id` | add `vat_id` to the customer |
| `invoice ... has already been issued` | that number is final; use the next installment |
