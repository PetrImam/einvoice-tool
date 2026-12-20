# Security Policy

## Project status

`einvoice-tool` is under active development. No stable release is currently designated as security-supported. Development versions may change without notice.

## Reporting a vulnerability

Please do not report security vulnerabilities in public GitHub Issues, Discussions, pull requests, or other public channels.

If the repository's **Report a vulnerability** option is available on the Security / Advisories page, use it to submit a private report. This option depends on GitHub Private Vulnerability Reporting being enabled for the repository.

If private reporting is unavailable, contact the maintainer through [the maintainer's GitHub profile](https://github.com/PetrImam) to arrange a private disclosure channel before sharing technical details. Do not post exploit details publicly.

Please include, where possible:

- The affected version or commit and the component involved (CLI, Rust library, or WebAssembly).
- The environment and relevant dependency versions.
- The potential impact and conditions required to reproduce the issue.
- A minimal reproduction using synthetic, sanitized XML.

Never include real invoices, personal data, tax identifiers, bank details, credentials, or other confidential business information in a report or test fixture.

## Scope

Security reports may concern XML parsing, DTD and entity handling, resource limits, input handling, the Rust API, command-line interface, WebAssembly interface, or project dependencies.

Incomplete validation-rule coverage, profile differences, or a disagreement about business-rule interpretation are not by themselves security vulnerabilities. The validator is not a certified legal or tax compliance system; see [the validation scope](docs/validation-scope.md).

## Response and disclosure

No fixed response-time or security-support SLA is currently offered. The maintainer will review reports and coordinate investigation and remediation as reasonably possible.

Please allow reasonable time for investigation and a fix before public disclosure. Coordinated disclosure helps protect users while a vulnerability is being addressed.
