use std::env;
use std::fs;

fn main() {
    let path = match env::args().nth(1) {
        Some(p) => p,
        None => {
            println!("Использование: einvoice-tool <файл.xml>");
            return;
        }
    };

    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            println!("Не удалось прочитать файл: {e}");
            return;
        }
    };

    let doc = match roxmltree::Document::parse(&text) {
        Ok(d) => d,
        Err(e) => {
            println!("Это не корректный XML: {e}");
            return;
        }
    };

    let root = doc.root_element();
    println!("Корневой элемент: {}", root.tag_name().name());

    for name in ["ID", "IssueDate", "DocumentCurrencyCode"] {
        let value = root
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == name)
            .and_then(|n| n.text());
        match value {
            Some(v) => println!("{name}: {v}"),
            None => println!("{name}: НЕ НАЙДЕНО"),
        }
    }
}