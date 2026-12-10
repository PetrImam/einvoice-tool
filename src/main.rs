use roxmltree::{Document, Node};
use std::env;
use std::fs;
use std::process;

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == name)
}

fn find_path<'a, 'i>(root: Node<'a, 'i>, path: &[&str]) -> Option<Node<'a, 'i>> {
    let mut cur = root;
    for name in path {
        cur = child(cur, name)?;
    }
    Some(cur)
}

fn has_text(root: Node, path: &[&str]) -> bool {
    find_path(root, path)
        .and_then(|n| n.text())
        .map(|t| !t.trim().is_empty())
        .unwrap_or(false)
}

fn parse_cents(s: &str) -> Option<i64> {
    let (neg, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, f),
        None => (s, ""),
    };
    if whole.is_empty() || frac.len() > 2 {
        return None;
    }
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let w: i64 = whole.parse().ok()?;
    let f: i64 = if frac.is_empty() {
        0
    } else {
        let v: i64 = frac.parse().ok()?;
        if frac.len() == 1 { v * 10 } else { v }
    };
    let total = w * 100 + f;
    Some(if neg { -total } else { total })
}

fn cents(root: Node, path: &[&str]) -> Option<i64> {
    let text = find_path(root, path)?.text()?.trim();
    parse_cents(text)
}

fn fmt(c: i64) -> String {
    format!(
        "{}{}.{:02}",
        if c < 0 { "-" } else { "" },
        c.abs() / 100,
        c.abs() % 100
    )
}

fn require(v: Option<i64>, label: &str, errors: &mut Vec<String>) {
    if v.is_none() {
        errors.push(format!("Не хватает или некорректно: {label}"));
    }
}

