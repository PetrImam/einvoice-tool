use einvoice_tool::validate_detailed;
use std::env;
use std::fs;
use std::process;

fn main() {
    let path = match env::args().nth(1) {
        Some(path) => path,
        None => {
            println!("Использование: einvoice-tool <файл.xml>");
            process::exit(2);
        }
    };

    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            println!("Не удалось прочитать файл: {error}");
            process::exit(2);
        }
    };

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
