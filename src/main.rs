use einvoice_tool::{MAX_XML_SIZE_BYTES, validate_detailed};
use std::env;
use std::fs::File;
use std::io::Read;
use std::process;

fn main() {
    let mut args = env::args().skip(1);
    let path = match args.next() {
        Some(path) => path,
        None => {
            println!("Использование: einvoice-tool <файл.xml>");
            process::exit(2);
        }
    };
    if args.next().is_some() {
        println!("Использование: einvoice-tool <файл.xml>");
        process::exit(2);
    }

    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) => {
            println!("Не удалось прочитать файл: {error}");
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
        println!("Не удалось прочитать XML-файл: {error}");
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
        println!("OK: поля и суммы в порядке");
        return;
    }

    for issue in &report.issues {
        let severity = match issue.severity {
            einvoice_tool::ValidationSeverity::Error => "ОШИБКА",
            einvoice_tool::ValidationSeverity::Warning => "ПРЕДУПРЕЖДЕНИЕ",
        };
        let code = issue
            .code
            .as_deref()
            .map(|code| format!("[{code}] "))
            .unwrap_or_default();
        println!("{severity}: {code}{}", issue.message);
    }

    println!(
        "Ошибок: {}; предупреждений: {}",
        report.error_count(),
        report.warning_count()
    );

    if !report.is_valid() {
        process::exit(1);
    }
}
