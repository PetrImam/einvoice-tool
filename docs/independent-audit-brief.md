# Independent technical audit brief

## Purpose

This brief is intended to help an independent Rust/XML security and e-invoicing reviewer assess `einvoice-tool` efficiently. It is an audit handoff document, not an audit report, certification, or claim that the project is ready for production use.

Review the exact source revision identified below. If the branch changes, record the new commit and repeat the relevant checks.

## Review baseline

- Repository: https://github.com/PetrImam/einvoice-tool
- Branch: `feature/peppol-country-type-rules`
- Baseline commit: `f51eb3613555cefdad0a1389a2b40925e8e9042f`
- Crate: `einvoice-tool 0.1.0`
- Edition / MSRV: Rust 2024 edition / Rust 1.85
- License metadata: MIT for the crate source
- Current status: development version; pull request #4 is Draft and unmerged
- No crates.io publication, release tag, or stable 1.0.0 release is claimed.

## Product scope to review

The implementation accepts UBL 2.x `Invoice` and `CreditNote` documents. It recognizes selected generic EN 16931 UBL, XRechnung 3.0 Standard/Extension, and Peppol BIS Billing 3.0 profile identifiers and applies only the implemented rules documented in [validation-scope.md](validation-scope.md).

The XRechnung Extension rule subset applies to UBL Invoice only. Factur-X / ZUGFeRD CII and Polish KSeF FA(3) are not supported.

The validator is not a complete EN 16931, XRechnung, Peppol, or national CIUS implementation. Profile recognition is not proof of full rule coverage. It is not a certification tool and must not be represented as a legal or tax-compliance guarantee.

Before testing, the reviewer should read:
- [validation-scope.md](validation-scope.md) for rule identifiers, document/profile contexts, severities, and known gaps;
- [usage.md](usage.md) for public interfaces and their semantics;
- [SECURITY.md](../SECURITY.md) for vulnerability reporting and disclosure expectations;
- [KoSIT fixture provenance](../tests/fixtures/kosit/README.md) for the origin and limits of the differential corpus.

## High-level implementation map

- `src/lib.rs`: XML parsing, UBL traversal, monetary arithmetic, validation rules, structured findings, and public validation APIs.
- `src/profile.rs`: profile identifier recognition and profile classification.
- `src/main.rs`: command-line argument handling, bounded file reading, validation invocation, output, and process exit codes.
- `build.rs`: build-time fixture detection and normalization for source-checkout regression tests; published Cargo packages intentionally omit source-only test fixtures.
- `web/`: browser demonstration using the WebAssembly build; the demo is intended to validate locally in the browser.
- `.github/workflows/`: CI, MSRV, KoSIT differential validation, dependency audit, and Pages workflows.
- `tests/`: unit, CLI, public API, and fixture-backed regression coverage.

Public interfaces include `validate`, `validate_detailed`, `detect_profile`, `ValidationReport`, `ValidationIssue`, `ValidationSeverity`, and `MAX_XML_SIZE_BYTES`. The WebAssembly text entry point is `validate_js`.

## Existing controls and evidence to verify

The implementation and project documentation describe these controls. The independent reviewer should verify them in code and test behavior rather than relying on this summary:

- XML input limit: 10 MiB.
- Parsed XML node limit: 100,000.
- DTD parsing disabled.
- External entity resolver absent/disabled.
- CLI reads at most one byte beyond the configured input limit.
- Monetary calculations use checked integer-cent arithmetic rather than binary floating point for the documented monetary paths.
- Validation findings distinguish blocking errors from non-blocking warnings.
- Cargo package contents intentionally exclude test fixtures, the web demo, CI files, and the separately licensed KoSIT fixture corpus.
- GitHub Actions pin third-party actions to full commit SHAs and run formatting, tests, Clippy, release CLI smoke tests, rustdoc, package-boundary checks, unpacked-package tests, downstream API smoke tests, WASM compilation, MSRV checks, KoSIT differential validation, and RustSec audit.

At the baseline revision, the maintainer's local Windows run reported 554 passing tests (535 library, 12 CLI, 7 public API), a successful optimized release build, and successful `cargo package --locked` verification. The PDB filename-collision warning between the Windows CLI and library targets was non-fatal. GitHub Actions reported success for Main CI, KoSIT differential validation, and dependency security audit on the baseline commit. These are maintainer-run checks, not independent findings.

