use einvoice_tool::{MAX_XML_SIZE_BYTES, validate_detailed};
use std::env;
use std::fs::File;
use std::io::Read;
use std::process;

fn print_usage() {
    println!("Использование: einvoice-tool [--help | -h] <файл.xml>");
}

fn print_help() {
    print_usage();
    println!();
    println!("Проверяет XML электронного счёта в формате UBL.");
    println!();
    println!("Аргументы:");
    println!("  <файл.xml>  путь к XML-файлу для проверки");
    println!();
    println!("Опции:");
    println!("  -h, --help  показать эту справку");
    println!();
    println!("Коды завершения:");
    println!("  0  документ прошёл проверку (предупреждения допускаются)");
    println!("  1  обнаружены ошибки валидации");
    println!("  2  ошибка аргументов, чтения файла или разбора XML");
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
            println!("Неизвестная опция: {arg}");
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
