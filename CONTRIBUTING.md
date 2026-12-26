# Contributing

Thank you for considering a contribution to `einvoice-tool`.

The project is under active development. For substantial changes, open an issue first to discuss the problem and the intended approach. Small, focused fixes can be submitted directly as pull requests.

## Development environment

- Rust stable is recommended.
- The minimum supported Rust version is 1.85.
- Keep changes focused and avoid unrelated formatting or refactoring.

## Before opening a pull request

Run the project's core checks:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
```

Pull requests are also expected to pass the repository's GitHub Actions checks. These include the configured MSRV, KoSIT differential, dependency security, documentation, package, and platform-specific checks where applicable.

## Validation-rule changes

When adding or changing a validation rule, include enough information for the rule to be reviewed and reproduced:

- Rule identifier and authoritative source, including the applicable specification or release.
- XPath or document context, cardinality, document type, and profile or country applicability, as relevant.
- Expected severity and a short explanation of the condition.
- Positive and negative regression tests.
- Coverage for both Invoice and CreditNote when the rule applies to both document types.

Update the relevant audit or scope documentation when implementation coverage changes.

## Test data and licensing

Use synthetic or properly anonymized invoice data. Do not commit real invoices, personal data, tax identifiers, bank details, credentials, or confidential business information.

For third-party fixtures and specifications, record the original source and applicable license. In particular, the KoSIT test fixtures have licensing terms separate from the project's MIT-licensed source; do not assume they can be redistributed under the project license.

Do not commit build output such as the `target/` directory, local secrets, or machine-specific files.

## Pull requests

A pull request should:

- Explain the problem and the proposed change.
- Reference a related issue, if one exists.
- Include tests and documentation appropriate to the change.
- Describe compatibility or behavior changes.
- Pass the required GitHub Actions checks.

Maintainers may request changes or defer contributions that are outside the project's current scope. By submitting a contribution, you agree that it may be distributed under the project's applicable licensing terms; please do not submit material you do not have the right to contribute.
