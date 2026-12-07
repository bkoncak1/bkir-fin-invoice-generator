// Classic invoice template.
//
// Usage (paths relative to --root):
//   typst compile --root . \
//     --input seller=examples/seller.toml \
//     --input invoice=examples/invoices/vb-26.001.1.toml \
//     [--input quote=examples/quotes/vb-26.001.toml] \
//     [--input customer=examples/customers/klant-bv.toml] \
//     [--input services=examples/services.toml] \
//     [--input theme=path/to/theme.toml] \
//     templates/classic/invoice.typ out/invoice.pdf
//
// Data (seller/invoice), style (theme) and text (locale) are kept separate,
// so a configurator only has to edit TOML, never this template.
//
// Data is resolved from general to specific; the more specific value wins:
//   customer, services (catalog)  <  quote (agreement)  <  invoice
// The invoice number is built from the quote id and the installment number
// using the seller's `invoice_number` pattern, unless the invoice sets `number`.
//
// The layout mirrors a Word document: no paragraph spacing, a fixed line
// height and empty lines as whitespace. `blank(n)` inserts n empty lines.

// ---------------------------------------------------------------- inputs

#let input-path(key) = {
  assert(key in sys.inputs, message: "missing input: --input " + key + "=<path>")
  // Windows: accept backslashes and "./"; Typst paths always use "/"
  let p = sys.inputs.at(key).replace("\\", "/").trim("./", at: start)
  if p.starts-with("/") { p } else { "/" + p }
}

#let merge(base, over) = {
  let out = base
  for (k, v) in over {
    if type(v) == dictionary and type(base.at(k, default: none)) == dictionary {
      out.insert(k, merge(base.at(k), v))
    } else {
      out.insert(k, v)
    }
  }
  out
}

#let optional-input(key) = if key in sys.inputs { toml(input-path(key)) } else { (:) }

#let seller = toml(input-path("seller"))
#let services = optional-input("services")
#let quote = optional-input("quote")
#let customer-file = optional-input("customer")
#let invoice = {
  let raw = toml(input-path("invoice"))
  if "quote" in raw {
    assert("id" in quote, message: "invoice refers to quote " + raw.quote + ": pass --input quote=<path>")
    assert(raw.quote == quote.id, message: "invoice refers to quote " + raw.quote + " but quote input is " + quote.id)
  }
  // Defaults, from general to specific: customer < quote < invoice
  let base = (:)
  for k in ("currency", "vat", "due_days") {
    if k in customer-file { base.insert(k, customer-file.at(k)) }
  }
  for k in ("customer", "attn", "reference", "terms", "currency", "vat", "due_days") {
    if k in quote { base.insert(k, quote.at(k)) }
  }
  let inv = merge(base, raw)

  // `customer` is either an id referring to the customer input, or an inline table
  let ref = inv.at("customer", default: customer-file.at("id", default: none))
  assert(ref != none, message: "no customer: set `customer` in the quote or invoice")
  let cust = if type(ref) == dictionary { ref } else {
    assert("id" in customer-file, message: "customer " + ref + ": pass --input customer=<path>")
    assert(ref == customer-file.id, message: "customer is " + ref + " but customer input is " + customer-file.id)
    customer-file
  }
  // Contact person per agreement overrides the customer's default contact
  if "attn" in inv { cust.insert("attn", inv.attn) }
  inv.insert("customer", cust)
  inv
}
#let theme = {
  let base = toml("theme.toml")
  if "theme" in sys.inputs { merge(base, toml(input-path("theme"))) } else { base }
}
#let L = toml("locale/" + theme.lang + ".toml")
#let opt = theme.show
#let lay = theme.layout
#let fs = theme.font
#let mm(xs) = xs.map(x => x * 1mm)

// ---------------------------------------------------------------- formatting

#let dec(v) = if type(v) == decimal { v } else if type(v) == float { decimal(str(v)) } else { decimal(v) }

#let group-thousands(digits) = {
  let groups = ()
  let rest = digits
  while rest.len() > 3 {
    groups.insert(0, rest.slice(rest.len() - 3))
    rest = rest.slice(0, rest.len() - 3)
  }
  groups.insert(0, rest)
  groups.join(L.thousands_sep)
}

