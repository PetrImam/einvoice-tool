# einvoice-tool

Fast, offline validator for European e-invoices, written in Rust.

## Status

Early prototype. Currently checks required fields of UBL invoices
(XRechnung-style). Not a full standard validator yet.

## Usage

    cargo run -- invoice.xml

Exit code: 0 = OK, 1 = validation errors, 2 = file or XML problem.

## Roadmap

- [x] Read UBL invoice, check required fields
- [x] Check totals (VAT category checks still to do)
- [ ] Factur-X / ZUGFeRD (PDF with embedded XML)
- [ ] Polish KSeF FA(3) format
- [ ] WebAssembly build: validate in the browser, no upload

## License

MIT