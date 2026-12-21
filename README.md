# einvoice-tool

![CI](https://github.com/PetrImam/einvoice-tool/actions/workflows/ci.yml/badge.svg)

**Try it online (XML is processed in your browser and is not uploaded):**
https://petrimam.github.io/einvoice-tool/

An offline Rust validator for European electronic invoices using UBL 2.x
Invoice and CreditNote documents. The validator recognizes selected EN 16931,
XRechnung 3.0, and Peppol BIS Billing 3.0 profiles and applies the subset of
general, profile-specific, and national business rules described below.

## Project status

The crate is currently version **0.1.0** and is under active development. It
implements a substantial but deliberately limited subset of the applicable
rules. It is **not** a complete EN 16931, XRechnung, or Peppol BIS Billing
validator, does not certify documents, and must not be used as the sole basis
for a legal or tax-compliance decision.

Rule coverage and known gaps are documented in
[Implemented validation scope](docs/validation-scope.md). In particular,
recognizing a profile does not mean that every rule in that profile or every
national CIUS is implemented.

## Supported document types and profiles

| Document / profile | Support |
| --- | --- |
| UBL Invoice | Yes |
| UBL CreditNote | Yes |
| Generic EN 16931 UBL | Selected checks |
| XRechnung 3.0 Standard | Selected checks |
| XRechnung 3.0 Extension | Selected checks for UBL Invoice only |
| Peppol BIS Billing 3.0 | Selected general and national checks |
| Factur-X / ZUGFeRD (CII) | Not supported |
| Polish KSeF FA(3) | Not supported |

Profile detection reads both BT-24 (CustomizationID) and BT-23
(ProfileID). Surrounding whitespace is trimmed. The CustomizationID is matched
against the supported syntax/profile identifiers; for generic EN 16931 and
XRechnung profiles, a non-empty ProfileID is required but its value is not
restricted to a fixed allowlist. Peppol Billing additionally checks ProfileID
against its approved process identifiers: Billing 01, Billing with Response,
and the two temporary French regulated and non-regulated identifiers listed
in the November 2026 rule release. Missing, duplicate, unsupported, and
mismatched identifiers are distinguished.

## What is checked

The implemented rule set includes the following areas. This is a summary, not
an exhaustive rule inventory.

- **UBL structure and required data:** document identifiers, dates, currency,
  seller and buyer information, line structures, document roots, and
  namespaces for Invoice and CreditNote.
- **Monetary calculations:** line extensions, document-level allowances and
  charges, tax-exclusive and tax-inclusive totals, prepaid amounts, rounding,
  payable amounts, currency attributes, and duplicate monetary elements.
  Monetary calculations use decimal/integer arithmetic with checked
  operations rather than binary floating point.
- **VAT:** selected category and rate consistency checks, VAT breakdown
  calculations, taxable-base reconciliation, tax-scheme checks, and selected
  exemption-reason code and category mappings.
- **XRechnung:** selected Standard and Extension mandatory and conditional
  requirements, including German seller/buyer data, payment instructions,
  delivery data, payment-means compatibility, direct-debit identifiers, and
  Extension third-party payment and SubInvoiceLine checks.
- **Peppol BIS Billing:** selected general rules for document references,
  periods, payment mandates, notes, allowance/charge and price calculations,
  currency and tax totals, endpoint identifiers, empty elements, VAT data,
  and document type codes.
- **PEPPOL-COMMON identifier rules:** selected GLN, organization-number,
  enterprise-number, VAT-number, and other scheme-specific format/check-digit
  validations. Implemented rules retain their published blocking or
  warning-only severity; retired R048 is not treated as an active rule.
- **National Peppol rules:** selected UBL rules for Germany, Denmark, Greece,
  Iceland, Italy, the Netherlands, Norway, Slovakia, and Sweden, plus selected
  Belgian and Luxembourg VAT checks. Country conditions, document scope, and
  warning/error severity are rule-specific.

The exact implemented rule identifiers, contexts, severities, and known
limitations are maintained in
[docs/validation-scope.md](docs/validation-scope.md) and the PEPPOL audit
documents. Do not infer support for an unlisted rule from a similar general
check.

## Usage

### Command line

With Rust 1.85 or newer installed, run the validator from the repository root:

```sh
cargo run -- path/to/invoice.xml
```

The CLI uses English output by default; Russian output is available with
`--lang ru`. Blocking errors and non-blocking warnings are printed separately.

| Exit code | Meaning |
| --- | --- |
| 0 | No blocking validation errors; warnings may be present |
| 1 | The XML was parsed, but blocking validation errors were found |
| 2 | File access, input decoding, XML parsing, or command-line usage problem |

### Rust library

The legacy `validate(&str)` API remains available and returns blocking
findings as `Result<Vec<String>, String>`. It includes fatal PEPPOL-COMMON
findings but does not return warnings.

For structured errors and warnings, use `validate_detailed(&str)`:

```rust
use einvoice_tool::validate_detailed;

fn main() -> Result<(), String> {
    let xml = std::fs::read_to_string("invoice.xml")
        .map_err(|error| error.to_string())?;
    let report = validate_detailed(&xml)?;

    if report.is_valid() {
        println!(
            "Accepted with {} warning(s)",
            report.warning_count()
        );
    } else {
        for issue in report.errors() {
            eprintln!(
                "{}: {}",
                issue.code.as_deref().unwrap_or("validation"),
                issue.message
            );
        }
    }

    Ok(())
}
```

`ValidationReport` exposes the full `issues` list, `is_valid()`,
`error_count()`, `warning_count()`, `errors()`, and `warnings()`.
Each `ValidationIssue` contains a severity, an optional rule code, and a
human-readable message. `is_valid()` is false only when at least one blocking
error is present. Warning-only documents remain valid.

The crate also exports `detect_profile()` and its `ProfileDetection` / `ProfileKind`
types for checking BT-24 and BT-23 values, plus `MAX_XML_SIZE_BYTES` for the
10 MiB parser input limit. The `validate_js()` function is the WebAssembly text
interface. See the [usage guide](docs/usage.md) for these APIs and their exact
semantics.

Both APIs return `Err(String)` for XML parsing or input-limit failures.
Validation findings for a parsed document are returned in `Ok(...)`, even
when the document contains blocking errors.

See the [usage guide](docs/usage.md) for complete CLI and library examples.

## XML input safety

All validation entry points enforce the same parser restrictions:

- Maximum input size: **10 MiB**.
- Maximum parsed XML nodes: **100,000**.
- DTD declarations are rejected.
- External entity resolution is disabled.

The CLI reads no more than one byte beyond the configured size limit before
rejecting an oversized file. Applications that read untrusted files should
also use a bounded reader before constructing a Rust `String`, because the
library cannot undo memory already allocated by its caller.

## WebAssembly

The library supports the `wasm32-unknown-unknown` target. The browser demo
performs validation locally in the browser; its XML input is not uploaded.
The WebAssembly text interface reports blocking errors and warnings separately.

## Regression tests and external validation

A focused set of positive and negative UBL business cases from the official
KoSIT XRechnung test suite is kept in `tests/fixtures/kosit`. The fixtures
cover XRechnung Standard, nested Extension SubInvoiceLine groups, direct debit,
and third-party payments. Their upstream revision and Apache-2.0 provenance
are recorded in `tests/fixtures/kosit/README.md`.

GitHub Actions also runs differential checks against the pinned official
KoSIT Validator and XRechnung configuration. These checks are a regression
gate for the project's selected fixtures; they do not establish complete
XRechnung or Peppol conformance.

## Documentation

- [Implemented validation scope](docs/validation-scope.md) — supported
  documents and profiles, implemented rule groups, warnings, security limits,
  and known gaps.
- [Usage guide](docs/usage.md) — CLI exit codes and Rust library examples.
- [Partner demo](docs/partner-demo.md) — reproducible Invoice, CreditNote, and negative CLI scenarios.
- [PEPPOL-COMMON rule audit](docs/peppol-common-rules-audit.md) — common-rule
  implementation inventory and severity notes.
- [National rule audit](docs/peppol-national-rules-audit.md) — selected
  country-specific rule inventory.
- [Changelog](CHANGELOG.md) — project changes and known limitations.
- [Release checklist](docs/release-checklist.md) — gates required before
  version 1.0.0.

## Development

Run the test suite and formatting check from the repository root:

```sh
cargo fmt --all -- --check
cargo test --locked
```

The CI pipeline additionally runs Clippy, rustdoc with warnings denied,
an optimized release-CLI build and positive/negative smoke tests, package
verification (archive-content and license-boundary checks, unpacked-crate
tests, and a downstream public-API smoke test), the WebAssembly target check,
the minimum supported Rust version check, KoSIT differential validation, and
the RustSec dependency audit.

## License

The validator source code is licensed under MIT (see [LICENSE](LICENSE)).
The upstream KoSIT regression fixtures retained in the source repository are
redistributed under Apache License 2.0. Their license and provenance are
documented in the fixture directory. These test-only fixtures are not included
in the published Cargo package; the published crate contains the MIT-licensed
library and CLI source.
