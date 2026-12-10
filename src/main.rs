use roxmltree::{Document, Node};
use std::env;
use std::fs;
use std::process;

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == name)
}

fn has_text(root: Node, path: &[&str]) -> bool {
    let mut cur = root;
    for name in path {
        match child(cur, name) {
            Some(n) => cur = n,
            None => return false,
        }
    }
    cur.text().map(|t| !t.trim().is_empty()).unwrap_or(false)
}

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

    let doc = match Document::parse(&text) {
        Ok(d) => d,
        Err(e) => {
            println!("Это не корректный XML: {e}");
            process::exit(2);
        }
    };

    let root = doc.root_element();
    if root.tag_name().name() != "Invoice" {
        println!("Ошибка: корневой элемент должен быть Invoice (UBL)");
        process::exit(1);
    }

    let checks: Vec<(&str, Vec<&str>)> = vec![
        ("Номер счёта (BT-1)", vec!["ID"]),
        ("Дата выставления (BT-2)", vec!["IssueDate"]),
        ("Код типа счёта (BT-3)", vec!["InvoiceTypeCode"]),
        ("Валюта (BT-5)", vec!["DocumentCurrencyCode"]),
        ("Ссылка покупателя (BT-10)", vec!["BuyerReference"]),
        ("Название продавца (BT-27)", vec!["AccountingSupplierParty", "Party", "PartyLegalEntity", "RegistrationName"]),
        ("Название покупателя (BT-44)", vec!["AccountingCustomerParty", "Party", "PartyLegalEntity", "RegistrationName"]),
        ("Сумма к оплате (BT-115)", vec!["LegalMonetaryTotal", "PayableAmount"]),
    ];

    let mut errors: Vec<String> = Vec::new();
    for (label, p) in &checks {
        if !has_text(root, p) {
            errors.push(format!("Не хватает: {label}"));
        }
    }

    let has_line = root
        .children()
        .any(|n| n.is_element() && n.tag_name().name() == "InvoiceLine");
    if !has_line {
        errors.push("Не хватает: хотя бы одной строки счёта (InvoiceLine)".to_string());
    }

    if errors.is_empty() {
        println!("OK: все проверенные поля на месте");
    } else {
        for e in &errors {
            println!("{e}");
        }
        println!("Ошибок: {}", errors.len());
        process::exit(1);
    }
}