fn validate(text: &str) -> Result<Vec<String>, String> {
    let doc = Document::parse(text).map_err(|e| format!("Это не корректный XML: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "Invoice" {
        return Ok(vec![
            "Корневой элемент должен быть Invoice (UBL)".to_string(),
        ]);
    }

    let mut errors: Vec<String> = Vec::new();

    // 1. Обязательные поля
    let checks: Vec<(&str, Vec<&str>)> = vec![
        ("Номер счёта (BT-1)", vec!["ID"]),
        ("Дата выставления (BT-2)", vec!["IssueDate"]),
        ("Код типа счёта (BT-3)", vec!["InvoiceTypeCode"]),
        ("Валюта (BT-5)", vec!["DocumentCurrencyCode"]),
        ("Ссылка покупателя (BT-10)", vec!["BuyerReference"]),
        (
            "Название продавца (BT-27)",
            vec![
                "AccountingSupplierParty",
                "Party",
                "PartyLegalEntity",
                "RegistrationName",
            ],
        ),
        (
            "Название покупателя (BT-44)",
            vec![
                "AccountingCustomerParty",
                "Party",
                "PartyLegalEntity",
                "RegistrationName",
            ],
        ),
    ];
    for (label, p) in &checks {
        if !has_text(root, p) {
            errors.push(format!("Не хватает: {label}"));
        }
    }

    // 2. Строки счёта
    let lines: Vec<Node> = root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "InvoiceLine")
        .collect();
    if lines.is_empty() {
        errors.push("Не хватает: хотя бы одной строки счёта (InvoiceLine)".to_string());
    }
    let mut lines_sum: i64 = 0;
    let mut lines_ok = !lines.is_empty();
    for (i, line) in lines.iter().enumerate() {
        match cents(*line, &["LineExtensionAmount"]) {
            Some(v) => lines_sum += v,
            None => {
                errors.push(format!(
                    "Строка {}: нет корректной суммы LineExtensionAmount",
                    i + 1
                ));
                lines_ok = false;
            }
        }
    }

    // 3. Итоги документа
    let line_total = cents(root, &["LegalMonetaryTotal", "LineExtensionAmount"]);
    let net = cents(root, &["LegalMonetaryTotal", "TaxExclusiveAmount"]);
    let gross = cents(root, &["LegalMonetaryTotal", "TaxInclusiveAmount"]);
    let payable = cents(root, &["LegalMonetaryTotal", "PayableAmount"]);
    let tax = cents(root, &["TaxTotal", "TaxAmount"]);
    let allowance = cents(root, &["LegalMonetaryTotal", "AllowanceTotalAmount"]).unwrap_or(0);
    let charge = cents(root, &["LegalMonetaryTotal", "ChargeTotalAmount"]).unwrap_or(0);
    let prepaid = cents(root, &["LegalMonetaryTotal", "PrepaidAmount"]).unwrap_or(0);
    let rounding = cents(root, &["LegalMonetaryTotal", "PayableRoundingAmount"]).unwrap_or(0);
    let is_extension = find_path(root, &["CustomizationID"])
        .and_then(|n| n.text())
        .map(|t| t.contains("extension"))
        .unwrap_or(false);
    let mut third_party: i64 = 0;
    if is_extension {
        for p in root
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "PrepaidPayment")
        {
            if let Some(v) = cents(p, &["PaidAmount"]) {
                third_party += v;
            }
        }
    }

    require(
        line_total,
        "Сумма строк LineExtensionAmount (BT-106)",
        &mut errors,
    );
    require(
        net,
        "Сумма без налога TaxExclusiveAmount (BT-109)",
        &mut errors,
    );
    require(
        gross,
        "Сумма с налогом TaxInclusiveAmount (BT-112)",
        &mut errors,
    );
    require(
        payable,
        "Сумма к оплате PayableAmount (BT-115)",
        &mut errors,
    );
    require(tax, "Сумма налога TaxTotal/TaxAmount (BT-110)", &mut errors);

    if lines_ok {
        if let Some(t) = line_total {
            if t != lines_sum {
                errors.push(format!(
                    "Сумма строк ({}) не равна LineExtensionAmount ({})",
                    fmt(lines_sum),
                    fmt(t)
                ));
            }
        }
    }
    if let (Some(a), Some(b)) = (line_total, net) {
        let expected = a - allowance + charge;
        if b != expected {
            errors.push(format!(
                "TaxExclusiveAmount ({}) не сходится: ожидалось {}",
                fmt(b),
                fmt(expected)
            ));
        }
    }
    if let (Some(n), Some(t), Some(g)) = (net, tax, gross) {
        if g != n + t {
            errors.push(format!(
                "TaxInclusiveAmount ({}) не равна сумме без налога + налог ({})",
                fmt(g),
                fmt(n + t)
            ));
        }
    }
    if let (Some(g), Some(p)) = (gross, payable) {
        let expected = g - prepaid + rounding + third_party;
        if p != expected {
            errors.push(format!(
                "Сумма к оплате ({}) не сходится: ожидалось {}",
                fmt(p),
                fmt(expected)
            ));
        }
    }

    Ok(errors)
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

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = include_str!("../test.xml");

    #[test]
    fn valid_invoice_passes() {
        assert!(validate(VALID).unwrap().is_empty());
    }

    #[test]
    fn missing_currency_is_reported() {
        let xml = VALID.replace(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
            "",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Валюта")));
    }

    #[test]
    fn wrong_payable_amount_is_reported() {
        let xml = VALID.replace(
            "<cbc:PayableAmount currencyID=\"EUR\">119.00",
            "<cbc:PayableAmount currencyID=\"EUR\">120.00",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Сумма к оплате")));
    }

    #[test]
    fn broken_xml_is_error() {
        assert!(validate("<Invoice>").is_err());
    }

    #[test]
    fn cents_parsing() {
        assert_eq!(parse_cents("119.00"), Some(11900));
        assert_eq!(parse_cents("0.5"), Some(50));
        assert_eq!(parse_cents("-3.25"), Some(-325));
        assert_eq!(parse_cents("abc"), None);
    }

    #[test]
    fn extension_profile_adds_third_party_payments() {
        let xml = VALID
            .replace(
                "<cbc:InvoiceTypeCode>",
                "<cbc:CustomizationID>urn:xeinkauf.de:kosit:extension:xrechnung_3.0</cbc:CustomizationID><cbc:InvoiceTypeCode>",
            )
            .replace(
                "<cac:TaxTotal>",
                "<cac:PrepaidPayment><cbc:ID>X</cbc:ID><cbc:PaidAmount currencyID=\"EUR\">10.00</cbc:PaidAmount></cac:PrepaidPayment><cac:TaxTotal>",
            )
            .replace("\">119.00</cbc:PayableAmount>", "\">129.00</cbc:PayableAmount>");
        assert!(validate(&xml).unwrap().is_empty());
    }
}
