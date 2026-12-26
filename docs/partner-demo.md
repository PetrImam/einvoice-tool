# Partner demo

This guide provides a short, reproducible command-line demonstration of
`einvoice-tool` using the regression examples maintained in this repository.
It is intended for technical evaluation, not as a compliance certificate.

## What the demo shows

1. A positive UBL Invoice is processed.
2. A derived UBL CreditNote is processed.
3. A controlled negative Invoice example is rejected for a missing buyer
   reference (XRechnung BR-DE-15).

The examples are based on the KoSIT XRechnung test material or are controlled
project-derived mutations. See
[`tests/fixtures/kosit/README.md`](../tests/fixtures/kosit/README.md) for
their provenance and Apache-2.0 attribution. The derived CreditNote is not an
upstream KoSIT CreditNote sample.

## Requirements

- Rust 1.85 or newer.
- A checkout of this repository.
- A terminal opened in the repository root.

The CLI is run from source below so that the demo does not depend on a
pre-built binary or a published crate.

## 1. Positive UBL Invoice

Run:

```sh
cargo run -- tests/fixtures/kosit/01.01a-INVOICE_ubl.xml
```

Expected result: the command completes without blocking validation errors.
The process exit code is `0`. Non-blocking warnings, if any, do not change
that exit code.

## 2. Positive UBL CreditNote

Run:

```sh
cargo run -- tests/fixtures/kosit/derived-credit-note-01.xml
```

Expected result: the derived CreditNote is processed without blocking
validation errors and the process exit code is `0`.

This is a project-derived CreditNote fixture transformed from the positive
KoSIT Invoice fixture. It is included to exercise the CreditNote path; it
must not be described as an official upstream KoSIT CreditNote sample.

## 3. Negative Invoice: missing buyer reference

Run:

```sh
cargo run -- tests/fixtures/kosit/negative/negative-01-missing-buyer-reference.xml
```

Expected result: the validator reports a blocking BR-DE-15 finding for the
missing buyer reference and exits with code `1`. This file is a controlled
project-derived negative mutation, not an upstream KoSIT negative sample.

## Exit-code interpretation

| Exit code | Meaning |
| --- | --- |
| `0` | No blocking validation errors; warnings may be present. |
| `1` | The XML was parsed, but blocking validation errors were found. |
| `2` | File access, input decoding, XML parsing, or command-line usage problem. |

A non-zero exit code in the third scenario is the expected demonstration
result, not a failed demo run.

## Optional Russian CLI output

The CLI uses English output by default. To request Russian CLI framing and
severity labels, add `--lang ru` before the file path:

```sh
cargo run -- --lang ru tests/fixtures/kosit/01.01a-INVOICE_ubl.xml
```

Individual validation-rule messages are supplied by the validation engine
and may retain their original wording; the language option localizes the
CLI's own messages and labels.

## Scope and limitations to explain

- The validator supports UBL Invoice and UBL CreditNote.
- It recognizes selected EN 16931, XRechnung 3.0, and Peppol BIS Billing 3.0
  profiles and implements a documented subset of their rules.
- It is not a complete EN 16931, XRechnung, or Peppol BIS Billing validator.
- It does not certify documents and must not be presented as a guarantee of
  legal or tax compliance.
- A successful result means only that no blocking issue was found by the
  implemented checks for that input. It does not prove that every applicable
  external rule or code list has been checked.

For the exact implemented rules and known gaps, see
[`validation-scope.md`](validation-scope.md).

## Suggested technical discussion

The demo can be used to discuss whether a small Rust validation component
could complement an existing e-invoicing platform through local pre-validation,
ERP integration, batch processing, or an embedded deployment. These are
potential integration scenarios, not features or commercial commitments
already delivered by this repository.
