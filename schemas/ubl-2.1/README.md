# UBL 2.1 XML schemas (XSD)

The runtime schemas (`xsdrt`, without inline documentation) for the UBL 2.1 **Invoice** and
**CreditNote** documents, plus the common modules they import. Used to validate the generated
e-invoice XML.

| | |
|---|---|
| Standard | OASIS Universal Business Language (UBL) 2.1, OASIS Standard, 4 November 2013 |
| Source | <https://docs.oasis-open.org/ubl/os-UBL-2.1/UBL-2.1.zip> |
| SHA-256 of the zip | `60b80d76394a8a2add90723ecb8e0e2e9d826775de9749df37a72d60703f86ed` |
| Extracted | `xsdrt/common/*.xsd`, `xsdrt/maindoc/UBL-Invoice-2.1.xsd`, `xsdrt/maindoc/UBL-CreditNote-2.1.xsd` |
| Changes | none; files are byte-identical to the release |
| Copyright | Copyright (c) OASIS Open 2013. All Rights Reserved. See the header of each file and the [OASIS IPR Policy](https://www.oasis-open.org/policies-guidelines/ipr/). |

These files are not covered by this project's MIT/Apache-2.0 license.

## Validate

```sh
xmllint --nonet --noout --schema schemas/ubl-2.1/maindoc/UBL-Invoice-2.1.xsd examples/expected/vb-26.001.1.xml
```

`xmllint` ships with macOS and most Linux distributions; on Windows use WSL, or install libxml2
via MSYS2.

The XSD checks the structure only. The business rules of EN 16931 and Peppol BIS 3.0 (amounts,
mandatory fields, code lists) are checked with the official schematron rules; see
[`docs/e-invoice.md`](../../docs/e-invoice.md#validation).