// Number with a fixed number of decimals in locale notation, e.g. 2.520,00
#let num(v, digits: 2) = {
  let v = calc.round(dec(v), digits: digits)
  let neg = v < decimal("0")
  let parts = str(calc.abs(v)).split(".")
  let frac = (parts.at(1, default: "") + "0" * digits).slice(0, digits)
  let out = group-thousands(parts.at(0))
  if digits > 0 { out += L.decimal_sep + frac }
  if neg { "-" + out } else { out }
}
#let money(v) = num(v, digits: 2)
// Quantities: no decimals for whole numbers
#let qty(v) = {
  let v = dec(v)
  if v == calc.round(v) { num(v, digits: 0) } else { num(v, digits: 2) }
}
#let fmt-date(d, sep: " ") = (str(d.day()), L.months.at(d.month() - 1), str(d.year())).join(sep)
#let capitalize(s) = if s == "" { s } else { upper(s.first()) + s.slice(s.first().len()) }

// Address as lines: street, "postal_code city", and the country code only
// when it differs from the seller's country.
#let address-lines(a) = {
  let home = seller.address.at("country", default: "NL")
  let lines = (a.street, a.postal_code + " " + a.city)
  let country = a.at("country", default: home)
  if country != home { lines.push(L.at("countries", default: (:)).at(country, default: country)) }
  lines
}

#let sized(size, body) = text(size: size * 1pt, body)
// n empty lines at the given font size (Word: empty paragraph)
#let blank(n, size: fs.size) = v(n * size * fs.line_height * 1pt)

// ---------------------------------------------------------------- calculations

#let currency = invoice.at("currency", default: "EUR")
#let customer = invoice.customer

// VAT categories: the seller's rates (Dutch defaults) plus reverse charge,
// where the customer pays the VAT. The category is taken from, most specific
// first: the invoice line, the invoice or quote (e.g. reverse charge for a
// customer), the service, and finally "high".
#let vat-rates = merge((high: 21, low: 9), seller.at("vat", default: (:)))
#let vat-order = vat-rates.keys() + ("reverse_charge",)

#let number = if "number" in invoice { invoice.number } else {
  assert("id" in quote and "installment" in invoice,
    message: "set `number` in the invoice, or pass a quote (with `id`) and set `installment`")
  seller.at("invoice_number", default: "{quote}.{installment}")
    .replace("{quote}", quote.id)
    .replace("{installment}", str(invoice.installment))
}

// A line may refer to a service; the quote may override that service's fields
#let resolve-line(l) = {
  if "service" not in l { return l }
  let id = l.service
  let agreed = quote.at("services", default: (:)).at(id, default: (:))
  assert(id in services or agreed != (:), message: "unknown service: " + id)
  merge(merge(services.at(id, default: (:)), agreed), l)
}

#let lines = invoice.lines.map(raw => {
  let l = resolve-line(raw)
  let name = l.at("service", default: l.at("description", default: "?"))
  for k in ("description", "quantity", "unit", "unit_price") {
    assert(k in l, message: "line " + name + ": missing `" + k + "`")
  }
  let cat = raw.at("vat", default: invoice.at("vat", default: l.at("vat", default: "high")))
  assert(cat in vat-order, message: "line " + name + ": unknown vat category `" + cat + "`, use one of " + vat-order.join(", "))
  let q = dec(l.quantity)
  let p = dec(l.unit_price)
  let rate = if cat == "reverse_charge" { decimal("0") } else { dec(vat-rates.at(cat)) }
  (..l, q: q, p: p, amount: calc.round(q * p, digits: 2), vat-cat: cat, rate: rate)
})
#let sum(xs) = xs.fold(decimal("0"), (a, b) => a + b)
#let net = sum(lines.map(l => l.amount))
#let vat-cats = vat-order.filter(c => lines.any(l => l.vat-cat == c))
#let vat-rows = vat-cats.map(c => {
  let ls = lines.filter(l => l.vat-cat == c)
  let base = sum(ls.map(l => l.amount))
  let rate = ls.first().rate
  (cat: c, rate: rate, base: base, vat: calc.round(base * rate / decimal("100"), digits: 2))
})
#let total = net + sum(vat-rows.map(r => r.vat))
#if "reverse_charge" in vat-cats {
  assert("vat_id" in customer, message: "reverse charge requires the customer's vat_id")
}
// Mark the category per line when it is not the same for all lines
#let show-line-vat = vat-cats.len() > 1

