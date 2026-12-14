use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let output_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());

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
