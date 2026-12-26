use einvoice_tool::{MAX_XML_SIZE_BYTES, validate_detailed};
use std::env;
use std::fs::File;
use std::io::Read;
use std::process;

fn print_usage() {
    println!("Usage: einvoice-tool [--help | -h] <file.xml>");
}

fn print_help() {
    print_usage();
    println!();
    println!("Validates a UBL electronic invoice XML document.");
    println!();
    println!("Arguments:");
    println!("  <file.xml>  XML file to validate");
    println!();
    println!("Options:");
    println!("  -h, --help  show this help");
    println!();
    println!("Exit codes:");
    println!("  0  document has no blocking validation errors (warnings are allowed)");
    println!("  1  blocking validation errors were found");
    println!("  2  argument, file access, input decoding, or XML parsing error");
}

fn main() {
    let mut args = env::args().skip(1);

    let path = match args.next() {
        Some(arg) if arg == "--help" || arg == "-h" => {
            if args.next().is_some() {
                print_usage();
                process::exit(2);
            }
            print_help();
            return;
        }
        Some(arg) if arg.starts_with('-') => {
            println!("Unknown option: {arg}");
            print_usage();
            process::exit(2);
        }
        Some(path) => path,
        None => {
            print_usage();
            process::exit(2);
        }
    };
    if args.next().is_some() {
        print_usage();
        process::exit(2);
    }

    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) => {
            println!("Unable to read file: {error}");
            process::exit(2);
        }
    };

    // Read at most one byte beyond the library limit so oversized files are
    // rejected without loading the entire file into memory.
    let mut text = String::new();
    if let Err(error) = file
        .take(MAX_XML_SIZE_BYTES as u64 + 1)
        .read_to_string(&mut text)
    {
        println!("Unable to read XML file: {error}");
        process::exit(2);
    }

    let report = match validate_detailed(&text) {
        Ok(report) => report,
        Err(error) => {
            println!("{error}");
            process::exit(2);
        }
    };

    if report.issues.is_empty() {
        println!("OK: no validation issues found");
        return;
    }

    for issue in &report.issues {
        let severity = match issue.severity {
            einvoice_tool::ValidationSeverity::Error => "ERROR",
            einvoice_tool::ValidationSeverity::Warning => "WARNING",
        };
        let code = issue
            .code
            .as_deref()
            .map(|code| format!("[{code}] "))
            .unwrap_or_default();
        println!("{severity}: {code}{}", issue.message);
    }

    println!(
        "Errors: {}; Warnings: {}",
        report.error_count(),
        report.warning_count()
    );

    if !report.is_valid() {
        process::exit(1);
    }
}
