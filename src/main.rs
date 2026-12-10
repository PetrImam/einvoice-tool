use einvoice_tool::validate;
use std::env;
use std::fs;
use std::process;

fn main() {
    let path = match env::args().nth(1) {
        Some(p) => p,
        None => {
            println!("Использование: einvoice-tool <файл.xml>");
            process::exit(2);
        }
    };

    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            println!("Не удалось прочитать файл: {e}");
            process::exit(2);
        }
    };

    match validate(&text) {
        Err(e) => {
            println!("{e}");
            process::exit(2);
        }
        Ok(errors) if errors.is_empty() => {
            println!("OK: поля и суммы в порядке");
        }
        Ok(errors) => {
            for e in &errors {
                println!("{e}");
            }
            println!("Ошибок: {}", errors.len());
            process::exit(1);
        }
    }
}
