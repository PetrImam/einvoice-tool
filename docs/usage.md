# Usage

## Requirements

- Rust 1.85 or newer.
- The repository source, or the crate as a dependency once it is published.

The project is currently version 0.1.0 and is not documented here as a
published stable 1.0.0 release.

## Run the command-line validator from the repository

From the repository root:

```sh
cargo run -- path/to/invoice.xml
```

The CLI uses English output by default and prints blocking errors and
non-blocking warnings separately. Russian output is available with
`--lang ru`:

```sh
cargo run -- --lang ru -- path/to/invoice.xml
```

The default English invocation is:

```sh
cargo run -- path/to/invoice.xml
```

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Document has no blocking validation errors. Warnings may be present. |
| 1 | Document was parsed, but blocking validation errors were found. |
| 2 | File access, input decoding, XML parsing, or command-line usage problem. |

The CLI accepts one input path. Its file reader enforces the 10 MiB input cap
without loading an arbitrarily large file into memory.

## Use the Rust library

When using the repository as a local path dependency, add this to the
consumer's `Cargo.toml`:

```toml
[dependencies]
einvoice-tool = { path = "../einvoice-tool" }
```

Example using the detailed API:

```rust
use einvoice_tool::validate_detailed;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let xml = std::fs::read_to_string("invoice.xml")?;
    let report = validate_detailed(&xml)?;

    println!(
        "Valid: {}; errors: {}; warnings: {}",
        report.is_valid(),
        report.error_count(),
        report.warning_count()
    );

    for issue in &report.issues {
        println!(
            "{:?} [{}] {}",
            issue.severity,
            issue.code.as_deref().unwrap_or("no-rule-code"),
            issue.message
        );
    }

    if !report.is_valid() {
        std::process::exit(1);
    }

    Ok(())
}
```

For applications that accept untrusted files, use a bounded reader before
creating a `String`; the library also rejects inputs larger than 10 MiB, but
that parser limit cannot undo memory already allocated by the caller.

### Legacy API

Existing callers can continue using:

```rust
use einvoice_tool::validate;

let errors = validate(xml)?;
```

This API returns only blocking findings. Use `validate_detailed` to access
structured errors and warnings.

### Other public Rust API

The crate also exports profile-detection types and a helper:

- `ProfileKind` identifies the supported profile families: generic EN 16931,
  XRechnung Standard, XRechnung Extension, and Peppol BIS Billing 3.0.
- `ProfileDetection` describes a detected profile or why the supplied
  identifiers do not form a supported pair.
- `detect_profile(customization_id, profile_id)` evaluates already-extracted
  BT-24 (CustomizationID) and BT-23 (ProfileID) values. It trims surrounding
  whitespace. Both values must be present and non-empty. For generic EN 16931
  and XRechnung, any non-empty ProfileID is accepted; Peppol Billing requires
  one of the process identifiers supported by this crate.
- `MAX_XML_SIZE_BYTES` exposes the parser's 10 MiB input limit in bytes.
  The parser also limits the XML document to 100,000 nodes, rejects DTDs, and
  disables external entity resolution.

Example:

```rust
use einvoice_tool::{detect_profile, ProfileDetection, ProfileKind};

let profile = detect_profile(
    Some("urn:cen.eu:en16931:2017"),
    Some("urn:fdc:peppol.eu:2017:poacc:billing:01:1.0"),
);

assert_eq!(profile, ProfileDetection::Detected(ProfileKind::En16931));
```

The `DuplicateCustomizationId` and `DuplicateProfileId` variants are used
when the validator inspects an XML document and finds repeated BT-24 or BT-23
elements. The standalone `detect_profile` helper receives one optional value
for each identifier and therefore does not produce those duplicate variants.

For structured findings, `ValidationReport` exposes `issues`,
`is_valid()`, `error_count()`, `warning_count()`, `errors()`, and
`warnings()`. Each `ValidationIssue` has public `severity`, `code`, and
`message` fields. `ValidationSeverity::Error` is blocking;
`ValidationSeverity::Warning` is non-blocking. A missing rule code is
represented by `None`.

## WebAssembly

The library also builds for `wasm32-unknown-unknown`. The repository's browser
demo performs validation in the browser; XML is not uploaded by that demo.
The exported WebAssembly function is `validate_js(&str) -> String`. It
uses the same detailed validation path as `validate_detailed` and returns a
human-readable text summary with blocking errors and warnings separated.
Malformed XML and input-limit failures are rendered as an error string.
The output is intended for display; applications that need structured data
should use the Rust `validate_detailed` API.