## Requested independent review

Please assess and report at least the following:

### 1. XML parser and resource-exhaustion safety
- Confirm all public validation entry points apply the same parser restrictions.
- Test malformed XML, oversized input, node-limit boundaries, DTD declarations, internal entities, external entities, deeply nested structures, and adversarially large text/attribute values.
- Assess CPU and memory behavior within and around configured limits.
- Check whether callers can accidentally incur unbounded allocation before invoking the library and whether the API documentation explains that boundary accurately.

### 2. Monetary arithmetic and data handling
- Review decimal lexical parsing, sign handling, overflow/underflow boundaries, rounding, quantity × price / base quantity, allowances, charges, VAT, prepaid amounts, and payable totals.
- Check for panic paths, unchecked arithmetic, inconsistent treatment of malformed or repeated values, and incorrect acceptance/rejection at tolerance boundaries.
- Verify that no monetary calculation silently falls back to floating-point arithmetic.

### 3. Profile detection and rule applicability
- Independently verify BT-24 / BT-23 handling, duplicate/missing identifiers, unsupported combinations, whitespace handling, and profile-specific allowlists.
- For sampled rules, compare exact official source XPath/context, document type, country condition, cardinality, normalization, severity, and implementation behavior.
- Pay particular attention to rules intentionally scoped differently between Invoice and CreditNote, and between Peppol and XRechnung.
- Identify false positives, false negatives, and undocumented rule gaps. Do not infer complete conformance from passing selected fixtures.

### 4. Public API, CLI, and WebAssembly
- Check API stability implications of public structs/enums and the legacy versus detailed API behavior.
- Verify error/warning semantics and CLI exit codes 0, 1, and 2.
- Test invalid UTF-8, unreadable files, unknown options, multiple arguments, and input-limit boundaries.
- Review WASM behavior for malformed/oversized input and confirm the browser demo does not transmit invoice XML.

### 5. Packaging, dependencies, and supply-chain controls
- Rebuild the crate archive and inspect every included file and license notice.
- Confirm source-only and Apache-2.0 KoSIT fixtures are not accidentally included in the MIT Cargo package.
- Review dependency advisories, feature usage, lockfile consistency, workflow permissions, action pinning, and release artifact provenance.
- Treat Cargo license metadata as an index, not as a substitute for inspecting applicable license texts and notices.

### 6. Documentation and product claims
- Compare README, usage guide, validation scope, changelog, SECURITY.md, and actual behavior.
- Flag any wording that could imply complete standard coverage, certification, guaranteed legal compliance, or security support that has not been established.
- Confirm known limitations and unsupported formats are visible to downstream users.

## Reproduction commands

Run from the repository root with a current stable Rust toolchain, and separately with Rust 1.85:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo build --release --locked --bin einvoice-tool
cargo package --locked
cargo check --lib --target wasm32-unknown-unknown --locked
cargo audit --file Cargo.lock
```

Also run the GitHub Actions workflows and inspect the KoSIT differential reports. Record toolchain versions, operating system, commit SHA, exact commands, exit codes, and any skipped checks. Do not use real customer invoices; use synthetic or sanitized XML only.

## Expected audit deliverable

Please provide a written report containing:
- reviewer identity/organization and review date;
- exact commit SHA and environment;
- scope and exclusions;
- methods, tools, and test corpus used;
- findings ranked by severity, with file/line references and reproducible cases;
- explicit statement of whether the review was security-focused, functional, standards-conformance-focused, or a combination;
- remediation recommendations and retest results;
- residual risks and areas not reviewed.

A statement that no issues were found must be limited to the exact scope and methods actually used. This review does not itself constitute Peppol, XRechnung, EN 16931, or other certification.

## Data handling and disclosure

Use synthetic or sanitized XML. Do not send real invoices, names, tax identifiers, bank details, credentials, or confidential business data to the reviewer unless a separate lawful and secure process has been agreed.

Please disclose suspected vulnerabilities privately in accordance with [SECURITY.md](../SECURITY.md). Do not publish exploit details before coordinating remediation.

## Status

- [ ] Independent reviewer selected.
- [ ] Review scope and confidentiality terms agreed.
- [ ] Independent review completed.
- [ ] Findings triaged and remediated where appropriate.
- [ ] Retest completed and report approved.

No independent audit has been completed as of this document's baseline.