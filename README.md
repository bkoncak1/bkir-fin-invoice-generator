# invoice-generator

Open source invoice generator: invoice data in TOML, layout in a [Typst](https://typst.app) template, output as PDF.
A Rust CLI is in development.

## Quick start

Requires the [Typst CLI](https://github.com/typst/typst).

- macOS: `brew install typst`
- Windows: `winget install --id Typst.Typst`
- Linux / other: see the [installation instructions](https://github.com/typst/typst#installation)

The default theme uses Verdana (installed by default on Windows and macOS). If the font is missing, Typst falls back
to a built-in font. Paths may use `/` or `\`.

```sh
typst compile --root . \
  --input seller=examples/seller.toml \
  --input invoice=examples/invoice.toml \
  templates/classic/invoice.typ out/example.pdf
```

Optionally pass your own theme: `--input theme=path/to/theme.toml`. It only needs the values that differ from
`templates/classic/theme.toml`.

## Structure

| Path | Contents |
|---|---|
| `templates/classic/invoice.typ` | layout |
| `templates/classic/theme.toml` | style: colors, font, margins, options |
| `templates/classic/locale/` | labels and number/date notation per language |
| `examples/` | example data with fictitious details |
| `private/` | your own details and invoices, listed in `.gitignore` |

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you,
as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
