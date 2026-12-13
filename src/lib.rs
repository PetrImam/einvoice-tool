use roxmltree::{Document, Node};

const INVOICE_NS: &str = "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2";
const CBC_NS: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2";
const CAC_NS: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2";

fn expected_namespace(name: &str) -> &'static str {
    match name {
        "AccountingSupplierParty"
        | "AccountingCustomerParty"
        | "Party"
        | "PartyLegalEntity"
        | "TaxTotal"
        | "LegalMonetaryTotal"
        | "InvoiceLine"
        | "PrepaidPayment" => CAC_NS,
        _ => CBC_NS,
    }
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    let namespace = expected_namespace(name);
    node.children().find(|n| {
        n.is_element()
            && n.tag_name().name() == name
            && n.tag_name().namespace() == Some(namespace)
    })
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
    let (negative, raw) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };

    let (whole, frac) = match raw.split_once('.') {
        Some((w, f)) => (w, f),
        None => (raw, ""),
    };

    if whole.is_empty() || frac.len() > 2 {
        return None;
    }

    if !whole.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let whole: u64 = whole.parse().ok()?;

    let fraction: u64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()?.checked_mul(10)?,
        2 => frac.parse().ok()?,
        _ => return None,
    };

    let magnitude = whole.checked_mul(100)?.checked_add(fraction)?;

    if negative {
        let min_magnitude = (i64::MAX as u64) + 1;

        if magnitude == min_magnitude {
            Some(i64::MIN)
        } else if magnitude <= i64::MAX as u64 {
            Some(-(magnitude as i64))
        } else {
            None
        }
    } else {
        i64::try_from(magnitude).ok()
    }
}

fn fmt(cents: i64) -> String {
    let magnitude = cents.unsigned_abs();

    format!(
        "{}{}.{:02}",
        if cents < 0 { "-" } else { "" },
        magnitude / 100,
        magnitude % 100
    )
}

