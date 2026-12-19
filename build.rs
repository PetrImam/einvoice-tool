use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(test_fixtures_available)");

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let output_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // The published crate intentionally omits the Apache-2.0 KoSIT fixtures.
    // Compile the source-only regression suite only when its complete fixture
    // set is present (as it is in the repository checkout).
    const REQUIRED_TEST_FIXTURES: [&str; 9] = [
        "test.xml",
        "tests/fixtures/kosit/derived-credit-note-01.xml",
        "tests/fixtures/kosit/01.01a-INVOICE_ubl.xml",
        "tests/fixtures/kosit/04.01a-INVOICE_ubl.xml",
        "tests/fixtures/kosit/04.02a-INVOICE_ubl.xml",
        "tests/fixtures/kosit/05.01a-INVOICE_ubl.xml",
        "tests/fixtures/kosit/negative/negative-01-missing-buyer-reference.xml",
        "tests/fixtures/kosit/negative/negative-02-missing-payment-means.xml",
        "tests/fixtures/kosit/negative/negative-03-missing-seller-contact.xml",
    ];
    for fixture in REQUIRED_TEST_FIXTURES {
        println!("cargo:rerun-if-changed={fixture}");
    }
    if REQUIRED_TEST_FIXTURES
        .iter()
        .all(|fixture| manifest_dir.join(fixture).is_file())
    {
        println!("cargo:rustc-cfg=test_fixtures_available");
    }

    for (source, output) in [
        ("test.xml", "test.xml"),
        (
            "tests/fixtures/kosit/derived-credit-note-01.xml",
            "derived-credit-note-01.xml",
        ),
    ] {
        println!("cargo:rerun-if-changed={source}");
        let fixture_path = manifest_dir.join(source);
        let contents = match fs::read_to_string(&fixture_path) {
            Ok(contents) => contents,
            // Published packages omit these source-only regression fixtures.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => panic!(
                "failed to read test fixture '{}': {error}",
                fixture_path.display()
            ),
        };
        fs::write(output_dir.join(output), contents.replace("\r\n", "\n"))
            .expect("normalized test fixture should be written to OUT_DIR");
    }
}
