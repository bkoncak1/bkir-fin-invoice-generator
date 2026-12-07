// Classic invoice template.
//
// Gebruik (paden relatief aan --root):
//   typst compile --root . \
//     --input seller=examples/seller.toml \
//     --input invoice=examples/invoice.toml \
//     [--input theme=pad/naar/theme.toml] \
//     templates/classic/invoice.typ out/factuur.pdf
//
// Data (seller/invoice), stijl (theme) en teksten (locale) zijn gescheiden,
// zodat een configurator alleen TOML hoeft aan te passen, niet deze template.
//
// De layout volgt een Word-document: regels zonder alinea-afstand, een vaste
// regelhoogte en lege regels als witruimte. `blank(n)` is n lege regels.

// ---------------------------------------------------------------- inputs

#let input-path(key) = {
  assert(key in sys.inputs, message: "ontbrekende input: --input " + key + "=<pad>")
  // Windows: backslashes en "./" accepteren; Typst-paden gebruiken altijd "/"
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

#let seller = toml(input-path("seller"))
#let invoice = toml(input-path("invoice"))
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

// Getal met vast aantal decimalen, Nederlandse notatie: 2.520,00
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
// Aantallen: geen decimalen als het een heel getal is
#let qty(v) = {
  let v = dec(v)
  if v == calc.round(v) { num(v, digits: 0) } else { num(v, digits: 2) }
}
#let fmt-date(d, sep: " ") = (str(d.day()), L.months.at(d.month() - 1), str(d.year())).join(sep)
#let capitalize(s) = if s == "" { s } else { upper(s.first()) + s.slice(s.first().len()) }

#let sized(size, body) = text(size: size * 1pt, body)
// n lege regels in de gegeven lettergrootte (Word: lege alinea)
#let blank(n, size: fs.size) = v(n * size * fs.line_height * 1pt)

// ---------------------------------------------------------------- calculations

#let currency = invoice.at("currency", default: "EUR")
#let default-vat = invoice.at("vat_rate", default: 21)
#let customer = invoice.customer

#let lines = invoice.lines.map(l => {
  let q = dec(l.quantity)
  let p = dec(l.unit_price)
  (..l, q: q, p: p, amount: calc.round(q * p, digits: 2), vat: dec(l.at("vat_rate", default: default-vat)))
})
#let sum(xs) = xs.fold(decimal("0"), (a, b) => a + b)
#let net = sum(lines.map(l => l.amount))
#let vat-rows = lines.map(l => l.vat).dedup().sorted().rev().map(r => {
  let base = sum(lines.filter(l => l.vat == r).map(l => l.amount))
  (rate: r, base: base, vat: calc.round(base * r / decimal("100"), digits: 2))
})
#let total = net + sum(vat-rows.map(r => r.vat))

#let units = lines.map(l => l.at("unit", default: "")).dedup()
#let common-unit = if units.len() == 1 { units.first() } else { "" }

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
      (L.footer_kvk, seller.at("kvk", default: none)),
      (L.footer_vat, seller.at("vat_id", default: none)),
      (L.footer_iban, seller.at("iban", default: none)),
      (L.footer_bic, seller.at("bic", default: none)),
    ).filter(r => r.at(1) != none)
    let contact = (
      seller.address.join(", "),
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

#set document(title: L.title + " " + invoice.number, author: seller.name)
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
// Word-achtige regels: geen extra afstand tussen regels en alinea's
#set text(
  font: fs.family,
  size: fs.size * 1pt,
  lang: theme.lang,
  fill: rgb(theme.colors.text),
  // vaste regelhoogte, onafhankelijk van de font-metrics: zoals Word
  top-edge: (fs.line_height - 0.21) * 1em,
  bottom-edge: -0.21em,
)
#set par(leading: 0pt, spacing: 0pt)
#set table(inset: (x: lay.cell_padding * 1mm, y: 0pt))

// ---------------------------------------------------------------- sender (rechts)

#{
  let logo = seller.at("logo", default: "").replace("\\", "/").trim("./", at: start)
  let has-logo = opt.logo and logo != ""
  if has-logo {
    align(right, image(if logo.starts-with("/") { logo } else { "/" + logo }, width: theme.logo.width * 1mm))
  } else {
    align(right, sized(fs.title, text(weight: "bold", fill: rgb(theme.colors.accent), seller.name)))
  }
  blank(1)
  // Adresblok tegen de rechtermarge, tekst links uitgelijnd
  let rows = if has-logo { (seller.name,) } else { () }
  align(right, box(align(left, (rows + seller.address).join(linebreak()))))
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
  rows += customer.at("address", default: ())
  if "phone" in customer { rows.push([#L.phone #customer.phone]) }
  rows.join(linebreak())
}
#blank(1)

// ---------------------------------------------------------------- factuurgegevens (rechts)

#{
  let present(rows) = rows.filter(r => r.at(1) != none).map(r => (r.at(0), [#r.at(1)])).flatten()
  let meta = present((
    (L.invoice_date, fmt-date(invoice.date)),
    (L.invoice_number, invoice.number),
    (L.installment, invoice.at("installment", default: none)),
    (L.due_date, fmt-date(due)),
  ))
  let ids = present((
    (L.customer_kvk, customer.at("kvk", default: none)),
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

// ---------------------------------------------------------------- diensten

#{
  let head(label, sub) = [*#label* \ #sized(fs.sub, sub)]
  // Word reserveert per tabelrij ruimte voor de randlijn
  v(1pt)
  move(dx: lay.lines_offset * 1mm, table(
    columns: mm(lay.lines_columns),
    inset: (x: lay.cell_padding * 1mm, top: 0.75pt, bottom: 0pt),
    align: (left, right, right, right),
    stroke: if opt.table_rules { 0.5pt + rgb(theme.colors.rule) } else { none },
    table.header(
      strong(L.services),
      head(L.quantity, capitalize(common-unit)),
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
        (desc, qty(l.q), money(l.p), money(l.amount))
      })
      .flatten(),
    ..([], [], [], []).map(c => blank(1)),
    strong(L.subtotal),
    if common-unit != "" { qty(sum(lines.map(l => l.q))) } else { [] },
    [],
    money(net),
  ))
}

// ---------------------------------------------------------------- totalen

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
  for r in vat-rows { totals.push((num(r.rate) + "% " + L.vat, money(r.vat))) }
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

// ---------------------------------------------------------------- notities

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
