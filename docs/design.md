# Design decisions

Why the tool works the way it does. Each section states the choice, the reason, and what was considered instead.

## Plain text files instead of a database

**Choice:** seller, customers, quotes and invoices are TOML files in a directory you own.

**Why:** a freelancer sends a few invoices a month. At that scale, files are easier than a database: you can read
and edit them in any editor, see every change with git, back them up by copying a folder, and nothing can lock
you out. TOML was chosen over JSON or YAML because it allows comments, has real dates, and has no indentation
pitfalls.

**Instead:** a database (SQLite) becomes interesting for a website or many users. The code already has a `Store`
trait between the logic and the files, so a database can be added later without touching the calculation or the
template.

## One customer, many quotes, many invoices

**Choice:** customers, quotes and invoices are separate files that refer to each other by id.

**Why:** this mirrors how the work goes. You agree on a quote with a customer, and invoice it in installments.
Details you agreed once (the contact person, the purchase order number, a lower hourly rate) are written once in the
quote and apply to every invoice of it. An invoice file then only holds what is new: the date and what you did.

Values are resolved from general to specific (catalog and customer, then quote, then invoice, then line), so each
level only states what it changes. See the [reference](reference.md#how-values-are-resolved) for the exact order.

## Invoice number from quote and installment

**Choice:** the invoice number is the quote id plus a sequence number: quote `VB 26.001`, installment 3, gives
`VB 26.001.3`. The pattern is configurable, and a fixed `number` is possible too.

**Why:** you see at a glance which agreement an invoice belongs to, and Dutch tax rules only require numbers to be
unique and sequential, which this is. A fixed number covers work without a quote.

## Calculation in Rust, layout in Typst

**Choice:** Rust resolves the invoice and calculates every amount; the template receives a finished JSON document and
only lays it out.

**Why:** money needs exact decimal arithmetic (`rust_decimal`, never floating point), a single rounding rule, and
tests. Doing that in one place means the PDF and the e-invoice XML can never disagree. It also keeps the template
simple, so that changing the look can't break a total.

[Typst](https://typst.app) was chosen for the layout over HTML-to-PDF or LaTeX because it is a small, fast library
that embeds into one binary, produces exact PDFs on every platform, and has a readable template language. The
classic template closely reproduces the Word invoice it replaced.

**Instead:** the first version of the template did the calculation in Typst itself. That worked, but a second output
(the XML) would have had to repeat it.

## Theme separate from template

**Choice:** colours, fonts, margins, column widths and what to show live in a `theme.toml`; a data directory can
override any of these values.

**Why:** most people want their own colours and font, not a different template. Keeping those values in a
plain file also makes a future configurator (a web page with colour pickers) straightforward: it only has to write
TOML.

## Issued invoices are frozen

**Choice:** `invoice issue` writes the PDF, XML and a JSON snapshot to `issued/<number>/` and refuses if that
directory already exists. Drafts (`render`) can be regenerated freely.

**Why:** once sent, an invoice is a legal document that you must keep unchanged for seven years. If the PDF were
regenerated from the source files, a later change to a customer's address or to the template would silently change
old invoices. The snapshot records exactly what was sent, including every resolved value.

## E-invoice: UBL with Peppol BIS 3.0, no network

**Choice:** next to the PDF, every invoice is exported as UBL 2.1 XML following Peppol BIS Billing 3.0, with the
PDF embedded.

**Why:** UBL is the European standard (EN 16931) that most accounting software
can import directly, so the customer doesn't have to retype anything. Peppol BIS is the most widely accepted set of
rules for it. Following those rules doesn't require registering anywhere: the XML is just a file you send along.
Delivery through the Peppol network is only needed when a customer demands it, and is out of scope for now.

Details, field mapping and links to the specifications: [e-invoice](e-invoice.md).

## Strict input

**Choice:** unknown fields, unknown services, unknown VAT categories and missing required values are errors, with a
message that names the file and field.

**Why:** an invoice with a silently ignored typo (`quantiy = 24`) is worse than no invoice. `invoice check` lets you
find these before anything is written.

## One binary, works offline

**Choice:** the template and fallback fonts are compiled into the `invoice` binary. It needs no Typst installation,
no internet connection and no other tools, on Windows, macOS and Linux.

**Why:** an invoice tool has to keep working years from now, on whatever computer you have then.

**Cost:** the binary is large (about 56 MB, mostly fonts). That can be reduced later.

## Rust, after Python

The predecessor of this tool was written in Python. This version is written in Rust, partly to learn Rust and to
compare the two, developed together with [Claude](https://claude.com/claude-code). Rust also gives a single binary
without a runtime to install, which suits a tool that has to keep working on any machine.

## License

`MIT OR Apache-2.0`, the usual dual license in the Rust ecosystem: users can pick either. MIT is short and
permissive; Apache-2.0 adds an explicit patent grant.
