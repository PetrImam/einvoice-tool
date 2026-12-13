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

The CLI prints blocking errors and non-blocking warnings separately.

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

## WebAssembly

The library also builds for `wasm32-unknown-unknown`. The repository's browser
demo performs validation in the browser; XML is not uploaded by that demo.
The public text interface is intended for integration by the browser wrapper.
