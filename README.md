# invoice-generator

Open source factuurgenerator: factuurdata in TOML, opmaak in een [Typst](https://typst.app)-template, output als PDF.
Een Rust CLI is in ontwikkeling.

## Snel proberen

Vereist: de [Typst CLI](https://github.com/typst/typst).

- macOS: `brew install typst`
- Windows: `winget install --id Typst.Typst`
- Linux / overig: zie de [installatie-instructies](https://github.com/typst/typst#installation)

De standaardtheme gebruikt Verdana (standaard aanwezig op Windows en macOS). Ontbreekt het lettertype, dan valt Typst
terug op een ingebouwd lettertype. Paden mogen `/` of `\` gebruiken.

```sh
typst compile --root . \
  --input seller=examples/seller.toml \
  --input invoice=examples/invoice.toml \
  templates/classic/invoice.typ out/voorbeeld.pdf
```

Optioneel een eigen theme: `--input theme=pad/naar/theme.toml`. Daarin hoeven alleen de waarden te staan die afwijken van
`templates/classic/theme.toml`.

## Structuur

| Pad | Inhoud |
|---|---|
| `templates/classic/invoice.typ` | layout |
| `templates/classic/theme.toml` | stijl: kleuren, lettertype, marges, opties |
| `templates/classic/locale/` | teksten en getal-/datumnotatie per taal |
| `examples/` | voorbeelddata met fictieve gegevens |
| `private/` | eigen gegevens en facturen, staat in `.gitignore` |

## Licentie

Gelicenseerd onder een van beide, naar keuze:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) of <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT-licentie ([LICENSE-MIT](LICENSE-MIT) of <http://opensource.org/licenses/MIT>)

### Bijdragen

Tenzij je expliciet anders aangeeft, wordt elke bijdrage die je bewust indient voor opname in dit project, zoals
gedefinieerd in de Apache-2.0-licentie, dubbel gelicenseerd zoals hierboven, zonder aanvullende voorwaarden.
