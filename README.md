# einvoice-tool

![CI](https://github.com/PetrImam/einvoice-tool/actions/workflows/ci.yml/badge.svg)
**Try it online (nothing is uploaded):** https://petrimam.github.io/einvoice-tool/

Fast, offline validator for European e-invoices, written in Rust.

## Status

Early prototype. Checks required fields, totals, and basic VAT category/rate
consistency, VAT breakdown calculations, and taxable-base reconciliation for
UBL invoices (XRechnung-style). It is **not** a full EN 16931 or XRechnung
validator: national VAT deviations, VAT exemption reason code lists, and the
complete set of profile-specific business rules are not yet implemented.

## Usage

    cargo run -- invoice.xml

Exit code: 0 = OK, 1 = validation errors, 2 = file or XML problem.

## What is checked

- Required fields (invoice number, date, type code, currency, buyer
  reference, seller and buyer names, invoice lines)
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
- Third-party payments in the XRechnung `extension` profile
- Basic VAT category and rate checks for `AE`, `E`, `S`, `Z`, `G`, `O`, `K`, `L` and `M` on invoice lines, document-level allowances/charges, and VAT breakdowns
- VAT breakdown tax calculations using decimal arithmetic and two-decimal rounding
- Reconciliation of VAT taxable bases by category/rate, including document-level allowances and charges

## Roadmap

- [x] Read UBL invoice, check required fields
- [x] Check totals (VAT category checks still to do)
- [ ] Complete VAT code lists, VAT exemption reasons, and national deviations
- [ ] Factur-X / ZUGFeRD (CII format)
- [ ] Polish KSeF FA(3) format
- [ ] WebAssembly build: validate in the browser, no upload

## Development

    cargo test

## License

MIT