// Units are keys into the locale (e.g. "hour" -> uur/uren); unknown keys are shown as-is
#let unit-label(u, q: 2) = {
  let forms = L.at("units", default: (:)).at(u, default: none)
  if forms == none { u } else if q == 1 { forms.at(0) } else { forms.at(1) }
}
#let units = lines.map(l => l.unit).dedup()
#let common-unit = if units.len() == 1 { units.first() } else { "" }
#let vat-label(cat, rate) = if cat == "reverse_charge" { L.vat_reverse_charge } else { num(rate) + "% " + L.vat }

#let due = if "due_date" in invoice {
  invoice.due_date
} else {
  invoice.date + duration(days: invoice.at("due_days", default: 30))
}

// ---------------------------------------------------------------- page

#let footer = {
  if opt.page_numbers != "" {
    align(right, sized(fs.sub, context counter(page).display(opt.page_numbers, both: opt.page_numbers.contains("/"))))
  } else {
    blank(1, size: fs.sub)
  }
  blank(1, size: fs.sub)
  if opt.footer {
    let ids = (
      (L.footer_coc, seller.at("coc", default: none)),
      (L.footer_vat, seller.at("vat_id", default: none)),
      (L.footer_iban, seller.at("iban", default: none)),
      (L.footer_bic, seller.at("bic", default: none)),
    ).filter(r => r.at(1) != none)
    let contact = (
      address-lines(seller.address).join(", "),
      "",
      if "phone" in seller { L.footer_phone + " " + seller.phone } else { "" },
      if "email" in seller { L.footer_email + " " + seller.email } else { "" },
    )
    set text(size: fs.small * 1pt)
    table(
      columns: mm(lay.footer_columns),
      inset: (x: lay.cell_padding * 1mm, y: 0pt),
      stroke: none,
      table.cell(colspan: 4, sized(fs.sub, strong(seller.name))),
      ..range(calc.max(contact.len(), ids.len()))
        .map(i => {
          let id = ids.at(i, default: ("", "", ""))
          (contact.at(i, default: ""), id.at(0), if id.at(0) != "" { ":" } else { "" }, id.at(1))
        })
        .flatten(),
    )
  }
}

#set document(title: L.title + " " + number, author: seller.name)
#set page(
  paper: theme.page.paper,
  margin: (
    top: theme.page.margin.top * 1mm,
    bottom: theme.page.margin.bottom * 1mm,
    left: theme.page.margin.left * 1mm,
    right: theme.page.margin.right * 1mm,
  ),
  footer: footer,
  footer-descent: 0pt,
)
// Word-like text: no extra spacing between lines and paragraphs
#set text(
  font: fs.family,
  size: fs.size * 1pt,
  lang: theme.lang,
  fill: rgb(theme.colors.text),
  // fixed line height, independent of font metrics, as in Word
  top-edge: (fs.line_height - 0.21) * 1em,
  bottom-edge: -0.21em,
)
#set par(leading: 0pt, spacing: 0pt)
#set table(inset: (x: lay.cell_padding * 1mm, y: 0pt))

// ---------------------------------------------------------------- sender (right)

#{
  let logo = seller.at("logo", default: "").replace("\\", "/").trim("./", at: start)
  let has-logo = opt.logo and logo != ""
  if has-logo {
    align(right, image(if logo.starts-with("/") { logo } else { "/" + logo }, width: theme.logo.width * 1mm))
  } else {
    align(right, sized(fs.title, text(weight: "bold", fill: rgb(theme.colors.accent), seller.name)))
  }
  blank(1)
  // Address block against the right margin, text left-aligned
  let rows = if has-logo { (seller.name,) } else { () }
  align(right, box(align(left, (rows + address-lines(seller.address)).join(linebreak()))))
}

#blank(2)
#pad(left: lay.title_indent * 1mm, sized(fs.title, {
  let t = upper(L.title)
  if opt.title_underline { underline(t) } else { t }
}))
#blank(2)

// ---------------------------------------------------------------- customer

