# einvoice-tool

![CI](https://github.com/PetrImam/einvoice-tool/actions/workflows/ci.yml/badge.svg)
**Try it online (nothing is uploaded):** https://petrimam.github.io/einvoice-tool/

Fast, offline validator for European e-invoices, written in Rust. It currently
supports UBL Invoice and UBL CreditNote document structures.

## Status

Early prototype. Checks required fields, totals, and basic VAT category/rate
consistency, VAT breakdown calculations, and taxable-base reconciliation for
UBL Invoice and UBL CreditNote documents (XRechnung-style). It is **not** a full EN 16931 or XRechnung
validator: national VAT deviations, VAT exemption reason code lists, and the
complete set of profile-specific business rules are not yet implemented.

## Usage

    cargo run -- invoice.xml

Exit code: 0 = valid document (warnings are non-blocking), 1 = validation
errors, 2 = file or XML problem.

### XML input safety limits

For predictable resource use, all validation entry points accept XML documents
up to **10 MiB** and at most **100,000 parsed XML nodes**. DTD declarations are
rejected and external entity resolution is disabled. The Rust API, CLI, and
WebAssembly interface use the same parser restrictions. The CLI reads no more
than one byte beyond the configured size limit before rejecting an oversized
file.

The Rust library keeps the original `validate(&str)` API, which returns only
blocking errors as `Result<Vec<String>, String>`. For structured findings,
use `validate_detailed(&str)`, which returns a `ValidationReport` containing
`ValidationIssue` values with severity (`Error` or `Warning`), an optional
business-rule code, and a message. `ValidationReport::is_valid()` is false
only when at least one error is present. The CLI and WebAssembly text output
show warnings separately; warning-only documents keep exit code 0.

Example library usage:

```rust
use einvoice_tool::{validate, validate_detailed};

let legacy_errors = validate(xml)?;
let report = validate_detailed(xml)?;

if report.is_valid() {
    println!("Accepted with {} warning(s)", report.warning_count());
} else {
    for issue in report.errors() {
        eprintln!("{}: {}", issue.code.as_deref().unwrap_or("validation"), issue.message);
    }
}
# Ok::<(), String>(())
```

The legacy API returns only blocking errors. The detailed API includes both
blocking errors and the currently implemented XRechnung warnings (BR-DE-26
and BR-DEX-02); it does not yet implement every warning rule in the standards.

### Error handling

Both Rust validation functions use `Result` to distinguish malformed XML from
a parsed document's validation findings:

- `Err(String)`: the input cannot be parsed as XML.
- `Ok(Vec<String>)` from `validate`: zero or more blocking findings.
- `Ok(ValidationReport)` from `validate_detailed`: structured blocking
  findings and non-blocking warnings. An unsupported or structurally invalid
  invoice is still a parsed document, so its findings are returned in
  `Ok(report)`, not as a parsing error.

The public report exposes `issues`, `is_valid()`, `error_count()`,
`warning_count()`, `errors()`, and `warnings()`. A rule code is optional:
not every validation finding maps to a single EN 16931 / XRechnung rule ID.

## What is checked

- Required fields (document number, date, document type code, currency, seller
  and buyer names, InvoiceLine or CreditNoteLine); buyer-reference rules are
  profile-specific (XRechnung requires BT-10; Peppol accepts BT-10 or BT-13)
- UBL CreditNote uses its own root namespace, CreditNoteTypeCode and
  CreditNoteLine; shared VAT and monetary-total checks are reused
- CreditNoteTypeCode is checked against the EN 16931 list and the narrower
  Peppol BIS Billing profile subset (381, 396, 81, 83, 532)
- Peppol PEPPOL-EN16931-R008 rejects empty leaf elements (including
  whitespace-only elements) on UBL Invoice and UBL CreditNote; R010/R020 check
  buyer and seller EndpointID presence on both document types
- Peppol PEPPOL-EN16931-R007 rejects unapproved ProfileID business-process
  identifiers on UBL Invoice and UBL CreditNote (Billing 01 and Billing with
  Response are the two recognized process identifiers, plus the two temporary French national process identifiers introduced in November 2026)
- InvoiceTypeCode is checked for exact cardinality and against the Peppol BIS
  Billing 3.0 P0100 code subset (profiles 01 and 02); P0112 uses postal-address
  countries for the DE/DE condition and VAT-country fallbacks (seller VAT, tax
  representative VAT, seller postal country; buyer VAT, buyer postal country)
  for the SK/SK condition (326/389: DE/DE; 384: DE/DE or SK/SK)
- XRechnung Extension rules are restricted to UBL Invoice; CreditNote is
  validated with the supported Standard / EN 16931 profiles
- XRechnung Standard/Extension mandatory fields: seller and buyer city/post code,
  seller contact name/phone/email, payment instructions, and conditional seller
  tax identifier or tax representative (BR-DE-1..9, BR-DE-16)
- XRechnung conditional checks: delivery city/post code when a delivery address
  is supplied, payment-means/payment-group compatibility, and direct-debit
  creditor/account identifiers (BR-DE-10..11, BR-DE-23..25, BR-DE-30..31)
- Totals: sum of lines, amount without tax, tax, amount with tax, amount
  payable (including prepaid amounts and rounding)
- XRechnung Extension: required third-party payment type/amount/description,
  two-decimal amount precision and invoice-currency consistency (BR-DEX-10..14)
- XRechnung Extension: exactly one VAT information group on every SubInvoiceLine
  (BR-DEX-03); BR-DEX-02 remains a warning-level recommendation and is not
  emitted as a hard validation error
- Structured validation results: blocking errors and non-blocking
  warnings have separate severity, optional rule IDs, and independent counts
- XRechnung warnings: BR-DE-26 for corrected invoices without a preceding
  document reference, and BR-DEX-02 for parent/sub-line amount differences
- Third-party payments in the XRechnung `extension` profile
- Basic VAT category and rate checks for `AE`, `E`, `S`, `Z`, `G`, `O`, `K`, `L` and `M` on invoice lines, document-level allowances/charges, and VAT breakdowns
- VAT breakdown tax calculations using decimal arithmetic and two-decimal rounding
- Reconciliation of VAT taxable bases by category/rate, including document-level allowances and charges

## Roadmap

- [x] Read UBL Invoice and CreditNote, check required fields
- [x] Check document totals, VAT categories and VAT breakdown reconciliation (implemented subset)
- [ ] Complete VAT code lists, VAT exemption reasons, and national deviations
- [ ] Factur-X / ZUGFeRD (CII format)
- [ ] Polish KSeF FA(3) format
- [x] WebAssembly browser validation: processing stays in the browser; XML is not uploaded

## Regression fixtures

A focused set of positive UBL business cases from the official KoSIT
XRechnung test suite is kept in `tests/fixtures/kosit`. The fixtures cover
XRechnung Standard, nested Extension SubInvoiceLine groups, direct debit, and
Third Party Payments. Their upstream revision and Apache-2.0 provenance are
recorded in `tests/fixtures/kosit/README.md`.

These regression tests exercise this project's current validation scope; they
do not replace the full KoSIT Validator or establish complete XRechnung
conformance.

## Documentation

- [Implemented validation scope](docs/validation-scope.md): supported document
  types, profiles, rule groups, warnings, security limits, and known gaps.
- [Usage guide](docs/usage.md): CLI exit codes and Rust library examples.
- [Changelog](CHANGELOG.md): project changes and known limitations.
- [Release checklist](docs/release-checklist.md): gates that must pass before 1.0.0.

## Development

    cargo test

## License

The validator source code is licensed under MIT (see [LICENSE](LICENSE)).
The upstream KoSIT regression fixtures retained in the source repository are
redistributed under Apache License 2.0. Their license and provenance are
documented in the source repository; the fixtures are test-only assets and are
not included in the published Cargo package. The published crate contains the
MIT-licensed library and CLI source.