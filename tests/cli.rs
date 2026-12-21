use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(0);

const VALID_INVOICE: &str = include_str!(concat!(env!("OUT_DIR"), "/test.xml"));

fn write_temp_xml(contents: &str) -> PathBuf {
    let id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("einvoice-tool-cli-{}-{id}.xml", std::process::id()));
    fs::write(&path, contents).expect("temporary XML fixture should be written");
    path
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_einvoice-tool"))
        .args(args)
        .output()
        .expect("CLI binary should start")
}

#[test]
fn cli_shows_help_for_long_option() {
    let output = run_cli(&["--help"]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout.contains("Usage:"));
    assert!(stdout.contains("--help"));
    assert!(stdout.contains("<file.xml>"));
}

#[test]
fn cli_supports_russian_output_when_requested() {
    let output = run_cli(&["--lang", "ru", "--help"]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout.contains("Использование:"));
    assert!(stdout.contains("<файл.xml>"));
}

#[test]
fn cli_shows_help_for_short_option() {
    let output = run_cli(&["-h"]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout.contains("Использование:"));
    assert!(stdout.contains("-h, --help"));
}

#[test]
fn cli_returns_two_for_unknown_options() {
    let output = run_cli(&["--unknown"]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(2));
    assert!(stdout.contains("Unknown option: --unknown"));
    assert!(stdout.contains("Использование:"));
}

#[test]
fn cli_returns_zero_for_valid_invoice() {
    let xml = VALID_INVOICE;
    let path = write_temp_xml(xml);
    let output = run_cli(&[path.to_str().unwrap()]);
    let _ = fs::remove_file(path);

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("OK:"));
}

#[test]
fn cli_returns_zero_for_warning_only_document() {
    let xml = VALID_INVOICE.replace(
        "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
        "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
    );
    let path = write_temp_xml(&xml);
    let output = run_cli(&[path.to_str().unwrap()]);
    let _ = fs::remove_file(path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("WARNING: [BR-DE-26]"));
    assert!(stdout.contains("Errors: 0; Warnings: 1"));
}

#[test]
fn cli_returns_one_for_blocking_validation_errors() {
    let xml = VALID_INVOICE.replace(
        "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
        "",
    );
    let path = write_temp_xml(&xml);
    let output = run_cli(&[path.to_str().unwrap()]);
    let _ = fs::remove_file(path);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("ERROR:"));
}

#[test]
fn cli_returns_two_for_malformed_xml() {
    let path = write_temp_xml("<Invoice");
    let output = run_cli(&[path.to_str().unwrap()]);
    let _ = fs::remove_file(path);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Invalid XML:"));
}

#[test]
fn cli_returns_two_for_missing_file() {
    let path = std::env::temp_dir().join(format!(
        "einvoice-tool-cli-missing-{}.xml",
        std::process::id()
    ));
    let _ = fs::remove_file(&path);
    let output = run_cli(&[path.to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Unable to read file"));
}

#[test]
fn cli_rejects_xml_file_over_the_configured_size_limit() {
    let path = std::env::temp_dir().join(format!(
        "einvoice-tool-cli-oversized-{}.xml",
        std::process::id()
    ));
    let mut contents = Vec::with_capacity(einvoice_tool::MAX_XML_SIZE_BYTES + 1);
    contents.extend(std::iter::repeat_n(
        b' ',
        einvoice_tool::MAX_XML_SIZE_BYTES + 1,
    ));
    fs::write(&path, contents).expect("oversized temporary file should be written");

    let output = run_cli(&[path.to_str().unwrap()]);
    let _ = fs::remove_file(path);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("maximum allowed"));
}

#[test]
fn cli_returns_two_for_invalid_utf8_input() {
    let path = std::env::temp_dir().join(format!(
        "einvoice-tool-cli-invalid-utf8-{}.xml",
        std::process::id()
    ));
    fs::write(&path, [0xFF, 0xFE, 0x00]).expect("invalid UTF-8 fixture should be written");

    let output = run_cli(&[path.to_str().unwrap()]);
    let _ = fs::remove_file(path);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Unable to read XML file"));
}

#[test]
fn cli_returns_two_for_extra_input_paths() {
    let path = write_temp_xml(VALID_INVOICE);
    let path_string = path.to_str().unwrap();
    let output = run_cli(&[path_string, path_string]);
    let _ = fs::remove_file(path);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Usage:"));
}

#[test]
fn cli_returns_two_when_no_input_path_is_given() {
    let output = run_cli(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Использование:"));
}