#L.bill_to
#blank(1)
#{
  let rows = (strong(customer.name),)
  if "attn" in customer { rows.push([#L.attn #customer.attn]) }
  if "address" in customer { rows += address-lines(customer.address) }
  if "phone" in customer { rows.push([#L.phone #customer.phone]) }
  rows.join(linebreak())
}
#blank(1)

// ---------------------------------------------------------------- invoice details (right)

#{
  let present(rows) = rows.filter(r => r.at(1) != none).map(r => (r.at(0), [#r.at(1)])).flatten()
  let meta = present((
    (L.invoice_date, fmt-date(invoice.date)),
    (L.invoice_number, number),
    (L.installment, invoice.at("installment", default: none)),
    (L.due_date, fmt-date(due)),
  ))
  let ids = present((
    (L.customer_coc, customer.at("coc", default: none)),
    (L.customer_vat, customer.at("vat_id", default: none)),
    (L.customer_reference, invoice.at("reference", default: none)),
  ))
  align(right, table(
    columns: mm(lay.meta_columns),
    align: left,
    stroke: none,
    ..meta,
    ..if ids.len() > 0 { (table.cell(colspan: 2, blank(1)),) + ids },
  ))
}
#blank(1)

// ---------------------------------------------------------------- lines

#{
  let head(label, sub) = [*#label* \ #sized(fs.sub, sub)]
  // Word reserves space for the border on every table row
  v(1pt)
  move(dx: lay.lines_offset * 1mm, table(
    columns: mm(lay.lines_columns),
    inset: (x: lay.cell_padding * 1mm, top: 0.75pt, bottom: 0pt),
    align: (left, right, right, right),
    stroke: if opt.table_rules { 0.5pt + rgb(theme.colors.rule) } else { none },
    table.header(
      strong(L.services),
      head(L.quantity, capitalize(if common-unit == "" { "" } else { unit-label(common-unit) })),
      head(L.unit_price, L.per_unit),
      head(L.amount, L.line_total),
    ),
    ..lines
      .map(l => {
        let desc = [#l.description]
        if "details" in l { desc += [\ #sized(fs.small, l.details)] }
        if "period_from" in l and "period_to" in l {
          desc += blank(1)
          desc += sized(fs.sub)[
            #L.period_from #fmt-date(l.period_from, sep: "-") \
            #L.period_to #fmt-date(l.period_to, sep: "-")
          ]
        }
        if show-line-vat { desc += [\ #sized(fs.small, vat-label(l.vat-cat, l.rate))] }
        let q = if common-unit == "" {
          [#qty(l.q) \ #sized(fs.sub, unit-label(l.unit, q: l.q))]
        } else { qty(l.q) }
        (desc, q, money(l.p), money(l.amount))
      })
      .flatten(),
    ..([], [], [], []).map(c => blank(1)),
    strong(L.subtotal),
    if common-unit != "" { qty(sum(lines.map(l => l.q))) } else { [] },
    [],
    money(net),
  ))
}

// ---------------------------------------------------------------- totals

#blank(2)
#{
  let pay = if opt.payment_details {
    (
      (L.vat_id, seller.at("vat_id", default: none)),
      (L.iban, seller.at("iban", default: "").replace(" ", "")),
      (L.bic, seller.at("bic", default: none)),
    ).filter(r => r.at(1) not in (none, "")).map(r => r.at(0) + " " + r.at(1))
  } else { () }
  let totals = ((L.net, money(net)),)
  for r in vat-rows { totals.push((vat-label(r.cat, r.rate), money(r.vat))) }
  totals.push((strong(L.total_due + " " + currency + ":"), strong(money(total))))
  box(width: lay.totals_right_at * 1mm, grid(
    columns: (lay.totals_label_at * 1mm, 1fr, auto),
    ..range(calc.max(pay.len(), totals.len()))
      .map(i => {
        let r = totals.at(i, default: ("", ""))
        (pay.at(i, default: ""), r.at(0), align(right, r.at(1)))
      })
      .flatten(),
  ))
}

// ---------------------------------------------------------------- notes

#blank(1)
#if "notes" in invoice {
  strong(L.extra_info)
  linebreak()
  invoice.notes
  blank(1)
}

#eval(L.payment.replace("{due}", fmt-date(due)), mode: "markup")
#if "terms" in invoice {
  parbreak()
  invoice.terms
}