fn cents(root: Node, path: &[&str]) -> Option<i64> {
    let text = find_path(root, path)?.text()?.trim();
    parse_cents(text)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Money {
    amount_cents: i64,
    currency: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TaxTotalData {
    tax_amount: Option<Money>,
    subtotal_count: usize,
}

fn extract_tax_totals(root: Node) -> Vec<TaxTotalData> {
    root.children()
        .filter(|n| {
            n.is_element()
                && n.tag_name().name() == "TaxTotal"
                && n.tag_name().namespace() == Some(CAC_NS)
        })
        .map(|total| {
            let tax_amount = child(total, "TaxAmount").and_then(|amount_node| {
                let amount_cents = parse_cents(amount_node.text()?.trim())?;
                Some(Money {
                    amount_cents,
                    currency: amount_node.attribute("currencyID").map(str::to_owned),
                })
            });

            let subtotal_count = total
                .children()
                .filter(|n| {
                    n.is_element()
                        && n.tag_name().name() == "TaxSubtotal"
                        && n.tag_name().namespace() == Some(CAC_NS)
                })
                .count();

            TaxTotalData {
                tax_amount,
                subtotal_count,
            }
        })
        .collect()
}

fn document_tax_amount(
    totals: &[TaxTotalData],
    document_currency: Option<&str>,
) -> Result<Option<i64>, &'static str> {
    let Some(currency) = document_currency else {
        return Ok(None);
    };

    let amounts: Vec<&Money> = totals
        .iter()
        .filter_map(|total| total.tax_amount.as_ref())
        .collect();

    let matching: Vec<&Money> = amounts
        .iter()
        .copied()
        .filter(|amount| amount.currency.as_deref() == Some(currency))
        .collect();

    match matching.as_slice() {
        [amount] => Ok(Some(amount.amount_cents)),
        [_, _, ..] => Err("Несколько TaxTotal содержат TaxAmount в валюте документа"),
        [] if totals.len() == 1 && amounts.len() == 1 && amounts[0].currency.is_none() => {
            // До этапа проверки currencyID сохраняем совместимость с одиночным TaxTotal.
            Ok(Some(amounts[0].amount_cents))
        }
        [] if totals.is_empty() => Ok(None),
        [] => Err("Не найден однозначный TaxTotal в валюте документа"),
    }
}

fn require(v: Option<i64>, label: &str, errors: &mut Vec<String>) {
    if v.is_none() {
        errors.push(format!("Не хватает или некорректно: {label}"));
    }
}

pub fn validate(text: &str) -> Result<Vec<String>, String> {
    let doc = Document::parse(text).map_err(|e| format!("Это не корректный XML: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "Invoice"
        || root.tag_name().namespace() != Some(INVOICE_NS)
    {
        return Ok(vec![
            "Корневой элемент должен быть Invoice в пространстве имён UBL Invoice-2".to_string(),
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
        .filter(|n| {
            n.is_element()
                && n.tag_name().name() == "InvoiceLine"
                && n.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();
    if lines.is_empty() {
        errors.push("Не хватает: хотя бы одной строки счёта (InvoiceLine)".to_string());
    }
    let mut lines_sum: i64 = 0;
    let mut lines_ok = !lines.is_empty();
    for (i, line) in lines.iter().enumerate() {
        match cents(*line, &["LineExtensionAmount"]) {
            Some(v) => match lines_sum.checked_add(v) {
                Some(sum) => lines_sum = sum,
                None => {
                    errors.push("Переполнение при суммировании LineExtensionAmount строк счёта".to_string());
                    lines_ok = false;
                }
            },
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
    let tax_totals = extract_tax_totals(root);
    for (i, total) in tax_totals.iter().enumerate() {
        if total.tax_amount.is_none() {
            errors.push(format!(
                "TaxTotal {}: отсутствует или некорректен TaxAmount",
                i + 1
            ));
        }
    }
    let document_currency = find_path(root, &["DocumentCurrencyCode"])
        .and_then(|n| n.text())
        .map(str::trim);
    let tax = match document_tax_amount(&tax_totals, document_currency) {
        Ok(amount) => amount,
        Err(message) => {
            errors.push(message.to_string());
            None
        }
    };
    let allowance = cents(root, &["LegalMonetaryTotal", "AllowanceTotalAmount"]).unwrap_or(0);
    let charge = cents(root, &["LegalMonetaryTotal", "ChargeTotalAmount"]).unwrap_or(0);
    let prepaid = cents(root, &["LegalMonetaryTotal", "PrepaidAmount"]).unwrap_or(0);
    let rounding = cents(root, &["LegalMonetaryTotal", "PayableRoundingAmount"]).unwrap_or(0);
    let is_extension = find_path(root, &["CustomizationID"])
        .and_then(|n| n.text())
        .map(|t| t.contains("extension"))
        .unwrap_or(false);
    let mut third_party: i64 = 0;
    let mut third_party_ok = true;
    if is_extension {
        for p in root.children().filter(|n| {
            n.is_element()
                && n.tag_name().name() == "PrepaidPayment"
                && n.tag_name().namespace() == Some(CAC_NS)
        }) {
            if let Some(v) = cents(p, &["PaidAmount"]) {
                match third_party.checked_add(v) {
                    Some(sum) => third_party = sum,
                    None => {
                        errors.push("Переполнение при суммировании сторонних платежей".to_string());
                        third_party_ok = false;
                    }
                }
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
        match a.checked_sub(allowance).and_then(|v| v.checked_add(charge)) {
            Some(expected) => {
                if b != expected {
                    errors.push(format!(
                        "TaxExclusiveAmount ({}) не сходится: ожидалось {}",
                        fmt(b),
                        fmt(expected)
                    ));
                }
            }
            None => errors.push(
                "Переполнение при расчёте TaxExclusiveAmount (LineExtensionAmount - AllowanceTotalAmount + ChargeTotalAmount)".to_string(),
            ),
        }
    }
    if let (Some(n), Some(t), Some(g)) = (net, tax, gross) {
        match n.checked_add(t) {
            Some(expected) => {
                if g != expected {
                    errors.push(format!(
                        "TaxInclusiveAmount ({}) не равна сумме без налога + налог ({})",
                        fmt(g),
                        fmt(expected)
                    ));
                }
            }
            None => errors.push(
                "Переполнение при расчёте TaxInclusiveAmount (TaxExclusiveAmount + TaxAmount)".to_string(),
            ),
        }
    }
    if let (Some(g), Some(p)) = (gross, payable) {
        if third_party_ok {
            match g.checked_sub(prepaid)
                .and_then(|v| v.checked_add(rounding))
                .and_then(|v| v.checked_add(third_party))
            {
                Some(expected) => {
                    if p != expected {
                        errors.push(format!(
                            "Сумма к оплате ({}) не сходится: ожидалось {}",
                            fmt(p),
                            fmt(expected)
                        ));
                    }
                }
                None => errors.push(
                    "Переполнение при расчёте PayableAmount (TaxInclusiveAmount - PrepaidAmount + PayableRoundingAmount + сторонние платежи)".to_string(),
                ),
            }
        }
    }

    Ok(errors)
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn validate_js(text: &str) -> String {
    match validate(text) {
        Err(e) => format!("Ошибка: {e}"),
        Ok(errors) if errors.is_empty() => "OK: поля и суммы в порядке".to_string(),
        Ok(errors) => format!("{}\nОшибок: {}", errors.join("\n"), errors.len()),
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
    fn line_amount_sum_overflow_is_reported() {
        let xml = VALID
            .replace(
                "<cbc:LineExtensionAmount currencyID=\"EUR\">100.00</cbc:LineExtensionAmount>",
                "<cbc:LineExtensionAmount currencyID=\"EUR\">92233720368547758.07</cbc:LineExtensionAmount>",
            )
            .replace(
                "</Invoice>",
                "<cac:InvoiceLine><cbc:ID>2</cbc:ID><cbc:LineExtensionAmount currencyID=\"EUR\">92233720368547758.07</cbc:LineExtensionAmount></cac:InvoiceLine></Invoice>",
            );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Переполнение при суммировании")));
    }

    #[test]
    fn third_party_payment_sum_overflow_is_reported() {
        let payment = "<cac:PrepaidPayment><cbc:ID>X</cbc:ID><cbc:PaidAmount currencyID=\"EUR\">92233720368547758.07</cbc:PaidAmount></cac:PrepaidPayment>";
        let xml = VALID
            .replace(
                "<cbc:InvoiceTypeCode>",
                "<cbc:CustomizationID>urn:xeinkauf.de:kosit:extension:xrechnung_3.0</cbc:CustomizationID><cbc:InvoiceTypeCode>",
            )
            .replace("<cac:TaxTotal>", &format!("{payment}{payment}<cac:TaxTotal>"));
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Переполнение при суммировании сторонних платежей")));
    }

    #[test]
    fn tax_exclusive_calculation_overflow_is_reported() {
        let xml = VALID
            .replace(
                "<cbc:LineExtensionAmount currencyID=\"EUR\">100.00</cbc:LineExtensionAmount>",
                "<cbc:LineExtensionAmount currencyID=\"EUR\">92233720368547758.07</cbc:LineExtensionAmount>",
            )
;
        let xml = xml.replace(
            "</cac:LegalMonetaryTotal>",
            "<cbc:AllowanceTotalAmount currencyID=\"EUR\">-0.01</cbc:AllowanceTotalAmount></cac:LegalMonetaryTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Переполнение при расчёте TaxExclusiveAmount")));
    }

    #[test]
    fn tax_inclusive_calculation_overflow_is_reported() {
        let xml = VALID
            .replace(
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">100.00</cbc:TaxExclusiveAmount>",
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">92233720368547758.07</cbc:TaxExclusiveAmount>",
            )
            .replace(
                "<cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount>",
                "<cbc:TaxAmount currencyID=\"EUR\">0.01</cbc:TaxAmount>",
            );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Переполнение при расчёте TaxInclusiveAmount")));
    }

    #[test]
    fn payable_calculation_overflow_is_reported() {
        let xml = VALID
            .replace(
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">119.00</cbc:TaxInclusiveAmount>",
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">92233720368547758.07</cbc:TaxInclusiveAmount>",
            )
            .replace(
                "</cac:LegalMonetaryTotal>",
                "<cbc:PrepaidAmount currencyID=\"EUR\">-0.01</cbc:PrepaidAmount></cac:LegalMonetaryTotal>",
            );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Переполнение при расчёте PayableAmount")));
    }

    #[test]
    fn wrong_invoice_namespace_is_rejected() {
        let xml = VALID.replace(
            "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2",
            "urn:example:wrong-invoice",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("пространстве имён UBL Invoice-2")));
    }

    #[test]
    fn wrong_cbc_namespace_is_not_accepted() {
        let xml = VALID
            .replace(
                "xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\"",
                "xmlns:cbc=\"urn:example:wrong-cbc\"",
            );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("Валюта")));
        assert!(errors.iter().any(|e| e.contains("Номер счёта")));
    }

    #[test]
    fn wrong_cac_namespace_does_not_create_invoice_lines() {
        let xml = VALID
            .replace(
                "xmlns:cac=\"urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2\"",
                "xmlns:cac=\"urn:example:wrong-cac\"",
            );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("хотя бы одной строки счёта")));
    }

    #[test]
    fn multiple_tax_totals_are_extracted_and_document_currency_is_selected() {
        let xml = VALID
            .replace(
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>USD</cbc:TaxCurrencyCode>",
            )
            .replace(
                "</cac:TaxTotal>",
                "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"EUR\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount></cac:TaxSubtotal></cac:TaxTotal><cac:TaxTotal><cbc:TaxAmount currencyID=\"USD\">20.50</cbc:TaxAmount></cac:TaxTotal>",
            );

        let doc = Document::parse(&xml).unwrap();
        let totals = extract_tax_totals(doc.root_element());

        assert_eq!(totals.len(), 2);
        assert_eq!(totals[0].subtotal_count, 1);
        assert_eq!(totals[1].subtotal_count, 0);
        assert_eq!(document_tax_amount(&totals, Some("EUR")), Ok(Some(1900)));
        assert_eq!(document_tax_amount(&totals, Some("USD")), Ok(Some(2050)));
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn duplicate_document_currency_tax_totals_are_rejected() {
        let totals = vec![
            TaxTotalData {
                tax_amount: Some(Money { amount_cents: 1900, currency: Some("EUR".to_string()) }),
                subtotal_count: 1,
            },
            TaxTotalData {
                tax_amount: Some(Money { amount_cents: 1900, currency: Some("EUR".to_string()) }),
                subtotal_count: 1,
            },
        ];

        assert!(document_tax_amount(&totals, Some("EUR")).is_err());
    }

    #[test]
    fn single_tax_total_without_currency_remains_selectable_temporarily() {
        let totals = vec![TaxTotalData {
            tax_amount: Some(Money { amount_cents: 1900, currency: None }),
            subtotal_count: 1,
        }];

        assert_eq!(document_tax_amount(&totals, Some("EUR")), Ok(Some(1900)));
    }

    #[test]
    fn multiple_tax_totals_without_matching_currency_are_ambiguous() {
        let totals = vec![
            TaxTotalData {
                tax_amount: Some(Money { amount_cents: 1900, currency: None }),
                subtotal_count: 1,
            },
            TaxTotalData {
                tax_amount: Some(Money { amount_cents: 2050, currency: Some("USD".to_string()) }),
                subtotal_count: 0,
            },
        ];

        assert!(document_tax_amount(&totals, Some("EUR")).is_err());
    }

    #[test]
    fn malformed_secondary_tax_total_is_reported() {
        let xml = VALID
            .replace(
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>USD</cbc:TaxCurrencyCode>",
            )
            .replace(
                "</cac:TaxTotal>",
                "</cac:TaxTotal><cac:TaxTotal><cbc:TaxAmount currencyID=\"USD\">not-a-number</cbc:TaxAmount></cac:TaxTotal>",
            );

        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("TaxTotal 2")));
    }

    #[test]
    fn tax_total_without_amount_is_reported() {
        let xml = VALID.replace(
            "<cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount>",
            "",
        );

        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.contains("TaxTotal 1")));
        assert!(errors.iter().any(|e| e.contains("TaxTotal/TaxAmount")));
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
#[test]
fn parse_cents_decimal_cases() {
    assert_eq!(parse_cents("5.9"), Some(590));
    assert_eq!(parse_cents("5.09"), Some(509));
    assert_eq!(parse_cents("-5.9"), Some(-590));
    assert_eq!(parse_cents("5"), Some(500));
}

#[test]
fn parse_cents_i64_boundaries() {
    assert_eq!(parse_cents("92233720368547758.07"), Some(i64::MAX));

    assert_eq!(parse_cents("-92233720368547758.08"), Some(i64::MIN));
}

#[test]
fn parse_cents_overflow_is_rejected() {
    assert_eq!(parse_cents("92233720368547758.08"), None);
    assert_eq!(parse_cents("-92233720368547758.09"), None);
    assert_eq!(parse_cents("999999999999999999999.00"), None);
}

#[test]
fn fmt_i64_boundaries() {
    assert_eq!(fmt(i64::MAX), "92233720368547758.07");
    assert_eq!(fmt(i64::MIN), "-92233720368547758.08");
}
