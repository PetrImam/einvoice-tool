use einvoice_tool::{MAX_XML_SIZE_BYTES, validate_detailed};
use std::env;
use std::fs::File;
use std::io::Read;
use std::process;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Language {
    English,
    Russian,
}

impl Language {
    fn text(self, english: &'static str, russian: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::Russian => russian,
        }
    }
}

fn print_usage(language: Language) {
    println!(
        "{}",
        language.text(
            "Usage: einvoice-tool [--lang en|ru] [--help | -h] <file.xml>",
            "Использование: einvoice-tool [--lang en|ru] [--help | -h] <файл.xml>",
        )
    );
}

fn print_help(language: Language) {
    print_usage(language);
    println!();
    println!(
        "{}",
        language.text(
            "Validates a UBL electronic invoice XML document.",
            "Проверяет XML электронного счёта в формате UBL.",
        )
    );
    println!();
    println!("{}", language.text("Arguments:", "Аргументы:"));
    println!(
        "  {}",
        language.text(
            "<file.xml>  XML file to validate",
            "<файл.xml>  путь к XML-файлу для проверки"
        )
    );
    println!();
    println!("{}", language.text("Options:", "Опции:"));
    println!(
        "  --lang en|ru  {}",
        language.text(
            "output language (default: en)",
            "язык сообщений (по умолчанию: en)"
        )
    );
    println!(
        "  -h, --help    {}",
        language.text("show this help", "показать эту справку")
    );
    println!();
    println!("{}", language.text("Exit codes:", "Коды завершения:"));
    println!(
        "  0  {}",
        language.text(
            "document has no blocking validation errors (warnings are allowed)",
            "документ прошёл проверку (предупреждения допускаются)"
        )
    );
    println!(
        "  1  {}",
        language.text(
            "blocking validation errors were found",
            "обнаружены ошибки валидации"
        )
    );
    println!(
        "  2  {}",
        language.text(
            "argument, file access, input decoding, or XML parsing error",
            "ошибка аргументов, чтения файла или разбора XML"
        )
    );
}

fn main() {
    let mut args = env::args().skip(1);
    let mut language = Language::English;
    let first = args.next();

    let first = if first.as_deref() == Some("--lang") {
        match args.next().as_deref() {
            Some("en") => language = Language::English,
            Some("ru") => language = Language::Russian,
            _ => {
                println!("Invalid language. Use --lang en or --lang ru.");
                process::exit(2);
            }
        }
        args.next()
    } else {
        first
    };

    let path = match first {
        Some(arg) if arg == "--help" || arg == "-h" => {
            if args.next().is_some() {
                print_usage(language);
                process::exit(2);
            }
            print_help(language);
            return;
        }
        Some(arg) if arg.starts_with('-') => {
            println!(
                "{}: {arg}",
                language.text("Unknown option", "Неизвестная опция")
            );
            print_usage(language);
            process::exit(2);
        }
        Some(path) => path,
        None => {
            print_usage(language);
            process::exit(2);
        }
    };
    if args.next().is_some() {
        print_usage(language);
        process::exit(2);
    }

    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) => {
            println!(
                "{}: {error}",
                language.text("Unable to read file", "Не удалось прочитать файл")
            );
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
        println!(
            "{}: {error}",
            language.text("Unable to read XML file", "Не удалось прочитать XML-файл")
        );
        process::exit(2);
    }

    let report = match validate_detailed(&text) {
        Ok(report) => report,
        Err(error) => {
            let message = if let Some(detail) = error.strip_prefix("Это не корректный XML: ")
            {
                format!(
                    "{}: {detail}",
                    language.text("Invalid XML", "Некорректный XML")
                )
            } else if error.starts_with("Размер XML превышает допустимый предел:")
            {
                language
                    .text(
                        "XML input exceeds the maximum allowed size (10 MiB).",
                        "Размер XML превышает допустимый предел (10 МиБ).",
                    )
                    .to_owned()
            } else {
                error
            };
            println!("{message}");
            process::exit(2);
        }
    };

    if report.issues.is_empty() {
        println!(
            "{}",
            language.text(
                "OK: no validation issues found",
                "OK: поля и суммы в порядке"
            )
        );
        return;
    }

    for issue in &report.issues {
        let severity = match issue.severity {
            einvoice_tool::ValidationSeverity::Error => language.text("ERROR", "ОШИБКА"),
            einvoice_tool::ValidationSeverity::Warning => {
                language.text("WARNING", "ПРЕДУПРЕЖДЕНИЕ")
            }
        };
        let code = issue
            .code
            .as_deref()
            .map(|code| format!("[{code}] "))
            .unwrap_or_default();
        println!("{severity}: {code}{}", issue.message);
    }

    println!(
        "{}: {}; {}: {}",
        language.text("Errors", "Ошибок"),
        report.error_count(),
        language.text("Warnings", "предупреждений"),
        report.warning_count()
    );

    if !report.is_valid() {
        process::exit(1);
    }
}
