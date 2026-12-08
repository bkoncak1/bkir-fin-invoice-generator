# Reference

Every file and field the `invoice` command reads. For a walkthrough, see [getting started](getting-started.md).

All files are [TOML](https://toml.io). Unknown fields are an error, so a typo never goes unnoticed. Amounts and
quantities can be written as numbers (`24`) or strings (`"105.00"`); strings are exact, so use them for prices.
Dates are written as `2026-12-01`.

## Data directory

```text
<data>/seller.toml              required
<data>/services.toml            optional
<data>/theme.toml               optional, overrides the template's theme
<data>/customers/<id>.toml
<data>/quotes/<any name>.toml   found by its `id`
<data>/invoices/<name>.toml
<data>/issued/<number>/         written by `invoice issue`
```

## How values are resolved

An invoice is assembled from several files. When a value is set in more than one place, the most specific one wins:

| Value | From (most specific first) | Default |
|---|---|---|
| line fields (description, unit, price, ...) | line → quote `[services.<id>]` → `services.toml` | — |
| VAT category of a line | line → invoice → quote → customer → service | `high` |
| contact person (`attn`) | invoice → quote → customer | none |
| `reference`, `terms` | invoice → quote | none |
| `currency` | invoice → quote → customer | `EUR` |
| payment term (`due_days`) | invoice → quote → customer | 30 |
| due date | invoice `due_date` → invoice date + payment term | |
| customer | invoice → quote | — |

Run `invoice resolve <invoice>` to see the result: every value as it will be printed.

## `seller.toml`

Your own company.

| Field | Required | Description |
|---|---|---|
| `name` | yes | company name |
| `address` | yes | [address](#address) |
| `phone`, `email` | | printed in the footer |
| `coc` | | Chamber of Commerce number (KvK); also the electronic address in the e-invoice |
| `vat_id` | for invoicing | VAT identification number (BTW-id) |
| `iban`, `bic` | | bank account for payment |
| `logo` | | image file relative to the data directory (PNG, JPEG or SVG); empty prints the name as text |
| `invoice_number` | | number pattern with `{quote}` and `{installment}`; default `"{quote}.{installment}"` |
| `[vat]` | | VAT rate in percent per category; default `high = 21`, `low = 9`. Add categories as needed, e.g. `zero = 0` |

## `services.toml`

The service catalog: one table per service, keyed by an id that invoice lines refer to.

```toml
[p1-incident]
description = "P1 storing"
unit = "hour"
unit_price = "135.00"
vat = "high"
```

A service can contain any [line field](#line-fields). The `quantity` is usually left to the invoice line.

## `customers/<id>.toml`

| Field | Required | Description |
|---|---|---|
| `id` | | id that quotes and invoices refer to; defaults to the file name |
| `name` | yes | |
| `attn` | | default contact person ("t.a.v.") |
| `address` | yes | [address](#address) |
| `phone`, `email` | | |
| `coc` | for e-invoice | Chamber of Commerce number; or a Dutch `vat_id` instead |
| `vat_id` | for reverse charge | |
| `vat` | | default VAT category for all work for this customer, e.g. `reverse_charge` |
| `due_days` | | payment term in days |
| `currency` | | ISO 4217 code, e.g. `EUR` |

The file is found as `customers/<id>.toml`, or else by its `id` field.

## `quotes/<name>.toml`

A quote or agreement. Invoices that refer to it inherit its values.

| Field | Required | Description |
|---|---|---|
| `id` | yes | quote number, e.g. `"VB 26.001"`; the base of the invoice numbers |
| `customer` | | customer id, or an inline customer table |
| `attn` | | contact person for this agreement |
| `reference` | for e-invoice | the customer's purchase order number |
| `terms` | | text printed under the totals, e.g. the applicable framework agreement |
| `vat`, `due_days`, `currency` | | defaults for this agreement |
| `[services.<id>]` | | agreed overrides of catalog services: any [line field](#line-fields) |

`[services.<id>]` can also define a service that is not in the catalog at all.

## `invoices/<name>.toml`

| Field | Required | Description |
|---|---|---|
| `quote` | | id of the quote this invoice belongs to |
| `installment` | with `quote` | sequence number within the quote |
| `number` | without `quote` | explicit invoice number; overrides the pattern |
| `date` | yes | invoice date |
| `due_date` | | explicit due date; otherwise `date` + payment term |
| `due_days` | | payment term in days |
| `customer` | without `quote` | customer id, or an inline `[customer]` table |
| `attn`, `reference`, `terms`, `currency`, `vat` | | override the quote and customer |
| `notes` | | printed under "Extra informatie" |
| `[[lines]]` | yes, at least one | [line fields](#line-fields) |

The command line accepts an invoice as a path or as a name in `invoices/`, with or without `.toml`.

## Line fields

Used in `services.toml`, in a quote's `[services.<id>]` and in an invoice's `[[lines]]`.

| Field | Description |
|---|---|
| `service` | id of a service in the quote or catalog; its fields are the defaults for this line |
| `description` | main text |
| `details` | smaller text under the description |
| `period_from`, `period_to` | period of the work, printed under the description |
| `quantity` | number of units; may be fractional (`"1.5"`) or negative (a discount) |
| `unit` | `hour`, `day`, `month`, `piece`, `km`, or any other text |
| `unit_code` | UN/ECE Rec 20 code; required for a unit not in the list above, for the e-invoice |
| `unit_price` | price per unit, excluding VAT |
| `vat` | `high`, `low`, `reverse_charge`, or a category from `[vat]` in `seller.toml` |

After resolving, every line needs a `description`, `quantity`, `unit` and `unit_price`.

## Address

An inline table:

```toml
address = { street = "Klantlaan 10", postal_code = "3500 AA", city = "Utrecht", country = "NL" }
```

`country` is an ISO 3166-1 alpha-2 code and defaults to `NL`. It is printed only when it differs from the seller's
country.

## Amounts and VAT

- Line amount = quantity × unit price, rounded to cents.
- VAT is calculated per category over the sum of its lines, not per line, then rounded to cents.
- Rounding is half away from zero: 0.005 becomes 0.01.
- Reverse charge (`reverse_charge`) is 0% on the invoice; the customer accounts for the VAT. It requires the
  customer's `vat_id` and prints "BTW verlegd".

## Theme

`<data>/theme.toml` (or `--theme <file>`) overrides values of the template's
[`theme.toml`](../templates/classic/theme.toml): page margins, fonts, colours, column widths and what to show.
Only list the values that differ.

## Commands

```text
invoice [--data <dir>] [--theme <file>] <command>
```

| Command | Description |
|---|---|
| `check <invoice>...` | resolve, validate and build the e-invoice for each invoice; writes nothing |
| `render <invoice> [-o <file.pdf>] [--xml] [--png] [--ppi <n>]` | draft to `out/<number>.pdf` (relative to the current directory) |
| `issue <invoice> [--no-xml]` | final files to `<data>/issued/<number>/`; fails if the number was issued before |
| `resolve <invoice>` | print the resolved invoice as JSON |

`--data` defaults to the `INVOICE_DATA` environment variable, then the current directory.
