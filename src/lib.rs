//! Validation library for UBL invoices and credit notes.
//!
//! Use [`validate`] for the legacy string-error API or [`validate_detailed`]
//! for structured errors and warnings. XML parsing failures are returned as
//! `Err`; document validation findings are returned in an `Ok` report.

#![warn(missing_docs)]

mod profile;

/// Supported profile detection results and helper.
pub use profile::{ProfileDetection, ProfileKind, detect_profile};

use profile::{PEPPOL_CUSTOMIZATION_ID, is_peppol_profile_id};
use roxmltree::{Document, Node};

const INVOICE_NS: &str = "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2";
const CREDIT_NOTE_NS: &str = "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2";
const CBC_NS: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2";
const CAC_NS: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2";

/// Maximum accepted XML input size (10 MiB).
pub const MAX_XML_SIZE_BYTES: usize = 10 * 1024 * 1024;

/// Maximum number of XML nodes accepted by the parser.
const MAX_XML_NODES: u32 = 100_000;

/// Parses untrusted XML with explicit resource and DTD restrictions.
fn parse_document(text: &str) -> Result<Document<'_>, String> {
    if text.len() > MAX_XML_SIZE_BYTES {
        return Err(format!(
            "Размер XML превышает допустимый предел: максимум {MAX_XML_SIZE_BYTES} байт"
        ));
    }

    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_XML_NODES,
        entity_resolver: None,
    };

    Document::parse_with_options(text, options)
        .map_err(|error| format!("Это не корректный XML: {error}"))
}

/// Severity assigned to a validation finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    /// A blocking violation. A document with errors is not valid.
    Error,
    /// A non-blocking recommendation or warning.
    Warning,
}

/// One structured validation finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Whether this finding blocks acceptance.
    pub severity: ValidationSeverity,
    /// Business-rule identifier, when the finding is tied to a known rule.
    pub code: Option<String>,
    /// Human-readable explanation of the finding.
    pub message: String,
}

/// Complete validation result. Warnings do not make a document invalid.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    /// All blocking errors and non-blocking warnings in validation order.
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// Returns true when no blocking errors were reported.
    pub fn is_valid(&self) -> bool {
        !self
            .issues
            .iter()
            .any(|issue| issue.severity == ValidationSeverity::Error)
    }

    /// Returns the number of blocking errors in this report.
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Error)
            .count()
    }

    /// Returns the number of non-blocking warnings in this report.
    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Warning)
            .count()
    }

    /// Iterates over blocking errors, preserving their report order.
    pub fn errors(&self) -> impl Iterator<Item = &ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Error)
    }

    /// Iterates over non-blocking warnings, preserving their report order.
    pub fn warnings(&self) -> impl Iterator<Item = &ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Warning)
    }
}

fn expected_namespace(name: &str) -> &'static str {
    match name {
        "AccountingSupplierParty"
        | "AccountingCustomerParty"
        | "Party"
        | "PartyName"
        | "PartyLegalEntity"
        | "PostalAddress"
        | "Country"
        | "Contact"
        | "PaymentMeans"
        | "OrderReference"
        | "InvoicePeriod"
        | "AdditionalDocumentReference"
        | "Attachment"
        | "ExternalReference"
        | "DocumentReference"
        | "InvoiceDocumentReference"
        | "PartyTaxScheme"
        | "TaxRepresentativeParty"
        | "Delivery"
        | "DeliveryLocation"
        | "Address"
        | "PaymentMandate"
        | "PayeeFinancialAccount"
        | "PayerFinancialAccount"
        | "FinancialInstitutionBranch"
        | "CardAccount"
        | "PartyIdentification"
        | "PayeeParty"
        | "Item"
        | "Price"
        | "ClassifiedTaxCategory"
        | "AllowanceCharge"
        | "TaxTotal"
        | "LegalMonetaryTotal"
        | "InvoiceLine"
        | "CreditNoteLine"
        | "SubInvoiceLine"
        | "SubCreditNoteLine"
        | "WithholdingTaxTotal"
        | "ItemPriceExtension"
        | "PrepaidPayment"
        | "TaxSubtotal"
        | "TaxCategory"
        | "TaxScheme" => CAC_NS,
        _ => CBC_NS,
    }
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    let namespace = expected_namespace(name);
    node.children().find(|n| {
        n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(namespace)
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
    let (negative, raw) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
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

fn optional_cents(
    root: Node,
    path: &[&str],
    label: &str,
    errors: &mut Vec<String>,
) -> Result<Option<i64>, ()> {
    let Some(node) = find_path(root, path) else {
        return Ok(None);
    };

    let amount = node.text().and_then(|value| parse_cents(value.trim()));
    match amount {
        Some(value) => Ok(Some(value)),
        None => {
            errors.push(format!(
                "{label}: поле присутствует, но содержит некорректную денежную сумму"
            ));
            Err(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Money {
    amount_cents: i64,
    currency: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TaxSubtotalData {
    taxable_amount: Option<Money>,
    tax_amount: Option<Money>,
    category_code: Option<String>,
    percent: Option<String>,
    tax_scheme: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TaxTotalData {
    tax_amount: Option<Money>,
    subtotals: Vec<TaxSubtotalData>,
}

fn extract_money(node: Node) -> Option<Money> {
    let amount_cents = parse_cents(node.text()?.trim())?;
    Some(Money {
        amount_cents,
        currency: node.attribute("currencyID").map(str::to_owned),
    })
}

fn validate_duplicate_monetary_elements(root: Node, errors: &mut Vec<String>) {
    for parent in root.descendants().filter(|node| node.is_element()) {
        let mut seen = std::collections::HashSet::new();
        for child in parent.children().filter(|node| {
            node.is_element()
                && node.tag_name().namespace() == Some(CBC_NS)
                && node.tag_name().name().ends_with("Amount")
        }) {
            let name = child.tag_name().name();
            if !seen.insert(name) {
                errors.push(format!(
                    "{}: повторяется денежный элемент {name}",
                    parent.tag_name().name()
                ));
            }
        }
    }

    for name in ["DocumentCurrencyCode", "TaxCurrencyCode"] {
        let count = root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == name
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if count > 1 {
            errors.push(format!("{name}: элемент не должен повторяться"));
        }
    }
}

fn valid_currency_code(value: &str) -> bool {
    value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_uppercase())
}

fn validate_currency_attributes(
    root: Node,
    document_currency: Option<&str>,
    tax_currency: Option<&str>,
    is_peppol: bool,
    errors: &mut Vec<String>,
) {
    if let Some(currency) = document_currency {
        if !valid_currency_code(currency) {
            errors.push(format!(
                "DocumentCurrencyCode содержит некорректный код валюты: {currency}"
            ));
        }
    }

    if let Some(currency) = tax_currency {
        if !valid_currency_code(currency) {
            errors.push(format!(
                "TaxCurrencyCode содержит некорректный код валюты: {currency}"
            ));
        } else if document_currency == Some(currency) {
            errors.push("TaxCurrencyCode должен отличаться от DocumentCurrencyCode".to_string());
        }
    }

    for node in root.descendants().filter(|node| {
        node.is_element()
            && node.tag_name().namespace() == Some(CBC_NS)
            && node.tag_name().name().ends_with("Amount")
    }) {
        let element_name = node.tag_name().name();
        let Some(currency) = node.attribute("currencyID") else {
            errors.push(format!(
                "{element_name}: отсутствует обязательный атрибут currencyID"
            ));
            continue;
        };

        if !valid_currency_code(currency) {
            errors.push(format!(
                "{element_name}: некорректный код currencyID: {currency}"
            ));
            continue;
        }

        let is_document_tax_total = element_name == "TaxAmount"
            && node.parent().is_some_and(|parent| {
                parent.tag_name().name() == "TaxTotal"
                    && parent.tag_name().namespace() == Some(CAC_NS)
                    && parent.parent() == Some(root)
            });
        let is_document_tax_total_without_subtotals = is_document_tax_total
            && node.parent().is_some_and(|parent| {
                !parent.children().any(|child| {
                    child.is_element()
                        && child.tag_name().name() == "TaxSubtotal"
                        && child.tag_name().namespace() == Some(CAC_NS)
                })
            });

        // PEPPOL-EN16931-R051 narrows the accounting-currency exception to
        // BT-111 (the separate TaxTotal without TaxSubtotal). Preserve the
        // pre-existing generic/XRechnung behavior outside the Peppol profile.
        let accounting_currency_exception = is_document_tax_total
            && (!is_peppol || is_document_tax_total_without_subtotals)
            && tax_currency.is_some_and(|tax| currency == tax);
        let allowed = currency == document_currency.unwrap_or("") || accounting_currency_exception;

        if !allowed {
            let expected = if is_document_tax_total {
                match (document_currency, tax_currency) {
                    (Some(document), Some(tax)) => format!("{document} или {tax}"),
                    (Some(document), None) => document.to_string(),
                    _ => "валюта документа".to_string(),
                }
            } else {
                document_currency.unwrap_or("валюта документа").to_string()
            };
            errors.push(format!(
                "{element_name}: currencyID={currency} не соответствует ожидаемой валюте ({expected})"
            ));
        }
    }
}

fn validate_peppol_tax_currency_rules(
    root: Node,
    profile: &ProfileDetection,
    tax_currency: Option<&str>,
    tax_currency_present: bool,
    document_currency: Option<&str>,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let tax_totals: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxTotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();
    let with_subtotals = tax_totals
        .iter()
        .filter(|total| child(**total, "TaxSubtotal").is_some())
        .count();
    let without_subtotals = tax_totals.len() - with_subtotals;

    // PEPPOL-EN16931-R053
    if with_subtotals != 1 {
        errors.push(format!(
            "PEPPOL-EN16931-R053: требуется ровно один TaxTotal с TaxSubtotal; найдено {with_subtotals}"
        ));
    }

    // PEPPOL-EN16931-R054
    let expected_without_subtotals = usize::from(tax_currency_present);
    if without_subtotals != expected_without_subtotals {
        errors.push(format!(
            "PEPPOL-EN16931-R054: TaxTotal без TaxSubtotal должно быть {expected_without_subtotals}; найдено {without_subtotals}"
        ));
    }

    // PEPPOL-EN16931-R055. XPath operational-sign comparison treats zero
    // as both non-negative and non-positive, so zero matches either sign.
    let Some(tax_currency) = tax_currency else {
        return;
    };
    let amount_for_currency = |currency: &str| -> Option<i64> {
        tax_totals.iter().find_map(|total| {
            child(*total, "TaxAmount")
                .filter(|amount| amount.attribute("currencyID") == Some(currency))
                .and_then(|amount| amount.text())
                .and_then(|value| parse_cents(value.trim()))
        })
    };
    let accounting_tax = amount_for_currency(tax_currency);
    let document_tax = document_currency.and_then(amount_for_currency);
    match (accounting_tax, document_tax) {
        (Some(accounting), Some(document))
            if (accounting <= 0 && document <= 0) || (accounting >= 0 && document >= 0) => {}
        _ => errors.push(
            "PEPPOL-EN16931-R055: итоговые суммы НДС в валюте документа и учётной валюте должны иметь одинаковый знак"
                .to_string(),
        ),
    }
}

fn normalize_xml_space(value: &str) -> String {
    value
        .split(|character| matches!(character, ' ' | '\t' | '\n' | '\r'))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn xml_node_string_value(node: Node) -> String {
    node.descendants()
        .filter(|descendant| descendant.is_text())
        .filter_map(|descendant| descendant.text())
        .collect()
}

fn is_valid_greek_tin(value: &str) -> bool {
    let digits: Vec<u32> = value
        .chars()
        .take(9)
        .map(|character| character.to_digit(10))
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default();
    if digits.len() != 9 {
        return false;
    }

    const WEIGHTS: [u32; 8] = [256, 128, 64, 32, 16, 8, 4, 2];
    let checksum = digits[..8]
        .iter()
        .zip(WEIGHTS)
        .map(|(digit, weight)| digit * weight)
        .sum::<u32>();
    (checksum % 11) % 10 == digits[8]
}

fn is_xpath_nonnegative_integer(value: &str) -> bool {
    let normalized = normalize_xml_space(value);
    let (negative, digits) = if let Some(rest) = normalized.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = normalized.strip_prefix('+') {
        (false, rest)
    } else {
        (false, normalized.as_str())
    };

    !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && (!negative || digits.bytes().all(|byte| byte == b'0'))
}

fn is_greek_date_component(value: &str, minimum: u32, maximum: u32) -> bool {
    (1..=2).contains(&value.len())
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value
            .parse::<u32>()
            .is_ok_and(|number| (minimum..=maximum).contains(&number))
}

fn greek_invoice_id_date_matches(value: &str, issue_date: &str) -> bool {
    let normalized = normalize_xml_space(value);
    if normalized.is_empty() {
        return false;
    }

    let id_parts: Vec<_> = value.split('/').collect();
    let issue_parts: Vec<_> = issue_date.split('-').collect();
    if id_parts.len() < 3 || issue_parts.len() != 3 {
        return false;
    }

    let day = id_parts[0];
    let month = id_parts[1];
    let year = id_parts[2];

    is_greek_date_component(day, 1, 31)
        && is_greek_date_component(month, 1, 12)
        && year.len() == 4
        && (year.starts_with("19") || year.starts_with("20"))
        && year.bytes().all(|byte| byte.is_ascii_digit())
        && year == issue_parts[0]
        && month == issue_parts[1]
        && day == issue_parts[2]
}

fn greek_vat_company_ids(container: Node) -> Vec<String> {
    container
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyTaxScheme"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .filter(|tax_scheme| {
            child(*tax_scheme, "TaxScheme")
                .and_then(|scheme| child(scheme, "ID"))
                .map(xml_node_string_value)
                .as_deref()
                == Some("VAT")
        })
        .filter_map(|tax_scheme| child(tax_scheme, "CompanyID"))
        .map(xml_node_string_value)
        .collect()
}

fn validate_peppol_greek_supplier_rules(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    let supplier_country = supplier_country(root, supplier).unwrap_or_default();
    if !matches!(supplier_country.as_str(), "GR" | "EL") {
        return;
    }

    // GR-R-002 tests raw string length; whitespace-only PartyName/Name is
    // therefore non-empty according to the published XPath assertion.
    let supplier_name = find_path(supplier, &["PartyName", "Name"])
        .map(xml_node_string_value)
        .unwrap_or_default();
    if supplier_name.is_empty() {
        errors.push("GR-R-002: греческий поставщик должен предоставить PartyName/Name".to_string());
    }

    // GR-R-003 applies to each CompanyID in a VAT PartyTaxScheme. The
    // TaxScheme ID is normalized, but the CompanyID prefix and TIN are not.
    for party_tax_scheme in supplier.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PartyTaxScheme"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let tax_scheme_id = child(party_tax_scheme, "TaxScheme")
            .and_then(|scheme| child(scheme, "ID"))
            .map(xml_node_string_value)
            .map(|value| normalize_xml_space(&value))
            .unwrap_or_default();
        if tax_scheme_id != "VAT" {
            continue;
        }

        for company_id in party_tax_scheme.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "CompanyID"
                && node.tag_name().namespace() == Some(CBC_NS)
        }) {
            let value = xml_node_string_value(company_id);
            let prefix: String = value.chars().take(2).collect();
            let tin: String = value.chars().skip(2).collect();
            if prefix != "EL" || !is_valid_greek_tin(&tin) {
                errors.push(
                    "GR-R-003: VAT CompanyID греческого поставщика должен начинаться с EL и содержать действительный TIN"
                        .to_string(),
                );
            }
        }
    }

    // GR-R-004-1 and GR-R-004-2 apply only when the seller's postal
    // country is exactly GR (in addition to the Greek sender variable).
    if party_postal_country(supplier).as_deref() == Some("GR") {
        let mark_references: Vec<Node> = root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "AdditionalDocumentReference"
                    && node.tag_name().namespace() == Some(CAC_NS)
                    && child(*node, "DocumentDescription")
                        .map(xml_node_string_value)
                        .as_deref()
                        == Some("##M.AR.K##")
            })
            .collect();

        if mark_references.len() != 1 {
            errors.push(
                "GR-R-004-1: для греческого поставщика требуется ровно одна ссылка MARK (##M.AR.K##)"
                    .to_string(),
            );
        }

        // The published XPath regex is intentionally not end-anchored:
        // any ID beginning with an ASCII digit 1–9 passes this pattern.
        for reference in mark_references {
            if let Some(identifier) = child(reference, "ID") {
                let value = xml_node_string_value(identifier);
                if !value
                    .as_bytes()
                    .first()
                    .is_some_and(|byte| (b'1'..=b'9').contains(byte))
                {
                    errors.push(
                        "GR-R-004-2: MARK ID должен начинаться с положительной цифры".to_string(),
                    );
                }
            }
        }
    }

    // GR-R-005: buyer PartyName/Name uses raw string-length, not normalize-space.
    if let Some(customer) = find_path(root, &["AccountingCustomerParty", "Party"]) {
        let buyer_name = find_path(customer, &["PartyName", "Name"])
            .map(xml_node_string_value)
            .unwrap_or_default();
        if buyer_name.is_empty() {
            errors.push(
                "GR-R-005: для греческого поставщика требуется PartyName/Name покупателя"
                    .to_string(),
            );
        }

        // GR-R-006 applies only when both country variables resolve to Greece.
        let customer_country = customer_country(customer).unwrap_or_default();
        if matches!(customer_country.as_str(), "GR" | "EL") {
            let vat_company_ids: Vec<Node> = customer
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "PartyTaxScheme"
                        && node.tag_name().namespace() == Some(CAC_NS)
                        && child(*node, "TaxScheme")
                            .and_then(|scheme| child(scheme, "ID"))
                            .map(xml_node_string_value)
                            .map(|value| normalize_xml_space(&value))
                            .as_deref()
                            == Some("VAT")
                })
                .flat_map(|party_tax_scheme| {
                    party_tax_scheme.children().filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "CompanyID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                })
                .collect();

            let valid_buyer_vat = vat_company_ids.len() == 1 && {
                let value = xml_node_string_value(vat_company_ids[0]);
                value.starts_with("EL") && is_valid_greek_tin(&value[2..])
            };
            if !valid_buyer_vat {
                errors.push(
                    "GR-R-006: для греческого покупателя требуется ровно один действительный VAT CompanyID с префиксом EL"
                        .to_string(),
                );
            }
        }
    }

    // GR-R-008-2 limits invoice URL references for a Greek sender whose
    // seller postal-country identifier is exactly GR.
    if party_postal_country(supplier).as_deref() == Some("GR") {
        let invoice_url_count = root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "AdditionalDocumentReference"
                    && node.tag_name().namespace() == Some(CAC_NS)
                    && child(*node, "DocumentDescription")
                        .map(xml_node_string_value)
                        .as_deref()
                        == Some("##INVOICE|URL##")
            })
            .count();
        if invoice_url_count > 1 {
            errors.push(
                "GR-R-008-2: греческий документ не должен содержать более одной ссылки на URL счёта"
                    .to_string(),
            );
        }
    }

    // GR-R-008-3 applies to each invoice URL reference for a Greek sender;
    // unlike GR-R-008-2, its context does not require seller postal GR.
    for reference in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "AdditionalDocumentReference"
            && node.tag_name().namespace() == Some(CAC_NS)
            && child(*node, "DocumentDescription")
                .map(xml_node_string_value)
                .as_deref()
                == Some("##INVOICE|URL##")
    }) {
        let uri = find_path(reference, &["Attachment", "ExternalReference", "URI"])
            .map(xml_node_string_value)
            .map(|value| normalize_xml_space(&value))
            .unwrap_or_default();
        if uri.is_empty() {
            errors.push(
                "GR-R-008-3: для ссылки ##INVOICE|URL## требуется непустой ExternalReference/URI"
                    .to_string(),
            );
        }
    }
    // GR-R-009: a Greek sender's existing EndpointID must use scheme 9933
    // and contain a valid Greek TIN. The value is not whitespace-normalized.
    if let Some(endpoint_id) = child(supplier, "EndpointID") {
        let scheme_id = endpoint_id.attribute("schemeID").unwrap_or_default();
        let value = xml_node_string_value(endpoint_id);
        if scheme_id != "9933" || !is_valid_greek_tin(&value) {
            errors.push(
                "GR-R-009: EndpointID греческого поставщика должен иметь schemeID=9933 и содержать действительный TIN"
                    .to_string(),
            );
        }
    }

    // GR-R-010 applies only when both supplier and customer country variables
    // resolve to Greece.
    if let Some(customer) = find_path(root, &["AccountingCustomerParty", "Party"]) {
        let customer_country = customer_country(customer).unwrap_or_default();
        if matches!(customer_country.as_str(), "GR" | "EL") {
            if let Some(endpoint_id) = child(customer, "EndpointID") {
                let scheme_id = endpoint_id.attribute("schemeID").unwrap_or_default();
                let value = xml_node_string_value(endpoint_id);
                if scheme_id != "9933" || !is_valid_greek_tin(&value) {
                    errors.push(
                        "GR-R-010: EndpointID греческого покупателя должен иметь schemeID=9933 и содержать действительный TIN"
                            .to_string(),
                    );
                }
            }
        }
    }
}

fn is_valid_icelandic_xs_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || !bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
    {
        return false;
    }
    let Some(year) = value[0..4].parse::<u32>().ok() else {
        return false;
    };
    let Some(month) = value[5..7].parse::<u32>().ok() else {
        return false;
    };
    let Some(day) = value[8..10].parse::<u32>().ok() else {
        return false;
    };
    if year == 0 || !(1..=12).contains(&month) {
        return false;
    }
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days_in_month).contains(&day)
}

fn xpath_decimal_sign(value: &str) -> Option<std::cmp::Ordering> {
    let normalized = normalize_xml_space(value);
    let (negative, raw) = match normalized.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, normalized.strip_prefix('+').unwrap_or(&normalized)),
    };
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    if (whole.is_empty() && fraction.is_empty())
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let is_zero = whole
        .bytes()
        .chain(fraction.bytes())
        .all(|byte| byte == b'0');
    Some(if is_zero {
        std::cmp::Ordering::Equal
    } else if negative {
        std::cmp::Ordering::Less
    } else {
        std::cmp::Ordering::Greater
    })
}

fn has_nl_company_identifier_scheme(company_id: Node) -> bool {
    let has_allowed_scheme = company_id.attribute("schemeID").is_some_and(|schemes| {
        schemes
            .split_ascii_whitespace()
            .any(|scheme| matches!(scheme, "0106" | "0190"))
    });
    let has_value = !normalize_xml_space(&xml_node_string_value(company_id)).is_empty();
    has_allowed_scheme && has_value
}

fn is_valid_norwegian_organization_number(number: &str) -> bool {
    if number.len() != 9
        || !number.bytes().all(|byte| byte.is_ascii_digit())
        || !number.bytes().any(|byte| byte != b'0')
    {
        return false;
    }

    // Brønnøysundregistrene MOD-11 weights, applied left-to-right
    // to the first eight digits of the nine-digit organization number.
    const WEIGHTS: [u32; 8] = [3, 2, 7, 6, 5, 4, 3, 2];
    let weighted_sum: u32 = number
        .bytes()
        .take(8)
        .zip(WEIGHTS)
        .map(|(digit, weight)| u32::from(digit - b'0') * weight)
        .sum();
    let remainder = weighted_sum % 11;
    let check_digit = 11 - remainder;

    // A check digit of 10 is not representable; 11 maps to zero.
    if check_digit == 10 {
        return false;
    }
    let expected = if check_digit == 11 { 0 } else { check_digit };
    u32::from(number.as_bytes()[8] - b'0') == expected
}

fn validate_peppol_norwegian_rules(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    if supplier_country(root, supplier).as_deref() != Some("NO") {
        return;
    }

    // NO-R-001's official XPath deliberately does not require a VAT ID to
    // exist or require a non-NO VAT identifier to be rewritten. It validates
    // VAT CompanyID values that actually start with the NO country prefix.
    let norwegian_vat_ids: Vec<String> = supplier
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyTaxScheme"
                && node.tag_name().namespace() == Some(CAC_NS)
                && child(*node, "TaxScheme")
                    .and_then(|scheme| child(scheme, "ID"))
                    .map(xml_node_string_value)
                    .map(|value| normalize_xml_space(&value))
                    .as_deref()
                    == Some("VAT")
        })
        .filter_map(|tax_scheme| child(tax_scheme, "CompanyID"))
        .map(xml_node_string_value)
        .filter(|identifier| identifier.starts_with("NO"))
        .collect();

    if norwegian_vat_ids.iter().any(|identifier| {
        let Some(number_and_suffix) = identifier.strip_prefix("NO") else {
            return false;
        };
        let Some(number) = number_and_suffix.strip_suffix("MVA") else {
            return true;
        };
        !is_valid_norwegian_organization_number(number)
    }) {
        errors.push(
            "NO-R-001: VAT-nummer for norsk leverandør må ha format NO + gyldig ni-sifret organisasjonsnummer + MVA (MOD-11)"
                .to_string(),
        );
    }
}

fn validate_peppol_netherlands_rules(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    let supplier_is_nl = supplier_country(root, supplier).as_deref() == Some("NL");
    if !supplier_is_nl {
        return;
    }

    let customer = find_path(root, &["AccountingCustomerParty", "Party"]);
    let customer_is_nl =
        customer.is_some_and(|party| customer_country(party).as_deref() == Some("NL"));

    // NL-R-001: the official context is CreditNoteTypeCode, and the test
    // requires the invoice-reference ID element to exist (not non-empty text).
    if is_credit_note
        && find_path(
            root,
            &["BillingReference", "InvoiceDocumentReference", "ID"],
        )
        .is_none()
    {
        errors.push(
            "NL-R-001: per una nota di credito olandese è richiesto il riferimento alla fattura precedente"
                .to_string(),
        );
    }

    // NL-R-002: the Schematron context selects existing seller PostalAddress
    // groups; each selected group must contain all three child elements.
    for address in supplier.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PostalAddress"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        if child(address, "StreetName").is_none()
            || child(address, "CityName").is_none()
            || child(address, "PostalZone").is_none()
        {
            errors.push(
                "NL-R-002: l'indirizzo del fornitore olandese deve contenere StreetName, CityName e PostalZone"
                    .to_string(),
            );
        }
    }

    // NL-R-003: only existing PartyLegalEntity/CompanyID elements are in
    // the official assertion context; schemeID must contain 0106 or 0190.
    for company_id in supplier
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyLegalEntity"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .filter_map(|legal_entity| child(legal_entity, "CompanyID"))
    {
        if !has_nl_company_identifier_scheme(company_id) {
            errors.push(
                "NL-R-003: CompanyID dell'entità legale del fornitore deve avere schemeID 0106 o 0190 e un valore non vuoto"
                    .to_string(),
            );
        }
    }

    if customer_is_nl {
        if let Some(customer) = customer {
            // NL-R-004: the assertion runs for each existing buyer PostalAddress.
            for address in customer.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PostalAddress"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                if child(address, "StreetName").is_none()
                    || child(address, "CityName").is_none()
                    || child(address, "PostalZone").is_none()
                {
                    errors.push(
                        "NL-R-004: l'indirizzo del cliente olandese deve contenere StreetName, CityName e PostalZone"
                            .to_string(),
                    );
                }
            }

            // NL-R-005: like NL-R-003, this checks every existing CompanyID.
            for company_id in customer
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "PartyLegalEntity"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .filter_map(|legal_entity| child(legal_entity, "CompanyID"))
            {
                if !has_nl_company_identifier_scheme(company_id) {
                    errors.push(
                        "NL-R-005: CompanyID dell'entità legale del cliente deve avere schemeID 0106 o 0190 e un valore non vuoto"
                            .to_string(),
                    );
                }
            }
        }
    }

    // NL-R-006: taxRepresentativeCountryIsNL uses the representative's VAT
    // country prefix with postal-country fallback, like the general country
    // variable family. The assertion context selects existing addresses.
    if let Some(representative) = find_path(root, &["TaxRepresentativeParty"]) {
        let representative_is_nl = party_vat_country_prefix(representative)
            .or_else(|| party_postal_country(representative))
            .as_deref()
            == Some("NL");
        if representative_is_nl {
            for address in representative.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PostalAddress"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                if child(address, "StreetName").is_none()
                    || child(address, "CityName").is_none()
                    || child(address, "PostalZone").is_none()
                {
                    errors.push(
                        "NL-R-006: l'indirizzo del rappresentante fiscale olandese deve contenere StreetName, CityName e PostalZone"
                            .to_string(),
                    );
                }
            }
        }
    }

    // NL-R-007: payment is required only when the payable amount represents
    // a customer-to-supplier payment. The XPath sign exception differs for
    // Invoice and CreditNote and is intentionally evaluated per monetary total.
    for monetary_total in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "LegalMonetaryTotal"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let payable_sign = child(monetary_total, "PayableAmount")
            .and_then(|amount| amount.text())
            .and_then(xpath_decimal_sign);
        let no_customer_payment = match (is_invoice, is_credit_note, payable_sign) {
            (true, false, Some(sign)) => sign != std::cmp::Ordering::Greater,
            (false, true, Some(sign)) => sign != std::cmp::Ordering::Less,
            _ => false,
        };
        if !no_customer_payment
            && !root.children().any(|node| {
                node.is_element()
                    && node.tag_name().name() == "PaymentMeans"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
        {
            errors.push(
                "NL-R-007: per un pagamento dal cliente al fornitore olandese è richiesto PaymentMeans"
                    .to_string(),
            );
        }
    }

    // NL-R-008: every PaymentMeans in the NL/NL context must use one of the
    // six explicitly permitted payment means codes.
    if customer_is_nl {
        for payment_means in root.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PaymentMeans"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let code = child(payment_means, "PaymentMeansCode")
                .map(xml_node_string_value)
                .map(|value| normalize_xml_space(&value))
                .unwrap_or_default();
            if !matches!(code.as_str(), "30" | "48" | "49" | "57" | "58" | "59") {
                errors.push(
                    "NL-R-008: il codice PaymentMeansCode per operazioni NL/NL deve essere 30, 48, 49, 57, 58 o 59"
                        .to_string(),
                );
            }
        }
    }

    // NL-R-009: each line-level order reference requires the document-level
    // OrderReference/ID element to exist; its text need not be non-empty.
    let has_order_line_reference = root.descendants().any(|node| {
        node.is_element()
            && node.tag_name().name() == "OrderLineReference"
            && node.tag_name().namespace() == Some(CAC_NS)
            && child(node, "LineID").is_some()
    });
    if has_order_line_reference && find_path(root, &["OrderReference", "ID"]).is_none() {
        errors.push(
            "NL-R-009: se è presente OrderLineReference/LineID è richiesto OrderReference/ID a livello documento"
                .to_string(),
        );
    }
}

fn validate_peppol_italian_rules(root: Node, profile: &ProfileDetection, errors: &mut Vec<String>) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    if supplier_country(root, supplier).as_deref() != Some("IT") {
        return;
    }

    // IT-R-001 applies to every seller PartyTaxScheme whose normalized
    // TaxScheme ID is not VAT. CompanyID must normalize to 11–16 uppercase
    // ASCII alphanumeric characters.
    for party_tax_scheme in supplier.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PartyTaxScheme"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let tax_scheme_id = child(party_tax_scheme, "TaxScheme")
            .and_then(|scheme| child(scheme, "ID"))
            .map(xml_node_string_value)
            .map(|value| normalize_xml_space(&value))
            .unwrap_or_default();
        if tax_scheme_id == "VAT" {
            continue;
        }

        let company_id = child(party_tax_scheme, "CompanyID")
            .map(xml_node_string_value)
            .map(|value| normalize_xml_space(&value))
            .unwrap_or_default();
        let valid = (11..=16).contains(&company_id.len())
            && company_id
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
        if !valid {
            errors.push(
                "IT-R-001: per il fornitore italiano CompanyID non-VAT deve contenere da 11 a 16 caratteri alfanumerici maiuscoli"
                    .to_string(),
            );
        }
    }

    // IT-R-002..IT-R-004 are element-presence assertions; empty elements
    // satisfy the published XPath.
    let seller_address = find_path(supplier, &["PostalAddress"]);
    let has_street = seller_address.is_some_and(|address| child(address, "StreetName").is_some());
    let has_city = seller_address.is_some_and(|address| child(address, "CityName").is_some());
    let has_postal_zone =
        seller_address.is_some_and(|address| child(address, "PostalZone").is_some());

    if !has_street {
        errors.push("IT-R-002: il fornitore italiano deve indicare StreetName".to_string());
    }
    if !has_city {
        errors.push("IT-R-003: il fornitore italiano deve indicare CityName".to_string());
    }
    if !has_postal_zone {
        errors.push("IT-R-004: il fornitore italiano deve indicare PostalZone".to_string());
    }
}

fn validate_peppol_icelandic_rules(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    if supplier_country(root, supplier).as_deref() != Some("IS") {
        return;
    }

    // IS-R-002: any seller legal CompanyID with schemeID 0196 satisfies
    // the published existence + attribute assertion.
    let seller_has_kennitala = party_legal_entity_company_ids(supplier)
        .iter()
        .any(|company_id| company_id.attribute("schemeID") == Some("0196"));
    if !seller_has_kennitala {
        errors.push(
            "IS-R-002: seljanda þarf að fylgja íslensk kennitala með schemeID=0196".to_string(),
        );
    }

    // IS-R-003 checks element existence, not non-empty text.
    let seller_address = find_path(supplier, &["PostalAddress"]);
    if !seller_address.is_some_and(|address| {
        child(address, "StreetName").is_some() && child(address, "PostalZone").is_some()
    }) {
        errors.push(
            "IS-R-003: heimilisfang íslensks seljanda þarf StreetName og PostalZone".to_string(),
        );
    }

    if let Some(customer) = find_path(root, &["AccountingCustomerParty", "Party"]) {
        if customer_country(customer).as_deref() == Some("IS") {
            let buyer_has_kennitala = party_legal_entity_company_ids(customer)
                .iter()
                .any(|company_id| company_id.attribute("schemeID") == Some("0196"));
            if !buyer_has_kennitala {
                errors.push(
                    "IS-R-004: við íslenskan kaupanda þarf að fylgja kennitala með schemeID=0196"
                        .to_string(),
                );
            }

            let buyer_address = find_path(customer, &["PostalAddress"]);
            if !buyer_address.is_some_and(|address| {
                child(address, "StreetName").is_some() && child(address, "PostalZone").is_some()
            }) {
                errors.push(
                    "IS-R-005: heimilisfang íslensks kaupanda þarf StreetName og PostalZone"
                        .to_string(),
                );
            }
        }
    }
    // IS-R-006 and IS-R-007: every matching payment means group must carry
    // a 12-character account identifier after XML normalize-space.
    for payment_means in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PaymentMeans"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let payment_code = child(payment_means, "PaymentMeansCode")
            .map(xml_node_string_value)
            .unwrap_or_default();
        let rule_code = match payment_code.as_str() {
            "9" => Some("IS-R-006"),
            "42" => Some("IS-R-007"),
            _ => None,
        };
        if let Some(rule_code) = rule_code {
            let account_id = find_path(payment_means, &["PayeeFinancialAccount", "ID"])
                .map(xml_node_string_value)
                .map(|value| normalize_xml_space(&value))
                .unwrap_or_default();
            if account_id.chars().count() != 12 {
                errors.push(format!(
                    "{rule_code}: íslenskur greiðslumáti {payment_code} þarf PayeeFinancialAccount/ID með lengd 12"
                ));
            }
        }
    }

    // IS-R-008..IS-R-010 apply when an EINDAGI supporting reference exists.
    let eindagi_references: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AdditionalDocumentReference"
                && node.tag_name().namespace() == Some(CAC_NS)
                && child(*node, "DocumentDescription")
                    .map(xml_node_string_value)
                    .as_deref()
                    == Some("EINDAGI")
        })
        .collect();
    if !eindagi_references.is_empty() {
        let due_date = child(root, "DueDate")
            .map(xml_node_string_value)
            .unwrap_or_default();
        if child(root, "DueDate").is_none() {
            errors.push("IS-R-009: ef EINDAGI fylgir þarf DueDate á reikningnum".to_string());
        }

        for reference in eindagi_references {
            let eindagi_date = child(reference, "ID")
                .map(xml_node_string_value)
                .unwrap_or_default();
            if !is_valid_icelandic_xs_date(&eindagi_date) {
                errors.push(
                    "IS-R-008: EINDAGI ID þarf að vera gild dagsetning á sniðinu YYYY-MM-DD"
                        .to_string(),
                );
            }

            if is_valid_icelandic_xs_date(&due_date)
                && is_valid_icelandic_xs_date(&eindagi_date)
                && eindagi_date < due_date
            {
                errors
                    .push("IS-R-010: EINDAGI dagsetning má ekki vera fyrr en DueDate".to_string());
            }
        }
    }
}

fn validate_peppol_greek_invoice_id_rules(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    let supplier_country = supplier_country(root, supplier).unwrap_or_default();
    if !matches!(supplier_country.as_str(), "GR" | "EL") {
        return;
    }

    let invoice_id = child(root, "ID")
        .map(xml_node_string_value)
        .unwrap_or_default();
    let segments: Vec<&str> = if invoice_id.is_empty() {
        Vec::new()
    } else {
        invoice_id.split('|').collect()
    };

    if segments.len() != 6 {
        errors.push(
            "GR-R-001-1: идентификатор греческого счёта должен состоять ровно из 6 сегментов"
                .to_string(),
        );
    }

    let first_segment = segments.first().copied().unwrap_or("");
    let normalized_first = normalize_xml_space(first_segment);
    let supplier_vat_ids = greek_vat_company_ids(supplier);
    let tax_representative_vat_ids = find_path(root, &["TaxRepresentativeParty"])
        .map(greek_vat_company_ids)
        .unwrap_or_default();
    let matches_supplier_or_tax_representative = supplier_vat_ids
        .iter()
        .chain(tax_representative_vat_ids.iter())
        .any(|company_id| company_id.chars().skip(2).take(9).collect::<String>() == first_segment);

    if normalized_first.chars().count() != 9
        || !is_valid_greek_tin(first_segment)
        || !matches_supplier_or_tax_representative
    {
        errors.push(
            "GR-R-001-2: первый сегмент должен быть действительным 9-значным греческим TIN поставщика или налогового представителя"
                .to_string(),
        );
    }

    let second_segment = segments.get(1).copied().unwrap_or("");
    let issue_date = child(root, "IssueDate")
        .map(xml_node_string_value)
        .unwrap_or_default();
    if !greek_invoice_id_date_matches(second_segment, &issue_date) {
        errors.push(
            "GR-R-001-3: второй сегмент должен содержать дату, совпадающую с IssueDate в формате DD/MM/YYYY"
                .to_string(),
        );
    }

    let third_segment = segments.get(2).copied().unwrap_or("");
    if !is_xpath_nonnegative_integer(third_segment) {
        errors
            .push("GR-R-001-4: третий сегмент должен быть целым числом не меньше нуля".to_string());
    }

    if segments.get(4).is_none_or(|segment| segment.is_empty()) {
        errors.push("GR-R-001-6: пятый сегмент не должен быть пустым".to_string());
    }
    if segments.get(5).is_none_or(|segment| segment.is_empty()) {
        errors.push("GR-R-001-7: шестой сегмент не должен быть пустым".to_string());
    }
}

fn profile_identifier_counts(root: Node) -> (usize, usize) {
    let customization_id_count = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "CustomizationID"
                && node.tag_name().namespace() == Some(CBC_NS)
        })
        .count();
    let profile_id_count = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "ProfileID"
                && node.tag_name().namespace() == Some(CBC_NS)
        })
        .count();

    (customization_id_count, profile_id_count)
}

fn has_peppol_profile_evidence(root: Node) -> bool {
    let customization_ids: Vec<&str> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "CustomizationID"
                && node.tag_name().namespace() == Some(CBC_NS)
        })
        .filter_map(|node| node.text().map(str::trim).filter(|value| !value.is_empty()))
        .collect();

    if customization_ids
        .iter()
        .any(|value| *value == PEPPOL_CUSTOMIZATION_ID)
    {
        return true;
    }
    if !customization_ids.is_empty() {
        return false;
    }

    root.children().any(|node| {
        node.is_element()
            && node.tag_name().name() == "ProfileID"
            && node.tag_name().namespace() == Some(CBC_NS)
            && node.text().map(str::trim).is_some_and(is_peppol_profile_id)
    })
}

fn validate_peppol_root_cardinality(root: Node, is_credit_note: bool, errors: &mut Vec<String>) {
    let rules: &[(&str, &str)] = if is_credit_note {
        &[
            ("CreditNoteTypeCode", "R205"),
            ("CustomizationID", "R206"),
            ("DocumentCurrencyCode", "R207"),
            ("ProfileID", "R208"),
        ]
    } else {
        &[
            ("InvoiceTypeCode", "R275"),
            ("CustomizationID", "R273"),
            ("DocumentCurrencyCode", "R274"),
            ("ProfileID", "R276"),
        ]
    };

    for (element_name, rule_id) in rules {
        let count = root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == *element_name
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        let type_code_duplicate_is_reported_by_type_validator =
            count > 1 && matches!(*element_name, "InvoiceTypeCode" | "CreditNoteTypeCode");
        if count != 1 && !type_code_duplicate_is_reported_by_type_validator {
            errors.push(format!(
                "PEPPOL-EN16931-{rule_id}: cbc:{element_name} должен присутствовать ровно один раз; найдено {count}"
            ));
        }
    }
}

fn has_unambiguous_profile_identifiers(root: Node) -> bool {
    profile_identifier_counts(root) == (1, 1)
}

fn optional_text(node: Node, path: &[&str]) -> Option<String> {
    find_path(node, path)
        .and_then(|value| value.text())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn validate_credit_note_type_code(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    // EN 16931 BR-CL-01: CreditNoteTypeCode has its own UNTDID 1001 subset.
    // These values are not interchangeable with InvoiceTypeCode values.
    const ALLOWED_CREDIT_NOTE_CODES: &[&str] = &[
        "81", "83", "261", "262", "296", "308", "381", "396", "420", "458", "502", "503", "532",
    ];

    let type_codes: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "CreditNoteTypeCode"
                && node.tag_name().namespace() == Some(CBC_NS)
        })
        .collect();

    // UBL CreditNote syntax and Peppol R205 require exactly one BT-3.
    // The generic mandatory-field check reports the missing (zero) case.
    if type_codes.len() > 1 {
        let rule = if matches!(
            profile,
            ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
        ) {
            "PEPPOL-EN16931-R205"
        } else {
            "R205"
        };
        errors.push(format!(
            "{rule}: CreditNoteTypeCode (BT-3) должен присутствовать ровно один раз"
        ));
        return;
    }

    if let Some(node) = type_codes.first() {
        let code = node.text().unwrap_or_default().trim();
        if code.chars().any(char::is_whitespace) || !ALLOWED_CREDIT_NOTE_CODES.contains(&code) {
            errors.push(format!(
                "BR-CL-01: CreditNoteTypeCode (BT-3) не входит в допустимый список UNTDID 1001 для UBL CreditNote: {code}"
            ));
        }

        // Peppol BIS Billing profiles 01/02 apply the narrower P0101 subset.
        const PEPPOL_CREDIT_NOTE_CODES: &[&str] = &["381", "396", "81", "83", "532"];
        if matches!(
            profile,
            ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
        ) && !PEPPOL_CREDIT_NOTE_CODES.contains(&code)
        {
            errors.push(format!(
                "PEPPOL-EN16931-P0101: CreditNoteTypeCode {code} не разрешён для профиля Peppol BIS Billing 3.0"
            ));
        }
    }
}

fn validate_invoice_type_code(
    root: Node,
    profile: &ProfileDetection,
    peppol_cardinality_checked: bool,
    errors: &mut Vec<String>,
) {
    let type_codes: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "InvoiceTypeCode"
                && node.tag_name().namespace() == Some(CBC_NS)
        })
        .collect();

    // UBL Invoice requires exactly one BT-3. The generic mandatory-field
    // check reports the missing (zero) case; this catches duplicates.
    if type_codes.len() > 1 {
        if peppol_cardinality_checked {
            errors.push(
                "PEPPOL-EN16931-R275: cbc:InvoiceTypeCode должен присутствовать ровно один раз"
                    .to_string(),
            );
        } else {
            errors.push(
                "BR-04: InvoiceTypeCode (BT-3) должен присутствовать ровно один раз".to_string(),
            );
        }
        return;
    }

    let Some(node) = type_codes.first() else {
        return;
    };
    let code = node.text().unwrap_or_default().trim();

    // Peppol BIS Billing 3.0 profiles 01 and 02 apply P0100.
    const PEPPOL_INVOICE_CODES: &[&str] = &[
        "71", "80", "82", "84", "102", "218", "219", "326", "331", "380", "382", "383", "384",
        "386", "388", "389", "393", "395", "553", "575", "623", "780", "817", "870", "875", "876",
        "877",
    ];
    if matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        if code.chars().any(char::is_whitespace) || !PEPPOL_INVOICE_CODES.contains(&code) {
            errors.push(format!(
                "PEPPOL-EN16931-P0100: InvoiceTypeCode {code} не разрешён для профиля Peppol BIS Billing 3.0"
            ));
        } else {
            validate_peppol_invoice_type_country_restrictions(root, code, errors);
        }
    }
}

fn party_legal_entity_company_ids<'a, 'i>(party: Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    party
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyLegalEntity"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .filter_map(|legal_entity| child(legal_entity, "CompanyID"))
        .collect()
}

fn party_vat_country_prefix(party: Node) -> Option<String> {
    let vat_scheme = party.children().find(|node| {
        node.is_element()
            && node.tag_name().name() == "PartyTaxScheme"
            && node.tag_name().namespace() == Some(CAC_NS)
            && optional_text(*node, &["TaxScheme", "ID"]).as_deref() == Some("VAT")
    })?;
    let identifier = optional_text(vat_scheme, &["CompanyID"])?;
    let prefix = identifier.get(..2)?;
    if !prefix.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return None;
    }
    Some(prefix.to_ascii_uppercase())
}

fn party_postal_country(party: Node) -> Option<String> {
    optional_text(party, &["PostalAddress", "Country", "IdentificationCode"])
        .map(|country| country.to_ascii_uppercase())
}

fn supplier_country(root: Node, supplier: Node) -> Option<String> {
    party_vat_country_prefix(supplier)
        .or_else(|| {
            find_path(root, &["TaxRepresentativeParty"])
                .and_then(|representative| party_vat_country_prefix(representative))
        })
        .or_else(|| party_postal_country(supplier))
}

fn customer_country(customer: Node) -> Option<String> {
    party_vat_country_prefix(customer).or_else(|| party_postal_country(customer))
}

fn validate_peppol_invoice_type_country_restrictions(
    root: Node,
    code: &str,
    errors: &mut Vec<String>,
) {
    // PEPPOL-EN16931-P0112 uses postal-address countries for the DE/DE
    // condition. The general supplier/customer country variables use VAT
    // prefixes first, with tax-representative (seller only) and postal
    // country fallbacks, matching the official November 2026 Schematron.
    if !matches!(code, "326" | "384" | "389") {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    let Some(customer) = find_path(root, &["AccountingCustomerParty", "Party"]) else {
        return;
    };

    let supplier_is_de = party_postal_country(supplier).as_deref() == Some("DE");
    let customer_is_de = party_postal_country(customer).as_deref() == Some("DE");
    let supplier_country = supplier_country(root, supplier);
    let customer_country = customer_country(customer);
    let german_pair = supplier_is_de && customer_is_de;
    let slovak_pair =
        supplier_country.as_deref() == Some("SK") && customer_country.as_deref() == Some("SK");

    let allowed = match code {
        "326" | "389" => german_pair,
        "384" => german_pair || slovak_pair,
        _ => true,
    };

    if !allowed {
        errors.push(format!(
            "PEPPOL-EN16931-P0112: InvoiceTypeCode {code} не разрешён; postal DE продавца/покупателя={supplier_is_de}/{customer_is_de}, страны продавца/покупателя={supplier_country:?}/{customer_country:?}"
        ));
    }
}

fn validate_profile_buyer_reference(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    match profile {
        ProfileDetection::Detected(
            ProfileKind::XRechnungStandard | ProfileKind::XRechnungExtension,
        ) => {
            if !has_text(root, &["BuyerReference"]) {
                errors.push("BR-DE-15: отсутствует Buyer reference (BT-10)".to_string());
            }
        }
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3) => {
            if !has_text(root, &["BuyerReference"]) && !has_text(root, &["OrderReference", "ID"]) {
                errors.push(
                    "PEPPOL-EN16931-R003: требуется BuyerReference (BT-10) или OrderReference/ID (BT-13)"
                        .to_string(),
                );
            }
        }
        _ => {}
    }
}

fn validate_peppol_document_notes(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    // PEPPOL-EN16931-R002 counts document-level cbc:Note elements only.
    let note_count = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "Note"
                && node.tag_name().namespace() == Some(CBC_NS)
        })
        .count();
    if note_count <= 1 {
        return;
    }

    let supplier_is_de = find_path(root, &["AccountingSupplierParty", "Party"])
        .and_then(party_postal_country)
        .as_deref()
        == Some("DE");
    let customer_is_de = find_path(root, &["AccountingCustomerParty", "Party"])
        .and_then(party_postal_country)
        .as_deref()
        == Some("DE");

    if !(supplier_is_de && customer_is_de) {
        errors.push(
            "PEPPOL-EN16931-R002: допускается не более одного примечания на уровне документа, кроме случая когда продавец и покупатель находятся в Германии"
                .to_string(),
        );
    }
}

fn is_peppol_document_or_line_allowance_charge(root: Node, node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    if parent == root {
        return true;
    }
    matches!(parent.tag_name().name(), "InvoiceLine" | "CreditNoteLine")
        && parent.tag_name().namespace() == Some(CAC_NS)
        && parent.parent() == Some(root)
}

fn validate_peppol_allowance_charge_rules(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    // R040-R043 apply to document- and line-level AllowanceCharge groups,
    // but not to the separate price-level discount group.
    for (index, allowance) in root
        .descendants()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AllowanceCharge"
                && node.tag_name().namespace() == Some(CAC_NS)
                && is_peppol_document_or_line_allowance_charge(root, *node)
        })
        .enumerate()
    {
        let context = format!("AllowanceCharge {}", index + 1);
        let multiplier = child(allowance, "MultiplierFactorNumeric");
        let base_amount = child(allowance, "BaseAmount");
        let amount = child(allowance, "Amount");

        if multiplier.is_some() && base_amount.is_none() {
            errors.push(format!(
                "PEPPOL-EN16931-R041: {context}: при наличии MultiplierFactorNumeric требуется BaseAmount"
            ));
        }
        if base_amount.is_some() && multiplier.is_none() {
            errors.push(format!(
                "PEPPOL-EN16931-R042: {context}: при наличии BaseAmount требуется MultiplierFactorNumeric"
            ));
        }

        if let (Some(base_node), Some(multiplier_node)) = (base_amount, multiplier) {
            let base = base_node
                .text()
                .and_then(|value| parse_decimal_scaled(value.trim()));
            let percentage = multiplier_node
                .text()
                .and_then(|value| parse_decimal_scaled(value.trim()));
            let actual_cents = match amount {
                Some(node) => node.text().and_then(|value| parse_cents(value.trim())),
                None => Some(0),
            };

            match (base, percentage, actual_cents) {
                (Some((base_value, base_scale)), Some((percent_value, percent_scale)), Some(actual)) => {
                    let denominator = base_scale.checked_mul(percent_scale);
                    let expected_numerator = base_value.checked_mul(percent_value);
                    let actual_numerator = denominator
                        .and_then(|denominator| i128::from(actual).checked_mul(denominator));
                    let difference = expected_numerator
                        .zip(actual_numerator)
                        .and_then(|(expected, actual)| actual.checked_sub(expected))
                        .and_then(i128::checked_abs);
                    let tolerance = denominator.and_then(|value| value.checked_mul(2));

                    match (difference, tolerance) {
                        (Some(difference), Some(tolerance)) if difference <= tolerance => {}
                        (Some(_), Some(_)) => errors.push(format!(
                            "PEPPOL-EN16931-R040: {context}: Amount должен соответствовать BaseAmount × MultiplierFactorNumeric / 100 с допуском 0.02"
                        )),
                        _ => errors.push(format!(
                            "PEPPOL-EN16931-R040: {context}: невозможно безопасно рассчитать сумму скидки/надбавки"
                        )),
                    }
                }
                _ => errors.push(format!(
                    "PEPPOL-EN16931-R040: {context}: BaseAmount, MultiplierFactorNumeric или Amount содержит некорректное значение"
                )),
            }
        }

        let indicator = child(allowance, "ChargeIndicator")
            .and_then(|node| node.text())
            .map(|value| {
                value.trim_matches(|character| matches!(character, ' ' | '\t' | '\n' | '\r'))
            });
        if !matches!(indicator, Some("true" | "false")) {
            errors.push(format!(
                "PEPPOL-EN16931-R043: {context}: ChargeIndicator должен быть true или false"
            ));
        }
    }

    // R044 and R046 apply only to the allowance group nested under cac:Price.
    for price in root.descendants().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "Price"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let Some(allowance) = child(price, "AllowanceCharge") else {
            continue;
        };
        let indicator = child(allowance, "ChargeIndicator")
            .and_then(|node| node.text())
            .map(|value| value.trim_matches([' ', '\t', '\n', '\r']));
        if indicator != Some("false") {
            errors.push(
                "PEPPOL-EN16931-R044: Price/AllowanceCharge ChargeIndicator должен быть false"
                    .to_string(),
            );
        }

        if child(allowance, "BaseAmount").is_some() {
            let price_amount = child(price, "PriceAmount")
                .and_then(|node| node.text())
                .and_then(|value| parse_cents(value.trim()));
            let gross_amount = child(allowance, "BaseAmount")
                .and_then(|node| node.text())
                .and_then(|value| parse_cents(value.trim()));
            let discount_amount = child(allowance, "Amount")
                .and_then(|node| node.text())
                .and_then(|value| parse_cents(value.trim()));
            let expected = gross_amount
                .zip(discount_amount)
                .and_then(|(gross, discount)| gross.checked_sub(discount));

            if price_amount.is_none() || expected.is_none() || price_amount != expected {
                errors.push(
                    "PEPPOL-EN16931-R046: PriceAmount должен равняться BaseAmount минус Amount на уровне цены"
                        .to_string(),
                );
            }
        }
    }
}

fn validate_peppol_endpoint_addresses(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    // R010/R020 and the 2026-Q4 cardinality assertions have Party contexts:
    // validate every existing Party, but do not emit these rules when Party
    // itself is absent (the separate wrapper-cardinality rules cover that).
    let is_credit_note = root.tag_name().name() == "CreditNote";
    let (buyer_cardinality_rule, seller_cardinality_rule) = if is_credit_note {
        ("R150", "R160")
    } else {
        ("R219", "R229")
    };
    for (account_name, party_label, rule, presence_rule) in [
        (
            "AccountingCustomerParty",
            "Buyer",
            buyer_cardinality_rule,
            "R010",
        ),
        (
            "AccountingSupplierParty",
            "Seller",
            seller_cardinality_rule,
            "R020",
        ),
    ] {
        let parties: Vec<Node> = root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == account_name
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .flat_map(|accounting_party| {
                accounting_party.children().filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "Party"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
            })
            .collect();

        for (index, party) in parties.iter().enumerate() {
            let endpoint_count = party
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "EndpointID"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();

            if endpoint_count == 0 {
                errors.push(format!(
                    "PEPPOL-EN16931-{presence_rule}: отсутствует электронный адрес {party_label} (EndpointID) в Party #{}",
                    index + 1
                ));
            }
            if endpoint_count != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{rule}: {party_label} Party #{} MUST contain exactly one cbc:EndpointID; found {endpoint_count}",
                    index + 1
                ));
            }
        }
    }
}

fn validate_peppol_no_empty_elements(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    // PEPPOL-EN16931-R008 context:
    // //*[not(*) and not(normalize-space())]
    // XPath normalize-space() recognizes only XML whitespace characters.
    for node in root.descendants().filter(|node| node.is_element()) {
        if node.children().any(|child| child.is_element()) {
            continue;
        }

        let has_non_whitespace_text = node
            .children()
            .filter(|child| child.is_text())
            .filter_map(|child| child.text())
            .flat_map(str::chars)
            .any(|character| !matches!(character, ' ' | '\t' | '\n' | '\r'));

        if !has_non_whitespace_text {
            errors.push(format!(
                "PEPPOL-EN16931-R008: элемент {} не должен быть пустым",
                node.tag_name().name()
            ));
        }
    }
}

fn parse_peppol_calendar_date(value: &str) -> Option<(u32, u32, u32)> {
    let value = value.trim();
    if value.len() != 10 {
        return None;
    }
    let mut parts = value.split('-');
    let year: u32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || year == 0 || !(1..=12).contains(&month) {
        return None;
    }

    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return None,
    };
    if day == 0 || day > days_in_month {
        return None;
    }
    Some((year, month, day))
}

fn validate_peppol_reference_and_period_rules(
    root: Node,
    profile: &ProfileDetection,
    line_element: &str,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_credit_note = line_element == "CreditNoteLine";
    let external_uri_rule = if is_credit_note { "R161" } else { "R230" };
    for reference in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "AdditionalDocumentReference"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        for attachment in reference.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "Attachment"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            for external_reference in attachment.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "ExternalReference"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let uri_count = external_reference
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "URI"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if uri_count != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{external_uri_rule}: cac:ExternalReference должен содержать ровно один cbc:URI; найдено {uri_count}"
                    ));
                }
            }
        }
    }

    // R061: direct-debit means 49 and 59 require a mandate reference.
    for (index, payment_means) in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PaymentMeans"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .enumerate()
    {
        let code = child(payment_means, "PaymentMeansCode")
            .and_then(|node| node.text())
            .map(str::trim)
            .unwrap_or_default();
        if matches!(code, "49" | "59") && !has_text(payment_means, &["PaymentMandate", "ID"]) {
            errors.push(format!(
                "PEPPOL-EN16931-R061: PaymentMeans {} с кодом {} требует PaymentMandate/ID",
                index + 1,
                code
            ));
        }
    }

    // R080: at most one project reference (AdditionalDocumentReference type 50).
    let project_reference_count = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AdditionalDocumentReference"
                && node.tag_name().namespace() == Some(CAC_NS)
                && node.children().any(|code| {
                    code.is_element()
                        && code.tag_name().name() == "DocumentTypeCode"
                        && code.tag_name().namespace() == Some(CBC_NS)
                        && code.text().is_some_and(|value| value.trim() == "50")
                })
        })
        .count();
    if project_reference_count > 1 {
        errors.push(format!(
            "PEPPOL-EN16931-R080: допускается не более одной ссылки на проект (DocumentTypeCode 50); найдено {project_reference_count}"
        ));
    }

    let document_period = child(root, "InvoicePeriod");
    let document_start = document_period
        .and_then(|period| child(period, "StartDate"))
        .and_then(|date| date.text())
        .and_then(parse_peppol_calendar_date);
    let document_end = document_period
        .and_then(|period| child(period, "EndDate"))
        .and_then(|date| date.text())
        .and_then(parse_peppol_calendar_date);

    for (index, line) in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == line_element
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .enumerate()
    {
        let document_references: Vec<Node> = line
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "DocumentReference"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();

        if document_references.len() > 1 {
            errors.push(format!(
                "PEPPOL-EN16931-R100: строка {} может содержать не более одного DocumentReference",
                index + 1
            ));
        }
        let document_type_rule = if is_credit_note { "R167" } else { "R240" };
        for reference in &document_references {
            let document_type_codes = reference
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "DocumentTypeCode"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if document_type_codes != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{document_type_rule}: DocumentReference в строке {} должен содержать ровно один cbc:DocumentTypeCode; найдено {document_type_codes}",
                    index + 1
                ));
            } else if !child(*reference, "DocumentTypeCode")
                .and_then(|code| code.text())
                .is_some_and(|value| value.trim() == "130")
            {
                errors.push(format!(
                    "PEPPOL-EN16931-R101: DocumentReference в строке {} допускается только для объекта типа 130 (Invoice line object)",
                    index + 1
                ));
            }
        }

        let line_period = child(line, "InvoicePeriod");
        if let (Some(document_start), Some(line_start)) = (
            document_start,
            line_period
                .and_then(|period| child(period, "StartDate"))
                .and_then(|date| date.text())
                .and_then(parse_peppol_calendar_date),
        ) {
            if line_start < document_start {
                errors.push(format!(
                    "PEPPOL-EN16931-R110: дата начала периода строки {} должна быть не раньше начала периода документа",
                    index + 1
                ));
            }
        }
        if let (Some(document_end), Some(line_end)) = (
            document_end,
            line_period
                .and_then(|period| child(period, "EndDate"))
                .and_then(|date| date.text())
                .and_then(parse_peppol_calendar_date),
        ) {
            if line_end > document_end {
                errors.push(format!(
                    "PEPPOL-EN16931-R111: дата окончания периода строки {} должна быть не позже окончания периода документа",
                    index + 1
                ));
            }
        }
    }
}

fn validate_billing_references(
    root: Node,
    profile: &ProfileDetection,
    is_credit_note: bool,
    errors: &mut Vec<String>,
) {
    // BG-3 is optional (0..n). Each supplied BillingReference must contain
    // exactly one InvoiceDocumentReference. Peppol has document-specific
    // inferred cardinality assertions for this child element.
    let peppol_rule = if is_credit_note { "R166" } else { "R235" };
    let is_peppol = matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    );
    let billing_references: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "BillingReference"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    for (index, billing_reference) in billing_references.iter().enumerate() {
        let invoice_references: Vec<Node> = billing_reference
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "InvoiceDocumentReference"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();

        if invoice_references.len() != 1 {
            if is_peppol {
                errors.push(format!(
                    "PEPPOL-EN16931-{peppol_rule}: BillingReference #{} должен содержать ровно один InvoiceDocumentReference; найдено {}",
                    index + 1,
                    invoice_references.len()
                ));
            } else {
                errors.push(format!(
                    "BG-3: BillingReference #{} должен содержать ровно один InvoiceDocumentReference",
                    index + 1
                ));
            }
            continue;
        }

        let invoice_reference = invoice_references[0];
        let identifiers: Vec<Node> = invoice_reference
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "ID"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .collect();

        if identifiers.len() != 1
            || identifiers[0]
                .text()
                .is_none_or(|value| value.trim().is_empty())
        {
            errors.push(format!(
                "BR-55: BillingReference #{} должен содержать ровно один непустой номер исходного документа (BT-25)",
                index + 1
            ));
        }

        let issue_dates = invoice_reference
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "IssueDate"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if issue_dates > 1 {
            errors.push(format!(
                "BT-26: IssueDate в BillingReference #{} не должен повторяться",
                index + 1
            ));
        }
    }
}

fn extract_tax_subtotals(total: Node) -> Vec<TaxSubtotalData> {
    total
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxSubtotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .map(|subtotal| TaxSubtotalData {
            taxable_amount: child(subtotal, "TaxableAmount").and_then(extract_money),
            tax_amount: child(subtotal, "TaxAmount").and_then(extract_money),
            category_code: optional_text(subtotal, &["TaxCategory", "ID"]),
            percent: optional_text(subtotal, &["TaxCategory", "Percent"]),
            tax_scheme: optional_text(subtotal, &["TaxCategory", "TaxScheme", "ID"]),
        })
        .collect()
}

fn extract_tax_totals(root: Node) -> Vec<TaxTotalData> {
    root.children()
        .filter(|n| {
            n.is_element()
                && n.tag_name().name() == "TaxTotal"
                && n.tag_name().namespace() == Some(CAC_NS)
        })
        .map(|total| TaxTotalData {
            tax_amount: child(total, "TaxAmount").and_then(extract_money),
            subtotals: extract_tax_subtotals(total),
        })
        .collect()
}

fn valid_decimal(value: &str) -> bool {
    let raw = value
        .strip_prefix('-')
        .or_else(|| value.strip_prefix('+'))
        .unwrap_or(value);
    let mut parts = raw.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    parts.next().is_none()
        && (whole.is_empty() || whole.bytes().all(|byte| byte.is_ascii_digit()))
        && fraction.is_none_or(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()))
        && (!whole.is_empty() || fraction.is_some_and(|digits| !digits.is_empty()))
        && (!raw.is_empty())
}

fn validate_tax_category(
    category_code: Option<&str>,
    percent: Option<&str>,
    tax_scheme: Option<&str>,
    context: &str,
    require_rate: bool,
    errors: &mut Vec<String>,
) {
    let code_supported = match category_code {
        Some(code) if matches!(code, "AE" | "E" | "S" | "Z" | "G" | "O" | "K" | "L" | "M") => true,
        Some(code) => {
            errors.push(format!("{context}: неподдерживаемая VAT-категория: {code}"));
            false
        }
        None => {
            errors.push(format!("{context}: отсутствует код VAT TaxCategory/ID"));
            false
        }
    };

    match tax_scheme {
        Some("VAT") => {}
        Some(value) => errors.push(format!(
            "{context}: TaxScheme/ID должен быть VAT, получено: {value}"
        )),
        None => errors.push(format!("{context}: отсутствует TaxScheme/ID")),
    }

    let Some(rate) = percent else {
        if code_supported && category_code != Some("O") && require_rate {
            errors.push(format!(
                "{context}: для VAT-категории {} отсутствует ставка Percent",
                category_code.unwrap_or_default()
            ));
        }
        return;
    };

    if category_code == Some("O") {
        errors.push(format!(
            "{context}: для VAT-категории O ставка Percent не допускается"
        ));
        return;
    }

    if !valid_decimal(rate) {
        errors.push(format!(
            "{context}: некорректная ставка VAT Percent: {rate}"
        ));
        return;
    }

    let unsigned = rate
        .strip_prefix('-')
        .or_else(|| rate.strip_prefix('+'))
        .unwrap_or(rate);
    let is_zero = unsigned
        .chars()
        .filter(|character| *character != '.')
        .all(|c| c == '0');
    let is_negative = rate.starts_with('-') && !is_zero;

    if is_negative {
        errors.push(format!(
            "{context}: ставка VAT не может быть отрицательной: {rate}"
        ));
        return;
    }

    if !code_supported {
        return;
    }

    match category_code.unwrap_or_default() {
        "S" if is_zero => errors.push(format!(
            "{context}: для VAT-категории S ставка должна быть больше нуля"
        )),
        "Z" | "E" | "AE" | "G" | "K" if !is_zero => errors.push(format!(
            "{context}: для VAT-категории {} ставка должна быть равна нулю",
            category_code.unwrap_or_default()
        )),
        _ => {}
    }
}

fn validate_tax_category_node(
    category: Node,
    context: &str,
    require_rate: bool,
    errors: &mut Vec<String>,
) {
    validate_tax_category(
        optional_text(category, &["ID"]).as_deref(),
        optional_text(category, &["Percent"]).as_deref(),
        optional_text(category, &["TaxScheme", "ID"]).as_deref(),
        context,
        require_rate,
        errors,
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VatKey {
    category: String,
    rate: Option<String>,
}

fn normalized_rate(rate: &str) -> Option<String> {
    if !valid_decimal(rate) || rate.starts_with('-') {
        return None;
    }
    let raw = rate.strip_prefix('+').unwrap_or(rate);
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    let whole = if whole.is_empty() { "0" } else { whole };
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        Some(whole.to_string())
    } else {
        Some(format!("{whole}.{fraction}"))
    }
}

fn vat_key(category: Option<&str>, rate: Option<&str>) -> Option<VatKey> {
    let category = category?;
    let rate = match category {
        "O" | "AE" | "E" | "Z" | "G" | "K" => None,
        "S" | "L" | "M" => Some(normalized_rate(rate?)?),
        _ => return None,
    };
    Some(VatKey {
        category: category.to_string(),
        rate,
    })
}

fn parse_decimal_scaled(value: &str) -> Option<(i128, i128)> {
    let (negative, raw) = match value.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, value.strip_prefix('+').unwrap_or(value)),
    };
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    if (whole.is_empty() && fraction.is_empty())
        || fraction.len() > 9
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole = if whole.is_empty() { "0" } else { whole };
    let scale = 10_i128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
    let digits = format!("{whole}{fraction}");
    let magnitude = digits.parse::<i128>().ok()?;
    let coefficient = if negative {
        magnitude.checked_neg()?
    } else {
        magnitude
    };
    Some((coefficient, scale))
}

fn validate_line_net_amounts(
    lines: &[Node],
    line_quantity_name: &str,
    line_label: &str,
    errors: &mut Vec<String>,
) {
    for (index, line) in lines.iter().enumerate() {
        let context = format!("{line_label} {}", index + 1);
        let quantity_node = child(*line, line_quantity_name);

        // PEPPOL-EN16931-R130: when Price/BaseQuantity carries a unitCode and
        // the line quantity exists, both unit codes must be identical.
        if let (Some(base_node), Some(quantity_element)) =
            (find_path(*line, &["Price", "BaseQuantity"]), quantity_node)
        {
            if let Some(base_unit) = base_node.attribute("unitCode") {
                if quantity_element.attribute("unitCode") != Some(base_unit) {
                    errors.push(format!(
                        "PEPPOL-EN16931-R130: {context}: unitCode у Price/BaseQuantity должен совпадать с unitCode количества строки"
                    ));
                }
            }
        }

        let quantity = quantity_node
            .and_then(|node| node.text())
            .and_then(|value| parse_decimal_scaled(value.trim()));
        let price = cents(*line, &["Price", "PriceAmount"]);
        let base_quantity = match find_path(*line, &["Price", "BaseQuantity"]) {
            Some(node) => node
                .text()
                .and_then(|value| parse_decimal_scaled(value.trim())),
            None => Some((1_i128, 1_i128)),
        };
        let line_amount = cents(*line, &["LineExtensionAmount"]);

        let (
            Some((quantity_value, quantity_scale)),
            Some(price_cents),
            Some((base_value, base_scale)),
            Some(line_cents),
        ) = (quantity, price, base_quantity, line_amount)
        else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: невозможно проверить BT-131 — требуется корректное количество, PriceAmount, BaseQuantity и LineExtensionAmount"
            ));
            continue;
        };

        if base_value <= 0 {
            errors.push(format!(
                "PEPPOL-EN16931-R121: {context}: Price/BaseQuantity должен быть больше нуля"
            ));
            continue;
        }

        let mut line_adjustments = 0_i64;
        let mut adjustments_valid = true;
        for allowance in line.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AllowanceCharge"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let Some(amount) = child(allowance, "Amount").and_then(extract_money) else {
                errors.push(format!(
                    "PEPPOL-EN16931-R120: {context}: некорректная сумма line-level AllowanceCharge"
                ));
                adjustments_valid = false;
                continue;
            };
            let signed_amount = match optional_text(allowance, &["ChargeIndicator"]).as_deref() {
                Some("true") => amount.amount_cents,
                Some("false") => match amount.amount_cents.checked_neg() {
                    Some(value) => value,
                    None => {
                        adjustments_valid = false;
                        errors.push(format!(
                            "PEPPOL-EN16931-R120: {context}: переполнение при учёте скидки"
                        ));
                        continue;
                    }
                },
                _ => {
                    // R043 is reported by validate_peppol_allowance_charge_rules.
                    adjustments_valid = false;
                    continue;
                }
            };
            match line_adjustments.checked_add(signed_amount) {
                Some(value) => line_adjustments = value,
                None => {
                    adjustments_valid = false;
                    errors.push(format!(
                        "PEPPOL-EN16931-R120: {context}: переполнение при суммировании скидок и начислений"
                    ));
                }
            }
        }
        if !adjustments_valid {
            continue;
        }

        // Compare rational values directly: no floating-point arithmetic or
        // premature rounding. Peppol R120 permits a slack of EUR 0.02.
        let Some(denominator) = quantity_scale.checked_mul(base_value) else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: переполнение знаменателя"
            ));
            continue;
        };
        let Some(price_numerator) = quantity_value
            .checked_mul(i128::from(price_cents))
            .and_then(|value| value.checked_mul(base_scale))
        else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: переполнение расчёта цены"
            ));
            continue;
        };
        let Some(adjustment_numerator) = i128::from(line_adjustments).checked_mul(denominator)
        else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: переполнение скидок и начислений"
            ));
            continue;
        };
        let Some(expected_numerator) = price_numerator.checked_add(adjustment_numerator) else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: переполнение итоговой суммы строки"
            ));
            continue;
        };
        let Some(actual_numerator) = i128::from(line_cents).checked_mul(denominator) else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: переполнение фактической суммы строки"
            ));
            continue;
        };
        let Some(difference) = actual_numerator
            .checked_sub(expected_numerator)
            .and_then(i128::checked_abs)
        else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: переполнение при сравнении сумм"
            ));
            continue;
        };
        let Some(tolerance) = denominator.checked_mul(2) else {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: переполнение допуска округления"
            ));
            continue;
        };
        if difference > tolerance {
            errors.push(format!(
                "PEPPOL-EN16931-R120: {context}: LineExtensionAmount ({}) не соответствует количеству × цене / BaseQuantity с учётом скидок и начислений",
                fmt(line_cents)
            ));
        }
    }
}

fn rounded_vat_cents(taxable_cents: i64, rate: &str) -> Option<i64> {
    if !valid_decimal(rate) || rate.starts_with('-') {
        return None;
    }
    let raw = rate.strip_prefix('+').unwrap_or(rate);
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    let digits = format!("{}{}", if whole.is_empty() { "0" } else { whole }, fraction);
    let coefficient = digits.parse::<i128>().ok()?;
    let scale = 10_i128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
    let denominator = 100_i128.checked_mul(scale)?;
    let numerator = i128::from(taxable_cents).checked_mul(coefficient)?;
    let magnitude = numerator.checked_abs()?;
    let quotient = magnitude / denominator;
    let remainder = magnitude % denominator;
    let rounded = if remainder.checked_mul(2)? >= denominator {
        quotient.checked_add(1)?
    } else {
        quotient
    };
    let signed = if numerator < 0 {
        rounded.checked_neg()?
    } else {
        rounded
    };
    i64::try_from(signed).ok()
}

fn add_vat_group(groups: &mut Vec<(VatKey, i64)>, key: VatKey, amount: i64) -> bool {
    if let Some((_, total)) = groups.iter_mut().find(|(existing, _)| *existing == key) {
        if let Some(sum) = total.checked_add(amount) {
            *total = sum;
            true
        } else {
            false
        }
    } else {
        groups.push((key, amount));
        true
    }
}

fn validate_peppol_not_subject_vat_breakdown_exclusivity(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let mut has_not_subject = false;
    let mut has_other_vat_category = false;

    for subtotal in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxTotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .flat_map(|total| {
            total.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "TaxSubtotal"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
        })
    {
        let Some(category) = child(subtotal, "TaxCategory") else {
            continue;
        };
        let tax_scheme = optional_text(category, &["TaxScheme", "ID"]);
        if !tax_scheme
            .as_deref()
            .is_some_and(|value| value.eq_ignore_ascii_case("VAT"))
        {
            continue;
        }

        match optional_text(category, &["ID"]).as_deref() {
            Some("O") => has_not_subject = true,
            Some(_) => has_other_vat_category = true,
            None => {}
        }
    }

    if has_not_subject && has_other_vat_category {
        errors.push(
            "BR-O-11: VAT breakdown с категорией O не может содержать другие VAT-категории"
                .to_string(),
        );
    }
}

fn validate_peppol_vat_exemption_reasons(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    // BR-CL-22: the exact November 2026 Peppol CEF VATEX list.
    // Keep this in sync with the published 2026-Q4 rule expression.
    const ALLOWED_VATEX_CODES: &str = "VATEX-EU-79-C VATEX-EU-132 VATEX-EU-132-1A VATEX-EU-132-1B VATEX-EU-132-1C VATEX-EU-132-1D VATEX-EU-132-1E VATEX-EU-132-1F VATEX-EU-132-1G VATEX-EU-132-1H VATEX-EU-132-1I VATEX-EU-132-1J VATEX-EU-132-1K VATEX-EU-132-1L VATEX-EU-132-1M VATEX-EU-132-1N VATEX-EU-132-1O VATEX-EU-132-1P VATEX-EU-132-1Q VATEX-EU-135-1 VATEX-EU-143 VATEX-EU-143-1A VATEX-EU-143-1B VATEX-EU-143-1C VATEX-EU-143-1D VATEX-EU-143-1E VATEX-EU-143-1F VATEX-EU-143-1FA VATEX-EU-143-1G VATEX-EU-143-1H VATEX-EU-143-1I VATEX-EU-143-1J VATEX-EU-143-1K VATEX-EU-143-1L VATEX-EU-144 VATEX-EU-146-1E VATEX-EU-159 VATEX-EU-309 VATEX-EU-148 VATEX-EU-148-A VATEX-EU-148-B VATEX-EU-148-C VATEX-EU-148-D VATEX-EU-148-E VATEX-EU-148-F VATEX-EU-148-G VATEX-EU-151 VATEX-EU-151-1A VATEX-EU-151-1AA VATEX-EU-151-1B VATEX-EU-151-1C VATEX-EU-151-1D VATEX-EU-151-1E VATEX-EU-G VATEX-EU-O VATEX-EU-IC VATEX-EU-AE VATEX-EU-D VATEX-EU-F VATEX-EU-I VATEX-EU-J VATEX-FR-FRANCHISE VATEX-FR-CNWVAT VATEX-EU-153 VATEX-FR-CGI261-1 VATEX-FR-CGI261-2 VATEX-FR-CGI261-3 VATEX-FR-CGI261-4 VATEX-FR-CGI261-5 VATEX-FR-CGI261-7 VATEX-FR-CGI261-8 VATEX-FR-CGI261A VATEX-FR-CGI261B VATEX-FR-CGI261C-1 VATEX-FR-CGI261C-2 VATEX-FR-CGI261C-3 VATEX-FR-CGI261D-1 VATEX-FR-CGI261D-1BIS VATEX-FR-CGI261D-2 VATEX-FR-CGI261D-3 VATEX-FR-CGI261D-4 VATEX-FR-CGI261E-1 VATEX-FR-CGI261E-2 VATEX-FR-CGI277A VATEX-FR-CGI275 VATEX-FR-298SEXDECIESA VATEX-FR-CGI295 VATEX-FR-AE VATEX-ES-N1 VATEX-ES-N2 VATEX-ES-IVA20 VATEX-ES-IVA21 VATEX-ES-IVA22 VATEX-ES-IVA23/24 VATEX-ES-IVA25 VATEX-ES-IVA140BIS VATEX-ES-OTROS VATEX-ES-IGIC1TR VATEX-ES-IGIC11 VATEX-ES-IGIC12 VATEX-ES-IGIC13 VATEX-ES-IGIC25 VATEX-ES-IGIC47 VATEX-ES-IGIC90 VATEX-ES-IPSI7 VATEX-ES-IPSI8";
    // EN 16931 BR-*‑10 rules apply to VAT breakdowns (BG-23), not to
    // invoice-line or allowance/charge TaxCategory elements.
    // Peppol P0104-P0111 bind selected VATEX codes to one VAT category.
    const VATEX_CATEGORY_RULES: &[(&str, &str, &str)] = &[
        ("VATEX-EU-G", "G", "P0104"),
        ("VATEX-EU-O", "O", "P0105"),
        ("VATEX-EU-IC", "K", "P0106"),
        ("VATEX-EU-AE", "AE", "P0107"),
        ("VATEX-EU-D", "E", "P0108"),
        ("VATEX-EU-F", "E", "P0109"),
        ("VATEX-EU-I", "E", "P0110"),
        ("VATEX-EU-J", "E", "P0111"),
    ];

    for subtotal in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxTotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .flat_map(|total| {
            total.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "TaxSubtotal"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
        })
    {
        let Some(category) = child(subtotal, "TaxCategory") else {
            continue;
        };
        let is_vat = child(category, "TaxScheme")
            .and_then(|scheme| optional_text(scheme, &["ID"]))
            .is_some_and(|value| value.eq_ignore_ascii_case("VAT"));
        if !is_vat {
            continue;
        }

        let category_code = optional_text(category, &["ID"]).unwrap_or_default();
        let reason_code = child(category, "TaxExemptionReasonCode");
        let reason_text = child(category, "TaxExemptionReason");
        let has_reason = reason_code.is_some() || reason_text.is_some();

        let required_reason_rule = match category_code.as_str() {
            "S" if has_reason => Some("BR-S-10"),
            "Z" if has_reason => Some("BR-Z-10"),
            "E" if !has_reason => Some("BR-E-10"),
            "AE" if !has_reason => Some("BR-AE-10"),
            "K" if !has_reason => Some("BR-IC-10"),
            "G" if !has_reason => Some("BR-G-10"),
            "O" if !has_reason => Some("BR-O-10"),
            _ => None,
        };
        if let Some(rule) = required_reason_rule {
            let message = match rule {
                "BR-S-10" => "VAT category S must not contain a VAT exemption reason code or text",
                "BR-Z-10" => "VAT category Z must not contain a VAT exemption reason code or text",
                "BR-E-10" => "VAT category E requires a VAT exemption reason code or text",
                "BR-AE-10" => "VAT category AE requires a VAT exemption reason code or text",
                "BR-IC-10" => "VAT category K requires a VAT exemption reason code or text",
                "BR-G-10" => "VAT category G requires a VAT exemption reason code or text",
                _ => "VAT category O requires a VAT exemption reason code or text",
            };
            errors.push(format!("{rule}: {message}"));
        }

        if let Some(code_node) = reason_code {
            let code = code_node
                .text()
                .unwrap_or_default()
                .trim_matches(|character| matches!(character, ' ' | '\t' | '\n' | '\r'))
                .to_ascii_uppercase();

            // Match XPath normalize-space(): only XML whitespace is trimmed
            // or collapsed. Any remaining XML whitespace invalidates the code.
            if code
                .bytes()
                .any(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
                || !ALLOWED_VATEX_CODES
                    .split_whitespace()
                    .any(|allowed| allowed == code)
            {
                errors.push(format!(
                    "BR-CL-22: VAT exemption reason code is not in the November 2026 CEF VATEX code list: {code}"
                ));
            }

            if let Some((_, required_category, rule)) = VATEX_CATEGORY_RULES
                .iter()
                .find(|(vat_exemption_code, _, _)| *vat_exemption_code == code)
            {
                if category_code != *required_category {
                    errors.push(format!(
                        "PEPPOL-EN16931-{rule}: VATEX code {code} requires VAT category {required_category}, found {category_code}"
                    ));
                }
            }
        }
    }
}

fn validate_peppol_vat_breakdown_rate_presence(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    // EN 16931 BR-48: every VAT TaxSubtotal requires BT-119 (Percent),
    // except category O (not subject to VAT). This applies to Invoice
    // and CreditNote. The line and allowance/charge rate rules are
    // validated separately by validate_tax_category_node.
    for subtotal in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxTotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .flat_map(|total| {
            total.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "TaxSubtotal"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
        })
    {
        let Some(category) = child(subtotal, "TaxCategory") else {
            continue;
        };
        let is_vat = child(category, "TaxScheme")
            .and_then(|scheme| optional_text(scheme, &["ID"]))
            .is_some_and(|value| value.eq_ignore_ascii_case("VAT"));
        if !is_vat {
            continue;
        }

        if optional_text(category, &["ID"]).as_deref() != Some("O")
            && child(category, "Percent").is_none()
        {
            errors.push(
                "BR-48: VAT breakdown должен содержать ставку VAT Percent (BT-119), кроме категории O"
                    .to_string(),
            );
        }
    }
}

fn validate_vat_breakdowns(
    root: Node,
    lines: &[Node],
    totals: &[TaxTotalData],
    document_currency: Option<&str>,
    errors: &mut Vec<String>,
) {
    let mut expected_groups: Vec<(VatKey, i64)> = Vec::new();

    for (index, line) in lines.iter().enumerate() {
        let amount = cents(*line, &["LineExtensionAmount"]);
        let category = child(*line, "Item").and_then(|item| child(item, "ClassifiedTaxCategory"));
        if let (Some(amount), Some(category)) = (amount, category) {
            let key = vat_key(
                optional_text(category, &["ID"]).as_deref(),
                optional_text(category, &["Percent"]).as_deref(),
            );
            if let Some(key) = key {
                if !add_vat_group(&mut expected_groups, key, amount) {
                    errors.push(format!(
                        "InvoiceLine {}: переполнение при группировке налоговой базы",
                        index + 1
                    ));
                }
            }
        }
    }

    // Line-level allowances/charges are already included in LineExtensionAmount.
    // Only document-level allowances/charges adjust the VAT breakdown base here.
    for (index, allowance) in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AllowanceCharge"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .enumerate()
    {
        let Some(amount) = child(allowance, "Amount").and_then(extract_money) else {
            continue;
        };
        let Some(category) = child(allowance, "TaxCategory") else {
            continue;
        };
        let Some(key) = vat_key(
            optional_text(category, &["ID"]).as_deref(),
            optional_text(category, &["Percent"]).as_deref(),
        ) else {
            continue;
        };
        let is_charge = match optional_text(allowance, &["ChargeIndicator"]).as_deref() {
            Some("true") => true,
            Some("false") => false,
            _ => continue,
        };
        let signed_amount = if is_charge {
            amount.amount_cents
        } else {
            match amount.amount_cents.checked_neg() {
                Some(value) => value,
                None => {
                    errors.push(format!(
                        "Document AllowanceCharge {}: переполнение при учёте скидки",
                        index + 1
                    ));
                    continue;
                }
            }
        };
        if !add_vat_group(&mut expected_groups, key, signed_amount) {
            errors.push(format!(
                "Document AllowanceCharge {}: переполнение при группировке налоговой базы",
                index + 1
            ));
        }
    }

    let mut actual_groups: Vec<(VatKey, i64)> = Vec::new();
    for (total_index, total) in totals.iter().enumerate() {
        let is_document_currency = total
            .tax_amount
            .as_ref()
            .and_then(|amount| amount.currency.as_deref())
            == document_currency;
        if !is_document_currency {
            continue;
        }
        for (subtotal_index, subtotal) in total.subtotals.iter().enumerate() {
            let context = format!(
                "TaxTotal {}, TaxSubtotal {}",
                total_index + 1,
                subtotal_index + 1
            );
            let Some(key) = vat_key(
                subtotal.category_code.as_deref(),
                subtotal.percent.as_deref(),
            ) else {
                continue;
            };
            let Some(taxable) = subtotal.taxable_amount.as_ref() else {
                continue;
            };
            if taxable.currency.as_deref() != document_currency {
                continue;
            }
            if actual_groups
                .iter()
                .any(|(actual_key, _)| actual_key == &key)
            {
                errors.push(format!(
                    "{context}: повторяется VAT breakdown для категории {} со ставкой {:?}",
                    key.category, key.rate
                ));
            }
            if !add_vat_group(&mut actual_groups, key.clone(), taxable.amount_cents) {
                errors.push(format!(
                    "{context}: переполнение при суммировании TaxableAmount"
                ));
            }
            let expected_tax = match key.rate.as_deref() {
                Some(rate) => rounded_vat_cents(taxable.amount_cents, rate),
                None => Some(0),
            };
            if let (Some(expected), Some(actual)) = (expected_tax, subtotal.tax_amount.as_ref()) {
                if actual.currency.as_deref() == document_currency
                    && actual.amount_cents != expected
                {
                    errors.push(format!(
                        "{context}: TaxAmount ({}) не соответствует расчёту VAT ({}) для базы {}",
                        fmt(actual.amount_cents),
                        fmt(expected),
                        fmt(taxable.amount_cents)
                    ));
                }
            } else if expected_tax.is_none() {
                errors.push(format!("{context}: не удалось безопасно рассчитать VAT"));
            }
        }
    }

    for (key, expected_base) in &expected_groups {
        match actual_groups.iter().find(|(actual_key, _)| actual_key == key) {
            Some((_, actual_base)) if actual_base == expected_base => {}
            Some((_, actual_base)) => errors.push(format!(
                "VAT breakdown {} {:?}: TaxableAmount ({}) не совпадает с рассчитанной налоговой базой ({})",
                key.category,
                key.rate,
                fmt(*actual_base),
                fmt(*expected_base)
            )),
            None => errors.push(format!(
                "Отсутствует VAT breakdown для категории {} со ставкой {:?}",
                key.category,
                key.rate
            )),
        }
    }

    for (key, actual_base) in &actual_groups {
        if !expected_groups
            .iter()
            .any(|(expected_key, _)| expected_key == key)
        {
            errors.push(format!(
                "Лишний VAT breakdown для категории {} со ставкой {:?} и базой {}",
                key.category,
                key.rate,
                fmt(*actual_base)
            ));
        }
    }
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
        [] if totals.is_empty() => Ok(None),
        [] => Err("Не найден однозначный TaxTotal в валюте документа"),
    }
}

fn require(v: Option<i64>, label: &str, errors: &mut Vec<String>) {
    if v.is_none() {
        errors.push(format!("Не хватает или некорректно: {label}"));
    }
}

fn validate_xrechnung_extension_fields(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::XRechnungExtension)
    ) {
        return;
    }

    // BR-DEX-10..12: every Third Party Payment group requires type, amount and description.
    for (index, payment) in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PrepaidPayment"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .enumerate()
    {
        let context = format!("Third Party Payment {}", index + 1);
        if !has_text(payment, &["ID"]) {
            errors.push(format!(
                "BR-DEX-10: {context} требует Third party payment type (BT-DEX-001 / cbc:ID)"
            ));
        }
        if !has_text(payment, &["PaidAmount"]) {
            errors.push(format!(
                "BR-DEX-11: {context} требует Third party payment amount (BT-DEX-002 / cbc:PaidAmount)"
            ));
        }
        if !has_text(payment, &["InstructionID"]) {
            errors.push(format!(
                "BR-DEX-12: {context} требует Third party payment description (BT-DEX-003 / cbc:InstructionID)"
            ));
        }
        // BR-DEX-13 is also enforced by parse_cents: amounts with >2 decimal places are invalid.
        // BR-DEX-14 is enforced by validate_currency_attributes against BT-5.
    }

    // BR-DEX-03: every SubInvoiceLine must contain exactly one VAT information group.
    for (index, sub_line) in root
        .descendants()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "SubInvoiceLine"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .enumerate()
    {
        let context = format!("SubInvoiceLine {} (BG-DEX-01)", index + 1);
        let item = child(sub_line, "Item");
        let categories: Vec<Node> = item
            .into_iter()
            .flat_map(|item| item.children())
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "ClassifiedTaxCategory"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();

        if categories.len() != 1 {
            errors.push(format!(
                "BR-DEX-03: {context} должен содержать ровно один Item/ClassifiedTaxCategory (BG-DEX-06); найдено: {}",
                categories.len()
            ));
        } else {
            validate_tax_category_node(categories[0], &context, true, errors);
        }
    }
}

fn validate_xrechnung_conditional_fields(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(
            ProfileKind::XRechnungStandard | ProfileKind::XRechnungExtension
        )
    ) {
        return;
    }

    // BR-DE-10 / BR-DE-11: city and post code are required when a delivery address is supplied.
    let deliveries: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "Delivery"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();
    for (index, delivery) in deliveries.iter().enumerate() {
        let address = find_path(*delivery, &["DeliveryLocation", "Address"]);
        if let Some(address) = address {
            if !has_text(address, &["CityName"]) {
                errors.push(format!(
                    "BR-DE-10: Delivery {} содержит адрес без Deliver to city (BT-77)",
                    index + 1
                ));
            }
            if !has_text(address, &["PostalZone"]) {
                errors.push(format!(
                    "BR-DE-11: Delivery {} содержит адрес без Deliver to post code (BT-78)",
                    index + 1
                ));
            }
        }
    }

    // BR-DE-23..25: payment means code controls which payment group is allowed/required.
    let payment_instructions: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PaymentMeans"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    for (index, means) in payment_instructions.iter().enumerate() {
        let context = format!("PaymentMeans {}", index + 1);
        let code = optional_text(*means, &["PaymentMeansCode"]);
        let has_transfer = child(*means, "PayeeFinancialAccount").is_some();
        let has_card = child(*means, "CardAccount").is_some();
        let has_direct_debit = child(*means, "PaymentMandate").is_some();

        match code.as_deref() {
            Some("30" | "58") => {
                if !has_transfer {
                    errors.push(format!(
                        "BR-DE-23-a: {context} с кодом {} требует CreditTransfer (BG-17 / PayeeFinancialAccount)",
                        code.as_deref().unwrap_or_default()
                    ));
                }
                if has_card || has_direct_debit {
                    errors.push(format!(
                        "BR-DE-23-b: {context} с кодом {} не должен содержать PaymentCard (BG-18) или DirectDebit (BG-19)",
                        code.as_deref().unwrap_or_default()
                    ));
                }
            }
            Some("48" | "54" | "55") => {
                if !has_card {
                    errors.push(format!(
                        "BR-DE-24-a: {context} с кодом {} требует PaymentCardInformation (BG-18 / CardAccount)",
                        code.as_deref().unwrap_or_default()
                    ));
                }
                if has_transfer || has_direct_debit {
                    errors.push(format!(
                        "BR-DE-24-b: {context} с кодом {} не должен содержать CreditTransfer (BG-17) или DirectDebit (BG-19)",
                        code.as_deref().unwrap_or_default()
                    ));
                }
            }
            Some("59") => {
                if !has_direct_debit {
                    errors.push(format!(
                        "BR-DE-25-a: {context} с кодом 59 требует DirectDebit (BG-19 / PaymentMandate)"
                    ));
                }
                if has_transfer || has_card {
                    errors.push(format!(
                        "BR-DE-25-b: {context} с кодом 59 не должен содержать CreditTransfer (BG-17) или PaymentCard (BG-18)"
                    ));
                }
                if has_direct_debit {
                    // BR-DE-30: creditor identifier (BT-90) is a PartyIdentification with schemeID=SEPA.
                    let seller_has_creditor_id =
                        find_path(root, &["AccountingSupplierParty", "Party"])
                            .is_some_and(has_peppol_sepa_party_identifier);
                    let payee_has_creditor_id =
                        child(root, "PayeeParty").is_some_and(has_peppol_sepa_party_identifier);
                    if !seller_has_creditor_id && !payee_has_creditor_id {
                        errors.push(
                            "BR-DE-30: при DirectDebit (BG-19) требуется Bank assigned creditor identifier (BT-90) с schemeID=SEPA у продавца или получателя платежа".to_string(),
                        );
                    }

                    // BR-DE-31: debited account identifier (BT-91).
                    if !has_text(*means, &["PaymentMandate", "PayerFinancialAccount", "ID"]) {
                        errors.push(
                            "BR-DE-31: при DirectDebit (BG-19) требуется Debited account identifier (BT-91)".to_string(),
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

fn validate_peppol_vat_identifiers(
    root: Node,
    profile: &ProfileDetection,
    is_credit_note: bool,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    // PEPPOL-EN16931 R213/R214, R223/R224 (Invoice) and
    // R144/R145, R154/R155 (CreditNote). PartyTaxScheme itself is optional
    // for seller/buyer; when supplied, its required children are cardinality checked.
    let party_specs = [
        (
            "AccountingCustomerParty",
            "покупателя",
            if is_credit_note { "R144" } else { "R213" },
            if is_credit_note { "R145" } else { "R214" },
        ),
        (
            "AccountingSupplierParty",
            "продавца",
            if is_credit_note { "R154" } else { "R223" },
            if is_credit_note { "R155" } else { "R224" },
        ),
    ];

    for (account_name, label, tax_scheme_rule, company_id_rule) in party_specs {
        let parties: Vec<Node> = root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == account_name
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .flat_map(|accounting_party| {
                accounting_party.children().filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "Party"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
            })
            .collect();

        for party in &parties {
            let groups: Vec<Node> = party
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "PartyTaxScheme"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .collect();

            // Peppol BIS narrows the UBL PartyTaxScheme repetition:
            // Seller permits 0..2 groups, while Buyer permits 0..1.
            // Validate the party-level limit in addition to each group's children.
            let max_groups = if account_name == "AccountingSupplierParty" {
                2
            } else {
                1
            };
            if groups.len() > max_groups {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: cac:{account_name}/cac:Party/cac:PartyTaxScheme допускается не более {max_groups} групп; найдено {}",
                    groups.len()
                ));
            }

            let mut seller_vat_groups = 0usize;
            let mut seller_tax_registration_groups = 0usize;

            for (index, group) in groups.iter().enumerate() {
                let tax_schemes: Vec<Node> = group
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "TaxScheme"
                            && node.tag_name().namespace() == Some(CAC_NS)
                    })
                    .collect();
                if tax_schemes.len() != 1 {
                    errors.push(format!(
                        "UBL-STRUCTURE-CARDINALITY: у {label} PartyTaxScheme #{} должен содержать ровно один cac:TaxScheme; найдено {}",
                        index + 1,
                        tax_schemes.len()
                    ));
                }
                for tax_scheme in &tax_schemes {
                    let ids: Vec<Node> = tax_scheme
                        .children()
                        .filter(|node| {
                            node.is_element()
                                && node.tag_name().name() == "ID"
                                && node.tag_name().namespace() == Some(CBC_NS)
                        })
                        .collect();
                    if ids.len() != 1 {
                        errors.push(format!(
                            "PEPPOL-EN16931-{tax_scheme_rule}: у {label} PartyTaxScheme #{} TaxScheme должен содержать ровно один ID; найдено {}",
                            index + 1,
                            ids.len()
                        ));
                    }
                }

                let company_ids: Vec<Node> = group
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "CompanyID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .collect();
                if company_ids.len() != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{company_id_rule}: у {label} PartyTaxScheme #{} должен содержать ровно один CompanyID; найдено {}",
                        index + 1,
                        company_ids.len()
                    ));
                }

                let scheme_id = if tax_schemes.len() == 1 {
                    let ids: Vec<Node> = tax_schemes[0]
                        .children()
                        .filter(|node| {
                            node.is_element()
                                && node.tag_name().name() == "ID"
                                && node.tag_name().namespace() == Some(CBC_NS)
                        })
                        .collect();
                    if ids.len() == 1 {
                        ids[0].text().map(str::to_owned)
                    } else {
                        None
                    }
                } else {
                    None
                };
                let is_vat_scheme = scheme_id.as_deref() == Some("VAT");

                if account_name == "AccountingSupplierParty" {
                    if let Some(value) = scheme_id.as_deref() {
                        if value == "VAT" {
                            seller_vat_groups += 1;
                        } else {
                            seller_tax_registration_groups += 1;
                        }
                    }
                } else if account_name == "AccountingCustomerParty"
                    && tax_schemes.len() == 1
                    && !is_vat_scheme
                {
                    errors.push(format!(
                        "PEPPOL-STRUCTURE-SEMANTICS: у {label} PartyTaxScheme TaxScheme/ID должен быть VAT; найдено {}",
                        scheme_id.as_deref().unwrap_or_default()
                    ));
                }

                if is_vat_scheme {
                    for company_id in company_ids {
                        if let Some(value) = company_id.text() {
                            validate_peppol_vat_country_prefix(value, label, errors);
                        }
                    }
                }
            }

            // The Seller may provide BT-31 (VAT identifier), BT-32 (tax
            // registration identifier), or both. If both groups are supplied,
            // exactly one must use VAT and the other must use a non-VAT scheme.
            if account_name == "AccountingSupplierParty"
                && groups.len() == 2
                && (seller_vat_groups != 1 || seller_tax_registration_groups != 1)
            {
                errors.push(
                    "PEPPOL-STRUCTURE-SEMANTICS: две группы Seller PartyTaxScheme должны представлять ровно один VAT identifier и один tax registration identifier".to_string()
                );
            }
        }
    }

    // A supplied TaxRepresentativeParty is a complete business group:
    // R261-R268 (Invoice) / R193-R200 (CreditNote), plus BR-56.
    let tax_representatives: Vec<Node> = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxRepresentativeParty"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    for (index, representative) in tax_representatives.iter().enumerate() {
        let context = format!("TaxRepresentativeParty #{}", index + 1);
        let (name_rule, scheme_rule, tax_id_rule, address_rule, country_rule, code_rule) =
            if is_credit_note {
                ("R193", "R194", "R196", "R197", "R199", "R200")
            } else {
                ("R261", "R262", "R264", "R265", "R267", "R268")
            };

        let party_names = representative
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PartyName"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .count();
        if party_names != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{name_rule}: {context} должен содержать ровно один PartyName; найдено {party_names}"
            ));
        }
        for party_name in representative.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyName"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let names = party_name
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "Name"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if names != 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: {context}/cac:PartyName должен содержать ровно один cbc:Name; найдено {names}"
                ));
            }
        }

        let schemes: Vec<Node> = representative
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PartyTaxScheme"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();
        if schemes.len() != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{scheme_rule}: {context} должен содержать ровно один PartyTaxScheme; найдено {}",
                schemes.len()
            ));
        }

        let mut has_vat_identifier = false;
        for scheme in &schemes {
            let tax_schemes: Vec<Node> = scheme
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "TaxScheme"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .collect();
            if tax_schemes.len() != 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: {context}/PartyTaxScheme должен содержать ровно один cac:TaxScheme; найдено {}",
                    tax_schemes.len()
                ));
            }

            let company_ids: Vec<Node> = scheme
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "CompanyID"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .collect();
            if company_ids.len() != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{tax_id_rule}: {context}/PartyTaxScheme должен содержать ровно один CompanyID; найдено {}",
                    company_ids.len()
                ));
            }

            for tax_scheme in &tax_schemes {
                let ids: Vec<Node> = tax_scheme
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "ID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .collect();
                if ids.len() != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{}: {context}/TaxScheme должен содержать ровно один ID; найдено {}",
                        if is_credit_note { "R195" } else { "R263" },
                        ids.len()
                    ));
                }

                let is_vat = ids.len() == 1
                    && ids[0]
                        .text()
                        .is_some_and(|value| value.trim().eq_ignore_ascii_case("VAT"));
                if is_vat && company_ids.len() == 1 {
                    if let Some(value) = company_ids[0].text() {
                        if !value.trim().is_empty() {
                            has_vat_identifier = true;
                        }
                        validate_peppol_vat_country_prefix(
                            value,
                            "налогового представителя",
                            errors,
                        );
                    }
                }
            }
        }

        if !has_vat_identifier {
            errors.push(format!(
                "BR-56: {context} должен содержать VAT CompanyID в PartyTaxScheme/TaxScheme"
            ));
        }

        validate_party_postal_address_cardinality(
            *representative,
            &context,
            address_rule,
            country_rule,
            code_rule,
            None,
            errors,
        );
    }
}

fn peppol_tax_scheme_has_company_id(group: Node, vat_only: bool) -> bool {
    if vat_only
        && !child(group, "TaxScheme")
            .and_then(|scheme| optional_text(scheme, &["ID"]))
            .is_some_and(|value| value.eq_ignore_ascii_case("VAT"))
    {
        return false;
    }

    group.children().any(|node| {
        node.is_element()
            && node.tag_name().name() == "CompanyID"
            && node.tag_name().namespace() == Some(CBC_NS)
    })
}

fn peppol_party_has_company_id(root: Node, party_path: &[&str], vat_only: bool) -> bool {
    find_path(root, party_path).is_some_and(|party| {
        party.children().any(|group| {
            group.is_element()
                && group.tag_name().name() == "PartyTaxScheme"
                && group.tag_name().namespace() == Some(CAC_NS)
                && peppol_tax_scheme_has_company_id(group, vat_only)
        })
    })
}

fn peppol_tax_representative_has_vat_id(root: Node) -> bool {
    root.children().any(|representative| {
        representative.is_element()
            && representative.tag_name().name() == "TaxRepresentativeParty"
            && representative.tag_name().namespace() == Some(CAC_NS)
            && representative.children().any(|group| {
                group.is_element()
                    && group.tag_name().name() == "PartyTaxScheme"
                    && group.tag_name().namespace() == Some(CAC_NS)
                    && peppol_tax_scheme_has_company_id(group, true)
            })
    })
}

fn peppol_buyer_has_legal_registration_id(root: Node) -> bool {
    find_path(root, &["AccountingCustomerParty", "Party"])
        .is_some_and(|party| !party_legal_entity_company_ids(party).is_empty())
}

fn peppol_category_is_vat(category: Node, expected_code: &str) -> bool {
    optional_text(category, &["ID"]).as_deref() == Some(expected_code)
        && child(category, "TaxScheme")
            .and_then(|scheme| optional_text(scheme, &["ID"]))
            .is_some_and(|value| value.eq_ignore_ascii_case("VAT"))
}

fn peppol_has_line_vat_category(root: Node, expected_code: &str) -> bool {
    let line_name = if root.tag_name().name() == "CreditNote" {
        "CreditNoteLine"
    } else {
        "InvoiceLine"
    };

    root.children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == line_name
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .filter_map(|line| child(line, "Item"))
        .filter_map(|item| child(item, "ClassifiedTaxCategory"))
        .any(|category| peppol_category_is_vat(category, expected_code))
}

fn peppol_has_document_allowance_charge_vat_category(
    root: Node,
    expected_code: &str,
    charge_indicator: &str,
) -> bool {
    root.children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AllowanceCharge"
                && node.tag_name().namespace() == Some(CAC_NS)
                && optional_text(*node, &["ChargeIndicator"]).as_deref() == Some(charge_indicator)
        })
        .filter_map(|allowance| child(allowance, "TaxCategory"))
        .any(|category| peppol_category_is_vat(category, expected_code))
}

fn validate_peppol_conditional_vat_identifiers(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let seller = &["AccountingSupplierParty", "Party"];
    let buyer = &["AccountingCustomerParty", "Party"];
    let seller_any_tax_id = peppol_party_has_company_id(root, seller, false);
    let seller_vat_id = peppol_party_has_company_id(root, seller, true)
        || peppol_tax_representative_has_vat_id(root);
    let tax_representative_vat_id = peppol_tax_representative_has_vat_id(root);
    let buyer_vat_id = peppol_party_has_company_id(root, buyer, true);
    let buyer_legal_id = peppol_buyer_has_legal_registration_id(root);

    // November 2026 EN 16931 UBL rules. The same XPath contexts cover
    // UBL Invoice and UBL CreditNote. Only VAT-scheme categories trigger
    // these conditional identifier requirements.
    let categories = [
        ("S", "BR-S"),
        ("Z", "BR-Z"),
        ("E", "BR-E"),
        ("AE", "BR-AE"),
        ("K", "BR-IC"),
        ("G", "BR-G"),
        ("O", "BR-O"),
    ];

    for (category_code, rule_prefix) in categories {
        let line = peppol_has_line_vat_category(root, category_code);
        let allowance =
            peppol_has_document_allowance_charge_vat_category(root, category_code, "false");
        let charge = peppol_has_document_allowance_charge_vat_category(root, category_code, "true");

        for (present, suffix) in [(line, "02"), (allowance, "03"), (charge, "04")] {
            if !present {
                continue;
            }

            let valid = match category_code {
                // Standard, zero-rated and exempt: supplier tax identifier
                // (VAT or another tax registration) or tax representative VAT ID.
                "S" | "Z" | "E" => seller_any_tax_id || tax_representative_vat_id,
                // Reverse charge: supplier tax identifier / representative VAT
                // and buyer VAT identifier or legal registration identifier.
                "AE" => {
                    (seller_any_tax_id || tax_representative_vat_id)
                        && (buyer_vat_id || buyer_legal_id)
                }
                // Intra-community supply: seller VAT / representative VAT and buyer VAT.
                "K" => seller_vat_id && buyer_vat_id,
                // Export: seller VAT / representative VAT.
                "G" => seller_vat_id,
                // Not subject to VAT: VAT identifiers must not be present.
                "O" => !(seller_vat_id || buyer_vat_id),
                _ => true,
            };

            if !valid {
                errors.push(format!(
                    "{rule_prefix}-{suffix}: условие наличия VAT/налоговых идентификаторов для VAT-категории {category_code} не выполнено"
                ));
            }
        }
    }
}

fn validate_peppol_vat_country_prefix(
    identifier: &str,
    party_label: &str,
    errors: &mut Vec<String>,
) {
    // Exact country-prefix set from the November 2026 BR-CO-09 XPath.
    const ISO_3166_ALPHA2_PREFIXES: &str = "1A AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BL BJ BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IO IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS XI YE YT ZA ZW";
    let prefix = identifier.get(..2).unwrap_or("");
    if prefix != "EL"
        && !ISO_3166_ALPHA2_PREFIXES
            .split_whitespace()
            .any(|code| code == prefix)
    {
        errors.push(format!(
            "BR-CO-09: VAT identifier {identifier:?} у {party_label} должен начинаться с допустимого ISO 3166-1 alpha-2 кода страны (для Греции также EL)"
        ));
    }
}

fn validate_xrechnung_mandatory_fields(
    root: Node,
    lines: &[Node],
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(
            ProfileKind::XRechnungStandard | ProfileKind::XRechnungExtension
        )
    ) {
        return;
    }

    // BR-DE-3 / BR-DE-4: seller postal address.
    if !has_text(
        root,
        &[
            "AccountingSupplierParty",
            "Party",
            "PostalAddress",
            "CityName",
        ],
    ) {
        errors.push("BR-DE-3: fehlt Seller city (BT-37)".to_string());
    }
    if !has_text(
        root,
        &[
            "AccountingSupplierParty",
            "Party",
            "PostalAddress",
            "PostalZone",
        ],
    ) {
        errors.push("BR-DE-4: fehlt Seller post code (BT-38)".to_string());
    }

    // BR-DE-2 / BR-DE-5..7: seller contact group and its three required fields.
    let seller_contact = find_path(root, &["AccountingSupplierParty", "Party", "Contact"]);
    if seller_contact.is_none() {
        errors.push("BR-DE-2: fehlt Seller Contact (BG-6)".to_string());
    }
    if !seller_contact.is_some_and(|contact| has_text(contact, &["Name"])) {
        errors.push("BR-DE-5: fehlt Seller contact point (BT-41)".to_string());
    }
    if !seller_contact.is_some_and(|contact| has_text(contact, &["Telephone"])) {
        errors.push("BR-DE-6: fehlt Seller contact telephone number (BT-42)".to_string());
    }
    if !seller_contact.is_some_and(|contact| has_text(contact, &["ElectronicMail"])) {
        errors.push("BR-DE-7: fehlt Seller contact email address (BT-43)".to_string());
    }

    // BR-DE-8 / BR-DE-9: buyer postal address.
    if !has_text(
        root,
        &[
            "AccountingCustomerParty",
            "Party",
            "PostalAddress",
            "CityName",
        ],
    ) {
        errors.push("BR-DE-8: fehlt Buyer city (BT-52)".to_string());
    }
    if !has_text(
        root,
        &[
            "AccountingCustomerParty",
            "Party",
            "PostalAddress",
            "PostalZone",
        ],
    ) {
        errors.push("BR-DE-9: fehlt Buyer post code (BT-53)".to_string());
    }

    // BR-DE-1: the payment instructions group must be present and identify a means.
    let payment_means = child(root, "PaymentMeans");
    if !payment_means.is_some_and(|means| has_text(means, &["PaymentMeansCode"])) {
        errors.push(
            "BR-DE-1: fehlt Payment Instructions (BG-16) / PaymentMeansCode (BT-81)".to_string(),
        );
    }

    // BR-DE-16: a seller tax identifier or a tax representative is required
    // when one of the specified VAT categories is used on a line or document allowance/charge.
    const TAX_ID_REQUIRED_CATEGORIES: &[&str] = &["S", "Z", "E", "AE", "K", "G", "L", "M"];
    let line_uses_category = lines.iter().any(|line| {
        find_path(*line, &["Item", "ClassifiedTaxCategory", "ID"])
            .and_then(|node| node.text())
            .map(str::trim)
            .is_some_and(|code| TAX_ID_REQUIRED_CATEGORIES.contains(&code))
    });
    let document_allowance_uses_category = root.children().any(|node| {
        node.is_element()
            && node.tag_name().name() == "AllowanceCharge"
            && node.tag_name().namespace() == Some(CAC_NS)
            && find_path(node, &["TaxCategory", "ID"])
                .and_then(|id| id.text())
                .map(str::trim)
                .is_some_and(|code| TAX_ID_REQUIRED_CATEGORIES.contains(&code))
    });
    if line_uses_category || document_allowance_uses_category {
        let seller_has_tax_id = find_path(
            root,
            &[
                "AccountingSupplierParty",
                "Party",
                "PartyTaxScheme",
                "CompanyID",
            ],
        )
        .and_then(|node| node.text())
        .is_some_and(|value| !value.trim().is_empty());
        let has_tax_representative = child(root, "TaxRepresentativeParty").is_some();
        if !seller_has_tax_id && !has_tax_representative {
            errors.push(
                "BR-DE-16: требуется Seller VAT identifier (BT-31), Seller tax registration identifier (BT-32) или TaxRepresentativeParty (BG-11)".to_string(),
            );
        }
    }
}

/// Validates a UBL Invoice or CreditNote and returns blocking findings only.
///
/// This compatibility API returns `Ok(Vec::new())` for documents without
/// blocking findings, including documents that would have warnings in the
/// detailed report. Malformed XML is returned as `Err`.
pub fn validate(text: &str) -> Result<Vec<String>, String> {
    let document = parse_document(text)?;
    let root = document.root_element();
    let mut errors = validate_document(root);

    // Keep the compatibility API aligned with the detailed API for all
    // blocking PEPPOL-COMMON findings. Warnings remain detailed-only.
    errors.extend(
        collect_peppol_common_errors(root)
            .into_iter()
            .map(|issue| issue.message),
    );

    Ok(errors)
}

fn is_skonto_integer(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_skonto_decimal(value: &str, allow_negative: bool) -> bool {
    let value = if allow_negative {
        value.strip_prefix('-').unwrap_or(value)
    } else {
        value
    };
    let Some((whole, fraction)) = value.split_once('.') else {
        return false;
    };
    is_skonto_integer(whole)
        && fraction.len() == 2
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_valid_german_skonto_line(line: &str) -> bool {
    let segments: Vec<&str> = line.split('#').collect();
    if !(segments.len() == 5 || segments.len() == 6)
        || segments[0] != ""
        || segments[1] != "SKONTO"
        || segments[segments.len() - 1] != ""
    {
        return false;
    }

    let days = segments[2].strip_prefix("TAGE=").unwrap_or("");
    let percentage = segments[3].strip_prefix("PROZENT=").unwrap_or("");
    if !is_skonto_integer(days) || !is_skonto_decimal(percentage, false) {
        return false;
    }

    segments.len() == 5
        || segments[4]
            .strip_prefix("BASISBETRAG=")
            .is_some_and(|amount| is_skonto_decimal(amount, true))
}

fn validate_peppol_german_skonto(root: Node, errors: &mut Vec<String>) {
    // DE-R-018 checks only the first cbc:Note in each PaymentTerms group.
    // It does not require Skonto to be present; it validates Skonto entries
    // when a line in BT-20 starts with '#', matching the published Schematron.
    let notes = root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PaymentTerms"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .filter_map(|payment_terms| {
            payment_terms.children().find(|node| {
                node.is_element()
                    && node.tag_name().name() == "Note"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
        });

    for note in notes {
        // XPath string-value concatenates all descendant text nodes, including
        // text split by comments or processing instructions. Reconstruct that
        // value instead of using Node::text(), which returns only the first
        // text child for an element.
        let value: String = note
            .descendants()
            .filter(|child| child.is_text())
            .filter_map(|child| child.text())
            .collect();
        let mut has_skonto_line = false;
        let mut last_skonto_line_has_newline = false;

        for raw_line in value.split_inclusive('\n') {
            let normalized =
                raw_line.trim_matches(|character| matches!(character, ' ' | '\t' | '\r' | '\n'));
            if !normalized.starts_with('#') {
                continue;
            }

            has_skonto_line = true;
            last_skonto_line_has_newline = raw_line.ends_with('\n');
            if !is_valid_german_skonto_line(normalized) {
                errors.push(
                    "DE-R-018: запись Skonto в PaymentTerms/Note (BT-20) не соответствует официальному формату Peppol"
                        .to_string(),
                );
                return;
            }
        }

        if has_skonto_line && !last_skonto_line_has_newline {
            errors.push(
                "DE-R-018: полная запись Skonto должна завершаться XML-переносом строки"
                    .to_string(),
            );
            return;
        }
    }
}

// Matches the November 2026 DE-R-019/020 IBAN assertion. The rule removes
// whitespace before checking the country/check-digit shape and MOD-97.
// It deliberately does not enforce country-specific IBAN lengths.
fn normalize_peppol_xml_space(value: &str) -> String {
    value
        .split(|character| matches!(character as u32, 9 | 10 | 13 | 32))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_valid_german_telephone(value: &str) -> bool {
    let normalized = normalize_peppol_xml_space(value);
    normalized.bytes().filter(u8::is_ascii_digit).count() >= 3
}

fn is_valid_german_email(value: &str) -> bool {
    let normalized = normalize_peppol_xml_space(value);
    if normalized.contains(' ') {
        return false;
    }

    let mut parts = normalized.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }

    let labels: Vec<&str> = domain.split('.').collect();
    labels.len() >= 2 && labels.iter().all(|label| !label.is_empty())
}

fn has_peppol_sepa_party_identifier(party: Node) -> bool {
    party
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyIdentification"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .any(|identification| {
            identification.children().any(|identifier| {
                identifier.is_element()
                    && identifier.tag_name().name() == "ID"
                    && identifier.tag_name().namespace() == Some(CBC_NS)
                    && identifier.attribute("schemeID") == Some("SEPA")
            })
        })
}

fn is_valid_peppol_iban(value: &str) -> bool {
    let compact: String = value
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    let bytes = compact.as_bytes();
    if bytes.len() < 4
        || bytes.len() > 34
        || !bytes[0].is_ascii_uppercase()
        || !bytes[1].is_ascii_uppercase()
        || !bytes[2].is_ascii_digit()
        || !bytes[3].is_ascii_digit()
        || !bytes[4..].iter().all(u8::is_ascii_alphanumeric)
    {
        return false;
    }

    // ISO 7064 MOD-97-10, streaming to avoid integer overflow.
    let mut remainder: u32 = 0;
    for byte in bytes[4..].iter().chain(bytes[..4].iter()) {
        let digits = if byte.is_ascii_digit() {
            vec![*byte - b'0']
        } else if *byte > b'@' {
            // Mirror the published XPath codepoint conversion exactly:
            // codepoint - 55 (including its treatment of lowercase letters).
            let value = *byte - 55;
            vec![value / 10, value % 10]
        } else {
            return false;
        };
        for digit in digits {
            remainder = (remainder * 10 + u32::from(digit)) % 97;
        }
    }
    remainder == 1
}

fn matches_peppol_absolute_url(value: &str) -> bool {
    // Match the official XR-URL-REGEX exactly:
    // ^([a-zA-Z])([a-zA-Z0-9+.-])+:.*  after XPath normalize-space().
    let normalized = value
        .split(|character| matches!(character, ' ' | '\t' | '\n' | '\r'))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let Some(colon) = normalized.find(':') else {
        return false;
    };
    let scheme = &normalized[..colon];
    let mut bytes = scheme.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && scheme.len() >= 2
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'))
}

fn validate_peppol_german_attachment_filenames(root: Node, errors: &mut Vec<String>) {
    // DE-R-022 applies to filenames of embedded supporting documents.
    // The rule's prose explicitly requires case-insensitive uniqueness.
    let mut previous_filenames: Vec<String> = Vec::new();
    let mut has_duplicate = false;

    for reference in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "AdditionalDocumentReference"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let filename = child(reference, "Attachment")
            .and_then(|attachment| child(attachment, "EmbeddedDocumentBinaryObject"))
            .and_then(|document| document.attribute("filename"));

        if let Some(filename) = filename {
            let normalized = filename.to_lowercase();
            if previous_filenames
                .iter()
                .any(|previous| previous == &normalized)
            {
                has_duplicate = true;
                break;
            }
            previous_filenames.push(normalized);
        }
    }

    if has_duplicate {
        errors.push(
            "DE-R-022: имена прикреплённых документов (BT-125) должны быть уникальными без учёта регистра"
                .to_string(),
        );
    }
}

fn validate_peppol_german_domestic_rules(
    root: Node,
    profile: &ProfileDetection,
    errors: &mut Vec<String>,
) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    let Some(customer) = find_path(root, &["AccountingCustomerParty", "Party"]) else {
        return;
    };

    // DE-R-001..DE-R-009 use the official supplierCountryIsDE and
    // customerCountryIsDE variables. In the November 2026 UBL Schematron
    // both variables are derived from the respective postal-address country
    // code (uppercase + normalize-space), not VAT identifier prefixes.
    let german_domestic = party_postal_country(supplier).as_deref() == Some("DE")
        && party_postal_country(customer).as_deref() == Some("DE");
    if !german_domestic {
        return;
    }

    // DE-R-T02 (fatal in Peppol BIS 3.1.0 / 2026-Q4) applies to each
    // external document reference in German domestic Invoice/CreditNote.
    // The published XPath uses normalize-space() and XR-URL-REGEX; this is
    // intentionally a regex-shape check, not a network request or full URL parser.
    for external_reference in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AdditionalDocumentReference"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .filter_map(|reference| child(reference, "Attachment"))
        .filter_map(|attachment| child(attachment, "ExternalReference"))
    {
        let uri = child(external_reference, "URI");
        let value = uri
            .map(|node| {
                node.descendants()
                    .filter(|descendant| descendant.is_text())
                    .filter_map(|descendant| descendant.text())
                    .collect::<String>()
            })
            .unwrap_or_default();
        if !matches_peppol_absolute_url(&value) {
            errors.push(
                "DE-R-T02: BT-124 (External document location) должен содержать абсолютный URL с допустимой схемой"
                    .to_string(),
            );
        }
    }

    // DE-R-023-1..DE-R-025-2: each German domestic PaymentMeans group must
    // contain only the payment-specific aggregate matching its BT-81 code.
    // The November 2026 Schematron applies these assertions to each
    // PaymentMeans independently and normalizes whitespace around BT-81.
    for payment_means in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PaymentMeans"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let payment_code = child(payment_means, "PaymentMeansCode")
            .and_then(|code| code.text())
            .map(|value| {
                value.trim_matches(|character| matches!(character as u32, 9 | 10 | 13 | 32))
            })
            .unwrap_or("");

        match payment_code {
            "30" | "58" => {
                if child(payment_means, "PayeeFinancialAccount").is_none() {
                    errors.push(
                        "DE-R-023-1: при способе оплаты 30 или 58 требуется банковский счёт получателя (BG-17)"
                            .to_string(),
                    );
                }
                if child(payment_means, "CardAccount").is_some()
                    || child(payment_means, "PaymentMandate").is_some()
                {
                    errors.push(
                        "DE-R-023-2: при способе оплаты 30 или 58 запрещены данные карты (BG-18) и прямого списания (BG-19)"
                            .to_string(),
                    );
                }
            }
            "48" | "54" | "55" => {
                if child(payment_means, "CardAccount").is_none() {
                    errors.push(
                        "DE-R-024-1: при способе оплаты 48, 54 или 55 требуются данные карты (BG-18)"
                            .to_string(),
                    );
                }
                if child(payment_means, "PayeeFinancialAccount").is_some()
                    || child(payment_means, "PaymentMandate").is_some()
                {
                    errors.push(
                        "DE-R-024-2: при способе оплаты 48, 54 или 55 запрещены банковский счёт получателя (BG-17) и прямое списание (BG-19)"
                            .to_string(),
                    );
                }
            }
            "59" => {
                if child(payment_means, "PaymentMandate").is_none() {
                    errors.push(
                        "DE-R-025-1: при способе оплаты 59 требуется группа прямого списания (BG-19)"
                            .to_string(),
                    );
                }
                if child(payment_means, "PayeeFinancialAccount").is_some()
                    || child(payment_means, "CardAccount").is_some()
                {
                    errors.push(
                        "DE-R-025-2: при способе оплаты 59 запрещены банковский счёт получателя (BG-17) и данные карты (BG-18)"
                            .to_string(),
                    );
                }
            }
            _ => {}
        }
    }

    // DE-R-001: the document must contain the PaymentMeans group.
    if !root.children().any(|node| {
        node.is_element()
            && node.tag_name().name() == "PaymentMeans"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        errors.push(
            "DE-R-001: для внутреннего немецкого документа требуется PaymentMeans (BG-16)"
                .to_string(),
        );
    }

    // DE-R-002: the seller contact group itself is mandatory.
    let supplier_contact = find_path(supplier, &["Contact"]);
    if let Some(supplier_contact) = supplier_contact {
        // DE-R-005..DE-R-007 apply only when the Contact context exists.
        for (element, code, label) in [
            ("Name", "DE-R-005", "имя контактного лица продавца (BT-41)"),
            (
                "Telephone",
                "DE-R-006",
                "телефон контактного лица продавца (BT-42)",
            ),
            (
                "ElectronicMail",
                "DE-R-007",
                "электронная почта контактного лица продавца (BT-43)",
            ),
        ] {
            if !has_text(supplier_contact, &[element]) {
                errors.push(format!("{code}: требуется {label}"));
            }
        }
    } else {
        errors.push(
            "DE-R-002: для внутреннего немецкого документа требуется контакт продавца (BG-6)"
                .to_string(),
        );
    }

    validate_peppol_german_party_address_rules(root, supplier, customer, errors);
    validate_peppol_german_attachment_filenames(root, errors);
    validate_peppol_german_skonto(root, errors);

    // DE-R-014: unlike generic BR-48, the German rule requires BT-119
    // for every document VAT breakdown, including category O.
    for subtotal in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxTotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .flat_map(|total| {
            total.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "TaxSubtotal"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
        })
    {
        let has_rate =
            child(subtotal, "TaxCategory").is_some_and(|category| has_text(category, &["Percent"]));
        if !has_rate {
            errors.push(
                "DE-R-014: для немецкого внутреннего документа требуется ставка НДС в VAT breakdown (BT-119)"
                    .to_string(),
            );
        }
    }

    // DE-R-015 specifically requires BuyerReference; OrderReference does
    // not satisfy this national rule even though generic Peppol R003 allows it.
    if !has_text(root, &["BuyerReference"]) {
        errors.push(
            "DE-R-015: для немецкого внутреннего документа требуется BuyerReference (BT-10)"
                .to_string(),
        );
    }

    // DE-R-016 covers the exact VAT category set and contexts published by
    // the November 2026 UBL Schematron: line categories and document-level
    // allowance/charge categories. No TaxScheme filter is applied here.
    const DE_R_016_VAT_CODES: &[&str] = &["S", "Z", "E", "AE", "K", "G", "L", "M"];
    let has_de_r_016_category = root.children().any(|node| {
        if !node.is_element() || node.tag_name().namespace() != Some(CAC_NS) {
            return false;
        }
        match node.tag_name().name() {
            "AllowanceCharge" => child(node, "TaxCategory")
                .and_then(|category| optional_text(category, &["ID"]))
                .is_some_and(|code| DE_R_016_VAT_CODES.contains(&code.as_str())),
            "InvoiceLine" | "CreditNoteLine" => child(node, "Item")
                .and_then(|item| child(item, "ClassifiedTaxCategory"))
                .and_then(|category| optional_text(category, &["ID"]))
                .is_some_and(|code| DE_R_016_VAT_CODES.contains(&code.as_str())),
            _ => false,
        }
    });
    let seller_has_bt31_or_bt32 =
        peppol_party_has_company_id(root, &["AccountingSupplierParty", "Party"], false);
    let has_tax_representative = child(root, "TaxRepresentativeParty").is_some();
    if has_de_r_016_category && !seller_has_bt31_or_bt32 && !has_tax_representative {
        errors.push(
            "DE-R-016: при указанных немецких VAT-категориях требуется Seller VAT ID, налоговый регистрационный номер или TaxRepresentativeParty"
                .to_string(),
        );
    }

    // DE-R-030/031 are document-level fatal assertions. Their Schematron
    // tests check node presence (not non-empty text) whenever any BG-19 exists.
    let has_direct_debit = root.children().any(|payment_means| {
        payment_means.is_element()
            && payment_means.tag_name().name() == "PaymentMeans"
            && payment_means.tag_name().namespace() == Some(CAC_NS)
            && child(payment_means, "PaymentMandate").is_some()
    });
    if has_direct_debit {
        let has_creditor_identifier = has_peppol_sepa_party_identifier(supplier)
            || child(root, "PayeeParty").is_some_and(has_peppol_sepa_party_identifier);
        if !has_creditor_identifier {
            errors.push(
                "DE-R-030: при прямом списании требуется идентификатор кредитора SEPA (BT-90) у продавца или получателя платежа"
                    .to_string(),
            );
        }

        let has_debited_account_identifier = root.children().any(|payment_means| {
            if !payment_means.is_element()
                || payment_means.tag_name().name() != "PaymentMeans"
                || payment_means.tag_name().namespace() != Some(CAC_NS)
            {
                return false;
            }
            child(payment_means, "PaymentMandate")
                .and_then(|mandate| child(mandate, "PayerFinancialAccount"))
                .is_some_and(|account| child(account, "ID").is_some())
        });
        if !has_debited_account_identifier {
            errors.push(
                "DE-R-031: при прямом списании требуется идентификатор списываемого счёта (BT-91)"
                    .to_string(),
            );
        }
    }
}

fn is_swedish_postal_party(party: Node) -> bool {
    find_path(party, &["PostalAddress", "Country", "IdentificationCode"])
        .is_some_and(|country| xml_node_string_value(country) == "SE")
}

fn is_xpath_numeric_value(value: &str) -> bool {
    // XPath 1.0 number() accepts an optional minus sign and a decimal
    // representation, but not Rust-specific forms such as exponent notation.
    let value = normalize_xml_space(value);
    if value.is_empty() {
        return false;
    }
    let value = value.strip_prefix('-').unwrap_or(&value);
    let mut parts = value.split('.');
    let integer = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if parts.next().is_some() {
        return false;
    }
    let integer_is_valid = integer.bytes().all(|byte| byte.is_ascii_digit());
    let fraction_is_valid =
        fraction.is_none_or(|part| part.bytes().all(|byte| byte.is_ascii_digit()));
    let has_digit = integer.bytes().any(|byte| byte.is_ascii_digit())
        || fraction.is_some_and(|part| part.bytes().any(|byte| byte.is_ascii_digit()));
    integer_is_valid && fraction_is_valid && has_digit
}

// Mirrors the official OpenPeppol u:abn helper for an 11-digit Australian ABN.
fn is_valid_australian_business_number(value: &str) -> bool {
    let digits = value.as_bytes();
    if digits.len() != 11 || !digits.iter().all(u8::is_ascii_digit) {
        return false;
    }

    const WEIGHTS: [i32; 11] = [10, 1, 3, 5, 7, 9, 11, 13, 15, 17, 19];
    let weighted_sum: i32 = digits
        .iter()
        .zip(WEIGHTS)
        .enumerate()
        .map(|(index, (digit, weight))| {
            let digit = i32::from(*digit - b'0');
            let adjusted = if index == 0 { digit - 1 } else { digit };
            adjusted * weight
        })
        .sum();

    weighted_sum.rem_euclid(89) == 0
}

fn is_valid_swedish_organisation_number(value: &str) -> bool {
    // Exact logic of OpenPeppol u:checkSEOrgnr in the UBL Schematron:
    // numeric input, first nine digits as the main part, tenth as check digit.
    // Length is checked independently by SE-R-004.
    let digits = value.as_bytes();
    if !digits.iter().all(u8::is_ascii_digit) || digits.len() < 10 {
        return false;
    }

    let mut sum = 0_u32;
    for (position, digit) in digits[..9].iter().rev().enumerate() {
        let value = u32::from(*digit - b'0');
        if position % 2 == 0 {
            let doubled = value * 2;
            sum += doubled % 10 + doubled / 10;
        } else {
            sum += value;
        }
    }

    let calculated_check_digit = (10 - sum % 10) % 10;
    calculated_check_digit == u32::from(digits[9] - b'0')
}

fn validate_peppol_swedish_rules(root: Node, profile: &ProfileDetection, errors: &mut Vec<String>) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };
    let swedish_supplier = is_swedish_postal_party(supplier);

    // SE-R-001/002: Swedish VAT identifiers require the exact VAT scheme,
    // an SE prefix, and the Swedish supplier postal-country context.
    if swedish_supplier {
        for tax_scheme in supplier.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyTaxScheme"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let is_vat = child(tax_scheme, "TaxScheme")
                .and_then(|scheme| child(scheme, "ID"))
                .is_some_and(|scheme_id| xml_node_string_value(scheme_id) == "VAT");
            if !is_vat {
                continue;
            }
            let Some(company_id) = child(tax_scheme, "CompanyID") else {
                continue;
            };
            let value = xml_node_string_value(company_id);
            if !value.starts_with("SE") {
                continue;
            }

            if normalize_xml_space(&value).chars().count() != 14 {
                errors.push(
                    "SE-R-001: шведский VAT-номер поставщика должен содержать 14 символов"
                        .to_string(),
                );
            }
            let trailing_twelve: String = value.chars().skip(2).take(12).collect();
            if !is_xpath_numeric_value(&trailing_twelve) {
                errors.push(
                    "SE-R-002: последние 12 символов шведского VAT-номера должны быть числовыми"
                        .to_string(),
                );
            }
        }

        // SE-R-003/004/013 share the exact PartyLegalEntity context.
        for legal_entity in supplier.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyLegalEntity"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let Some(company_id) = child(legal_entity, "CompanyID") else {
                continue;
            };
            let value = xml_node_string_value(company_id);
            if !is_xpath_numeric_value(&value) {
                errors.push(
                    "SE-R-003: шведский регистрационный номер организации должен быть числовым"
                        .to_string(),
                );
            }
            if normalize_xml_space(&value).chars().count() != 10 {
                errors.push(
                    "SE-R-004: шведский регистрационный номер организации должен содержать 10 символов"
                        .to_string(),
                );
            }
            if !is_valid_swedish_organisation_number(&normalize_xml_space(&value)) {
                errors.push(
                    "SE-R-013: контрольная цифра шведского регистрационного номера организации не соответствует алгоритму Luhn"
                        .to_string(),
                );
            }
        }

        // SE-R-005: every non-VAT Seller tax registration identifier is
        // checked when the seller has a legal registration CompanyID.
        let has_legal_company_id = supplier.children().any(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyLegalEntity"
                && node.tag_name().namespace() == Some(CAC_NS)
                && child(node, "CompanyID").is_some()
        });
        if has_legal_company_id {
            for tax_scheme in supplier.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PartyTaxScheme"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let scheme_id = child(tax_scheme, "TaxScheme")
                    .and_then(|scheme| child(scheme, "ID"))
                    .map(xml_node_string_value)
                    .unwrap_or_default();
                if normalize_xml_space(&scheme_id).to_uppercase() == "VAT" {
                    continue;
                }
                if let Some(company_id) = child(tax_scheme, "CompanyID") {
                    let value =
                        normalize_xml_space(&xml_node_string_value(company_id)).to_uppercase();
                    if value != "GODKÄND FÖR F-SKATT" {
                        errors.push(
                            "SE-R-005: для шведского поставщика в Seller tax registration identifier требуется GODKÄND FÖR F-SKATT"
                                .to_string(),
                        );
                    }
                }
            }
        }
    }

    // SE-R-006 is domestic-only in the November 2026 release, and its UBL
    // context selects category S only. It requires a Swedish VAT prefix too.
    let swedish_vat_supplier = swedish_supplier
        && supplier.children().any(|tax_scheme| {
            tax_scheme.is_element()
                && tax_scheme.tag_name().name() == "PartyTaxScheme"
                && tax_scheme.tag_name().namespace() == Some(CAC_NS)
                && child(tax_scheme, "TaxScheme")
                    .and_then(|scheme| child(scheme, "ID"))
                    .is_some_and(|id| xml_node_string_value(id) == "VAT")
                && child(tax_scheme, "CompanyID")
                    .is_some_and(|id| xml_node_string_value(id).starts_with("SE"))
        });
    let swedish_buyer =
        find_path(root, &["AccountingCustomerParty", "Party"]).is_some_and(is_swedish_postal_party);
    if swedish_vat_supplier && swedish_buyer {
        for category in root.descendants().filter(|node| {
            node.is_element()
                && node.tag_name().namespace() == Some(CAC_NS)
                && matches!(
                    node.tag_name().name(),
                    "TaxCategory" | "ClassifiedTaxCategory"
                )
        }) {
            let is_standard_category =
                child(category, "ID").is_some_and(|id| xml_node_string_value(id) == "S");
            if !is_standard_category {
                continue;
            }
            let valid_rate = child(category, "Percent")
                .map(xml_node_string_value)
                .is_some_and(|value| {
                    is_xpath_numeric_value(&value)
                        && value
                            .trim()
                            .parse::<f64>()
                            .is_ok_and(|rate| rate == 6.0 || rate == 12.0 || rate == 25.0)
                });
            if !valid_rate {
                errors.push(
                    "SE-R-006: для стандартной категории VAT S в шведской внутренней операции ставка должна быть 6, 12 или 25"
                        .to_string(),
                );
            }
        }
    }
}

fn validate_peppol_danish_rules(root: Node, profile: &ProfileDetection, errors: &mut Vec<String>) {
    if !matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return;
    };

    // The November 2026 UBL Schematron defines DKSupplierCountry and
    // DKCustomerCountry directly from the respective postal-address country
    // codes. Unlike the general supplierCountry/customerCountry variables,
    // these national variables do not use VAT-prefix fallbacks.
    let supplier_postal_country = find_path(
        supplier,
        &["PostalAddress", "Country", "IdentificationCode"],
    )
    .and_then(|node| node.text())
    .unwrap_or("");
    let danish_supplier = supplier_postal_country == "DK";

    // DK-R-002: seller legal registration identifier is required whenever
    // the Danish supplier country variable is DK, even for cross-border buyers.
    let seller_cvr = find_path(root, &["AccountingSupplierParty", "Party"])
        .and_then(|party| party_legal_entity_company_ids(party).into_iter().next())
        .and_then(|node| node.text())
        .map(normalize_xml_space)
        .unwrap_or_default();
    if danish_supplier && seller_cvr.is_empty() {
        errors.push(
            "DK-R-002: для датского поставщика требуется CVR в PartyLegalEntity/CompanyID"
                .to_string(),
        );
    }

    // DK-R-014: if seller CompanyID is present, its schemeID must be 0184.
    // The rule uses the seller-country variable only and also applies when
    // the buyer is outside Denmark or the buyer party is absent.
    if danish_supplier {
        if let Some(company_id) = find_path(root, &["AccountingSupplierParty", "Party"])
            .and_then(|party| party_legal_entity_company_ids(party).into_iter().next())
        {
            let scheme_id = company_id
                .attribute("schemeID")
                .map(normalize_xml_space)
                .unwrap_or_default();
            if scheme_id != "0184" {
                errors.push(
                    "DK-R-014: CompanyID датского поставщика должен иметь schemeID=0184"
                        .to_string(),
                );
            }
        }
    }

    // DK-R-003..DK-R-006 require the buyer-country variable as well.
    // DK-R-002 above intentionally remains applicable without a buyer party.
    let Some(customer) = find_path(root, &["AccountingCustomerParty", "Party"]) else {
        return;
    };
    let customer_postal_country = find_path(
        customer,
        &["PostalAddress", "Country", "IdentificationCode"],
    )
    .and_then(|node| node.text())
    .unwrap_or("");
    let danish_domestic = danish_supplier && customer_postal_country == "DK";

    if danish_domestic {
        // DK-R-016: a Danish domestic CreditNote cannot have a negative
        // PayableAmount. The published assertion does not apply to Invoice.
        if is_credit_note {
            let payable_amount = find_path(root, &["LegalMonetaryTotal", "PayableAmount"])
                .and_then(|node| node.text())
                .map(normalize_xml_space)
                .unwrap_or_default();
            if payable_amount
                .parse::<f64>()
                .is_ok_and(|amount| amount < 0.0)
            {
                errors.push(
                    "DK-R-016: датская внутренняя CreditNote не может иметь отрицательный PayableAmount"
                        .to_string(),
                );
            }
        }

        // DK-R-017: if the buyer CompanyID exists in a DK/DK transaction,
        // its schemeID must normalize to exactly 0184.
        if let Some(company_id) = party_legal_entity_company_ids(customer).into_iter().next() {
            let scheme_id = company_id
                .attribute("schemeID")
                .map(normalize_xml_space)
                .unwrap_or_default();
            if scheme_id != "0184" {
                errors.push(
                    "DK-R-017: CompanyID датского покупателя должен иметь schemeID=0184"
                        .to_string(),
                );
            }
        }

        // DK-R-013: every PartyIdentification group with a cbc:ID must have
        // a non-empty schemeID. The rule applies to both parties and documents.
        for party in [supplier, customer] {
            for identification in party.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PartyIdentification"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                if let Some(identifier) = child(identification, "ID") {
                    let scheme_id = identifier
                        .attribute("schemeID")
                        .map(normalize_xml_space)
                        .unwrap_or_default();
                    if scheme_id.is_empty() {
                        errors.push(
                            "DK-R-013: PartyIdentification/ID в датском внутреннем документе должен иметь непустой schemeID"
                                .to_string(),
                        );
                    }
                }
            }
        }

        // DK-R-003: on each InvoiceLine/CreditNoteLine, a TST classification
        // requires one of the four listVersionID lexical forms accepted by
        // the official November 2026 assertion.
        let line_name = if is_credit_note {
            "CreditNoteLine"
        } else {
            "InvoiceLine"
        };
        for line in root.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == line_name
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let classification_codes: Vec<Node> = line
                .descendants()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "ItemClassificationCode"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .collect();
            let has_tst = classification_codes
                .iter()
                .any(|node| node.attribute("listID") == Some("TST"));
            const ALLOWED_UNSPSC_VERSIONS: &[&str] =
                &["19.05.01", "19.0501", "26.08.01", "26.0801"];
            let has_allowed_version = classification_codes.iter().any(|node| {
                node.attribute("listVersionID")
                    .is_some_and(|version| ALLOWED_UNSPSC_VERSIONS.contains(&version))
            });
            if has_tst && !has_allowed_version {
                errors.push(
                    "DK-R-003: классификация UNSPSC с listID=TST должна использовать listVersionID 19.05.01 или 26.08.01"
                        .to_string(),
                );
            }
        }

        // DK-R-004: this Schematron context covers every UBL AllowanceCharge
        // group (document-, line-, and price-level) for DK/DK transactions.
        for allowance in root.descendants().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AllowanceCharge"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let reason_code =
                child(allowance, "AllowanceChargeReasonCode").and_then(|node| node.text());
            if reason_code != Some("ZZZ") {
                continue;
            }

            let reason = child(allowance, "AllowanceChargeReason")
                .and_then(|node| node.text())
                .unwrap_or("");
            let normalized_reason = normalize_xml_space(reason);
            let four_digit_tax_category = normalized_reason.len() == 4
                && normalized_reason
                    .parse::<f64>()
                    .is_ok_and(|value| (0.0..=9999.0).contains(&value));
            let delimited_reason =
                reason.contains('#') && !reason.starts_with('#') && !reason.ends_with('#');
            if !four_digit_tax_category && !delimited_reason {
                errors.push(
                    "DK-R-004: при AllowanceChargeReasonCode=ZZZ требуется четырёхзначная категория налога или текст с # не в начале и не в конце"
                        .to_string(),
                );
            }
        }

        // DK-R-005 and DK-R-006 are defined only for UBL Invoice,
        // not CreditNote. Match PaymentMeansCode as the XPath does:
        // no implicit whitespace normalization is applied.
        if is_invoice {
            const ALLOWED_PAYMENT_CODES: &[&str] = &[
                "1", "10", "31", "42", "48", "49", "50", "58", "59", "93", "97",
            ];
            for payment_means in root.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PaymentMeans"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let code = child(payment_means, "PaymentMeansCode")
                    .and_then(|node| node.text())
                    .unwrap_or("");
                if !ALLOWED_PAYMENT_CODES.contains(&code) {
                    errors.push(format!(
                        "DK-R-005: код PaymentMeansCode {code:?} не входит в допустимый датский список"
                    ));
                }

                let payee_account_id = find_path(payment_means, &["PayeeFinancialAccount", "ID"])
                    .and_then(|node| node.text())
                    .unwrap_or("");
                let account_id = normalize_xml_space(payee_account_id);
                let registration_id = find_path(
                    payment_means,
                    &["PayeeFinancialAccount", "FinancialInstitutionBranch", "ID"],
                )
                .and_then(|node| node.text())
                .map(normalize_xml_space)
                .unwrap_or_default();
                if matches!(code, "31" | "42")
                    && (account_id.is_empty() || registration_id.is_empty())
                {
                    errors.push(
                        "DK-R-006: для PaymentMeansCode 31 или 42 требуются банковский счёт и регистрационный номер банка"
                            .to_string(),
                    );
                }

                // DK-R-007: code 49 requires both the mandate identifier
                // and the payer's financial-account identifier.
                if code == "49" {
                    let mandate_id = find_path(payment_means, &["PaymentMandate", "ID"])
                        .and_then(|node| node.text())
                        .map(normalize_xml_space)
                        .unwrap_or_default();
                    let payer_account_id = find_path(
                        payment_means,
                        &["PaymentMandate", "PayerFinancialAccount", "ID"],
                    )
                    .and_then(|node| node.text())
                    .map(normalize_xml_space)
                    .unwrap_or_default();
                    if mandate_id.is_empty() || payer_account_id.is_empty() {
                        errors.push(
                            "DK-R-007: при PaymentMeansCode 49 требуются ID мандата и ID счёта плательщика"
                                .to_string(),
                        );
                    }
                }

                let payment_id = child(payment_means, "PaymentID")
                    .and_then(|node| node.text())
                    .unwrap_or("");

                // DK-R-008: Danish Giro (code 50) requires one of the
                // specified card-type prefixes and a 7- or 8-digit account.
                if code == "50" {
                    let valid_giro_prefix = ["01#", "04#", "15#"]
                        .iter()
                        .any(|prefix| payment_id.starts_with(prefix));
                    let valid_giro_account = (7..=8).contains(&payee_account_id.chars().count())
                        && payee_account_id.bytes().all(|byte| byte.is_ascii_digit());
                    if !valid_giro_prefix || !valid_giro_account {
                        errors.push(
                            "DK-R-008: при PaymentMeansCode 50 требуется PaymentID с префиксом 01#, 04# или 15# и 7–8-значный Giro-счёт"
                                .to_string(),
                        );
                    }

                    // DK-R-009: 04#/15# Giro PaymentIDs must contain a
                    // 16-character instruction identifier (19 characters total).
                    if (payment_id.starts_with("04#") || payment_id.starts_with("15#"))
                        && payment_id.chars().count() != 19
                    {
                        errors.push(
                            "DK-R-009: при префиксе 04# или 15# в PaymentID требуется ровно 16 символов instruction ID"
                                .to_string(),
                        );
                    }
                }

                // DK-R-010: Danish FIK (code 93) requires a recognized
                // card-type prefix and an exactly eight-character account.
                if code == "93" {
                    let valid_fik_prefix = ["71#", "73#", "75#"]
                        .iter()
                        .any(|prefix| payment_id.starts_with(prefix));
                    if !valid_fik_prefix || payee_account_id.chars().count() != 8 {
                        errors.push(
                            "DK-R-010: при PaymentMeansCode 93 требуется PaymentID с префиксом 71#, 73# или 75# и восьмисимвольный счёт"
                                .to_string(),
                        );
                    }

                    // DK-R-011: 71#/75# FIK PaymentIDs carry a 15- or
                    // 16-character instruction identifier.
                    if (payment_id.starts_with("71#") || payment_id.starts_with("75#"))
                        && !matches!(payment_id.chars().count(), 18 | 19)
                    {
                        errors.push(
                            "DK-R-011: при префиксе 71# или 75# длина PaymentID должна быть 18 или 19 символов"
                                .to_string(),
                        );
                    }
                }
            }
        }
    }
}

fn validate_peppol_german_party_address_rules(
    root: Node,
    supplier: Node,
    customer: Node,
    errors: &mut Vec<String>,
) {
    // DE-R-003/004 and DE-R-008/009 are evaluated in the context of an
    // existing PostalAddress element. Missing addresses are handled by the
    // general Peppol postal-address cardinality rules.
    if let Some(address) = child(supplier, "PostalAddress") {
        for (element, code, label) in [
            ("CityName", "DE-R-003", "город продавца (BT-37)"),
            ("PostalZone", "DE-R-004", "почтовый индекс продавца (BT-38)"),
        ] {
            if !has_text(address, &[element]) {
                errors.push(format!("{code}: требуется {label}"));
            }
        }
    }

    if let Some(address) = child(customer, "PostalAddress") {
        for (element, code, label) in [
            ("CityName", "DE-R-008", "город покупателя (BT-52)"),
            (
                "PostalZone",
                "DE-R-009",
                "почтовый индекс покупателя (BT-53)",
            ),
        ] {
            if !has_text(address, &[element]) {
                errors.push(format!("{code}: требуется {label}"));
            }
        }
    }

    // DE-R-010/011 apply only when the optional Deliver-to Address (BG-15)
    // exists. The Schematron context is the Address element itself, so a
    // missing Delivery, DeliveryLocation, or Address group does not trigger
    // either rule. Both assertions require non-empty normalized text.
    for delivery in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "Delivery"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let Some(location) = child(delivery, "DeliveryLocation") else {
            continue;
        };
        let Some(address) = child(location, "Address") else {
            continue;
        };
        for (element, code, label) in [
            ("CityName", "DE-R-010", "город доставки (BT-77)"),
            ("PostalZone", "DE-R-011", "почтовый индекс доставки (BT-78)"),
        ] {
            if !has_text(address, &[element]) {
                errors.push(format!("{code}: требуется {label}"));
            }
        }
    }
}

fn validate_party_identification_cardinality(
    party: Node,
    party_label: &str,
    max_groups: Option<usize>,
    errors: &mut Vec<String>,
) {
    let groups: Vec<Node> = party
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyIdentification"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    if let Some(max_groups) = max_groups {
        if groups.len() > max_groups {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PartyIdentification допускается не более {max_groups} групп; найдено {}",
                groups.len()
            ));
        }
    }

    for (index, group) in groups.iter().enumerate() {
        let ids = group
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "ID"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if ids != 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PartyIdentification #{} должен содержать ровно один cbc:ID; найдено {ids}",
                index + 1
            ));
        }
    }
}

fn validate_peppol_payee_payment_cardinality(
    root: Node,
    is_credit_note: bool,
    errors: &mut Vec<String>,
) {
    let (
        payee_company_rule,
        payee_name_rule,
        branch_rule,
        account_rule,
        payer_account_rule,
        payment_terms_rule,
    ) = if is_credit_note {
        ("R187", "R188", "R189", "R190", "R191", "R192")
    } else {
        ("R255", "R256", "R257", "R258", "R259", "R260")
    };

    // Each supplied PayeeParty must contain exactly one PartyName.
    // Each supplied PartyLegalEntity must contain exactly one CompanyID.
    for payee in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PayeeParty"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let party_names = payee
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PartyName"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .count();
        if party_names != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{payee_name_rule}: PayeeParty MUST contain exactly one cac:PartyName; found {party_names}"
            ));
        }

        for legal_entity in payee.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyLegalEntity"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let company_ids = legal_entity
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "CompanyID"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if company_ids != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{payee_company_rule}: PayeeParty/PartyLegalEntity MUST contain exactly one cbc:CompanyID; found {company_ids}"
                ));
            }
        }
    }

    // Validate every supplied account and mandate group independently, as in
    // the official Schematron contexts (not merely the first matching node).
    for payment_means in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PaymentMeans"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        for account in payment_means.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PayeeFinancialAccount"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let account_ids = account
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "ID"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if account_ids != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{account_rule}: PayeeFinancialAccount MUST contain exactly one cbc:ID; found {account_ids}"
                ));
            }

            for branch in account.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "FinancialInstitutionBranch"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let branch_ids = branch
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "ID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if branch_ids != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{branch_rule}: FinancialInstitutionBranch MUST contain exactly one cbc:ID; found {branch_ids}"
                    ));
                }
            }
        }

        for mandate in payment_means.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PaymentMandate"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            for payer_account in mandate.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PayerFinancialAccount"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let payer_ids = payer_account
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "ID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if payer_ids != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{payer_account_rule}: PayerFinancialAccount MUST contain exactly one cbc:ID; found {payer_ids}"
                    ));
                }
            }
        }
    }

    for payment_terms in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "PaymentTerms"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let notes = payment_terms
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "Note"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if notes != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{payment_terms_rule}: PaymentTerms MUST contain exactly one cbc:Note; found {notes}"
            ));
        }
    }
}

fn validate_party_postal_address_cardinality(
    party: Node,
    party_label: &str,
    postal_rule: &str,
    country_rule: &str,
    country_code_rule: &str,
    address_line_rule: Option<&str>,
    errors: &mut Vec<String>,
) {
    let addresses: Vec<Node> = party
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PostalAddress"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    if addresses.len() != 1 {
        errors.push(format!(
            "PEPPOL-EN16931-{postal_rule}: {party_label} MUST contain exactly one cac:PostalAddress; found {}",
            addresses.len()
        ));
    }

    for (address_index, address) in addresses.iter().enumerate() {
        for element in [
            "StreetName",
            "AdditionalStreetName",
            "CityName",
            "PostalZone",
            "CountrySubentity",
        ] {
            let count = address
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == element
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if count > 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PostalAddress #{} допускает не более одного cbc:{element}; найдено {count}",
                    address_index + 1
                ));
            }
        }

        let address_lines: Vec<Node> = address
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "AddressLine"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();
        if address_lines.len() > 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PostalAddress допускает не более одной cac:AddressLine; найдено {}",
                address_lines.len()
            ));
        }
        for (line_index, address_line) in address_lines.iter().enumerate() {
            let lines = address_line
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "Line"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if lines != 1 {
                if let Some(rule) = address_line_rule {
                    errors.push(format!(
                        "PEPPOL-EN16931-{rule}: {party_label}/cac:PostalAddress/cac:AddressLine MUST contain exactly one cbc:Line; found {lines}"
                    ));
                } else {
                    errors.push(format!(
                        "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PostalAddress/cac:AddressLine #{} должен содержать ровно один cbc:Line; найдено {lines}",
                        line_index + 1
                    ));
                }
            }
        }

        let countries: Vec<Node> = address
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "Country"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();
        if countries.len() != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{country_rule}: {party_label}/cac:PostalAddress MUST contain exactly one cac:Country; found {}",
                countries.len()
            ));
        }

        for country in countries {
            let identification_codes: Vec<Node> = country
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "IdentificationCode"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .collect();
            if identification_codes.len() != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{country_code_rule}: {party_label}/cac:PostalAddress/cac:Country MUST contain exactly one cbc:IdentificationCode; found {}",
                    identification_codes.len()
                ));
            } else if identification_codes[0]
                .text()
                .is_none_or(|value| value.trim().is_empty())
            {
                errors.push(format!(
                    "PEPPOL-EN16931-{country_code_rule}: {party_label}/cac:PostalAddress/cac:Country MUST contain one non-empty cbc:IdentificationCode"
                ));
            }
        }
    }
}

fn validate_party_contact_cardinality(party: Node, party_label: &str, errors: &mut Vec<String>) {
    let contacts: Vec<Node> = party
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "Contact"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    if contacts.len() > 1 {
        errors.push(format!(
            "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:Contact допускается не более одной группы; найдено {}",
            contacts.len()
        ));
    }

    for (index, contact) in contacts.iter().enumerate() {
        for element in ["Name", "Telephone", "ElectronicMail"] {
            let count = contact
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == element
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if count > 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:Contact #{} допускает не более одного cbc:{element}; найдено {count}",
                    index + 1
                ));
            }
        }
    }
}

fn validate_party_name_cardinality(party: Node, party_label: &str, errors: &mut Vec<String>) {
    let groups: Vec<Node> = party
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyName"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    if groups.len() > 1 {
        errors.push(format!(
            "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PartyName допускается не более одной группы; найдено {}",
            groups.len()
        ));
    }

    for (index, group) in groups.iter().enumerate() {
        let names = group
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "Name"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if names != 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PartyName #{} должен содержать ровно один cbc:Name; найдено {names}",
                index + 1
            ));
        }
    }
}

fn validate_party_legal_entity_cardinality(
    party: Node,
    party_label: &str,
    legal_entity_rule: &str,
    registration_name_rule: &str,
    errors: &mut Vec<String>,
) {
    let legal_entities: Vec<Node> = party
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyLegalEntity"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();

    if legal_entities.len() != 1 {
        errors.push(format!(
            "PEPPOL-EN16931-{legal_entity_rule}: {party_label} MUST contain exactly one cac:PartyLegalEntity; found {}",
            legal_entities.len()
        ));
    }

    for (index, legal_entity) in legal_entities.iter().enumerate() {
        let registration_names = legal_entity
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "RegistrationName"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if registration_names != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{registration_name_rule}: {party_label}/cac:PartyLegalEntity #{} MUST contain exactly one cbc:RegistrationName; found {registration_names}",
                index + 1
            ));
        }

        // Peppol BIS Billing 2026-Q4 defines PartyLegalEntity/CompanyID
        // as optional with cardinality 0..1 for both Seller and Buyer.
        // Count only direct cbc:CompanyID children; similarly named extension
        // elements and nested descendants are outside this context.
        let company_ids = legal_entity
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "CompanyID"
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if company_ids > 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: {party_label}/cac:PartyLegalEntity #{} MUST contain at most one cbc:CompanyID; found {company_ids}",
                index + 1
            ));
        }
    }
}

fn validate_tax_and_delivery_structure(root: Node, errors: &mut Vec<String>) {
    let count_direct = |parent: Node, name: &str, namespace: &str| {
        parent
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == name
                    && node.tag_name().namespace() == Some(namespace)
            })
            .count()
    };

    // These aggregate groups have constrained parents in UBL 2.1.
    // PartyTaxScheme belongs directly to a Party (including the PartyType
    // represented by TaxRepresentativeParty); TaxRepresentativeParty is a
    // document-level child. TaxTotal, Delivery and WithholdingTaxTotal have
    // additional line-level/aggregate contexts defined by UBL 2.1 below;
    // TaxSubtotal belongs directly to TaxTotal or WithholdingTaxTotal.
    for node in root.descendants().filter(|node| node.is_element()) {
        let name = node.tag_name().name();
        let parent = node.parent();
        let parent_name = parent
            .filter(|parent| parent.is_element())
            .map(|parent| parent.tag_name().name())
            .unwrap_or_default();
        let parent_is_cac = parent.is_some_and(|parent| {
            parent.is_element() && parent.tag_name().namespace() == Some(CAC_NS)
        });

        if name == "PartyTaxScheme"
            && node.tag_name().namespace() == Some(CAC_NS)
            && !(parent_is_cac && matches!(parent_name, "Party" | "TaxRepresentativeParty"))
        {
            errors.push(
                "UBL-STRUCTURE-PARENT: cac:PartyTaxScheme должен быть непосредственным дочерним элементом cac:Party или cac:TaxRepresentativeParty".to_string(),
            );
        }

        if name == "TaxRepresentativeParty"
            && node.tag_name().namespace() == Some(CAC_NS)
            && parent != Some(root)
        {
            errors.push(
                "UBL-STRUCTURE-PARENT: cac:TaxRepresentativeParty должен быть непосредственным дочерним элементом корня Invoice/CreditNote".to_string(),
            );
        }

        if name == "Delivery"
            && node.tag_name().namespace() == Some(CAC_NS)
            && !(parent == Some(root)
                || (parent_is_cac
                    && matches!(
                        parent_name,
                        "InvoiceLine" | "CreditNoteLine" | "SubInvoiceLine" | "SubCreditNoteLine"
                    )))
        {
            errors.push(
                "UBL-STRUCTURE-PARENT: cac:Delivery должен быть дочерним элементом корня Invoice/CreditNote или строки документа".to_string(),
            );
        }

        if name == "TaxTotal"
            && node.tag_name().namespace() == Some(CAC_NS)
            && !(parent == Some(root)
                || (parent_is_cac
                    && matches!(
                        parent_name,
                        "InvoiceLine"
                            | "CreditNoteLine"
                            | "SubInvoiceLine"
                            | "SubCreditNoteLine"
                            | "AllowanceCharge"
                            | "ItemPriceExtension"
                    )))
        {
            errors.push(
                "UBL-STRUCTURE-PARENT: cac:TaxTotal имеет недопустимый родительский контекст UBL 2.1".to_string(),
            );
        }

        if name == "WithholdingTaxTotal"
            && node.tag_name().namespace() == Some(CAC_NS)
            && !(parent == Some(root)
                || (parent_is_cac && matches!(parent_name, "InvoiceLine" | "SubInvoiceLine")))
        {
            errors.push(
                "UBL-STRUCTURE-PARENT: cac:WithholdingTaxTotal имеет недопустимый родительский контекст UBL 2.1".to_string(),
            );
        }

        if name == "TaxSubtotal"
            && node.tag_name().namespace() == Some(CAC_NS)
            && !(parent_is_cac && matches!(parent_name, "TaxTotal" | "WithholdingTaxTotal"))
        {
            errors.push(
                "UBL-STRUCTURE-PARENT: cac:TaxSubtotal должен быть непосредственным дочерним элементом cac:TaxTotal или cac:WithholdingTaxTotal".to_string(),
            );
        }
    }

    // UBL 2.1 permits repeated TaxTotal/WithholdingTaxTotal and TaxSubtotal
    // groups, including line-level tax totals. Their required singleton
    // children must nevertheless not be missing or repeated. TaxableAmount
    // is intentionally not required here because it is optional in base UBL.
    for total in root.descendants().filter(|node| {
        node.is_element()
            && matches!(node.tag_name().name(), "TaxTotal" | "WithholdingTaxTotal")
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let tax_amounts = count_direct(total, "TaxAmount", CBC_NS);
        if tax_amounts != 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: cac:TaxTotal должен содержать ровно один cbc:TaxAmount; найдено {tax_amounts}"
            ));
        }

        for subtotal in total.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxSubtotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let subtotal_tax_amounts = count_direct(subtotal, "TaxAmount", CBC_NS);
            if subtotal_tax_amounts != 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: cac:TaxSubtotal должен содержать ровно один cbc:TaxAmount; найдено {subtotal_tax_amounts}"
                ));
            }

            let categories: Vec<Node> = subtotal
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "TaxCategory"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .collect();
            if categories.len() != 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: cac:TaxSubtotal должен содержать ровно один cac:TaxCategory; найдено {}",
                    categories.len()
                ));
            }

            for category in categories {
                for (element, label) in [("ID", "cbc:ID"), ("Percent", "cbc:Percent")] {
                    let count = count_direct(category, element, CBC_NS);
                    if count > 1 {
                        errors.push(format!(
                            "UBL-STRUCTURE-CARDINALITY: cac:TaxCategory допускает не более одного {label}; найдено {count}"
                        ));
                    }
                }

                let schemes: Vec<Node> = category
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "TaxScheme"
                            && node.tag_name().namespace() == Some(CAC_NS)
                    })
                    .collect();
                if schemes.len() != 1 {
                    errors.push(format!(
                        "UBL-STRUCTURE-CARDINALITY: cac:TaxCategory должен содержать ровно один cac:TaxScheme; найдено {}",
                        schemes.len()
                    ));
                }
                for scheme in schemes {
                    let ids = count_direct(scheme, "ID", CBC_NS);
                    if ids > 1 {
                        errors.push(format!(
                            "UBL-STRUCTURE-CARDINALITY: cac:TaxScheme допускает не более одного cbc:ID; найдено {ids}"
                        ));
                    }
                }
            }
        }
    }

    // Delivery is 0..n at document level. Do not reject repeated Delivery
    // groups; only its optional DeliveryLocation and Address children are
    // singletons in UBL 2.1.
    for delivery in root.descendants().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "Delivery"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let locations: Vec<Node> = delivery
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "DeliveryLocation"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();
        if locations.len() > 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: cac:Delivery допускает не более одного cac:DeliveryLocation; найдено {}",
                locations.len()
            ));
        }
        for location in locations {
            let location_ids = count_direct(location, "ID", CBC_NS);
            if location_ids > 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: cac:DeliveryLocation допускает не более одного cbc:ID; найдено {location_ids}"
                ));
            }
            let addresses = count_direct(location, "Address", CAC_NS);
            if addresses > 1 {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: cac:DeliveryLocation допускает не более одного cac:Address; найдено {addresses}"
                ));
            }
        }
    }
}

fn validate_peppol_delivery_address_cardinality(
    root: Node,
    is_credit_note: bool,
    errors: &mut Vec<String>,
) {
    let country_rule = if is_credit_note { "R181" } else { "R237" };
    let country_code_rule = if is_credit_note { "R182" } else { "R238" };
    let delivery_party_rule = if is_credit_note { "R183" } else { "R239" };
    for delivery in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "Delivery"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let delivery_parties: Vec<Node> = delivery
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "DeliveryParty"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();
        if delivery_parties.len() > 1 {
            errors.push(format!(
                "PEPPOL-STRUCTURE-CARDINALITY: cac:Delivery допускает не более одного cac:DeliveryParty; найдено {}",
                delivery_parties.len()
            ));
        }
        for delivery_party in &delivery_parties {
            let party_names = delivery_party
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "PartyName"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .count();
            if party_names != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{delivery_party_rule}: cac:Delivery/cac:DeliveryParty должен содержать ровно один cac:PartyName; найдено {party_names}"
                ));
            }
        }

        for location in delivery.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "DeliveryLocation"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            for address in location.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "Address"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                for element in [
                    "StreetName",
                    "AdditionalStreetName",
                    "CityName",
                    "PostalZone",
                    "CountrySubentity",
                ] {
                    let count = address
                        .children()
                        .filter(|node| {
                            node.is_element()
                                && node.tag_name().name() == element
                                && node.tag_name().namespace() == Some(CBC_NS)
                        })
                        .count();
                    if count > 1 {
                        errors.push(format!(
                            "PEPPOL-STRUCTURE-CARDINALITY: cac:Delivery/cac:DeliveryLocation/cac:Address допускает не более одного cbc:{element}; найдено {count}"
                        ));
                    }
                }

                let address_lines: Vec<Node> = address
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "AddressLine"
                            && node.tag_name().namespace() == Some(CAC_NS)
                    })
                    .collect();
                if address_lines.len() > 1 {
                    errors.push(format!(
                        "PEPPOL-STRUCTURE-CARDINALITY: Delivery Address допускает не более одного cac:AddressLine; найдено {}",
                        address_lines.len()
                    ));
                }
                for address_line in address_lines {
                    let line_count = address_line
                        .children()
                        .filter(|node| {
                            node.is_element()
                                && node.tag_name().name() == "Line"
                                && node.tag_name().namespace() == Some(CBC_NS)
                        })
                        .count();
                    if line_count != 1 {
                        errors.push(format!(
                            "PEPPOL-STRUCTURE-CARDINALITY: Delivery Address/cac:AddressLine должен содержать ровно один cbc:Line; найдено {line_count}"
                        ));
                    }
                }

                let countries: Vec<Node> = address
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "Country"
                            && node.tag_name().namespace() == Some(CAC_NS)
                    })
                    .collect();
                if countries.len() != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{country_rule}: cac:Delivery/cac:DeliveryLocation/cac:Address должен содержать ровно один cac:Country; найдено {}",
                        countries.len()
                    ));
                } else {
                    let codes = countries[0]
                        .children()
                        .filter(|node| {
                            node.is_element()
                                && node.tag_name().name() == "IdentificationCode"
                                && node.tag_name().namespace() == Some(CBC_NS)
                        })
                        .count();
                    if codes != 1 {
                        errors.push(format!(
                            "PEPPOL-EN16931-{country_code_rule}: Delivery Address/cac:Country должен содержать ровно один cbc:IdentificationCode; найдено {codes}"
                        ));
                    }
                }
            }
        }
    }
}

fn validate_peppol_line_cardinality(root: Node, is_credit_note: bool, errors: &mut Vec<String>) {
    let line_element = if is_credit_note {
        "CreditNoteLine"
    } else {
        "InvoiceLine"
    };
    let (
        item_rule,
        property_value_rule,
        classified_category_rule,
        tax_scheme_id_rule,
        category_id_rule,
        classification_code_rule,
        origin_country_code_rule,
        item_name_rule,
        price_rule,
        quantity_rule,
    ) = if is_credit_note {
        (
            Some("R168"),
            "R169",
            "R170",
            "R172",
            "R173",
            "R174",
            "R175",
            "R176",
            "R177",
            "R178",
        )
    } else {
        (
            None, "R241", "R242", "R244", "R245", "R246", "R247", "R248", "R249", "R250",
        )
    };

    for (line_index, line) in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == line_element
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .enumerate()
    {
        let items: Vec<Node> = line
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "Item"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();
        if items.len() != 1 {
            if let Some(rule) = item_rule {
                errors.push(format!(
                    "PEPPOL-EN16931-{rule}: {line_element} должен содержать ровно один cac:Item; найдено {}",
                    items.len()
                ));
            } else {
                errors.push(format!(
                    "UBL-STRUCTURE-CARDINALITY: InvoiceLine должен содержать ровно один cac:Item; найдено {}",
                    items.len()
                ));
            }
        }

        for item in &items {
            let item_names = item
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "Name"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if item_names != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{item_name_rule}: строка {} Item должен содержать ровно один cbc:Name; найдено {item_names}",
                    line_index + 1
                ));
            }

            for property in item.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "AdditionalItemProperty"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let values = property
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "Value"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if values != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{property_value_rule}: строка {} AdditionalItemProperty должен содержать ровно один cbc:Value; найдено {values}",
                        line_index + 1
                    ));
                }
            }

            let classified_categories: Vec<Node> = item
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "ClassifiedTaxCategory"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .collect();
            if classified_categories.len() != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{classified_category_rule}: строка {} Item должен содержать ровно один cac:ClassifiedTaxCategory; найдено {}",
                    line_index + 1,
                    classified_categories.len()
                ));
            }
            for category in classified_categories {
                let category_ids = category
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "ID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if category_ids != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{category_id_rule}: строка {} ClassifiedTaxCategory должен содержать ровно один cbc:ID; найдено {category_ids}",
                        line_index + 1
                    ));
                }

                for scheme in category.children().filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "TaxScheme"
                        && node.tag_name().namespace() == Some(CAC_NS)
                }) {
                    let scheme_ids = scheme
                        .children()
                        .filter(|node| {
                            node.is_element()
                                && node.tag_name().name() == "ID"
                                && node.tag_name().namespace() == Some(CBC_NS)
                        })
                        .count();
                    if scheme_ids != 1 {
                        errors.push(format!(
                            "PEPPOL-EN16931-{tax_scheme_id_rule}: строка {} ClassifiedTaxCategory/TaxScheme должен содержать ровно один cbc:ID; найдено {scheme_ids}",
                            line_index + 1
                        ));
                    }
                }
            }

            for classification in item.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "CommodityClassification"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let codes = classification
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "ItemClassificationCode"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if codes != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{classification_code_rule}: строка {} CommodityClassification должен содержать ровно один cbc:ItemClassificationCode; найдено {codes}",
                        line_index + 1
                    ));
                }
            }

            for origin_country in item.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "OriginCountry"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let codes = origin_country
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "IdentificationCode"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if codes != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{origin_country_code_rule}: строка {} OriginCountry должен содержать ровно один cbc:IdentificationCode; найдено {codes}",
                        line_index + 1
                    ));
                }
            }
        }

        let prices = line
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "Price"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .count();
        if prices != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{price_rule}: {line_element} должен содержать ровно один cac:Price; найдено {prices}"
            ));
        }

        let quantity_element = if is_credit_note {
            "CreditedQuantity"
        } else {
            "InvoicedQuantity"
        };
        let quantities = line
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == quantity_element
                    && node.tag_name().namespace() == Some(CBC_NS)
            })
            .count();
        if quantities != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{quantity_rule}: {line_element} должен содержать ровно один cbc:{quantity_element}; найдено {quantities}"
            ));
        }

        if is_credit_note {
            let line_extension_amounts = line
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "LineExtensionAmount"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if line_extension_amounts != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-R179: CreditNoteLine должен содержать ровно один cbc:LineExtensionAmount; найдено {line_extension_amounts}"
                ));
            }
        }
    }
}

fn validate_peppol_allowance_tax_cardinality(
    root: Node,
    is_credit_note: bool,
    errors: &mut Vec<String>,
) {
    let (category_rule, scheme_id_rule, category_id_rule) = if is_credit_note {
        ("R162", "R164", "R165")
    } else {
        ("R231", "R233", "R234")
    };

    for allowance in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "AllowanceCharge"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        let categories: Vec<Node> = allowance
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "TaxCategory"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .collect();
        if categories.len() != 1 {
            errors.push(format!(
                "PEPPOL-EN16931-{category_rule}: cac:AllowanceCharge должен содержать ровно один cac:TaxCategory; найдено {}",
                categories.len()
            ));
        }

        for category in categories {
            let category_ids = category
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "ID"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if category_ids != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{category_id_rule}: cac:AllowanceCharge/cac:TaxCategory должен содержать ровно один cbc:ID; найдено {category_ids}"
                ));
            }

            for scheme in category.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "TaxScheme"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let scheme_ids = scheme
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "ID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if scheme_ids != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{scheme_id_rule}: cac:AllowanceCharge/cac:TaxCategory/cac:TaxScheme должен содержать ровно один cbc:ID; найдено {scheme_ids}"
                    ));
                }
            }
        }
    }
}

fn validate_peppol_tax_subtotal_cardinality(
    root: Node,
    is_credit_note: bool,
    errors: &mut Vec<String>,
) {
    let (scheme_id_rule, category_id_rule, taxable_amount_rule) = if is_credit_note {
        ("R202", "R203", "R204")
    } else {
        ("R270", "R271", "R272")
    };

    for total in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "TaxTotal"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        for subtotal in total.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "TaxSubtotal"
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let taxable_amounts = subtotal
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "TaxableAmount"
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if taxable_amounts != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{taxable_amount_rule}: cac:TaxSubtotal должен содержать ровно один cbc:TaxableAmount; найдено {taxable_amounts}"
                ));
            }

            for category in subtotal.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "TaxCategory"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let category_ids = category
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "ID"
                            && node.tag_name().namespace() == Some(CBC_NS)
                    })
                    .count();
                if category_ids != 1 {
                    errors.push(format!(
                        "PEPPOL-EN16931-{category_id_rule}: cac:TaxSubtotal/cac:TaxCategory должен содержать ровно один cbc:ID; найдено {category_ids}"
                    ));
                }

                for scheme in category.children().filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "TaxScheme"
                        && node.tag_name().namespace() == Some(CAC_NS)
                }) {
                    let scheme_ids = scheme
                        .children()
                        .filter(|node| {
                            node.is_element()
                                && node.tag_name().name() == "ID"
                                && node.tag_name().namespace() == Some(CBC_NS)
                        })
                        .count();
                    if scheme_ids != 1 {
                        errors.push(format!(
                            "PEPPOL-EN16931-{scheme_id_rule}: cac:TaxSubtotal/cac:TaxCategory/cac:TaxScheme должен содержать ровно один cbc:ID; найдено {scheme_ids}"
                        ));
                    }
                }
            }
        }
    }
}

fn validate_peppol_legal_monetary_total_cardinality(
    root: Node,
    is_credit_note: bool,
    errors: &mut Vec<String>,
) {
    let rules = if is_credit_note {
        [
            ("LineExtensionAmount", "R184"),
            ("TaxExclusiveAmount", "R185"),
            ("TaxInclusiveAmount", "R186"),
        ]
    } else {
        [
            ("LineExtensionAmount", "R252"),
            ("TaxExclusiveAmount", "R253"),
            ("TaxInclusiveAmount", "R254"),
        ]
    };

    // The Schematron context is each supplied LegalMonetaryTotal. Do not
    // report these assertions when the parent aggregate itself is absent.
    for total in root.children().filter(|node| {
        node.is_element()
            && node.tag_name().name() == "LegalMonetaryTotal"
            && node.tag_name().namespace() == Some(CAC_NS)
    }) {
        for (element, rule) in rules {
            let count = total
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == element
                        && node.tag_name().namespace() == Some(CBC_NS)
                })
                .count();
            if count != 1 {
                errors.push(format!(
                    "PEPPOL-EN16931-{rule}: cac:LegalMonetaryTotal должен содержать ровно один cbc:{element}; найдено {count}"
                ));
            }
        }
    }
}

fn validate_document(root: Node) -> Vec<String> {
    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        let message = match root.tag_name().name() {
            "Invoice" => "Корневой элемент должен быть Invoice в пространстве имён UBL Invoice-2",
            "CreditNote" => {
                "Корневой элемент должен быть CreditNote в пространстве имён UBL CreditNote-2"
            }
            _ => {
                "Корневой элемент должен быть Invoice (UBL Invoice-2) или CreditNote (UBL CreditNote-2)"
            }
        };
        return vec![message.to_string()];
    }
    let line_element = if is_credit_note {
        "CreditNoteLine"
    } else {
        "InvoiceLine"
    };
    let type_code_element = if is_credit_note {
        "CreditNoteTypeCode"
    } else {
        "InvoiceTypeCode"
    };
    let line_label = if is_credit_note {
        "CreditNoteLine"
    } else {
        "InvoiceLine"
    };

    let mut errors: Vec<String> = Vec::new();

    // UBL 2.1 declares these root-level party groups as singletons.
    // Without an XSD validator, explicitly reject duplicates instead of
    // silently validating only the first group through find_path().
    let root_cac_count = |name: &str| {
        root.children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == name
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .count()
    };
    for name in [
        "AccountingSupplierParty",
        "AccountingCustomerParty",
        "LegalMonetaryTotal",
    ] {
        let count = root_cac_count(name);
        if count > 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: cac:{name} должен встречаться ровно один раз; найдено {count}"
            ));
        }
    }
    for name in [
        "PayeeParty",
        "BuyerCustomerParty",
        "SellerSupplierParty",
        "TaxRepresentativeParty",
    ] {
        let count = root_cac_count(name);
        if count > 1 {
            errors.push(format!(
                "UBL-STRUCTURE-CARDINALITY: cac:{name} может встречаться не более одного раза; найдено {count}"
            ));
        }
    }

    let peppol_cardinality_checked = has_peppol_profile_evidence(root);

    // Each existing Accounting*Party context must contain exactly one direct
    // cac:Party. Peppol has document-specific assertions for this cardinality;
    // other profiles retain the generic UBL structure diagnostic.
    for (account_name, invoice_rule, credit_note_rule) in [
        ("AccountingSupplierParty", "R220", "R151"),
        ("AccountingCustomerParty", "R210", "R141"),
    ] {
        let rule = if is_credit_note {
            credit_note_rule
        } else {
            invoice_rule
        };
        for accounting_party in root.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == account_name
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let party_count = accounting_party
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "Party"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .count();
            if party_count != 1 {
                if peppol_cardinality_checked {
                    errors.push(format!(
                        "PEPPOL-EN16931-{rule}: cac:{account_name} MUST contain exactly one cac:Party; found {party_count}"
                    ));
                } else {
                    errors.push(format!(
                        "UBL-STRUCTURE-CARDINALITY: cac:{account_name} должен содержать ровно один cac:Party; найдено {party_count}"
                    ));
                }
            }
        }
    }

    validate_tax_and_delivery_structure(root, &mut errors);

    let (customization_id_count, profile_id_count) = profile_identifier_counts(root);

    let customization_id = optional_text(root, &["CustomizationID"]);
    let profile_id = optional_text(root, &["ProfileID"]);
    let profile = if customization_id_count > 1 {
        ProfileDetection::DuplicateCustomizationId
    } else if profile_id_count > 1 {
        ProfileDetection::DuplicateProfileId
    } else {
        detect_profile(customization_id.as_deref(), profile_id.as_deref())
    };
    if peppol_cardinality_checked {
        validate_peppol_root_cardinality(root, is_credit_note, &mut errors);
    }
    if matches!(
        &profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        // Peppol BIS Billing narrows UBL 2.1 Invoice/CreditNote Delivery
        // cardinality from 0..n to 0..1, and UBL-CR-550 prohibits line-level
        // Delivery groups even though base UBL 2.1 permits them.
        for line_name in ["InvoiceLine", "CreditNoteLine"] {
            for line in root.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == line_name
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                let line_deliveries = line
                    .children()
                    .filter(|node| {
                        node.is_element()
                            && node.tag_name().name() == "Delivery"
                            && node.tag_name().namespace() == Some(CAC_NS)
                    })
                    .count();
                if line_deliveries > 0 {
                    errors.push(format!(
                        "UBL-CR-550: cac:{line_name}/cac:Delivery не допускается профилем Peppol; найдено {line_deliveries}"
                    ));
                }
            }
        }
        let delivery_count = root_cac_count("Delivery");
        if delivery_count > 1 {
            errors.push(format!(
                "PEPPOL-STRUCTURE-CARDINALITY: cac:Delivery допускается не более одной группы; найдено {delivery_count}"
            ));
        }
        validate_peppol_delivery_address_cardinality(root, is_credit_note, &mut errors);
        validate_peppol_line_cardinality(root, is_credit_note, &mut errors);
        validate_peppol_allowance_tax_cardinality(root, is_credit_note, &mut errors);
        validate_peppol_tax_subtotal_cardinality(root, is_credit_note, &mut errors);
        validate_peppol_legal_monetary_total_cardinality(root, is_credit_note, &mut errors);
    }
    if matches!(
        &profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        // PEPPOL-EN16931 R221/R222 and R211/R212 (Invoice), or
        // R152/R153 and R142/R143 (CreditNote), require exactly one
        // PartyLegalEntity and exactly one RegistrationName in that group.
        let (
            seller_legal_entity_rule,
            seller_registration_name_rule,
            buyer_legal_entity_rule,
            buyer_registration_name_rule,
        ) = if is_credit_note {
            ("R152", "R153", "R142", "R143")
        } else {
            ("R221", "R222", "R211", "R212")
        };
        // Schematron contexts select every direct Party beneath every
        // matching Accounting*Party wrapper. Do not use find_path here:
        // malformed duplicate wrappers/Party nodes must not hide later
        // contexts from their document-specific cardinality assertions.
        for (
            account_name,
            party_label,
            legal_entity_rule,
            registration_name_rule,
            postal_rule,
            country_rule,
            country_code_rule,
        ) in [
            (
                "AccountingSupplierParty",
                "Seller",
                seller_legal_entity_rule,
                seller_registration_name_rule,
                if is_credit_note { "R156" } else { "R225" },
                if is_credit_note { "R158" } else { "R227" },
                if is_credit_note { "R159" } else { "R228" },
            ),
            (
                "AccountingCustomerParty",
                "Buyer",
                buyer_legal_entity_rule,
                buyer_registration_name_rule,
                if is_credit_note { "R146" } else { "R215" },
                if is_credit_note { "R148" } else { "R217" },
                if is_credit_note { "R149" } else { "R218" },
            ),
        ] {
            for accounting_party in root.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == account_name
                    && node.tag_name().namespace() == Some(CAC_NS)
            }) {
                for party in accounting_party.children().filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "Party"
                        && node.tag_name().namespace() == Some(CAC_NS)
                }) {
                    validate_party_name_cardinality(party, party_label, &mut errors);
                    validate_party_contact_cardinality(party, party_label, &mut errors);
                    validate_party_postal_address_cardinality(
                        party,
                        party_label,
                        postal_rule,
                        country_rule,
                        country_code_rule,
                        None,
                        &mut errors,
                    );
                    validate_party_legal_entity_cardinality(
                        party,
                        party_label,
                        legal_entity_rule,
                        registration_name_rule,
                        &mut errors,
                    );
                }
            }
        }

        // Peppol BIS narrows UBL PartyIdentification cardinality by context:
        // Seller 0..n, Buyer 0..1, and PayeeParty 0..1. Each supplied group
        // must contain exactly one cbc:ID.
        if let Some(seller) = find_path(root, &["AccountingSupplierParty", "Party"]) {
            validate_party_identification_cardinality(
                seller,
                "cac:AccountingSupplierParty/cac:Party",
                None,
                &mut errors,
            );
        }
        if let Some(buyer) = find_path(root, &["AccountingCustomerParty", "Party"]) {
            validate_party_identification_cardinality(
                buyer,
                "cac:AccountingCustomerParty/cac:Party",
                Some(1),
                &mut errors,
            );
        }
        if let Some(payee) = child(root, "PayeeParty") {
            validate_party_identification_cardinality(
                payee,
                "cac:PayeeParty",
                Some(1),
                &mut errors,
            );
        }
        validate_peppol_payee_payment_cardinality(root, is_credit_note, &mut errors);
    }

    match &profile {
        ProfileDetection::Detected(_) => {}
        ProfileDetection::MissingCustomizationId => errors
            .push("Не хватает идентификатора спецификации CustomizationID (BT-24)".to_string()),
        ProfileDetection::MissingProfileId => {
            errors.push("Не хватает идентификатора бизнес-процесса ProfileID (BT-23)".to_string())
        }
        ProfileDetection::UnsupportedCustomizationId(value) => {
            errors.push(format!("Неподдерживаемый CustomizationID (BT-24): {value}"))
        }
        ProfileDetection::DuplicateCustomizationId => {
            errors.push("CustomizationID (BT-24) не должен повторяться".to_string())
        }
        ProfileDetection::DuplicateProfileId => {
            errors.push("ProfileID (BT-23) не должен повторяться".to_string())
        }
        ProfileDetection::MismatchedIdentifiers
            if customization_id.as_deref().map(str::trim) == Some(PEPPOL_CUSTOMIZATION_ID) =>
        {
            errors.push(
                "PEPPOL-EN16931-R007: Business process MUST have an approved identifier"
                    .to_string(),
            )
        }
        ProfileDetection::MismatchedIdentifiers => errors.push(
            "CustomizationID и ProfileID не образуют поддерживаемую комбинацию профиля".to_string(),
        ),
    }

    // 1. Обязательные поля
    let checks: Vec<(&str, Vec<&str>)> = vec![
        ("Номер счёта (BT-1)", vec!["ID"]),
        ("Дата выставления (BT-2)", vec!["IssueDate"]),
        ("Код типа документа (BT-3)", vec![type_code_element]),
        ("Валюта (BT-5)", vec!["DocumentCurrencyCode"]),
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
    if is_credit_note {
        validate_credit_note_type_code(root, &profile, &mut errors);
    } else {
        validate_invoice_type_code(root, &profile, peppol_cardinality_checked, &mut errors);
    }
    validate_profile_buyer_reference(root, &profile, &mut errors);
    validate_peppol_german_domestic_rules(root, &profile, &mut errors);
    validate_peppol_swedish_rules(root, &profile, &mut errors);
    validate_peppol_danish_rules(root, &profile, &mut errors);
    validate_peppol_greek_invoice_id_rules(root, &profile, &mut errors);
    validate_peppol_greek_supplier_rules(root, &profile, &mut errors);
    validate_peppol_icelandic_rules(root, &profile, &mut errors);
    validate_peppol_italian_rules(root, &profile, &mut errors);
    validate_peppol_netherlands_rules(root, &profile, &mut errors);
    validate_peppol_norwegian_rules(root, &profile, &mut errors);
    validate_peppol_document_notes(root, &profile, &mut errors);
    validate_peppol_allowance_charge_rules(root, &profile, &mut errors);
    validate_peppol_endpoint_addresses(root, &profile, &mut errors);
    validate_peppol_vat_identifiers(root, &profile, is_credit_note, &mut errors);
    validate_peppol_conditional_vat_identifiers(root, &profile, &mut errors);
    validate_peppol_no_empty_elements(root, &profile, &mut errors);
    validate_billing_references(root, &profile, is_credit_note, &mut errors);
    validate_peppol_reference_and_period_rules(root, &profile, line_element, &mut errors);

    // 2. Document lines (InvoiceLine or CreditNoteLine).
    let lines: Vec<Node> = root
        .children()
        .filter(|n| {
            n.is_element()
                && n.tag_name().name() == line_element
                && n.tag_name().namespace() == Some(CAC_NS)
        })
        .collect();
    if lines.is_empty() {
        if is_credit_note {
            errors.push("Не хватает: хотя бы одной строки документа (CreditNoteLine)".to_string());
        } else {
            errors.push("Не хватает: хотя бы одной строки счёта (InvoiceLine)".to_string());
        }
    }
    if is_credit_note
        && matches!(
            profile,
            ProfileDetection::Detected(ProfileKind::XRechnungExtension)
        )
    {
        errors.push(
            "XRechnung Extension 3.0 не поддерживает UBL CreditNote; используйте профиль XRechnung Standard".to_string(),
        );
    }
    validate_xrechnung_mandatory_fields(root, &lines, &profile, &mut errors);
    validate_xrechnung_conditional_fields(root, &profile, &mut errors);
    if !is_credit_note {
        validate_xrechnung_extension_fields(root, &profile, &mut errors);
    }
    let mut lines_sum: i64 = 0;
    let mut lines_ok = !lines.is_empty();
    for (i, line) in lines.iter().enumerate() {
        match cents(*line, &["LineExtensionAmount"]) {
            Some(v) => match lines_sum.checked_add(v) {
                Some(sum) => lines_sum = sum,
                None => {
                    errors.push(
                        "Переполнение при суммировании LineExtensionAmount строк счёта".to_string(),
                    );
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

        let mut subtotal_tax_sum = 0_i64;
        let mut subtotal_amounts_valid = !total.subtotals.is_empty();
        for (j, subtotal) in total.subtotals.iter().enumerate() {
            if subtotal.taxable_amount.is_none() {
                errors.push(format!(
                    "TaxTotal {}, TaxSubtotal {}: отсутствует или некорректен TaxableAmount",
                    i + 1,
                    j + 1
                ));
                subtotal_amounts_valid = false;
            }
            match subtotal.tax_amount.as_ref() {
                Some(amount) => match subtotal_tax_sum.checked_add(amount.amount_cents) {
                    Some(sum) => subtotal_tax_sum = sum,
                    None => {
                        errors.push(format!(
                            "TaxTotal {}: переполнение при суммировании TaxSubtotal TaxAmount",
                            i + 1
                        ));
                        subtotal_amounts_valid = false;
                    }
                },
                None => {
                    errors.push(format!(
                        "TaxTotal {}, TaxSubtotal {}: отсутствует или некорректен TaxAmount",
                        i + 1,
                        j + 1
                    ));
                    subtotal_amounts_valid = false;
                }
            }
            let context = format!("TaxTotal {}, TaxSubtotal {}", i + 1, j + 1);
            let subtotal_rate_required =
                matches!(subtotal.category_code.as_deref(), Some("S" | "L" | "M"));
            validate_tax_category(
                subtotal.category_code.as_deref(),
                subtotal.percent.as_deref(),
                subtotal.tax_scheme.as_deref(),
                &context,
                subtotal_rate_required,
                &mut errors,
            );
        }

        // Не сравниваем суммы, пока валюты не совпадают. Полная диагностика
        // currencyID выполняется отдельно на подэтапе 4.3.
        let subtotal_currencies_match = total
            .tax_amount
            .as_ref()
            .map(|total_amount| {
                total.subtotals.iter().all(|subtotal| {
                    subtotal
                        .tax_amount
                        .as_ref()
                        .is_some_and(|amount| amount.currency == total_amount.currency)
                })
            })
            .unwrap_or(false);

        if subtotal_amounts_valid && subtotal_currencies_match {
            if let Some(total_amount) = total.tax_amount.as_ref() {
                if subtotal_tax_sum != total_amount.amount_cents {
                    errors.push(format!(
                        "TaxTotal {}: сумма TaxSubtotal TaxAmount ({}) не равна TaxTotal TaxAmount ({})",
                        i + 1,
                        fmt(subtotal_tax_sum),
                        fmt(total_amount.amount_cents)
                    ));
                }
            }
        }
    }
    // PEPPOL-EN16931-R120 is fatal for the Peppol BIS profile. KoSIT
    // reports it as non-blocking under the XRechnung scenario, so do not
    // convert that informational finding into a fatal validation error.
    // The document type selects the quantity element; amount signs are kept.
    if matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        validate_line_net_amounts(
            &lines,
            if is_credit_note {
                "CreditedQuantity"
            } else {
                "InvoicedQuantity"
            },
            line_label,
            &mut errors,
        );
    }

    // VAT category checks on invoice lines (BT-151 / BT-152).
    for (i, line) in lines.iter().enumerate() {
        if let Some(item) = child(*line, "Item") {
            if let Some(category) = child(item, "ClassifiedTaxCategory") {
                validate_tax_category_node(
                    category,
                    &format!("{line_label} {} ClassifiedTaxCategory", i + 1),
                    true,
                    &mut errors,
                );
            } else {
                errors.push(format!(
                    "{line_label} {}: отсутствует Item/ClassifiedTaxCategory",
                    i + 1
                ));
            }
        } else {
            errors.push(format!("{line_label} {}: отсутствует Item", i + 1));
        }
    }

    // VAT category checks on document-level allowances and charges (BT-95/96, BT-102/103).
    for (i, allowance_charge) in root
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().name() == "AllowanceCharge"
                && node.tag_name().namespace() == Some(CAC_NS)
        })
        .enumerate()
    {
        if let Some(category) = child(allowance_charge, "TaxCategory") {
            validate_tax_category_node(
                category,
                &format!("Document AllowanceCharge {} TaxCategory", i + 1),
                true,
                &mut errors,
            );
        } else {
            errors.push(format!(
                "Document AllowanceCharge {}: отсутствует TaxCategory",
                i + 1
            ));
        }
    }

    // Line-level allowances/charges inherit the VAT category of their invoice line.

    let document_currency = find_path(root, &["DocumentCurrencyCode"])
        .and_then(|n| n.text())
        .map(str::trim);
    validate_duplicate_monetary_elements(root, &mut errors);
    let tax_currency_node = find_path(root, &["TaxCurrencyCode"]);
    let tax_currency = tax_currency_node
        .and_then(|node| node.text())
        .map(str::trim);
    if tax_currency_node.is_some() && tax_currency.is_none_or(str::is_empty) {
        errors.push("TaxCurrencyCode присутствует, но пуст".to_string());
    }
    let tax_currency = tax_currency.filter(|value| !value.is_empty());
    validate_currency_attributes(
        root,
        document_currency,
        tax_currency,
        matches!(
            profile,
            ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
        ),
        &mut errors,
    );
    validate_peppol_tax_currency_rules(
        root,
        &profile,
        tax_currency,
        tax_currency_node.is_some(),
        document_currency,
        &mut errors,
    );
    validate_vat_breakdowns(root, &lines, &tax_totals, document_currency, &mut errors);
    validate_peppol_vat_breakdown_rate_presence(root, &profile, &mut errors);
    validate_peppol_vat_exemption_reasons(root, &profile, &mut errors);
    validate_peppol_not_subject_vat_breakdown_exclusivity(root, &profile, &mut errors);
    let tax = match document_tax_amount(&tax_totals, document_currency) {
        Ok(amount) => amount,
        Err(message) => {
            errors.push(message.to_string());
            None
        }
    };
    let allowance_result = optional_cents(
        root,
        &["LegalMonetaryTotal", "AllowanceTotalAmount"],
        "AllowanceTotalAmount",
        &mut errors,
    );
    let charge_result = optional_cents(
        root,
        &["LegalMonetaryTotal", "ChargeTotalAmount"],
        "ChargeTotalAmount",
        &mut errors,
    );
    let prepaid_result = optional_cents(
        root,
        &["LegalMonetaryTotal", "PrepaidAmount"],
        "PrepaidAmount",
        &mut errors,
    );
    let rounding_result = optional_cents(
        root,
        &["LegalMonetaryTotal", "PayableRoundingAmount"],
        "PayableRoundingAmount",
        &mut errors,
    );
    let optional_totals_valid = allowance_result.is_ok()
        && charge_result.is_ok()
        && prepaid_result.is_ok()
        && rounding_result.is_ok();
    let allowance = allowance_result.ok().flatten().unwrap_or(0);
    let charge = charge_result.ok().flatten().unwrap_or(0);
    let prepaid = prepaid_result.ok().flatten().unwrap_or(0);
    let rounding = rounding_result.ok().flatten().unwrap_or(0);
    let is_extension = !is_credit_note
        && matches!(
            profile,
            ProfileDetection::Detected(ProfileKind::XRechnungExtension)
        );
    let mut third_party: i64 = 0;
    let mut third_party_ok = true;
    if is_extension {
        for p in root.children().filter(|n| {
            n.is_element()
                && n.tag_name().name() == "PrepaidPayment"
                && n.tag_name().namespace() == Some(CAC_NS)
        }) {
            match optional_cents(p, &["PaidAmount"], "PrepaidPayment/PaidAmount", &mut errors) {
                Ok(Some(v)) => match third_party.checked_add(v) {
                    Some(sum) => third_party = sum,
                    None => {
                        errors.push("Переполнение при суммировании сторонних платежей".to_string());
                        third_party_ok = false;
                    }
                },
                Ok(None) => {
                    errors.push("PrepaidPayment: отсутствует обязательный PaidAmount".to_string());
                    third_party_ok = false;
                }
                Err(()) => third_party_ok = false,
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
    if optional_totals_valid {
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
                "Переполнение при расчёте TaxInclusiveAmount (TaxExclusiveAmount + TaxAmount)"
                    .to_string(),
            ),
        }
    }
    if let (Some(g), Some(p)) = (gross, payable) {
        if third_party_ok && optional_totals_valid {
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

    errors
}
fn extract_rule_code(message: &str) -> Option<String> {
    let candidate = message.split(':').next()?.trim();
    if candidate.starts_with("BR-")
        || candidate.starts_with("PEPPOL-")
        || (candidate.starts_with("DE-R-")
            && candidate.len() > 5
            && candidate[5..]
                .split('-')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())))
        || (candidate.starts_with("DE-R-T")
            && candidate[6..].bytes().all(|byte| byte.is_ascii_digit())
            && candidate.len() > 6)
    {
        Some(candidate.to_string())
    } else if candidate.starts_with("GR-R-")
        && candidate[5..]
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        Some(candidate.to_string())
    } else if candidate.starts_with("DK-R-")
        && candidate.len() > 5
        && candidate[5..].bytes().all(|byte| byte.is_ascii_digit())
    {
        Some(candidate.to_string())
    } else if candidate.starts_with("IS-R-")
        && candidate[5..].bytes().all(|byte| byte.is_ascii_digit())
        && candidate.len() > 5
    {
        Some(candidate.to_string())
    } else if candidate.starts_with("IT-R-")
        && candidate[5..].bytes().all(|byte| byte.is_ascii_digit())
        && candidate.len() > 5
    {
        Some(candidate.to_string())
    } else if candidate.starts_with("SE-R-")
        && candidate.len() > 5
        && candidate[5..].bytes().all(|byte| byte.is_ascii_digit())
    {
        Some(candidate.to_string())
    } else if candidate.starts_with("NL-R-")
        && candidate.len() > 5
        && candidate[5..].bytes().all(|byte| byte.is_ascii_digit())
    {
        Some(candidate.to_string())
    } else if candidate.starts_with("NO-R-")
        && candidate.len() > 5
        && candidate[5..].bytes().all(|byte| byte.is_ascii_digit())
    {
        Some(candidate.to_string())
    } else if candidate.starts_with('R')
        && candidate.len() > 1
        && candidate[1..].bytes().all(|byte| byte.is_ascii_digit())
    {
        Some(candidate.to_string())
    } else {
        None
    }
}

// PEPPOL-COMMON-R058: Luxembourg VAT identifiers are warnings in the
// November 2026 release. The published XPath scopes the rule to CompanyID
// values under a VAT PartyTaxScheme that start with LU after XML-space
// normalization and case folding.
// PEPPOL-COMMON-R062: Belgian VAT identifiers in VAT PartyTaxScheme groups.
// Belgian enterprise number checksum used by OpenPeppol u:mod97-0208.
// The final two digits equal 97 minus the first eight digits modulo 97.
fn is_valid_belgian_enterprise_number(number: &str) -> bool {
    if number.len() != 10 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if !matches!(number.as_bytes()[0], b'0' | b'1') {
        return false;
    }

    let Some(base) = number
        .get(..8)
        .and_then(|digits| digits.parse::<u32>().ok())
    else {
        return false;
    };
    let Some(check_digits) = number
        .get(8..)
        .and_then(|digits| digits.parse::<u32>().ok())
    else {
        return false;
    };
    97 - (base % 97) == check_digits
}

fn is_valid_belgian_vat(value: &str) -> bool {
    let normalized = normalize_xml_space(value).to_ascii_uppercase();
    let Some(number) = normalized.strip_prefix("BE") else {
        return false;
    };
    is_valid_belgian_enterprise_number(number)
}

fn is_valid_luxembourg_vat(value: &str) -> bool {
    let normalized = normalize_xml_space(value).to_ascii_uppercase();
    let Some(number) = normalized.strip_prefix("LU") else {
        return false;
    };
    if number.len() != 8 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }

    let Some(base) = number
        .get(..6)
        .and_then(|digits| digits.parse::<u32>().ok())
    else {
        return false;
    };
    let Some(check_digits) = number
        .get(6..)
        .and_then(|digits| digits.parse::<u32>().ok())
    else {
        return false;
    };
    base % 89 == check_digits
}

// PEPPOL-COMMON-R059: Luxembourg Register of Legal Persons (Matricule).
// The official Schematron applies this to EndpointID, PartyIdentification/ID,
// and any CompanyID carrying schemeID 0240 in Invoice and CreditNote.
fn is_valid_luxembourg_matricule(value: &str) -> bool {
    let value = normalize_xml_space(value);
    let bytes = value.as_bytes();
    if bytes.len() != 11 || !bytes.iter().all(u8::is_ascii_digit) {
        return false;
    }

    let legal_form = (bytes[4] - b'0') * 10 + (bytes[5] - b'0');
    if !(20..=99).contains(&legal_form) {
        return false;
    }

    const WEIGHTS: [u32; 10] = [5, 4, 3, 2, 7, 6, 5, 4, 3, 2];
    let weighted_sum: u32 = bytes[..10]
        .iter()
        .zip(WEIGHTS)
        .map(|(digit, weight)| u32::from(digit - b'0') * weight)
        .sum();
    let remainder = weighted_sum % 11;
    let expected = if remainder == 0 { 0 } else { 11 - remainder };
    let alternative = if remainder == 0 {
        1
    } else if remainder == 1 {
        0
    } else {
        12 - remainder
    };
    let check_digit = u32::from(bytes[10] - b'0');

    if legal_form == 24 {
        check_digit == expected || check_digit == alternative
    } else {
        check_digit == expected
    }
}

fn is_peppol_r059_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0240")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

// PEPPOL-COMMON-R044's Schematron context selects EndpointID and CompanyID
// directly, and ID only when it is a PartyIdentification child.
fn is_peppol_r044_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0201")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

fn is_peppol_r045_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0210")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

fn is_peppol_r047_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0211")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

// PEPPOL-COMMON-R052 selects scheme 0096 on the three published supplier/customer identifier paths.
fn is_peppol_r052_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0096")
    {
        return false;
    }

    let Some(parent) = node.parent() else {
        return false;
    };
    if !parent.is_element() {
        return false;
    }

    let path_matches = match node.tag_name().name() {
        "EndpointID" => {
            parent.tag_name().name() == "Party" && parent.tag_name().namespace() == Some(CAC_NS)
        }
        "ID" => {
            parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        "CompanyID" => {
            parent.tag_name().name() == "PartyTaxScheme"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        _ => false,
    };
    if !path_matches {
        return false;
    }

    let party = if node.tag_name().name() == "EndpointID" {
        parent
    } else if let Some(party) = parent.parent() {
        party
    } else {
        return false;
    };
    party.parent().is_some_and(|party_group| {
        party_group.is_element()
            && party_group.tag_name().namespace() == Some(CAC_NS)
            && matches!(
                party_group.tag_name().name(),
                "AccountingSupplierParty" | "AccountingCustomerParty"
            )
    })
}

// PEPPOL-COMMON-R054 selects scheme 0106 on the three published supplier/customer identifier paths.
fn is_peppol_r054_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0106")
    {
        return false;
    }

    let Some(parent) = node.parent() else {
        return false;
    };
    if !parent.is_element() {
        return false;
    }

    let path_matches = match node.tag_name().name() {
        "EndpointID" => {
            parent.tag_name().name() == "Party" && parent.tag_name().namespace() == Some(CAC_NS)
        }
        "ID" => {
            parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        "CompanyID" => {
            parent.tag_name().name() == "PartyTaxScheme"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        _ => false,
    };
    if !path_matches {
        return false;
    }

    let party = if node.tag_name().name() == "EndpointID" {
        parent
    } else if let Some(party) = parent.parent() {
        party
    } else {
        return false;
    };
    party.parent().is_some_and(|party_group| {
        party_group.is_element()
            && party_group.tag_name().namespace() == Some(CAC_NS)
            && matches!(
                party_group.tag_name().name(),
                "AccountingSupplierParty" | "AccountingCustomerParty"
            )
    })
}

// PEPPOL-COMMON-R055 selects scheme 0190 on the three published supplier/customer identifier paths.
fn is_peppol_r055_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0190")
    {
        return false;
    }

    let Some(parent) = node.parent() else {
        return false;
    };
    if !parent.is_element() {
        return false;
    }

    let path_matches = match node.tag_name().name() {
        "EndpointID" => {
            parent.tag_name().name() == "Party" && parent.tag_name().namespace() == Some(CAC_NS)
        }
        "ID" => {
            parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        "CompanyID" => {
            parent.tag_name().name() == "PartyTaxScheme"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        _ => false,
    };
    if !path_matches {
        return false;
    }

    let party = if node.tag_name().name() == "EndpointID" {
        parent
    } else if let Some(party) = parent.parent() {
        party
    } else {
        return false;
    };
    party.parent().is_some_and(|party_group| {
        party_group.is_element()
            && party_group.tag_name().namespace() == Some(CAC_NS)
            && matches!(
                party_group.tag_name().name(),
                "AccountingSupplierParty" | "AccountingCustomerParty"
            )
    })
}

// PEPPOL-COMMON-R057 selects scheme 0217 on the three published supplier/customer identifier paths.
fn is_peppol_r057_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0217")
    {
        return false;
    }

    let Some(parent) = node.parent() else {
        return false;
    };
    if !parent.is_element() {
        return false;
    }

    let path_matches = match node.tag_name().name() {
        "EndpointID" => {
            parent.tag_name().name() == "Party" && parent.tag_name().namespace() == Some(CAC_NS)
        }
        "ID" => {
            parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        "CompanyID" => {
            parent.tag_name().name() == "PartyTaxScheme"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        _ => false,
    };
    if !path_matches {
        return false;
    }

    let party = if node.tag_name().name() == "EndpointID" {
        parent
    } else if let Some(party) = parent.parent() {
        party
    } else {
        return false;
    };
    party.parent().is_some_and(|party_group| {
        party_group.is_element()
            && party_group.tag_name().namespace() == Some(CAC_NS)
            && matches!(
                party_group.tag_name().name(),
                "AccountingSupplierParty" | "AccountingCustomerParty"
            )
    })
}

// PEPPOL-COMMON-R056-2 selects NL-prefixed CompanyID values in VAT PartyTaxScheme
// groups belonging to the supplier or customer Party, after XML normalize-space().
fn is_peppol_r056_2_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.tag_name().name() != "CompanyID"
    {
        return false;
    }

    let value = normalize_xml_space(&xml_node_string_value(node));
    if !value.starts_with("NL") {
        return false;
    }

    let Some(tax_scheme_group) = node.parent() else {
        return false;
    };
    if !tax_scheme_group.is_element()
        || tax_scheme_group.tag_name().name() != "PartyTaxScheme"
        || tax_scheme_group.tag_name().namespace() != Some(CAC_NS)
    {
        return false;
    }

    let is_vat_scheme = child(tax_scheme_group, "TaxScheme")
        .and_then(|scheme| child(scheme, "ID"))
        .map(xml_node_string_value)
        .is_some_and(|value| normalize_xml_space(&value) == "VAT");
    if !is_vat_scheme {
        return false;
    }

    tax_scheme_group.parent().is_some_and(|party| {
        party.is_element()
            && party.tag_name().name() == "Party"
            && party.tag_name().namespace() == Some(CAC_NS)
            && party.parent().is_some_and(|party_group| {
                party_group.is_element()
                    && party_group.tag_name().namespace() == Some(CAC_NS)
                    && matches!(
                        party_group.tag_name().name(),
                        "AccountingSupplierParty" | "AccountingCustomerParty"
                    )
            })
    })
}

// PEPPOL-COMMON-R056-1 selects scheme 9944 on the three published supplier/customer identifier paths.
fn is_peppol_r056_1_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("9944")
    {
        return false;
    }

    let Some(parent) = node.parent() else {
        return false;
    };
    if !parent.is_element() {
        return false;
    }

    let path_matches = match node.tag_name().name() {
        "EndpointID" => {
            parent.tag_name().name() == "Party" && parent.tag_name().namespace() == Some(CAC_NS)
        }
        "ID" => {
            parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        "CompanyID" => {
            parent.tag_name().name() == "PartyTaxScheme"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        _ => false,
    };
    if !path_matches {
        return false;
    }

    let party = if node.tag_name().name() == "EndpointID" {
        parent
    } else if let Some(party) = parent.parent() {
        party
    } else {
        return false;
    };
    party.parent().is_some_and(|party_group| {
        party_group.is_element()
            && party_group.tag_name().namespace() == Some(CAC_NS)
            && matches!(
                party_group.tag_name().name(),
                "AccountingSupplierParty" | "AccountingCustomerParty"
            )
    })
}

// PEPPOL-COMMON-R053 selects scheme 0198 on the same three supplier/customer identifier paths.
fn is_peppol_r053_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0198")
    {
        return false;
    }

    let Some(parent) = node.parent() else {
        return false;
    };
    if !parent.is_element() {
        return false;
    }

    let path_matches = match node.tag_name().name() {
        "EndpointID" => {
            parent.tag_name().name() == "Party" && parent.tag_name().namespace() == Some(CAC_NS)
        }
        "ID" => {
            parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        "CompanyID" => {
            parent.tag_name().name() == "PartyTaxScheme"
                && parent.tag_name().namespace() == Some(CAC_NS)
                && parent.parent().is_some_and(|party| {
                    party.is_element()
                        && party.tag_name().name() == "Party"
                        && party.tag_name().namespace() == Some(CAC_NS)
                })
        }
        _ => false,
    };
    if !path_matches {
        return false;
    }

    let party = if node.tag_name().name() == "EndpointID" {
        parent
    } else if let Some(party) = parent.parent() {
        party
    } else {
        return false;
    };
    party.parent().is_some_and(|party_group| {
        party_group.is_element()
            && party_group.tag_name().namespace() == Some(CAC_NS)
            && matches!(
                party_group.tag_name().name(),
                "AccountingSupplierParty" | "AccountingCustomerParty"
            )
    })
}

// PEPPOL-COMMON-R050 selects the same three UBL identifier paths for scheme 0151.
fn is_peppol_r050_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0151")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

// PEPPOL-COMMON-R049 selects the same three UBL identifier paths for scheme 0007.
fn is_peppol_r049_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0007")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

// PEPPOL-COMMON-R046 selects only cbc:EndpointID with schemeID 9907.
fn is_peppol_r046_endpoint(node: Node) -> bool {
    node.is_element()
        && node.tag_name().namespace() == Some(CBC_NS)
        && node.tag_name().name() == "EndpointID"
        && node.attribute("schemeID") == Some("9907")
}

// OpenPeppol u:checkCodiceIPA accepts exactly six ASCII letters or digits.
fn is_valid_codice_ipa(value: &str) -> bool {
    value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

// Mirrors OpenPeppol u:checkPIVAseIT: non-IT prefixes are accepted; IT/it
// values must contain an 11-digit Partita IVA with a valid modulo-10 check.
fn is_valid_italian_vat_code(value: &str) -> bool {
    let bytes = value.as_bytes();
    if !bytes.starts_with(b"IT") && !bytes.starts_with(b"it") {
        return true;
    }

    let Some(number) = bytes.get(2..) else {
        return false;
    };
    if number.len() != 11 || !number.iter().all(u8::is_ascii_digit) {
        return false;
    }

    const DOUBLED_DIGIT: &[u8; 10] = b"0246813579";
    let sum: u32 = number
        .iter()
        .enumerate()
        .map(|(index, digit)| {
            let digit = (*digit - b'0') as usize;
            if index % 2 == 1 {
                (DOUBLED_DIGIT[digit] - b'0') as u32
            } else {
                digit as u32
            }
        })
        .sum();

    sum % 10 == 0
}

// PEPPOL-COMMON-R045 mirrors the official XPath u:checkCF and u:checkCF16
// functions. The upstream 16-character predicate does not check a checksum.
fn is_valid_codice_fiscale(value: &str) -> bool {
    match value.chars().count() {
        11 => is_xpath_integer_castable(value),
        16 => is_valid_codice_fiscale_16(value),
        _ => false,
    }
}

fn is_valid_codice_fiscale_16(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    chars.len() == 16
        && chars[..6].iter().all(|character| character.is_ascii_alphabetic())
        && is_xpath_integer_castable(&chars[6..8].iter().collect::<String>())
        && chars[8].is_ascii_alphabetic()
        && is_xpath_integer_castable(&chars[9..11].iter().collect::<String>())
        // The upstream chars 12-14 check is castable as xs:string; since the
        // substring is already a string, that predicate imposes no restriction.
        && is_xpath_integer_castable(&chars[14..15].iter().collect::<String>())
        && chars[15].is_ascii_alphabetic()
}

// XPath castable as xs:integer uses XML Schema whitespace collapse and an
// optional sign followed by one or more ASCII decimal digits.
fn is_xpath_integer_castable(value: &str) -> bool {
    let collapsed = normalize_xml_space(value);
    let digits = collapsed
        .strip_prefix('+')
        .or_else(|| collapsed.strip_prefix('-'))
        .unwrap_or(&collapsed);

    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

// PEPPOL-COMMON-R040: GS1 Global Location Number (GLN), scheme 0088.
fn is_valid_gln(value: &str) -> bool {
    let value = normalize_xml_space(value);
    let bytes = value.as_bytes();
    if bytes.len() != 13 || !bytes.iter().all(u8::is_ascii_digit) {
        return false;
    }

    // OpenPeppol u:gln: from the right, alternate weights 3 and 1
    // over the twelve data digits; the final digit is the modulo-10 check digit.
    let weighted_sum: u32 = bytes[..12]
        .iter()
        .rev()
        .enumerate()
        .map(|(index, digit)| u32::from(digit - b'0') * if index % 2 == 0 { 3 } else { 1 })
        .sum();
    let expected_check_digit = (10 - (weighted_sum % 10)) % 10;
    u32::from(bytes[12] - b'0') == expected_check_digit
}

// PEPPOL-COMMON-R042: Danish CVR identifier, scheme 0184.
// PEPPOL-COMMON-R043: Belgian enterprise number, scheme 0208.
fn is_peppol_r043_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0208")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

fn is_peppol_r042_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0184")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

fn is_valid_danish_cvr_format(value: &str) -> bool {
    let bytes = value.as_bytes();
    let digits = |slice: &[u8]| slice.iter().all(u8::is_ascii_digit);

    (bytes.len() == 10 && &bytes[..2] == b"DK" && digits(&bytes[2..]))
        || (bytes.len() == 8 && digits(bytes))
}

// PEPPOL-COMMON-R041: Norwegian organization number, scheme 0192.
fn is_peppol_r041_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0192")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

fn is_peppol_r040_identifier(node: Node) -> bool {
    if !node.is_element()
        || node.tag_name().namespace() != Some(CBC_NS)
        || node.attribute("schemeID") != Some("0088")
    {
        return false;
    }

    match node.tag_name().name() {
        "EndpointID" | "CompanyID" => true,
        "ID" => node.parent().is_some_and(|parent| {
            parent.is_element()
                && parent.tag_name().name() == "PartyIdentification"
                && parent.tag_name().namespace() == Some(CAC_NS)
        }),
        _ => false,
    }
}

fn collect_peppol_common_errors(root: Node) -> Vec<ValidationIssue> {
    let mut errors = Vec::new();
    if !has_unambiguous_profile_identifiers(root) {
        return errors;
    }
    let customization_id = optional_text(root, &["CustomizationID"]);
    let profile_id = optional_text(root, &["ProfileID"]);
    if !matches!(
        detect_profile(customization_id.as_deref(), profile_id.as_deref()),
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return errors;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return errors;
    }

    // PEPPOL-COMMON-R050: Australian Business Number, scheme 0151.
    // The official assertion normalizes XML whitespace, requires exactly
    // eleven ASCII digits, and applies the OpenPeppol weighted modulo-89 check.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r050_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_australian_business_number(&value) {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R050".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R050: австралийский ABN {value:?} должен содержать ровно 11 цифр и иметь корректную контрольную сумму MOD-89"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R052: Danish chamber of commerce number (P), scheme 0096.
    // The published XPath uses string-length(string()) and translate() directly:
    // no normalize-space() and no checksum are part of this assertion.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r052_identifier(*node))
    {
        let value = xml_node_string_value(identifier);
        let valid = value.len() == 10 && value.bytes().all(|byte| byte.is_ascii_digit());
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R052".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R052: датский номер торговой палаты (P) {value:?} должен содержать ровно 10 цифр без пробелов"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R053: Danish ERSTORG number (SE), scheme 0198.
    // The published XPath requires exactly DK followed by eight ASCII digits.
    // It does not normalize whitespace or apply a checksum.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r053_identifier(*node))
    {
        let value = xml_node_string_value(identifier);
        let valid = value.len() == 10
            && value.starts_with("DK")
            && value.as_bytes()[2..].iter().all(u8::is_ascii_digit);
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R053".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R053: датский номер ERSTORG (SE) {value:?} должен иметь формат DK и 8 цифр без пробелов"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R054: Dutch Chamber of Commerce (KVK), scheme 0106.
    // The published XPath applies normalize-space() and requires exactly eight ASCII digits.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r054_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        let valid = value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit());
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R054".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R054: номер KVK {value:?} должен содержать ровно 8 цифр"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R055: Dutch organization identification number (OIN), scheme 0190.
    // The published XPath applies normalize-space() and requires exactly twenty ASCII digits.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r055_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        let valid = value.len() == 20 && value.bytes().all(|byte| byte.is_ascii_digit());
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R055".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R055: нидерландский идентификационный номер организации OIN {value:?} должен содержать ровно 20 цифр"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R056-1: Dutch VAT number, scheme 9944.
    // The published XPath applies normalize-space() and requires NL + 9 ASCII digits + B + 2 ASCII digits.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r056_1_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        let bytes = value.as_bytes();
        let valid = bytes.len() == 14
            && bytes.starts_with(b"NL")
            && bytes[2..11].iter().all(u8::is_ascii_digit)
            && bytes[11] == b'B'
            && bytes[12..14].iter().all(u8::is_ascii_digit);
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R056-1".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R056-1: нидерландский VAT number {value:?} должен иметь формат NL и 9 цифр, B и 2 цифры"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R056-2: VAT PartyTaxScheme CompanyID values beginning with NL.
    // The context and test both use XML normalize-space(); the assertion is fatal.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r056_2_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        let bytes = value.as_bytes();
        let valid = bytes.len() == 14
            && bytes.starts_with(b"NL")
            && bytes[2..11].iter().all(u8::is_ascii_digit)
            && bytes[11] == b'B'
            && bytes[12..14].iter().all(u8::is_ascii_digit);
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R056-2".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R056-2: нидерландский VAT number {value:?} должен иметь формат NL и 9 цифр, B и 2 цифры"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R057: Dutch Chamber of Commerce establishment number, scheme 0217.
    // The published XPath applies normalize-space() and requires exactly 12 ASCII digits.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r057_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        let valid = value.len() == 12 && value.bytes().all(|byte| byte.is_ascii_digit());
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R057".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R057: Dutch Chamber of Commerce establishment number {value:?} must contain exactly 12 ASCII digits"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R049: Swedish organization number, scheme 0007.
    // The official assertion normalizes XML whitespace, requires exactly ten
    // characters, numeric content, and the OpenPeppol Luhn check digit.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r049_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        let valid = value.len() == 10
            && value.bytes().all(|byte| byte.is_ascii_digit())
            && is_valid_swedish_organisation_number(&value);
        if !valid {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R049".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R049: шведский организационный номер {value:?} должен содержать ровно 10 цифр и иметь корректную контрольную цифру Luhn"
                ),
            });
        }
    }

    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r043_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_belgian_enterprise_number(&value) {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R043".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R043: бельгийский enterprise number {value:?} должен содержать 10 цифр, начинаться с 0 или 1 и иметь корректную контрольную цифру MOD-97"
                ),
            });
        }
    }

    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r042_identifier(*node))
    {
        // The published XPath uses string() without normalize-space(); preserve
        // exact value semantics, including rejecting surrounding whitespace.
        let value = xml_node_string_value(identifier);
        if !is_valid_danish_cvr_format(&value) {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R042".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R042: датский CVR {value:?} должен быть DK и 8 цифр либо ровно 8 цифр"
                ),
            });
        }
    }

    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r041_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_norwegian_organization_number(&value) {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R041".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R041: норвежский организационный номер {value:?} должен содержать 9 цифр и иметь корректную контрольную цифру MOD-11"
                ),
            });
        }
    }

    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r040_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_gln(&value) {
            errors.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("PEPPOL-COMMON-R040".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R040: GLN {value:?} должен содержать 13 цифр и иметь корректную контрольную цифру GS1"
                ),
            });
        }
    }

    errors
}

fn collect_peppol_common_warnings(root: Node) -> Vec<ValidationIssue> {
    let mut warnings = Vec::new();
    if !has_unambiguous_profile_identifiers(root) {
        return warnings;
    }
    let customization_id = optional_text(root, &["CustomizationID"]);
    let profile_id = optional_text(root, &["ProfileID"]);
    if !matches!(
        detect_profile(customization_id.as_deref(), profile_id.as_deref()),
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return warnings;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return warnings;
    }

    // PEPPOL-COMMON-R044: Italian IPA identifiers are advisory in the
    // November 2026 release. Match the complete Schematron context union
    // before applying normalize-space() and the six-character format check.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r044_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_codice_ipa(&value) {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("PEPPOL-COMMON-R044".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R044: IPA Code {value:?} должен содержать ровно 6 ASCII букв или цифр"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R045: Codice Fiscale format warning for scheme 0210.
    // Normalize the value exactly as the official normalize-space() call does.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r045_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_codice_fiscale(&value) {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("PEPPOL-COMMON-R045".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R045: Codice Fiscale {value:?} не соответствует формату u:checkCF"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R046: Codice Fiscale format warning for scheme 9907.
    // Unlike R045, the official context selects EndpointID only.
    for endpoint in root
        .descendants()
        .filter(|node| is_peppol_r046_endpoint(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(endpoint));
        if !is_valid_codice_fiscale(&value) {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("PEPPOL-COMMON-R046".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R046: Codice Fiscale {value:?} не соответствует формату u:checkCF"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R047: Italian Partita IVA warning for scheme 0211.
    // The official context selects EndpointID, PartyIdentification/ID, and
    // CompanyID; checkPIVAseIT intentionally accepts non-IT-prefixed values.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r047_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_italian_vat_code(&value) {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("PEPPOL-COMMON-R047".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R047: Italian VAT Code {value:?} не соответствует формату u:checkPIVAseIT"
                ),
            });
        }
    }

    // R058 applies to seller, buyer, and tax-representative VAT identifiers
    // on both Invoice and CreditNote. It does not depend on either party's
    // postal country; the VAT identifier's LU prefix activates the assertion.
    let mut tax_scheme_groups = Vec::new();
    for path in [
        &["AccountingSupplierParty", "Party"][..],
        &["AccountingCustomerParty", "Party"][..],
    ] {
        if let Some(party) = find_path(root, path) {
            tax_scheme_groups.extend(party.children().filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PartyTaxScheme"
                    && node.tag_name().namespace() == Some(CAC_NS)
            }));
        }
    }
    if let Some(tax_representative) = child(root, "TaxRepresentativeParty") {
        tax_scheme_groups.extend(tax_representative.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "PartyTaxScheme"
                && node.tag_name().namespace() == Some(CAC_NS)
        }));
    }

    for tax_scheme_group in tax_scheme_groups.iter().copied() {
        let is_vat_scheme = child(tax_scheme_group, "TaxScheme")
            .and_then(|scheme| child(scheme, "ID"))
            .map(xml_node_string_value)
            .is_some_and(|value| normalize_xml_space(&value) == "VAT");
        if !is_vat_scheme {
            continue;
        }

        for company_id in tax_scheme_group.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "CompanyID"
                && node.tag_name().namespace() == Some(CBC_NS)
        }) {
            let value = normalize_xml_space(&xml_node_string_value(company_id));
            if !value.to_ascii_uppercase().starts_with("LU") {
                continue;
            }
            if !is_valid_luxembourg_vat(&value) {
                warnings.push(ValidationIssue {
                    severity: ValidationSeverity::Warning,
                    code: Some("PEPPOL-COMMON-R058".to_string()),
                    message: format!(
                        "PEPPOL-COMMON-R058: люксембургский VAT identifier {value:?} должен иметь формат LU и 8 цифр с контрольным числом mod 89"
                    ),
                });
            }
        }
    }

    // R059 uses the document-wide Schematron context. In particular,
    // CompanyID is checked wherever it occurs with schemeID=0240; the rule
    // is not restricted to the legal-entity or VAT tax-scheme branch.
    for identifier in root
        .descendants()
        .filter(|node| is_peppol_r059_identifier(*node))
    {
        let value = normalize_xml_space(&xml_node_string_value(identifier));
        if !is_valid_luxembourg_matricule(&value) {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("PEPPOL-COMMON-R059".to_string()),
                message: format!(
                    "PEPPOL-COMMON-R059: люксембургский Matricule {value:?} должен содержать 11 цифр, код правовой формы 20–99 и контрольную цифру MOD-11"
                ),
            });
        }
    }

    // PEPPOL-COMMON-R062 checks BE-prefixed CompanyID values only when
    // they belong to a VAT PartyTaxScheme (seller, buyer, or tax representative).
    // The 2026-Q4 severity is Warning; it is not blocking.
    for tax_scheme_group in &tax_scheme_groups {
        let is_vat_scheme = child(*tax_scheme_group, "TaxScheme")
            .and_then(|scheme| child(scheme, "ID"))
            .map(xml_node_string_value)
            .is_some_and(|value| normalize_xml_space(&value) == "VAT");
        if !is_vat_scheme {
            continue;
        }

        for company_id in tax_scheme_group.children().filter(|node| {
            node.is_element()
                && node.tag_name().name() == "CompanyID"
                && node.tag_name().namespace() == Some(CBC_NS)
        }) {
            let value = normalize_xml_space(&xml_node_string_value(company_id));
            if !value.to_ascii_uppercase().starts_with("BE") {
                continue;
            }
            if !is_valid_belgian_vat(&value) {
                warnings.push(ValidationIssue {
                    severity: ValidationSeverity::Warning,
                    code: Some("PEPPOL-COMMON-R062".to_string()),
                    message: format!(
                        "PEPPOL-COMMON-R062: бельгийский VAT identifier {value:?} должен иметь формат BE0/1 и ещё 9 цифр с контрольным числом MOD-97"
                    ),
                });
            }
        }
    }

    warnings
}

fn collect_peppol_billing_reference_warnings(root: Node) -> Vec<ValidationIssue> {
    let mut warnings = Vec::new();
    if !has_unambiguous_profile_identifiers(root) {
        return warnings;
    }
    let customization_id = optional_text(root, &["CustomizationID"]);
    let profile_id = optional_text(root, &["ProfileID"]);
    if !matches!(
        detect_profile(customization_id.as_deref(), profile_id.as_deref()),
        ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
    ) {
        return warnings;
    }

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    let is_credit_note = root.tag_name().name() == "CreditNote"
        && root.tag_name().namespace() == Some(CREDIT_NOTE_NS);
    if !is_invoice && !is_credit_note {
        return warnings;
    }

    let Some(supplier) = find_path(root, &["AccountingSupplierParty", "Party"]) else {
        return warnings;
    };

    // NO-R-002 is an official warning on the supplier Party context. The
    // XPath accepts the exact normalized CompanyID value under a TAX scheme.
    if supplier_country(root, supplier).as_deref() == Some("NO") {
        let has_foretaksregisteret = supplier.children().any(|tax_scheme| {
            tax_scheme.is_element()
                && tax_scheme.tag_name().name() == "PartyTaxScheme"
                && tax_scheme.tag_name().namespace() == Some(CAC_NS)
                && child(tax_scheme, "TaxScheme")
                    .and_then(|scheme| child(scheme, "ID"))
                    .map(xml_node_string_value)
                    .map(|value| normalize_xml_space(&value))
                    .as_deref()
                    == Some("TAX")
                && child(tax_scheme, "CompanyID")
                    .map(xml_node_string_value)
                    .map(|value| normalize_xml_space(&value))
                    .as_deref()
                    == Some("Foretaksregisteret")
        });
        if !has_foretaksregisteret {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("NO-R-002".to_string()),
                message: "NO-R-002: для норвежского поставщика рекомендуется указать Foretaksregisteret в PartyTaxScheme с TaxScheme/ID TAX".to_string(),
            });
        }
    }

    // GR-S-008-1 is a non-blocking recommendation and does not depend on
    // the presence of a buyer party.
    let greek_supplier = matches!(
        supplier_country(root, supplier).as_deref(),
        Some("GR" | "EL")
    );
    if greek_supplier {
        // GR-S-011 mirrors the published VAT CompanyID count, prefix and
        // TIN test; it remains a warning when the VAT identifier is absent.
        let seller_vat_company_ids: Vec<String> = supplier
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PartyTaxScheme"
                    && node.tag_name().namespace() == Some(CAC_NS)
                    && child(*node, "TaxScheme")
                        .and_then(|scheme| child(scheme, "ID"))
                        .map(xml_node_string_value)
                        .map(|value| normalize_xml_space(&value))
                        .as_deref()
                        == Some("VAT")
            })
            .filter_map(|tax_scheme| child(tax_scheme, "CompanyID"))
            .map(xml_node_string_value)
            .collect();
        let seller_vat_is_valid = seller_vat_company_ids.len() == 1
            && seller_vat_company_ids[0].starts_with("EL")
            && is_valid_greek_tin(&seller_vat_company_ids[0][2..]);
        if !seller_vat_is_valid {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("GR-S-011".to_string()),
                message: "GR-S-011: греческому поставщику рекомендуется указать ровно один действительный Seller Tax Registration Number с префиксом EL".to_string(),
            });
        }
    }

    if greek_supplier && party_postal_country(supplier).as_deref() == Some("GR") {
        let invoice_url_count = root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "AdditionalDocumentReference"
                    && node.tag_name().namespace() == Some(CAC_NS)
                    && child(*node, "DocumentDescription")
                        .map(xml_node_string_value)
                        .as_deref()
                        == Some("##INVOICE|URL##")
            })
            .count();
        if invoice_url_count != 1 {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("GR-S-008-1".to_string()),
                message: "GR-S-008-1: греческому поставщику рекомендуется предоставить ровно одну ссылку ##INVOICE|URL##".to_string(),
            });
        }
    }

    // IS-R-001 is a non-blocking recommendation and depends only on
    // the seller country variable, not on buyer presence.
    if supplier_country(root, supplier).as_deref() == Some("IS") {
        let type_code_name = if is_credit_note {
            "CreditNoteTypeCode"
        } else {
            "InvoiceTypeCode"
        };
        let type_code = optional_text(root, &[type_code_name]).unwrap_or_default();
        let normalized = normalize_xml_space(&type_code);
        if !matches!(normalized.as_str(), "380" | "381") {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("IS-R-001".to_string()),
                message: format!(
                    "IS-R-001: fyrir íslenskan seljanda er mælt með reikningstegund 380 eða 381; núverandi gildi er {type_code:?}"
                ),
            });
        }
    }

    // SE-R-007..SE-R-010 are non-blocking payment-account recommendations.
    // Their context requires a Swedish seller, PaymentMeansCode 30, the
    // matching branch identifier, and an existing PayeeFinancialAccount/ID.
    if is_swedish_postal_party(supplier) {
        for (index, payment_means) in root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PaymentMeans"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .enumerate()
        {
            let code = optional_text(payment_means, &["PaymentMeansCode"]).unwrap_or_default();
            if code != "30" {
                continue;
            }
            let branch_id = optional_text(
                payment_means,
                &["PayeeFinancialAccount", "FinancialInstitutionBranch", "ID"],
            )
            .unwrap_or_default();
            let account_id = optional_text(payment_means, &["PayeeFinancialAccount", "ID"]);
            let Some(account_id) = account_id else {
                continue;
            };
            let normalized_account = normalize_xml_space(&account_id);

            let rule = match branch_id.as_str() {
                "SE:PLUSGIRO" => Some((
                    "SE-R-007",
                    "SE-R-010",
                    is_xpath_numeric_value(&normalized_account),
                    (2..=8).contains(&normalized_account.chars().count()),
                    "Plusgiro",
                )),
                "SE:BANKGIRO" => Some((
                    "SE-R-008",
                    "SE-R-009",
                    is_xpath_numeric_value(&normalized_account),
                    (7..=8).contains(&normalized_account.chars().count()),
                    "Bankgiro",
                )),
                _ => None,
            };
            if let Some((numeric_code, length_code, is_numeric, valid_length, label)) = rule {
                if !is_numeric {
                    warnings.push(ValidationIssue {
                        severity: ValidationSeverity::Warning,
                        code: Some(numeric_code.to_string()),
                        message: format!(
                            "{numeric_code}: {label} Account ID в PaymentMeans {} рекомендуется указывать числом",
                            index + 1
                        ),
                    });
                }
                if !valid_length {
                    warnings.push(ValidationIssue {
                        severity: ValidationSeverity::Warning,
                        code: Some(length_code.to_string()),
                        message: format!(
                            "{length_code}: {label} Account ID в PaymentMeans {} рекомендуется указывать требуемой длины",
                            index + 1
                        ),
                    });
                }
            }
        }
    }

    // SE-R-011 and SE-R-012 deliberately have false() as their published
    // November 2026 Schematron test. They must not emit warnings.

    let Some(customer) = find_path(root, &["AccountingCustomerParty", "Party"]) else {
        return warnings;
    };

    // SK-R-002..SK-R-007 are non-blocking UBL rules for domestic Slovak
    // transactions. Their context uses postal-address countries, not VAT IDs.
    let slovak_domestic = party_postal_country(supplier).as_deref() == Some("SK")
        && party_postal_country(customer).as_deref() == Some("SK");
    if slovak_domestic {
        let parties = [
            (
                supplier,
                "AccountingSupplierParty",
                [
                    ("StreetName", "SK-R-002", "BT-35 Seller street name"),
                    ("CityName", "SK-R-003", "BT-37 Seller city name"),
                    ("PostalZone", "SK-R-004", "BT-38 Seller postal code"),
                ],
            ),
            (
                customer,
                "AccountingCustomerParty",
                [
                    ("StreetName", "SK-R-005", "BT-50 Buyer street name"),
                    ("CityName", "SK-R-006", "BT-52 Buyer city name"),
                    ("PostalZone", "SK-R-007", "BT-53 Buyer postal code"),
                ],
            ),
        ];

        for (party, account_path, rules) in parties {
            let Some(address) = find_path(party, &["PostalAddress"]) else {
                continue;
            };
            for (element, code, label) in rules {
                // The official Schematron tests for the element's presence,
                // not for non-whitespace text content.
                if child(address, element).is_none() {
                    warnings.push(ValidationIssue {
                        severity: ValidationSeverity::Warning,
                        code: Some(code.to_string()),
                        message: format!(
                            "{code}: для внутренней словацкой операции рекомендуется указать {label} ({account_path})"
                        ),
                    });
                }
            }
        }
    }

    // DE-R-017 is a non-blocking recommendation for German domestic
    // UBL invoices and credit notes. The published November 2026 list is
    // shared by both document types.
    let german_domestic = party_postal_country(supplier).as_deref() == Some("DE")
        && party_postal_country(customer).as_deref() == Some("DE");
    let type_code_name = if is_credit_note {
        "CreditNoteTypeCode"
    } else {
        "InvoiceTypeCode"
    };
    if german_domestic {
        const DE_R_017_ALLOWED_CODES: &[&str] =
            &["326", "380", "384", "389", "381", "875", "876", "877"];
        let type_code = optional_text(root, &[type_code_name]).unwrap_or_default();
        if !DE_R_017_ALLOWED_CODES.contains(&type_code.as_str()) {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("DE-R-017".to_string()),
                message: format!(
                    "DE-R-017: тип немецкого внутреннего документа {type_code:?} не входит в рекомендуемый список UNTDID 1001"
                ),
            });
        }
    }

    // DE-R-019/020 are non-blocking recommendations in the November 2026
    // release. Their published XPath contexts are domestic DE/DE PaymentMeans.
    if german_domestic {
        for (index, payment_means) in root
            .children()
            .filter(|node| {
                node.is_element()
                    && node.tag_name().name() == "PaymentMeans"
                    && node.tag_name().namespace() == Some(CAC_NS)
            })
            .enumerate()
        {
            let code = optional_text(payment_means, &["PaymentMeansCode"]).unwrap_or_default();
            if code == "58" {
                let iban = optional_text(payment_means, &["PayeeFinancialAccount", "ID"]);
                if !iban.as_deref().is_some_and(is_valid_peppol_iban) {
                    warnings.push(ValidationIssue {
                        severity: ValidationSeverity::Warning,
                        code: Some("DE-R-019".to_string()),
                        message: format!(
                            "DE-R-019: PaymentMeans {} с кодом 58 рекомендуется снабдить корректным IBAN в PayeeFinancialAccount/ID (BT-84)",
                            index + 1
                        ),
                    });
                }
            } else if code == "59" {
                let iban = optional_text(
                    payment_means,
                    &["PaymentMandate", "PayerFinancialAccount", "ID"],
                );
                if !iban.as_deref().is_some_and(is_valid_peppol_iban) {
                    warnings.push(ValidationIssue {
                        severity: ValidationSeverity::Warning,
                        code: Some("DE-R-020".to_string()),
                        message: format!(
                            "DE-R-020: PaymentMeans {} с кодом 59 рекомендуется снабдить корректным IBAN в PaymentMandate/PayerFinancialAccount/ID (BT-91)",
                            index + 1
                        ),
                    });
                }
            }
        }
    }

    // DE-R-027/028 are contact-context warnings for every German domestic
    // Invoice/CreditNote, not only corrected documents (type code 384).
    if german_domestic {
        if let Some(contact) = child(supplier, "Contact") {
            let telephone = child(contact, "Telephone")
                .and_then(|node| node.text())
                .unwrap_or("");
            if !is_valid_german_telephone(telephone) {
                warnings.push(ValidationIssue {
                    severity: ValidationSeverity::Warning,
                    code: Some("DE-R-027".to_string()),
                    message: "DE-R-027: телефон продавца (BT-42) рекомендуется указывать минимум с тремя цифрами".to_string(),
                });
            }

            let email = child(contact, "ElectronicMail")
                .and_then(|node| node.text())
                .unwrap_or("");
            if !is_valid_german_email(email) {
                warnings.push(ValidationIssue {
                    severity: ValidationSeverity::Warning,
                    code: Some("DE-R-028".to_string()),
                    message: "DE-R-028: адрес электронной почты продавца (BT-43) рекомендуется привести к формату Peppol".to_string(),
                });
            }
        }
    }

    if optional_text(root, &[type_code_name]).as_deref() != Some("384") {
        return warnings;
    }

    let has_billing_reference = root.children().any(|node| {
        node.is_element()
            && node.tag_name().name() == "BillingReference"
            && node.tag_name().namespace() == Some(CAC_NS)
    });
    let has_invoice_document_reference = root.children().any(|node| {
        node.is_element()
            && node.tag_name().name() == "BillingReference"
            && node.tag_name().namespace() == Some(CAC_NS)
            && node.children().any(|reference| {
                reference.is_element()
                    && reference.tag_name().name() == "InvoiceDocumentReference"
                    && reference.tag_name().namespace() == Some(CAC_NS)
            })
    });

    // DE-R-026 uses the seller and buyer postal-address country variables
    // and applies to both UBL Invoice and UBL CreditNote.
    let supplier_is_de = party_postal_country(supplier).as_deref() == Some("DE");
    let customer_is_de = party_postal_country(customer).as_deref() == Some("DE");
    if supplier_is_de && customer_is_de && !has_invoice_document_reference {
        warnings.push(ValidationIssue {
            severity: ValidationSeverity::Warning,
            code: Some("DE-R-026".to_string()),
            message: "DE-R-026: для внутреннего исправленного документа типа 384 рекомендуется указать InvoiceDocumentReference в BillingReference (BG-3)".to_string(),
        });
    }

    // SK-R-001 is UBL Invoice only. Unlike DE-R-026, its country variables
    // use VAT-prefix-first fallback semantics, not postal countries alone.
    if is_invoice
        && supplier_country(root, supplier).as_deref() == Some("SK")
        && customer_country(customer).as_deref() == Some("SK")
        && !has_billing_reference
    {
        warnings.push(ValidationIssue {
            severity: ValidationSeverity::Warning,
            code: Some("SK-R-001".to_string()),
            message: "SK-R-001: для внутреннего исправленного счёта типа 384 рекомендуется указать предыдущий счёт в BillingReference (BG-3)".to_string(),
        });
    }

    warnings
}

fn collect_xrechnung_warnings(root: Node) -> Vec<ValidationIssue> {
    let mut warnings = Vec::new();
    if !has_unambiguous_profile_identifiers(root) {
        return warnings;
    }

    let customization_id = optional_text(root, &["CustomizationID"]);
    let profile_id = optional_text(root, &["ProfileID"]);
    let profile = detect_profile(customization_id.as_deref(), profile_id.as_deref());

    let is_invoice =
        root.tag_name().name() == "Invoice" && root.tag_name().namespace() == Some(INVOICE_NS);
    if !is_invoice {
        return warnings;
    }

    if matches!(
        profile,
        ProfileDetection::Detected(
            ProfileKind::XRechnungStandard | ProfileKind::XRechnungExtension
        )
    ) {
        let type_code = optional_text(root, &["InvoiceTypeCode"]);
        let has_preceding_reference = root.children().any(|node| {
            node.is_element()
                && node.tag_name().name() == "BillingReference"
                && node.tag_name().namespace() == Some(CAC_NS)
        });
        if type_code.as_deref() == Some("384") && !has_preceding_reference {
            warnings.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: Some("BR-DE-26".to_string()),
                message: "InvoiceTypeCode 384 (Corrected invoice): рекомендуется указать исходный документ в BillingReference (BG-3)".to_string(),
            });
        }
    }

    if matches!(
        profile,
        ProfileDetection::Detected(ProfileKind::XRechnungExtension)
    ) {
        // BR-DEX-02 is a SHOULD rule: compare each parent line only with
        // its direct SubInvoiceLine children, never with all descendants.
        for parent_line in root.descendants().filter(|node| {
            node.is_element()
                && matches!(node.tag_name().name(), "InvoiceLine" | "SubInvoiceLine")
                && node.tag_name().namespace() == Some(CAC_NS)
        }) {
            let children: Vec<Node> = parent_line
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().name() == "SubInvoiceLine"
                        && node.tag_name().namespace() == Some(CAC_NS)
                })
                .collect();
            if children.is_empty() {
                continue;
            }

            let Some(parent_amount) = child(parent_line, "LineExtensionAmount")
                .and_then(|node| node.text())
                .and_then(|value| parse_cents(value.trim()))
            else {
                continue;
            };

            let mut child_sum = 0_i64;
            let mut amounts_valid = true;
            for child_line in children {
                let Some(amount) = child(child_line, "LineExtensionAmount")
                    .and_then(|node| node.text())
                    .and_then(|value| parse_cents(value.trim()))
                else {
                    amounts_valid = false;
                    break;
                };
                let Some(sum) = child_sum.checked_add(amount) else {
                    amounts_valid = false;
                    break;
                };
                child_sum = sum;
            }

            if amounts_valid && parent_amount != child_sum {
                let identifier = optional_text(parent_line, &["ID"])
                    .map(|value| format!(" (ID {value})"))
                    .unwrap_or_default();
                warnings.push(ValidationIssue {
                    severity: ValidationSeverity::Warning,
                    code: Some("BR-DEX-02".to_string()),
                    message: format!(
                        "Сумма LineExtensionAmount родительской строки{identifier} ({}) не равна сумме непосредственных SubInvoiceLine ({})",
                        fmt(parent_amount),
                        fmt(child_sum)
                    ),
                });
            }
        }
    }

    warnings
}

/// Performs validation and returns blocking errors separately from warnings.
///
/// The legacy validate API remains unchanged and returns only blocking
/// findings as strings. Use this API when callers need severity and rule IDs.
/// Validates a UBL Invoice or CreditNote and returns structured findings.
///
/// Document validation errors and warnings are returned in `Ok(report)`;
/// only XML parsing failures are returned as `Err`. Warnings do not make
/// [`ValidationReport::is_valid`] return `false`.
pub fn validate_detailed(text: &str) -> Result<ValidationReport, String> {
    let document = parse_document(text)?;
    let root = document.root_element();
    let errors = validate_document(root);

    let mut issues: Vec<ValidationIssue> = errors
        .into_iter()
        .map(|message| ValidationIssue {
            severity: ValidationSeverity::Error,
            code: extract_rule_code(&message),
            message,
        })
        .collect();
    issues.extend(collect_peppol_billing_reference_warnings(root));
    issues.extend(collect_peppol_common_errors(root));
    issues.extend(collect_peppol_common_warnings(root));
    issues.extend(collect_xrechnung_warnings(root));

    Ok(ValidationReport { issues })
}

/// WebAssembly-friendly text interface for detailed validation.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn validate_js(text: &str) -> String {
    match validate_detailed(text) {
        Err(error) => format!("Ошибка: {error}"),
        Ok(report) if report.issues.is_empty() => "OK: поля и суммы в порядке".to_string(),
        Ok(report) => {
            let mut lines: Vec<String> = report
                .issues
                .iter()
                .map(|issue| {
                    let severity = match issue.severity {
                        ValidationSeverity::Error => "ОШИБКА",
                        ValidationSeverity::Warning => "ПРЕДУПРЕЖДЕНИЕ",
                    };
                    let code = issue
                        .code
                        .as_deref()
                        .map(|code| format!("[{code}] "))
                        .unwrap_or_default();
                    format!("{severity}: {code}{}", issue.message)
                })
                .collect();
            lines.push(format!(
                "Ошибок: {}; предупреждений: {}",
                report.error_count(),
                report.warning_count()
            ));
            lines.join("\n")
        }
    }
}

#[cfg(all(test, test_fixtures_available))]
macro_rules! test_fixture {
    ($name:ident, "../test.xml") => {
        const $name: &str = include_str!(concat!(env!("OUT_DIR"), "/test.xml"));
    };
    ($name:ident, "../tests/fixtures/kosit/derived-credit-note-01.xml") => {
        const $name: &str = include_str!(concat!(env!("OUT_DIR"), "/derived-credit-note-01.xml"));
    };
}

#[cfg(all(test, test_fixtures_available))]
mod tests {
    use super::*;

    test_fixture!(VALID, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn as_peppol_invoice(xml: &str) -> String {
        xml.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    fn as_peppol_credit_note(xml: &str) -> String {
        xml.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    fn mutate_root_cbc_element(xml: &str, name: &str, duplicate: bool) -> String {
        let opening = format!("<cbc:{name}");
        let start = xml.find(&opening).expect("root CBC element must exist");
        let opening_end = xml[start..].find('>').expect("element must open") + start + 1;
        let closing = format!("</cbc:{name}>");
        let end_start = xml[opening_end..]
            .find(&closing)
            .expect("element must close")
            + opening_end;
        let end = end_start + closing.len();

        if duplicate {
            let element = &xml[start..end];
            format!("{}{}{}", &xml[..end], element, &xml[end..])
        } else {
            format!("{}{}", &xml[..start], &xml[end..])
        }
    }

    #[test]
    fn peppol_root_cardinality_rules_cover_missing_and_duplicate_header_elements() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let documents = [
            (
                invoice,
                [
                    ("InvoiceTypeCode", "R275"),
                    ("CustomizationID", "R273"),
                    ("DocumentCurrencyCode", "R274"),
                    ("ProfileID", "R276"),
                ],
            ),
            (
                credit_note,
                [
                    ("CreditNoteTypeCode", "R205"),
                    ("CustomizationID", "R206"),
                    ("DocumentCurrencyCode", "R207"),
                    ("ProfileID", "R208"),
                ],
            ),
        ];

        for (xml, rules) in documents {
            for (element, rule) in rules {
                let missing = mutate_root_cbc_element(&xml, element, false);
                let errors = validate(&missing).unwrap();
                assert!(
                    errors
                        .iter()
                        .any(|error| error.starts_with(&format!("PEPPOL-EN16931-{rule}:"))),
                    "missing cbc:{element} must trigger {rule}: {errors:?}"
                );

                let duplicate = mutate_root_cbc_element(&xml, element, true);
                let errors = validate(&duplicate).unwrap();
                assert_eq!(
                    errors
                        .iter()
                        .filter(|error| { error.starts_with(&format!("PEPPOL-EN16931-{rule}:")) })
                        .count(),
                    1,
                    "duplicate cbc:{element} must trigger {rule} exactly once: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn peppol_party_tax_scheme_cardinality_does_not_apply_to_non_peppol_documents() {
        // The shared fixture has mismatched XRechnung/Peppol identifiers,
        // so it must not be treated as a detected Peppol BIS Billing profile.
        let missing_company_id =
            VALID.replacen("<cbc:CompanyID>DE123456789</cbc:CompanyID>", "", 1);
        assert_ne!(
            missing_company_id, VALID,
            "seller CompanyID mutation must apply"
        );
        let errors = validate(&missing_company_id).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.starts_with("PEPPOL-EN16931-R224:")
                    || error.starts_with("PEPPOL-EN16931-R155:")
            }),
            "non-Peppol document must not receive Peppol PartyTaxScheme CompanyID rules: {errors:?}"
        );

        let duplicate_tax_scheme_id = VALID.replacen(
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID><cbc:ID>TAX</cbc:ID></cac:TaxScheme>",
            1,
        );
        assert_ne!(
            duplicate_tax_scheme_id, VALID,
            "seller TaxScheme ID mutation must apply"
        );
        let errors = validate(&duplicate_tax_scheme_id).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.starts_with("PEPPOL-EN16931-R223:")
                    || error.starts_with("PEPPOL-EN16931-R154:")
            }),
            "non-Peppol document must not receive Peppol PartyTaxScheme TaxScheme ID rules: {errors:?}"
        );
    }

    #[test]
    fn peppol_root_cardinality_does_not_apply_to_non_peppol_documents() {
        let duplicate_currency = mutate_root_cbc_element(VALID, "DocumentCurrencyCode", true);
        let errors = validate(&duplicate_currency).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-EN16931-R274:")),
            "XRechnung must not receive Peppol root-cardinality rules: {errors:?}"
        );
    }

    #[test]
    fn peppol_root_cardinality_uses_profile_id_when_customization_is_missing() {
        // With BT-24 absent, a recognized Peppol BT-23 is the only remaining
        // evidence for the Peppol root-cardinality assertions. Check both UBL
        // document roots because the official Schematron has separate rules.
        let documents = [
            (VALID.to_string(), "R274"),
            (as_peppol_credit_note(VALID_CREDIT_NOTE), "R207"),
        ];

        for (xml, rule) in documents {
            let missing_customization = mutate_root_cbc_element(&xml, "CustomizationID", false);
            let errors = validate(&missing_customization).unwrap();
            let missing_customization_rule = if rule == "R274" { "R273" } else { "R206" };
            assert!(
                errors.iter().any(|error| {
                    error.starts_with(&format!("PEPPOL-EN16931-{missing_customization_rule}:"))
                }),
                "missing BT-24 with a Peppol BT-23 must trigger {missing_customization_rule}: {errors:?}"
            );

            let duplicate_currency =
                mutate_root_cbc_element(&missing_customization, "DocumentCurrencyCode", true);
            let errors = validate(&duplicate_currency).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.starts_with(&format!("PEPPOL-EN16931-{rule}:"))),
                "missing BT-24 with a Peppol BT-23 must retain {rule}: {errors:?}"
            );

            // An arbitrary BT-23 must not activate Peppol checks just because
            // BT-24 is absent.
            let profile_open = missing_customization
                .find("<cbc:ProfileID>")
                .expect("fixture must contain ProfileID")
                + "<cbc:ProfileID>".len();
            let profile_close = missing_customization[profile_open..]
                .find("</cbc:ProfileID>")
                .map(|offset| profile_open + offset)
                .expect("fixture must close ProfileID");
            let non_peppol_profile = format!(
                "{}urn:example:non-peppol{}",
                &missing_customization[..profile_open],
                &missing_customization[profile_close..]
            );
            let duplicate_currency =
                mutate_root_cbc_element(&non_peppol_profile, "DocumentCurrencyCode", true);
            let errors = validate(&duplicate_currency).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| error.starts_with(&format!("PEPPOL-EN16931-{rule}:"))),
                "missing BT-24 with an unrecognized BT-23 must not activate {rule}: {errors:?}"
            );
        }
    }

    fn replace_payment_means(xml: &str, payment_means: &str) -> String {
        let start = xml
            .find("<cac:PaymentMeans>")
            .expect("fixture must contain PaymentMeans");
        let closing = "</cac:PaymentMeans>";
        let end = xml[start..]
            .find(closing)
            .expect("fixture must close PaymentMeans")
            + start
            + closing.len();
        format!("{}{}{}", &xml[..start], payment_means, &xml[end..])
    }

    fn with_payment_terms_note(xml: &str, note: &str) -> String {
        let payment_terms =
            format!("<cac:PaymentTerms><cbc:Note>{note}</cbc:Note></cac:PaymentTerms>");
        if xml.contains("</Invoice>") {
            xml.replace("</Invoice>", &format!("{payment_terms}</Invoice>"))
        } else {
            xml.replace("</CreditNote>", &format!("{payment_terms}</CreditNote>"))
        }
    }

    #[test]
    fn peppol_de_r_001_to_r_009_reject_missing_german_domestic_invoice_fields() {
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cac:PaymentMeans>", "<cac:RemovedPaymentMeans>")
            .replace("</cac:PaymentMeans>", "</cac:RemovedPaymentMeans>")
            .replace(
                "<cbc:CityName>Berlin</cbc:CityName>",
                "<cbc:CityName> </cbc:CityName>",
            )
            .replace(
                "<cbc:PostalZone>10115</cbc:PostalZone>",
                "<cbc:PostalZone/>",
            )
            .replace("<cbc:Name>Accounts</cbc:Name>", "<cbc:Name> </cbc:Name>")
            .replace(
                "<cbc:Telephone>+49 30 123456</cbc:Telephone>",
                "<cbc:Telephone/>",
            )
            .replace(
                "<cbc:ElectronicMail>accounts@example.de</cbc:ElectronicMail>",
                "<cbc:ElectronicMail> </cbc:ElectronicMail>",
            )
            .replace("<cbc:CityName>Hamburg</cbc:CityName>", "<cbc:CityName/>")
            .replace(
                "<cbc:PostalZone>20095</cbc:PostalZone>",
                "<cbc:PostalZone> </cbc:PostalZone>",
            );
        let errors = validate(&xml).unwrap();
        for code in [
            "DE-R-001", "DE-R-003", "DE-R-004", "DE-R-005", "DE-R-006", "DE-R-007", "DE-R-008",
            "DE-R-009",
        ] {
            assert!(
                errors
                    .iter()
                    .any(|error| error.starts_with(&format!("{code}:"))),
                "expected {code} for German domestic invoice: {errors:?}"
            );
        }

        let missing_contact = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cac:Contact>", "<cac:RemovedContact>")
            .replace("</cac:Contact>", "</cac:RemovedContact>");
        let errors = validate(&missing_contact).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-002:")),
            "DE-R-002 must report a missing seller Contact group: {errors:?}"
        );
        assert!(
            !errors.iter().any(|error| {
                ["DE-R-005:", "DE-R-006:", "DE-R-007:"]
                    .iter()
                    .any(|code| error.starts_with(code))
            }),
            "DE-R-005..007 contexts do not exist when Contact is absent: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_001_to_r_009_apply_to_german_domestic_credit_notes() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace(
                "<cbc:CityName>[Seller city]</cbc:CityName>",
                "<cbc:CityName/>",
            )
            .replace(
                "<cbc:CityName>[Buyer city]</cbc:CityName>",
                "<cbc:CityName/>",
            )
            .replace(
                "<cbc:PostalZone>12345</cbc:PostalZone>",
                "<cbc:PostalZone/>",
            )
            .replace("<cbc:Name>nicht vorhanden</cbc:Name>", "<cbc:Name/>")
            .replace(
                "<cbc:Telephone>+49 1234-5678</cbc:Telephone>",
                "<cbc:Telephone/>",
            )
            .replace(
                "<cbc:ElectronicMail>seller@email.de</cbc:ElectronicMail>",
                "<cbc:ElectronicMail/>",
            )
            .replace("<cac:PaymentMeans>", "<cac:RemovedPaymentMeans>")
            .replace("</cac:PaymentMeans>", "</cac:RemovedPaymentMeans>");
        let errors = validate(&xml).unwrap();
        for code in [
            "DE-R-001", "DE-R-003", "DE-R-004", "DE-R-005", "DE-R-006", "DE-R-007", "DE-R-008",
            "DE-R-009",
        ] {
            assert!(
                errors
                    .iter()
                    .any(|error| error.starts_with(&format!("{code}:"))),
                "expected {code} for German domestic credit note: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_de_r_001_to_r_009_use_postal_countries_and_ignore_other_profiles() {
        let non_german = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let errors = validate(&non_german).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-")),
            "non-German postal countries must not trigger DE rules: {errors:?}"
        );

        // A German VAT prefix alone does not activate the rules when the
        // seller and buyer postal countries are not both DE.
        let vat_prefix_only =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "FR", "FR");
        let errors = validate(&vat_prefix_only).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-")),
            "DE VAT prefixes must not replace the postal-country context: {errors:?}"
        );

        let xrechnung = VALID
            .replace("<cbc:CityName>Berlin</cbc:CityName>", "<cbc:CityName/>")
            .replace(
                "<cbc:PostalZone>10115</cbc:PostalZone>",
                "<cbc:PostalZone/>",
            );
        let errors = validate(&xrechnung).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-")),
            "national Peppol rules must not run for XRechnung: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_014_requires_rate_for_every_german_vat_breakdown() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let missing_rate = base
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>O</cbc:ID>")
            .replacen(
                "<cbc:Percent>19</cbc:Percent>",
                "<cbc:Percent> </cbc:Percent>",
                1,
            );
        let errors = validate(&missing_rate).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-014:")),
            "DE-R-014 also applies to category O and requires non-empty BT-119: {errors:?}"
        );

        let non_german = base.replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let missing_rate_non_german =
            non_german.replacen("<cbc:Percent>19</cbc:Percent>", "<cbc:Percent/>", 1);
        let errors = validate(&missing_rate_non_german).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-014:")),
            "DE-R-014 must not apply outside DE/DE postal context: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replacen(
            "<cbc:Percent>7</cbc:Percent>",
            "<cbc:Percent/>",
            1,
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-014:")),
            "DE-R-014 must also apply to German domestic CreditNote: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_015_requires_buyer_reference_not_order_reference() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cbc:BuyerReference>04011000-12345-34</cbc:BuyerReference>",
            "<cbc:BuyerReference> </cbc:BuyerReference><cac:OrderReference><cbc:ID>PO-123</cbc:ID></cac:OrderReference>",
        );
        let errors = validate(&invoice).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-015:")),
            "OrderReference must not satisfy DE-R-015: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "<cbc:BuyerReference>04011000-12345-03</cbc:BuyerReference>",
            "<cbc:BuyerReference/>",
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-015:")),
            "DE-R-015 must apply to CreditNote: {errors:?}"
        );

        let non_german = invoice.replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let errors = validate(&non_german).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-015:")),
            "DE-R-015 must not apply outside DE/DE postal context: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_016_requires_seller_tax_identifier_for_supported_categories() {
        let seller_tax_scheme = "<cac:PartyTaxScheme>\n        <cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>\n      ";
        let missing_identifier = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>L</cbc:ID>")
            .replace(seller_tax_scheme, "");
        let errors = validate(&missing_identifier).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-016:")),
            "category L must trigger DE-R-016 when seller BT-31/BT-32 and BG-11 are absent: {errors:?}"
        );

        let with_seller_identifier = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>L</cbc:ID>");
        let errors = validate(&with_seller_identifier).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-016:")),
            "seller tax registration satisfies DE-R-016: {errors:?}"
        );

        let with_tax_representative = missing_identifier.replace(
            "</Invoice>",
            "<cac:TaxRepresentativeParty><cac:Party/></cac:TaxRepresentativeParty></Invoice>",
        );
        let errors = validate(&with_tax_representative).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-016:")),
            "presence of BG-11 is an alternative under the official assertion: {errors:?}"
        );

        let non_german = missing_identifier.replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let errors = validate(&non_german).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-016:")),
            "DE-R-016 must not apply outside DE/DE postal context: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>L</cbc:ID>")
            .replace("<cbc:CompanyID>DE 123456789</cbc:CompanyID>", "");
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-016:")),
            "DE-R-016 must apply to CreditNote when the seller identifier is absent: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_017_is_a_non_blocking_warning_for_unlisted_german_type_codes() {
        let invoice =
            peppol_invoice_with_countries("999", "DE123456789", "DE987654321", "DE", "DE");
        let report = validate_detailed(&invoice).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-017")),
            "unlisted German invoice type code must produce DE-R-017 warning"
        );
        assert!(
            report
                .errors()
                .all(|issue| issue.code.as_deref() != Some("DE-R-017")),
            "DE-R-017 must never be a blocking error"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
            "<cbc:CreditNoteTypeCode>999</cbc:CreditNoteTypeCode>",
        );
        let report = validate_detailed(&credit_note).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-017")),
            "unlisted German CreditNote type code must produce DE-R-017 warning"
        );
        assert!(
            report
                .errors()
                .all(|issue| issue.code.as_deref() != Some("DE-R-017")),
            "CreditNote DE-R-017 must remain non-blocking"
        );

        let allowed = peppol_invoice_with_endpoint_ids(true, true);
        let report = validate_detailed(&allowed).unwrap();
        assert!(
            report
                .warnings()
                .all(|issue| issue.code.as_deref() != Some("DE-R-017")),
            "allowed German type code 380 must not warn"
        );

        let non_german = invoice.replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let report = validate_detailed(&non_german).unwrap();
        assert!(
            report
                .warnings()
                .all(|issue| issue.code.as_deref() != Some("DE-R-017")),
            "DE-R-017 must not warn outside DE/DE postal context"
        );
    }

    #[test]
    fn peppol_de_r_018_accepts_valid_skonto_formats_for_invoice_and_credit_note() {
        let invoice = with_payment_terms_note(
            &peppol_invoice_with_endpoint_ids(true, true),
            "#SKONTO#TAGE=14#PROZENT=2.00#\n#SKONTO#TAGE=28#PROZENT=1.25#BASISBETRAG=-357.93#\n",
        );
        let errors = validate(&invoice).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-018:")),
            "valid multiple Skonto entries must be accepted: {errors:?}"
        );

        let credit_note = with_payment_terms_note(
            &as_peppol_credit_note(VALID_CREDIT_NOTE),
            "#SKONTO#TAGE=10#PROZENT=0.50#BASISBETRAG=100.00#\n",
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-018:")),
            "valid Skonto format must be accepted for CreditNote: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_018_rejects_malformed_skonto_segments_and_missing_line_break() {
        for invalid_note in [
            "#skonto#TAGE=14#PROZENT=2.00#\n",
            "#SKONTO#TAGE=14#PROZENT=2#\n",
            "#SKONTO#TAGE=14#PROZENT=2,00#\n",
            "#SKONTO#TAGE=14#PROZENT=+2.00#\n",
            "#SKONTO#TAGE=14#PROZENT=2.00#BASISBETRAG=10#\n",
            "#SKONTO#TAGE=14#PROZENT=2.00#EXTRA=1#\n",
            "#SKONTO#TAGE=14#PROZENT=2.00#",
            "#SKONTO#TAGE=14#PROZENT=2.00#\n#SKONTO#TAGE=21#PROZENT=1.00#",
            "#SKONTO#TAGE=14 #PROZENT=2.00#\n",
        ] {
            let invoice = with_payment_terms_note(
                &peppol_invoice_with_endpoint_ids(true, true),
                invalid_note,
            );
            let errors = validate(&invoice).unwrap();
            assert!(
                errors.iter().any(|error| error.starts_with("DE-R-018:")),
                "malformed Skonto note must be rejected: {invalid_note:?}; {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_de_r_018_checks_text_split_by_xml_comments() {
        let invalid_after_comment = with_payment_terms_note(
            &peppol_invoice_with_endpoint_ids(true, true),
            "#SKONTO#TAGE=14#PROZENT=2.00#\n<!-- split -->#INVALID#\n",
        );
        let errors = validate(&invalid_after_comment).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-018:")),
            "text after an XML comment must be included in the PaymentTerms note value: {errors:?}"
        );

        let valid_split_by_comment = with_payment_terms_note(
            &peppol_invoice_with_endpoint_ids(true, true),
            "#SKON<!-- split -->TO#TAGE=14#PROZENT=2.00#\n",
        );
        let errors = validate(&valid_split_by_comment).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-018:")),
            "text nodes split by an XML comment must be concatenated like XPath string-value: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_018_ignores_non_skonto_notes_and_non_german_or_non_peppol_documents() {
        let ordinary_note = with_payment_terms_note(
            &peppol_invoice_with_endpoint_ids(true, true),
            "Zahlbar innerhalb von 30 Tagen.",
        );
        let errors = validate(&ordinary_note).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-018:")),
            "ordinary payment terms without Skonto must not trigger DE-R-018: {errors:?}"
        );

        let malformed = "#SKONTO#TAGE=14#PROZENT=2#\n";
        let non_german = with_payment_terms_note(
            &peppol_invoice_with_endpoint_ids(true, true).replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
            ),
            malformed,
        );
        let errors = validate(&non_german).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-018:")),
            "DE-R-018 must not apply outside DE/DE postal context: {errors:?}"
        );

        let non_peppol = with_payment_terms_note(VALID, malformed);
        let errors = validate(&non_peppol).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-018:")),
            "DE-R-018 must not apply outside Peppol Billing: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_010_to_r_011_validate_delivered_invoice_address() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let delivery = r#"<cac:Delivery>
            <cac:DeliveryLocation>
                <cac:Address>
                    <cbc:StreetName>Delivery Street 1</cbc:StreetName>
                    <cbc:CityName>Berlin Delivery</cbc:CityName>
                    <cbc:PostalZone>10117</cbc:PostalZone>
                </cac:Address>
            </cac:DeliveryLocation>
        </cac:Delivery>"#;
        let complete = base.replace("</Invoice>", &format!("{delivery}</Invoice>"));
        let errors = validate(&complete).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| { error.starts_with("DE-R-010:") || error.starts_with("DE-R-011:") }),
            "a complete German domestic delivery address must pass DE-R-010/011: {errors:?}"
        );

        let missing_city = complete.replace(
            "<cbc:CityName>Berlin Delivery</cbc:CityName>",
            "<cbc:CityName> </cbc:CityName>",
        );
        let errors = validate(&missing_city).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-010:")),
            "DE-R-010 must reject an empty delivery city: {errors:?}"
        );
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-011:")),
            "a supplied delivery postal code must satisfy DE-R-011: {errors:?}"
        );

        let missing_postal = complete.replace(
            "<cbc:PostalZone>10117</cbc:PostalZone>",
            "<cbc:PostalZone/>",
        );
        let errors = validate(&missing_postal).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-011:")),
            "DE-R-011 must reject a missing delivery postal code: {errors:?}"
        );
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-010:")),
            "a supplied delivery city must satisfy DE-R-010: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_010_to_r_011_apply_to_credit_notes_and_only_when_address_exists() {
        let base = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let delivery_without_address = base.replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryLocation/></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&delivery_without_address).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| { error.starts_with("DE-R-010:") || error.starts_with("DE-R-011:") }),
            "DeliveryLocation without Address is outside both rule contexts: {errors:?}"
        );

        let delivery = r#"<cac:Delivery>
            <cac:DeliveryLocation>
                <cac:Address>
                    <cbc:StreetName>Credit delivery street</cbc:StreetName>
                    <cbc:CityName/>
                    <cbc:PostalZone>10117</cbc:PostalZone>
                </cac:Address>
            </cac:DeliveryLocation>
        </cac:Delivery>"#;
        let xml = base.replace("</ubl:CreditNote>", &format!("{delivery}</ubl:CreditNote>"));
        let errors = validate(&xml).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-010:")),
            "DE-R-010 must apply to German domestic CreditNote: {errors:?}"
        );
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-011:")),
            "a supplied delivery postal code must satisfy DE-R-011: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_010_to_r_011_do_not_apply_outside_german_domestic_context() {
        let base = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let delivery = r#"<cac:Delivery>
            <cac:DeliveryLocation>
                <cac:Address><cbc:StreetName>Rue de Test</cbc:StreetName></cac:Address>
            </cac:DeliveryLocation>
        </cac:Delivery>"#;
        let xml = base.replace("</Invoice>", &format!("{delivery}</Invoice>"));
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| { error.starts_with("DE-R-010:") || error.starts_with("DE-R-011:") }),
            "non-German postal countries must not trigger DE-R-010/011: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_026_warns_for_german_corrected_invoice_without_reference() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
            "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-026"))
        );
        assert!(
            report.is_valid(),
            "a recommendation must not invalidate the document"
        );
    }

    #[test]
    fn peppol_sk_r_001_warns_for_slovak_corrected_invoice_without_reference() {
        let xml = peppol_invoice_with_countries("384", "SK1234567890", "SK9876543210", "SK", "SK");
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("SK-R-001"))
        );
    }

    #[test]
    fn peppol_corrected_invoice_reference_suppresses_country_warning() {
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>", "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>")
            .replace(
                "<cac:AccountingSupplierParty>",
                "    <cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-OLD</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference>\n    <cac:AccountingSupplierParty>",
            );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| matches!(issue.code.as_deref(), Some("DE-R-026" | "SK-R-001")))
        );
    }

    #[test]
    fn peppol_corrected_invoice_warning_requires_domestic_postal_country_pair() {
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace(
                "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
                "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
            )
            .replacen(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>SK</cbc:IdentificationCode>",
                1,
            );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| matches!(issue.code.as_deref(), Some("DE-R-026" | "SK-R-001")))
        );
    }

    #[test]
    fn peppol_sk_r_001_does_not_apply_to_credit_notes() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace(
                "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
                "<cbc:CreditNoteTypeCode>384</cbc:CreditNoteTypeCode>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>SK</cbc:IdentificationCode>",
            );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("SK-R-001"))
        );
    }

    #[test]
    fn peppol_country_reference_warning_does_not_apply_to_other_document_types() {
        let xml = peppol_invoice_with_endpoint_ids(true, true);
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| matches!(issue.code.as_deref(), Some("DE-R-026" | "SK-R-001")))
        );
    }

    #[test]
    fn peppol_sk_r_002_to_r_007_warn_for_missing_domestic_invoice_address_fields() {
        let cases = [
            ("SK-R-002", None),
            ("SK-R-003", Some("<cbc:CityName>Berlin</cbc:CityName>")),
            ("SK-R-004", Some("<cbc:PostalZone>10115</cbc:PostalZone>")),
            ("SK-R-005", None),
            ("SK-R-006", Some("<cbc:CityName>Hamburg</cbc:CityName>")),
            ("SK-R-007", Some("<cbc:PostalZone>20095</cbc:PostalZone>")),
        ];

        for (code, missing_element) in cases {
            let mut xml =
                peppol_invoice_with_countries("380", "SK1234567890", "SK9876543210", "SK", "SK");
            if let Some(element) = missing_element {
                xml = xml.replacen(element, "", 1);
            }

            let report = validate_detailed(&xml).unwrap();
            assert!(
                report
                    .warnings()
                    .any(|issue| issue.code.as_deref() == Some(code)),
                "{code} must warn when its address element is absent"
            );
            assert!(
                report
                    .errors()
                    .all(|issue| issue.code.as_deref() != Some(code)),
                "{code} must not be reported as a blocking error"
            );
        }
    }

    #[test]
    fn peppol_sk_r_002_to_r_007_apply_to_domestic_credit_notes() {
        let mut xml = as_peppol_credit_note(VALID_CREDIT_NOTE);
        xml = xml.replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>SK</cbc:IdentificationCode>",
        );
        for element in [
            "<cbc:StreetName>[Seller address line 1]</cbc:StreetName>",
            "<cbc:StreetName>[Buyer address line 1]</cbc:StreetName>",
            "<cbc:CityName>[Seller city]</cbc:CityName>",
            "<cbc:CityName>[Buyer city]</cbc:CityName>",
            "<cbc:PostalZone>12345</cbc:PostalZone>",
        ] {
            xml = xml.replace(element, "");
        }
        let report = validate_detailed(&xml).unwrap();
        for code in [
            "SK-R-002", "SK-R-003", "SK-R-004", "SK-R-005", "SK-R-006", "SK-R-007",
        ] {
            assert!(
                report
                    .warnings()
                    .any(|issue| issue.code.as_deref() == Some(code)),
                "{code} must also apply to domestic credit notes"
            );
        }
        for code in [
            "SK-R-002", "SK-R-003", "SK-R-004", "SK-R-005", "SK-R-006", "SK-R-007",
        ] {
            assert!(
                report
                    .errors()
                    .all(|issue| issue.code.as_deref() != Some(code)),
                "{code} must remain a non-blocking warning"
            );
        }
    }

    #[test]
    fn peppol_sk_r_002_to_r_007_do_not_warn_for_non_domestic_postal_countries() {
        let xml = peppol_invoice_with_countries("380", "SK1234567890", "SK9876543210", "SK", "CZ");
        let report = validate_detailed(&xml).unwrap();
        assert!(!report.warnings().any(|issue| matches!(
            issue.code.as_deref(),
            Some("SK-R-002" | "SK-R-003" | "SK-R-004" | "SK-R-005" | "SK-R-006" | "SK-R-007")
        )));
    }

    #[test]
    fn peppol_de_r_022_rejects_duplicate_attachment_filenames() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let attachments = r#"
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-1</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="invoice-support.pdf" mimeCode="application/pdf">QQ==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-2</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="invoice-support.pdf" mimeCode="application/pdf">Qg==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>"#;
        let xml = base.replace("</Invoice>", &format!("{attachments}</Invoice>"));
        let errors = validate(&xml).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-022:")),
            "duplicate embedded filenames must be fatal: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_022_compares_filenames_without_case_sensitivity() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let attachments = r#"
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-1</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="Anlage.PDF" mimeCode="application/pdf">QQ==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-2</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="anlage.pdf" mimeCode="application/pdf">Qg==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>"#;
        let xml = base.replace("</Invoice>", &format!("{attachments}</Invoice>"));
        let errors = validate(&xml).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-022:")),
            "case-only filename differences must be treated as duplicates: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_022_accepts_unique_filenames_and_repeated_external_references() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let attachments = r#"
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-1</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="invoice.pdf" mimeCode="application/pdf">QQ==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-2</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="timesheet.pdf" mimeCode="application/pdf">Qg==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>
            <cac:AdditionalDocumentReference>
                <cbc:ID>EXT-1</cbc:ID>
                <cac:Attachment><cac:ExternalReference><cbc:URI>https://example.test/support</cbc:URI></cac:ExternalReference></cac:Attachment>
            </cac:AdditionalDocumentReference>"#;
        let xml = base.replace("</Invoice>", &format!("{attachments}</Invoice>"));
        let errors = validate(&xml).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-022:")),
            "unique embedded filenames and external references must pass: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_022_applies_to_credit_notes_and_only_german_domestic_context() {
        let base = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let attachments = r#"
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-1</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="proof.pdf" mimeCode="application/pdf">QQ==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>
            <cac:AdditionalDocumentReference>
                <cbc:ID>ATT-2</cbc:ID>
                <cac:Attachment><cbc:EmbeddedDocumentBinaryObject filename="PROOF.PDF" mimeCode="application/pdf">Qg==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>
            </cac:AdditionalDocumentReference>"#;
        let credit_note = base.replace(
            "</ubl:CreditNote>",
            &format!("{attachments}</ubl:CreditNote>"),
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("DE-R-022:")),
            "DE-R-022 must apply to German domestic credit notes: {errors:?}"
        );

        let non_german = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let xml = non_german.replace("</Invoice>", &format!("{attachments}</Invoice>"));
        let errors = validate(&xml).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-022:")),
            "DE-R-022 must not apply outside German domestic context: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_023_to_025_accept_matching_payment_groups() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let cases = [
            (
                "30",
                r#"<cac:PayeeFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayeeFinancialAccount>"#,
            ),
            (
                "58",
                r#"<cac:PayeeFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayeeFinancialAccount>"#,
            ),
            (
                "48",
                r#"<cac:CardAccount><cbc:PrimaryAccountNumberID>1234</cbc:PrimaryAccountNumberID></cac:CardAccount>"#,
            ),
            (
                "54",
                r#"<cac:CardAccount><cbc:PrimaryAccountNumberID>1234</cbc:PrimaryAccountNumberID></cac:CardAccount>"#,
            ),
            (
                "55",
                r#"<cac:CardAccount><cbc:PrimaryAccountNumberID>1234</cbc:PrimaryAccountNumberID></cac:CardAccount>"#,
            ),
            (
                "59",
                r#"<cac:PaymentMandate><cbc:ID>MANDATE-001</cbc:ID></cac:PaymentMandate>"#,
            ),
        ];

        for (code, group) in cases {
            let payment = format!(
                "<cac:PaymentMeans><cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode>{group}</cac:PaymentMeans>"
            );
            let xml = replace_payment_means(&base, &payment);
            let errors = validate(&xml).unwrap();
            assert!(
                !errors.iter().any(|error| {
                    [
                        "DE-R-023-1:",
                        "DE-R-023-2:",
                        "DE-R-024-1:",
                        "DE-R-024-2:",
                        "DE-R-025-1:",
                        "DE-R-025-2:",
                    ]
                    .iter()
                    .any(|rule| error.starts_with(rule))
                }),
                "payment code {code} with its matching group must pass: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_de_r_023_to_025_require_the_matching_payment_group() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        for (code, expected) in [
            ("30", "DE-R-023-1:"),
            ("58", "DE-R-023-1:"),
            ("48", "DE-R-024-1:"),
            ("54", "DE-R-024-1:"),
            ("55", "DE-R-024-1:"),
            ("59", "DE-R-025-1:"),
        ] {
            let payment = format!(
                "<cac:PaymentMeans><cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode></cac:PaymentMeans>"
            );
            let xml = replace_payment_means(&base, &payment);
            let errors = validate(&xml).unwrap();
            assert!(
                errors.iter().any(|error| error.starts_with(expected)),
                "payment code {code} must require its matching group {expected}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_de_r_023_to_025_forbid_incompatible_payment_groups() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let cases = [
            (
                "30",
                r#"<cac:CardAccount/><cac:PaymentMandate><cbc:ID>MANDATE-001</cbc:ID></cac:PaymentMandate>"#,
                "DE-R-023-2:",
            ),
            (
                "48",
                r#"<cac:PayeeFinancialAccount/><cac:PaymentMandate><cbc:ID>MANDATE-001</cbc:ID></cac:PaymentMandate>"#,
                "DE-R-024-2:",
            ),
            (
                "59",
                r#"<cac:PayeeFinancialAccount/><cac:CardAccount/>"#,
                "DE-R-025-2:",
            ),
        ];

        for (code, incompatible_groups, expected) in cases {
            let payment = format!(
                "<cac:PaymentMeans><cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode>{incompatible_groups}</cac:PaymentMeans>"
            );
            let xml = replace_payment_means(&base, &payment);
            let errors = validate(&xml).unwrap();
            assert!(
                errors.iter().any(|error| error.starts_with(expected)),
                "payment code {code} must reject incompatible groups ({expected}): {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_de_r_023_to_025_normalize_codes_and_apply_to_credit_notes_only_in_germany() {
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let valid_credit_payment = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>  48  </cbc:PaymentMeansCode>
            <cac:CardAccount><cbc:PrimaryAccountNumberID>1234</cbc:PrimaryAccountNumberID></cac:CardAccount>
        </cac:PaymentMeans>"#;
        let xml = replace_payment_means(&credit_note, valid_credit_payment);
        let errors = validate(&xml).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-024-")),
            "DE-R-024 must accept a correctly structured German domestic credit note: {errors:?}"
        );

        let base = peppol_invoice_with_endpoint_ids(true, true);
        let invalid_card = r#"<cac:PaymentMeans><cbc:PaymentMeansCode>48</cbc:PaymentMeansCode></cac:PaymentMeans>"#;
        let non_german = replace_payment_means(
            &base.replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
            ),
            invalid_card,
        );
        let errors = validate(&non_german).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-02")),
            "German national payment rules must not apply outside DE/DE: {errors:?}"
        );

        let non_peppol = replace_payment_means(
            &base.replace(
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            ),
            invalid_card,
        );
        let errors = validate(&non_peppol).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("DE-R-02")),
            "German national payment rules must not apply outside the Peppol profile: {errors:?}"
        );
    }

    #[test]
    fn peppol_de_r_019_warns_for_invalid_sepa_credit_transfer_iban() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let payment = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>
            <cac:PayeeFinancialAccount><cbc:ID>NOT-AN-IBAN</cbc:ID></cac:PayeeFinancialAccount>
        </cac:PaymentMeans>"#;
        let xml = base.replace("</Invoice>", &format!("{payment}</Invoice>"));
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-019"))
        );
        assert!(report.is_valid(), "DE-R-019 must remain non-blocking");
    }

    #[test]
    fn peppol_de_r_019_accepts_valid_iban_and_ignores_payment_code_30() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let valid = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>
            <cac:PayeeFinancialAccount><cbc:ID>DE89370400440532013000</cbc:ID></cac:PayeeFinancialAccount>
        </cac:PaymentMeans>"#;
        let code_30 = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>30</cbc:PaymentMeansCode>
        </cac:PaymentMeans>"#;
        let xml = base.replace("</Invoice>", &format!("{valid}{code_30}</Invoice>"));
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-019"))
        );
    }

    #[test]
    fn peppol_de_r_020_warns_for_invalid_sepa_direct_debit_iban() {
        let base = peppol_invoice_with_endpoint_ids(true, true).replacen(
            "<cac:PartyLegalEntity>",
            "<cac:PartyIdentification><cbc:ID schemeID=\"SEPA\">DE98ZZZ09999999999</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity>",
            1,
        );
        assert!(
            base.contains("schemeID=\"SEPA\""),
            "fixture must include the creditor identifier required by DE-R-030"
        );
        let baseline = validate_detailed(&base).unwrap();
        let payment = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>
            <cac:PaymentMandate>
                <cbc:ID>MANDATE-001</cbc:ID>
                <cac:PayerFinancialAccount><cbc:ID>DE00370400440532013000</cbc:ID></cac:PayerFinancialAccount>
            </cac:PaymentMandate>
        </cac:PaymentMeans>"#;
        let xml = base.replace("</Invoice>", &format!("{payment}</Invoice>"));
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-020"))
        );
        let baseline_errors: Vec<_> = baseline.errors().map(|issue| issue.code.clone()).collect();
        let report_errors: Vec<_> = report.errors().map(|issue| issue.code.clone()).collect();
        assert_eq!(
            report_errors, baseline_errors,
            "DE-R-020 must add a warning, not a blocking error"
        );
    }

    #[test]
    fn peppol_de_r_020_accepts_valid_iban_on_credit_note() {
        let base = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let payment = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>
            <cac:PaymentMandate>
                <cac:PayerFinancialAccount><cbc:ID>DE89370400440532013000</cbc:ID></cac:PayerFinancialAccount>
            </cac:PaymentMandate>
        </cac:PaymentMeans>"#;
        let xml = base.replace("</ubl:CreditNote>", &format!("{payment}</ubl:CreditNote>"));
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-020"))
        );
    }

    #[test]
    fn peppol_de_r_019_and_r_020_do_not_apply_outside_german_domestic_context() {
        let base = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let payment = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>
            <cac:PayeeFinancialAccount><cbc:ID>INVALID</cbc:ID></cac:PayeeFinancialAccount>
        </cac:PaymentMeans>
        <cac:PaymentMeans>
            <cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>
            <cac:PaymentMandate><cac:PayerFinancialAccount><cbc:ID>INVALID</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>
        </cac:PaymentMeans>"#;
        let xml = base.replace("</Invoice>", &format!("{payment}</Invoice>"));
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| matches!(issue.code.as_deref(), Some("DE-R-019" | "DE-R-020")))
        );
    }

    #[test]
    fn parser_rejects_input_over_the_size_limit_in_all_apis() {
        let oversized = format!("<root>{}</root>", " ".repeat(MAX_XML_SIZE_BYTES));

        let legacy_error = validate(&oversized).unwrap_err();
        assert!(legacy_error.contains("допустимый предел"));

        let detailed_error = validate_detailed(&oversized).unwrap_err();
        assert!(detailed_error.contains("допустимый предел"));

        let wasm_output = validate_js(&oversized);
        assert!(wasm_output.contains("допустимый предел"));
    }

    #[test]
    fn parser_accepts_input_at_the_exact_size_limit() {
        let overhead = "<root></root>".len();
        let xml = format!("<root>{}</root>", " ".repeat(MAX_XML_SIZE_BYTES - overhead));

        assert_eq!(xml.len(), MAX_XML_SIZE_BYTES);
        assert!(parse_document(&xml).is_ok());
    }

    #[test]
    fn parser_enforces_size_limit_in_utf8_bytes() {
        let xml = format!(
            "<r>{}</r>",
            "é".repeat((MAX_XML_SIZE_BYTES - "<r></r>".len()) / 2 + 1)
        );

        assert!(xml.len() > MAX_XML_SIZE_BYTES);
        assert!(xml.chars().count() < MAX_XML_SIZE_BYTES);
        assert!(parse_document(&xml).is_err());
    }

    #[test]
    fn parser_accepts_document_at_the_exact_node_limit() {
        let mut xml = String::from("<root>");
        // roxmltree counts the document node in addition to element nodes.
        for _ in 1..(MAX_XML_NODES - 1) {
            xml.push_str("<n/>");
        }
        xml.push_str("</root>");

        assert!(parse_document(&xml).is_ok());
    }

    #[test]
    fn parser_rejects_documents_over_the_node_limit() {
        let mut xml = String::from("<root>");
        // One more element than the remaining node budget must be rejected.
        for _ in 0..(MAX_XML_NODES - 1) {
            xml.push_str("<n/>");
        }
        xml.push_str("</root>");

        assert!(parse_document(&xml).is_err());
    }

    #[test]
    fn parser_handles_deeply_nested_elements() {
        let depth = 20_000;
        let xml = format!("{}{}", "<n>".repeat(depth), "</n>".repeat(depth));

        assert!(parse_document(&xml).is_ok());
    }

    #[test]
    fn parser_rejects_doctype_and_external_entities() {
        let xml =
            r#"<!DOCTYPE root [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><root>&xxe;</root>"#;

        let error = validate(xml).unwrap_err();
        assert!(error.contains("DTD") || error.contains("DOCTYPE"));
    }

    #[test]
    fn valid_invoice_passes() {
        assert!(validate(VALID).unwrap().is_empty());
    }

    #[test]
    fn peppol_r002_rejects_multiple_document_notes_for_non_german_parties() {
        let xml = peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "FR", "FR")
            .replace(
                "</cbc:DocumentCurrencyCode>",
                "</cbc:DocumentCurrencyCode><cbc:Note>First</cbc:Note><cbc:Note>Second</cbc:Note>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R002")),
            "R002 must reject multiple document-level notes outside the German exception: {errors:?}"
        );
    }

    #[test]
    fn peppol_r002_allows_multiple_document_notes_for_german_parties() {
        let xml = peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE")
            .replace(
                "</cbc:DocumentCurrencyCode>",
                "</cbc:DocumentCurrencyCode><cbc:Note>First</cbc:Note><cbc:Note>Second</cbc:Note>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R002")),
            "R002 German exception must allow multiple document-level notes: {errors:?}"
        );
    }

    #[test]
    fn peppol_r002_rejects_multiple_document_notes_on_credit_note_outside_germany() {
        let xml = include_str!(concat!(env!("OUT_DIR"), "/derived-credit-note-01.xml"))
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
            )
            .replace(
                "</cbc:DocumentCurrencyCode>",
                "</cbc:DocumentCurrencyCode><cbc:Note>First</cbc:Note><cbc:Note>Second</cbc:Note>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R002")),
            "R002 must apply to CreditNote document-level notes: {errors:?}"
        );
    }

    #[test]
    fn peppol_r002_allows_a_single_document_note() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</cbc:DocumentCurrencyCode>",
            "</cbc:DocumentCurrencyCode><cbc:Note>Only note</cbc:Note>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R002")),
            "R002 must allow one document-level note: {errors:?}"
        );
    }

    #[test]
    fn peppol_r040_validates_document_and_line_allowance_calculations() {
        let document_allowance = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:MultiplierFactorNumeric>10</cbc:MultiplierFactorNumeric>",
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:BaseAmount currencyID=\"EUR\">100.00</cbc:BaseAmount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
            "</cac:AllowanceCharge>"
        );
        let valid_document = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:TaxTotal>",
            &format!("{document_allowance}<cac:TaxTotal>"),
        );
        assert!(
            !validate(&valid_document)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R040"))
        );
        let within_tolerance = valid_document.replace(
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:Amount currencyID=\"EUR\">10.02</cbc:Amount>",
        );
        assert!(
            !validate(&within_tolerance)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R040")),
            "R040 must accept the official 0.02 tolerance"
        );
        let invalid_document = valid_document.replace(
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:Amount currencyID=\"EUR\">10.03</cbc:Amount>",
        );
        assert!(
            validate(&invalid_document)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R040"))
        );

        let line_allowance = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:MultiplierFactorNumeric>10</cbc:MultiplierFactorNumeric>",
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:BaseAmount currencyID=\"EUR\">100.00</cbc:BaseAmount>",
            "</cac:AllowanceCharge>"
        );
        let valid_line = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</cac:InvoiceLine>",
            &format!("{line_allowance}</cac:InvoiceLine>"),
        );
        assert!(
            !validate(&valid_line)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R040"))
        );
        let invalid_line = valid_line.replace(
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:Amount currencyID=\"EUR\">9.00</cbc:Amount>",
        );
        assert!(
            validate(&invalid_line)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R040"))
        );
    }

    #[test]
    fn peppol_r040_applies_to_credit_note_document_allowances() {
        let allowance = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator>",
            "<cbc:MultiplierFactorNumeric>5</cbc:MultiplierFactorNumeric>",
            "<cbc:Amount currencyID=\"EUR\">5.00</cbc:Amount>",
            "<cbc:BaseAmount currencyID=\"EUR\">100.00</cbc:BaseAmount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>7</cbc:Percent>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
            "</cac:AllowanceCharge>"
        );
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("<cac:TaxTotal>", &format!("{allowance}<cac:TaxTotal>"));
        assert!(
            !validate(&xml)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R040"))
        );
        let invalid = xml.replace(
            "<cbc:Amount currencyID=\"EUR\">5.00</cbc:Amount>",
            "<cbc:Amount currencyID=\"EUR\">4.00</cbc:Amount>",
        );
        assert!(
            validate(&invalid)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R040"))
        );
    }

    #[test]
    fn peppol_r041_and_r042_require_percentage_and_base_amount() {
        let percentage_without_base = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:MultiplierFactorNumeric>10</cbc:MultiplierFactorNumeric>",
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
            "</cac:AllowanceCharge>"
        );
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:TaxTotal>",
            &format!("{percentage_without_base}<cac:TaxTotal>"),
        );
        assert!(
            validate(&xml)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R041"))
        );

        let base_without_percentage = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:BaseAmount currencyID=\"EUR\">100.00</cbc:BaseAmount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
            "</cac:AllowanceCharge>"
        );
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:TaxTotal>",
            &format!("{base_without_percentage}<cac:TaxTotal>"),
        );
        assert!(
            validate(&xml)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R042"))
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "<cac:TaxTotal>",
            &format!("{percentage_without_base}<cac:TaxTotal>"),
        );
        assert!(
            validate(&credit_note)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R041"))
        );
    }

    #[test]
    fn peppol_r043_requires_boolean_charge_indicator_on_document_level() {
        let allowance = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>yes</cbc:ChargeIndicator>",
            "<cbc:Amount currencyID=\"EUR\">1.00</cbc:Amount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
            "</cac:AllowanceCharge>"
        );
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cac:TaxTotal>", &format!("{allowance}<cac:TaxTotal>"));
        assert!(
            validate(&xml)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R043"))
        );
    }

    #[test]
    fn peppol_r044_and_r046_validate_price_level_discount() {
        let valid_discount = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:BaseAmount currencyID=\"EUR\">110.00</cbc:BaseAmount>",
            "</cac:AllowanceCharge>"
        );
        let valid_invoice = peppol_invoice_with_endpoint_ids(true, true)
            .replace("</cac:Price>", &format!("{valid_discount}</cac:Price>"));
        let valid_errors = validate(&valid_invoice).unwrap();
        assert!(
            !valid_errors.iter().any(|error| {
                error.contains("PEPPOL-EN16931-R044") || error.contains("PEPPOL-EN16931-R046")
            }),
            "correct price discount should satisfy R044/R046: {valid_errors:?}"
        );

        let charge_on_price = valid_invoice.replace(
            "<cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:ChargeIndicator>true</cbc:ChargeIndicator>",
        );
        assert!(
            validate(&charge_on_price)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R044"))
        );

        let wrong_net_price = valid_invoice.replace(
            "<cbc:BaseAmount currencyID=\"EUR\">110.00</cbc:BaseAmount>",
            "<cbc:BaseAmount currencyID=\"EUR\">120.00</cbc:BaseAmount>",
        );
        assert!(
            validate(&wrong_net_price)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R046"))
        );

        let credit_note_discount = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cbc:BaseAmount currencyID=\"EUR\">298.79</cbc:BaseAmount>",
            "</cac:AllowanceCharge>"
        );
        let valid_credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replacen(
            "</cac:Price>",
            &format!("{credit_note_discount}</cac:Price>"),
            1,
        );
        assert!(
            !validate(&valid_credit_note)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R044")
                    || error.contains("PEPPOL-EN16931-R046"))
        );
    }

    #[test]
    fn peppol_r007_rejects_unapproved_invoice_business_process() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0",
            "urn:example:unapproved-process",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R007")),
            "unknown Peppol process identifier must trigger R007: {errors:?}"
        );
    }

    #[test]
    fn peppol_r007_accepts_temporary_french_invoice_business_processes() {
        for profile_id in [
            "urn:peppol:france:billing:regulated",
            "urn:peppol:france:billing:non-regulated",
        ] {
            let xml = peppol_invoice_with_endpoint_ids(true, true)
                .replace("urn:fdc:peppol.eu:2017:poacc:billing:01:1.0", profile_id);
            let errors = validate(&xml).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains("PEPPOL-EN16931-R007")),
                "approved French process {profile_id} must satisfy R007: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_invoice_type_code_must_match_p0100() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
            "<cbc:InvoiceTypeCode>261</cbc:InvoiceTypeCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("P0100")));
    }

    #[test]
    fn peppol_invoice_type_code_380_is_allowed() {
        let xml = peppol_invoice_with_endpoint_ids(true, true);
        assert!(validate(&xml).unwrap().is_empty());
    }

    fn remove_first_element(xml: &str, element: &str) -> String {
        let opening = format!("<{element}");
        let start = xml.find(&opening).expect("element opening tag must exist");
        let opening_end = xml[start..]
            .find('>')
            .expect("element start tag must close")
            + start
            + 1;
        let closing = format!("</{element}>");
        let closing_start = xml[opening_end..]
            .find(&closing)
            .expect("element closing tag must exist")
            + opening_end;
        let end = closing_start + closing.len();
        format!("{}{}", &xml[..start], &xml[end..])
    }

    fn duplicate_first_element(xml: &str, element: &str) -> String {
        let opening = format!("<{element}");
        let start = xml.find(&opening).expect("element opening tag must exist");
        let opening_end = xml[start..]
            .find('>')
            .expect("element start tag must close")
            + start
            + 1;
        let closing = format!("</{element}>");
        let closing_start = xml[opening_end..]
            .find(&closing)
            .expect("element closing tag must exist")
            + opening_end;
        let end = closing_start + closing.len();
        let fragment = &xml[start..end];
        format!("{}{}{}", &xml[..end], fragment, &xml[end..])
    }

    fn remove_legal_monetary_total_element(xml: &str, element: &str) -> String {
        let total_start = xml
            .find("<cac:LegalMonetaryTotal>")
            .expect("LegalMonetaryTotal must exist");
        let total_end = xml[total_start..]
            .find("</cac:LegalMonetaryTotal>")
            .map(|offset| total_start + offset + "</cac:LegalMonetaryTotal>".len())
            .expect("LegalMonetaryTotal must close");
        let total = &xml[total_start..total_end];
        let opening = format!("<cbc:{element}");
        let start = total
            .find(&opening)
            .expect("target total element must exist");
        let opening_end = total[start..]
            .find('>')
            .map(|offset| start + offset + 1)
            .expect("target element opening tag must close");
        let closing = format!("</cbc:{element}>");
        let end = total[opening_end..]
            .find(&closing)
            .map(|offset| opening_end + offset + closing.len())
            .expect("target element must close");
        format!(
            "{}{}{}",
            &xml[..total_start],
            &total[..start],
            &total[end..]
        ) + &xml[total_end..]
    }

    fn duplicate_legal_monetary_total_element(xml: &str, element: &str) -> String {
        let total_start = xml
            .find("<cac:LegalMonetaryTotal>")
            .expect("LegalMonetaryTotal must exist");
        let total_end = xml[total_start..]
            .find("</cac:LegalMonetaryTotal>")
            .map(|offset| total_start + offset + "</cac:LegalMonetaryTotal>".len())
            .expect("LegalMonetaryTotal must close");
        let total = &xml[total_start..total_end];
        let opening = format!("<cbc:{element}");
        let start = total
            .find(&opening)
            .expect("target total element must exist");
        let opening_end = total[start..]
            .find('>')
            .map(|offset| start + offset + 1)
            .expect("target element opening tag must close");
        let closing = format!("</cbc:{element}>");
        let end = total[opening_end..]
            .find(&closing)
            .map(|offset| opening_end + offset + closing.len())
            .expect("target element must close");
        let duplicate = &total[start..end];
        format!(
            "{}{}{}{}",
            &xml[..total_start],
            &total[..end],
            duplicate,
            &total[end..]
        ) + &xml[total_end..]
    }

    fn peppol_invoice_with_endpoint_ids(seller: bool, buyer: bool) -> String {
        let xml = VALID
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace("<cac:Item>", "<cac:Item><cbc:Name>Test item</cbc:Name>");
        let seller_endpoint = if seller {
            "<cbc:EndpointID schemeID=\"EM\">seller@example.test</cbc:EndpointID>\n      "
        } else {
            ""
        };
        let buyer_endpoint = if buyer {
            "<cbc:EndpointID schemeID=\"EM\">buyer@example.test</cbc:EndpointID>\n      "
        } else {
            ""
        };
        xml.replace(
            "<cac:AccountingSupplierParty>\n    <cac:Party>\n",
            &format!("<cac:AccountingSupplierParty>\n    <cac:Party>\n      {seller_endpoint}"),
        )
        .replace(
            "<cac:AccountingCustomerParty>\n    <cac:Party>\n",
            &format!("<cac:AccountingCustomerParty>\n    <cac:Party>\n      {buyer_endpoint}"),
        )
        .replace(
            "</cac:PostalAddress>",
            "<cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country>\n      </cac:PostalAddress>",
        )
    }

    #[test]
    fn peppol_conditional_vat_ids_require_buyer_vat_for_intracommunity_supply() {
        let without_buyer_vat = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>K</cbc:ID>");
        let errors = validate(&without_buyer_vat).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-IC-02:")),
            "intra-community supply requires seller and buyer VAT IDs: {errors:?}"
        );

        let with_buyer_vat =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE")
                .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>K</cbc:ID>");
        let errors = validate(&with_buyer_vat).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("BR-IC-02:")),
            "seller and buyer VAT IDs satisfy the conditional rule: {errors:?}"
        );
    }

    #[test]
    fn peppol_reverse_charge_accepts_buyer_legal_registration_alternative() {
        let missing_buyer_identifier = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>AE</cbc:ID>");
        let errors = validate(&missing_buyer_identifier).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-AE-02:")),
            "reverse charge requires a buyer VAT or legal registration ID: {errors:?}"
        );

        let legal_registration = missing_buyer_identifier.replace(
            "<cac:PartyLegalEntity>\n        <cbc:RegistrationName>Kunde AG</cbc:RegistrationName>",
            "<cac:PartyLegalEntity>\n        <cbc:RegistrationName>Kunde AG</cbc:RegistrationName><cbc:CompanyID>HRB12345</cbc:CompanyID>",
        );
        let errors = validate(&legal_registration).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("BR-AE-02:")),
            "buyer legal registration ID is an allowed alternative for reverse charge: {errors:?}"
        );
    }

    #[test]
    fn peppol_export_requires_seller_vat_or_tax_representative_vat_id() {
        let missing_seller_vat = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>G</cbc:ID>")
            .replace(
                "<cac:PartyTaxScheme>\n        <cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>",
                "",
            );
        let errors = validate(&missing_seller_vat).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-G-02:")),
            "export requires seller or tax representative VAT ID: {errors:?}"
        );

        let representative = "<cac:TaxRepresentativeParty><cac:PartyName><cbc:Name>Representative</cbc:Name></cac:PartyName><cac:PostalAddress><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress><cac:PartyTaxScheme><cbc:CompanyID>FR932874294</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>";
        let with_representative = missing_seller_vat.replace(
            "<cac:PaymentMeans>",
            &format!("{representative}\n  <cac:PaymentMeans>"),
        );
        let errors = validate(&with_representative).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("BR-G-02:")),
            "tax representative VAT ID satisfies the export rule: {errors:?}"
        );
    }

    #[test]
    fn peppol_not_subject_to_vat_forbids_party_vat_identifiers() {
        let with_vat_ids =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE")
                .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>O</cbc:ID>");
        let errors = validate(&with_vat_ids).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-O-02:")),
            "VAT identifiers are prohibited for category O: {errors:?}"
        );

        let without_vat_ids = with_vat_ids
            .replace(
                "<cac:PartyTaxScheme>\n        <cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>",
                "",
            )
            .replace(
                "<cac:PartyTaxScheme><cbc:CompanyID>DE987654321</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
                "",
            );
        let errors = validate(&without_vat_ids).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("BR-O-02:")),
            "category O passes when seller, buyer and tax representative VAT IDs are absent: {errors:?}"
        );
        let representative = "<cac:TaxRepresentativeParty><cac:PartyName><cbc:Name>Representative</cbc:Name></cac:PartyName><cac:PostalAddress><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress><cac:PartyTaxScheme><cbc:CompanyID>FR932874294</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>";
        let with_representative = without_vat_ids.replace(
            "<cac:PaymentMeans>",
            &format!("{representative}\n  <cac:PaymentMeans>"),
        );
        let errors = validate(&with_representative).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-O-02:")),
            "tax representative VAT ID is also prohibited for category O: {errors:?}"
        );
    }

    #[test]
    fn peppol_conditional_vat_ids_cover_document_allowances_and_charges() {
        let allowance = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:TaxTotal>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">1.00</cbc:Amount><cac:TaxCategory><cbc:ID>K</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge>\n  <cac:TaxTotal>",
        );
        let errors = validate(&allowance).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-IC-03:")),
            "intra-community document allowance requires seller and buyer VAT IDs: {errors:?}"
        );

        let charge = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:TaxTotal>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">1.00</cbc:Amount><cac:TaxCategory><cbc:ID>K</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge>\n  <cac:TaxTotal>",
        );
        let errors = validate(&charge).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-IC-04:")),
            "intra-community document charge requires seller and buyer VAT IDs: {errors:?}"
        );
    }

    #[test]
    fn peppol_standard_category_accepts_non_vat_seller_tax_registration_id() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:PartyTaxScheme>\n        <cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>",
            "<cac:PartyTaxScheme>\n        <cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>LOCAL</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("BR-S-02:")),
            "a seller tax registration identifier is an allowed alternative to VAT ID: {errors:?}"
        );
    }

    #[test]
    fn peppol_conditional_vat_identifiers_also_apply_to_credit_notes() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>K</cbc:ID>");
        let errors = validate(&xml).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-IC-02:")),
            "CreditNote intra-community supply requires seller and buyer VAT IDs: {errors:?}"
        );
    }

    #[test]
    fn peppol_vat_identifiers_validate_iso_country_prefix_and_greek_el() {
        let invalid =
            peppol_invoice_with_countries("380", "ZZ123456789", "XX987654321", "DE", "DE");
        let errors = validate(&invalid).unwrap();
        assert_eq!(
            errors
                .iter()
                .filter(|error| error.starts_with("BR-CO-09:"))
                .count(),
            2,
            "invalid seller and buyer VAT prefixes must both be reported: {errors:?}"
        );

        let greek = peppol_invoice_with_countries("380", "EL123456789", "GR987654321", "DE", "DE");
        let errors = validate(&greek).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("BR-CO-09:")),
            "EL is the permitted Greek VAT prefix and GR is ISO alpha-2: {errors:?}"
        );
    }

    #[test]
    fn ubl_root_singleton_party_and_total_groups_reject_duplicates() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);

        let duplicate_supplier = invoice.replace(
            "</cac:AccountingSupplierParty>",
            "</cac:AccountingSupplierParty><cac:AccountingSupplierParty><cac:Party/></cac:AccountingSupplierParty>",
        );
        let errors = validate(&duplicate_supplier).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingSupplierParty")),
            "duplicate supplier party must be rejected: {errors:?}"
        );

        let duplicate_customer = invoice.replace(
            "</cac:AccountingCustomerParty>",
            "</cac:AccountingCustomerParty><cac:AccountingCustomerParty><cac:Party/></cac:AccountingCustomerParty>",
        );
        let errors = validate(&duplicate_customer).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingCustomerParty")),
            "duplicate customer party must be rejected: {errors:?}"
        );

        let duplicate_total = invoice.replace(
            "</cac:LegalMonetaryTotal>",
            "</cac:LegalMonetaryTotal><cac:LegalMonetaryTotal><cbc:PayableAmount currencyID=\"EUR\">0.00</cbc:PayableAmount></cac:LegalMonetaryTotal>",
        );
        let errors = validate(&duplicate_total).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("LegalMonetaryTotal")),
            "duplicate monetary total must be rejected: {errors:?}"
        );

        let representative = "<cac:TaxRepresentativeParty><cac:PartyName><cbc:Name>Representative</cbc:Name></cac:PartyName><cac:PostalAddress><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress><cac:PartyTaxScheme><cbc:CompanyID>FR932874294</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>";
        let duplicate_representative = invoice.replace(
            "<cac:PaymentMeans>",
            &format!("{representative}{representative}<cac:PaymentMeans>"),
        );
        let errors = validate(&duplicate_representative).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("TaxRepresentativeParty")),
            "duplicate tax representative must be rejected: {errors:?}"
        );

        let credit_note_with_duplicate_representative = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace(
                "<cac:PaymentMeans>",
                &format!("{representative}{representative}<cac:PaymentMeans>"),
            );
        assert!(
            credit_note_with_duplicate_representative
                .contains(&format!("{representative}{representative}")),
            "CreditNote fixture must contain both root tax representatives"
        );
        let errors = validate(&credit_note_with_duplicate_representative).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("TaxRepresentativeParty")),
            "CreditNote duplicate tax representative must be rejected: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</cac:LegalMonetaryTotal>",
            "</cac:LegalMonetaryTotal><cac:LegalMonetaryTotal><cbc:PayableAmount currencyID=\"EUR\">0.00</cbc:PayableAmount></cac:LegalMonetaryTotal>",
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("LegalMonetaryTotal")),
            "CreditNote duplicate monetary total must be rejected: {errors:?}"
        );
    }

    #[test]
    fn accounting_party_missing_context_does_not_trigger_party_scoped_endpoint_rules() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);
        let without_buyer_party = invoice.replacen(
            "</cac:Party></cac:AccountingCustomerParty>",
            "</cac:AccountingCustomerParty>",
            1,
        );
        let errors = validate(&without_buyer_party).unwrap();
        for rule in ["R010", "R219"] {
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "Invoice without Buyer Party must not trigger Party-scoped {rule}: {errors:?}"
            );
        }

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let without_seller_party = credit_note.replacen(
            "</cac:Party></cac:AccountingSupplierParty>",
            "</cac:AccountingSupplierParty>",
            1,
        );
        let errors = validate(&without_seller_party).unwrap();
        for rule in ["R020", "R160"] {
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "CreditNote without Seller Party must not trigger Party-scoped {rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn accounting_party_wrappers_require_exactly_one_direct_party() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);

        for (account_name, label, rule) in [
            ("AccountingSupplierParty", "продавца", "R220"),
            ("AccountingCustomerParty", "покупателя", "R210"),
        ] {
            let duplicate = invoice.replacen(
                &format!("</cac:{account_name}>"),
                &format!("<cac:Party/></cac:{account_name}>"),
                1,
            );
            let errors = validate(&duplicate).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{rule}")) && error.contains("found 2")
                }),
                "multiple direct Party elements for {label} must trigger {rule}: {errors:?}"
            );

            let account_start = invoice
                .find(&format!("<cac:{account_name}>"))
                .expect("fixture must contain accounting party wrapper");
            let party_start = invoice[account_start..]
                .find("<cac:Party>")
                .map(|offset| account_start + offset)
                .expect("accounting party wrapper must contain Party");
            let party_end = invoice[party_start..]
                .find("</cac:Party>")
                .map(|offset| party_start + offset + "</cac:Party>".len())
                .expect("Party must be closed");
            let mut missing = invoice.clone();
            missing.replace_range(party_start..party_end, "");
            let errors = validate(&missing).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{rule}")) && error.contains("found 0")
                }),
                "missing direct Party element for {label} must trigger {rule}: {errors:?}"
            );
        }

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</cac:AccountingCustomerParty>",
            "<cac:Party/></cac:AccountingCustomerParty>",
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PEPPOL-EN16931-R141") && error.contains("found 2")
            }),
            "CreditNote Buyer duplicate Party must trigger R141: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let account_start = credit_note
            .find("<cac:AccountingCustomerParty>")
            .expect("CreditNote Buyer wrapper must exist");
        let party_start = credit_note[account_start..]
            .find("<cac:Party>")
            .map(|offset| account_start + offset)
            .expect("CreditNote Buyer wrapper must contain Party");
        let party_end = credit_note[party_start..]
            .find("</cac:Party>")
            .map(|offset| party_start + offset + "</cac:Party>".len())
            .expect("CreditNote Buyer Party must be closed");
        let mut missing_buyer = credit_note.clone();
        missing_buyer.replace_range(party_start..party_end, "");
        let errors = validate(&missing_buyer).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PEPPOL-EN16931-R141") && error.contains("found 0")
            }),
            "CreditNote Buyer missing Party must trigger R141: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let duplicate_supplier = credit_note.replacen(
            "</cac:AccountingSupplierParty>",
            "<cac:Party/></cac:AccountingSupplierParty>",
            1,
        );
        let errors = validate(&duplicate_supplier).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PEPPOL-EN16931-R151") && error.contains("found 2")
            }),
            "CreditNote Seller duplicate Party must trigger R151: {errors:?}"
        );

        let account_start = credit_note
            .find("<cac:AccountingSupplierParty>")
            .expect("CreditNote Seller wrapper must exist");
        let party_start = credit_note[account_start..]
            .find("<cac:Party>")
            .map(|offset| account_start + offset)
            .expect("CreditNote Seller wrapper must contain Party");
        let party_end = credit_note[party_start..]
            .find("</cac:Party>")
            .map(|offset| party_start + offset + "</cac:Party>".len())
            .expect("CreditNote Seller Party must be closed");
        let mut missing_supplier = credit_note.clone();
        missing_supplier.replace_range(party_start..party_end, "");
        let errors = validate(&missing_supplier).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PEPPOL-EN16931-R151") && error.contains("found 0")
            }),
            "CreditNote Seller missing Party must trigger R151: {errors:?}"
        );
    }

    #[test]
    fn peppol_invoice_requires_company_id_and_tax_scheme_id_in_supplied_party_tax_schemes() {
        let xml = peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE")
            .replace("<cbc:CompanyID>DE123456789</cbc:CompanyID>", "")
            .replace(
                "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
                "<cac:TaxScheme/>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R224")),
            "seller CompanyID cardinality must be checked: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R223")),
            "seller TaxScheme/ID cardinality must be checked: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R213")),
            "buyer CompanyID cardinality must be checked: {errors:?}"
        );
    }

    #[test]
    fn peppol_party_legal_entity_and_registration_name_cardinality_are_enforced() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);

        for (account_name, party_label, legal_rule, name_rule) in [
            ("AccountingSupplierParty", "Seller", "R221", "R222"),
            ("AccountingCustomerParty", "Buyer", "R211", "R212"),
        ] {
            let account_start = invoice
                .find(&format!("<cac:{account_name}>"))
                .expect("fixture must contain accounting party");
            let account_end = invoice[account_start..]
                .find(&format!("</cac:{account_name}>"))
                .map(|offset| account_start + offset)
                .expect("accounting party must be closed");
            let entity_close = invoice[account_start..account_end]
                .find("</cac:PartyLegalEntity>")
                .map(|offset| account_start + offset + "</cac:PartyLegalEntity>".len())
                .expect("party must contain PartyLegalEntity");

            let mut duplicate_group = invoice.clone();
            duplicate_group.insert_str(
                entity_close,
                "<cac:PartyLegalEntity><cbc:RegistrationName>Duplicate</cbc:RegistrationName></cac:PartyLegalEntity>",
            );
            let errors = validate(&duplicate_group).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(legal_rule)
                    && error.contains("exactly one cac:PartyLegalEntity")
                    && error.contains("found 2")),
                "duplicate {party_label} PartyLegalEntity must be rejected: {errors:?}"
            );

            let name_start = invoice[account_start..account_end]
                .find("<cbc:RegistrationName>")
                .map(|offset| account_start + offset)
                .expect("PartyLegalEntity must contain RegistrationName");
            let name_end = invoice[name_start..account_end]
                .find("</cbc:RegistrationName>")
                .map(|offset| name_start + offset + "</cbc:RegistrationName>".len())
                .expect("RegistrationName must be closed");

            let mut duplicate_name = invoice.clone();
            let original_name = &invoice[name_start..name_end];
            duplicate_name.insert_str(name_end, original_name);
            let errors = validate(&duplicate_name).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(name_rule)
                    && error.contains("exactly one cbc:RegistrationName")
                    && error.contains("found 2")),
                "duplicate {party_label} RegistrationName must be rejected: {errors:?}"
            );

            let mut missing_name = invoice.clone();
            missing_name.replace_range(name_start..name_end, "");
            let errors = validate(&missing_name).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(name_rule)
                    && error.contains("exactly one cbc:RegistrationName")
                    && error.contains("found 0")),
                "missing {party_label} RegistrationName must be rejected: {errors:?}"
            );
        }

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        for (account_name, legal_rule, name_rule) in [
            ("AccountingSupplierParty", "R152", "R153"),
            ("AccountingCustomerParty", "R142", "R143"),
        ] {
            let account_start = credit_note
                .find(&format!("<cac:{account_name}>"))
                .expect("CreditNote fixture must contain accounting party");
            let account_end = credit_note[account_start..]
                .find(&format!("</cac:{account_name}>"))
                .map(|offset| account_start + offset)
                .expect("CreditNote accounting party must be closed");
            let entity_close = credit_note[account_start..account_end]
                .find("</cac:PartyLegalEntity>")
                .map(|offset| account_start + offset + "</cac:PartyLegalEntity>".len())
                .expect("CreditNote party must contain PartyLegalEntity");

            let mut duplicate_group = credit_note.clone();
            duplicate_group.insert_str(
                entity_close,
                "<cac:PartyLegalEntity><cbc:RegistrationName>Duplicate</cbc:RegistrationName></cac:PartyLegalEntity>",
            );
            let errors = validate(&duplicate_group).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(legal_rule)
                    && error.contains("exactly one cac:PartyLegalEntity")
                    && error.contains("found 2")),
                "CreditNote {account_name} PartyLegalEntity cardinality must be checked: {errors:?}"
            );

            let name_start = credit_note[account_start..account_end]
                .find("<cbc:RegistrationName>")
                .map(|offset| account_start + offset)
                .expect("CreditNote PartyLegalEntity must contain RegistrationName");
            let name_end = credit_note[name_start..account_end]
                .find("</cbc:RegistrationName>")
                .map(|offset| name_start + offset + "</cbc:RegistrationName>".len())
                .expect("CreditNote RegistrationName must be closed");
            let mut duplicate_name = credit_note.clone();
            let original_name = &credit_note[name_start..name_end];
            duplicate_name.insert_str(name_end, original_name);
            let errors = validate(&duplicate_name).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(name_rule)
                    && error.contains("exactly one cbc:RegistrationName")
                    && error.contains("found 2")),
                "CreditNote {account_name} RegistrationName cardinality must be checked: {errors:?}"
            );

            let mut missing_name = credit_note.clone();
            missing_name.replace_range(name_start..name_end, "");
            let errors = validate(&missing_name).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(name_rule)
                    && error.contains("exactly one cbc:RegistrationName")
                    && error.contains("found 0")),
                "CreditNote {account_name} missing RegistrationName must trigger {name_rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_nested_party_cardinality_checks_every_party_context() {
        let cases = [
            (
                as_peppol_credit_note(VALID_CREDIT_NOTE),
                "AccountingSupplierParty",
                "R152",
                "R153",
            ),
            (
                as_peppol_credit_note(VALID_CREDIT_NOTE),
                "AccountingCustomerParty",
                "R142",
                "R143",
            ),
            (
                peppol_invoice_with_endpoint_ids(true, true),
                "AccountingSupplierParty",
                "R221",
                "R222",
            ),
            (
                peppol_invoice_with_endpoint_ids(true, true),
                "AccountingCustomerParty",
                "R211",
                "R212",
            ),
        ];

        for (xml, account_name, legal_entity_rule, registration_name_rule) in cases {
            let duplicate_without_legal_entity = xml.replacen(
                &format!("</cac:{account_name}>"),
                &format!("<cac:Party/></cac:{account_name}>"),
                1,
            );
            let errors = validate(&duplicate_without_legal_entity).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(legal_entity_rule)
                    && error.contains("exactly one cac:PartyLegalEntity")
                    && error.contains("found 0")),
                "every {account_name}/Party context must be checked for {legal_entity_rule}: {errors:?}"
            );

            let duplicate_without_registration_name = xml.replacen(
                &format!("</cac:{account_name}>"),
                &format!("<cac:Party><cac:PartyLegalEntity/></cac:Party></cac:{account_name}>"),
                1,
            );
            let errors = validate(&duplicate_without_registration_name).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(registration_name_rule)
                        && error.contains("exactly one cbc:RegistrationName")
                        && error.contains("found 0")),
                "every {account_name}/PartyLegalEntity context must be checked for {registration_name_rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_party_legal_entity_cardinality_rejects_missing_group_for_all_party_contexts() {
        let remove_legal_entity = |xml: &str, account_name: &str| {
            let account_open = format!("<cac:{account_name}>");
            let account_start = xml
                .find(&account_open)
                .expect("accounting party must exist");
            let account_close = format!("</cac:{account_name}>");
            let account_end = account_start
                + xml[account_start..]
                    .find(&account_close)
                    .expect("accounting party must close")
                + account_close.len();
            let group_open = "<cac:PartyLegalEntity>";
            let group_start = account_start
                + xml[account_start..account_end]
                    .find(group_open)
                    .expect("PartyLegalEntity must exist");
            let group_end = group_start
                + xml[group_start..account_end]
                    .find("</cac:PartyLegalEntity>")
                    .expect("PartyLegalEntity must close")
                + "</cac:PartyLegalEntity>".len();
            let mut result = xml.to_owned();
            result.replace_range(group_start..group_end, "");
            result
        };

        for (xml, contexts) in [
            (
                peppol_invoice_with_endpoint_ids(true, true),
                [
                    ("AccountingSupplierParty", "R221"),
                    ("AccountingCustomerParty", "R211"),
                ],
            ),
            (
                as_peppol_credit_note(VALID_CREDIT_NOTE),
                [
                    ("AccountingSupplierParty", "R152"),
                    ("AccountingCustomerParty", "R142"),
                ],
            ),
        ] {
            for (account_name, rule) in contexts {
                let missing_group = remove_legal_entity(&xml, account_name);
                let errors = validate(&missing_group).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.contains(&format!("PEPPOL-EN16931-{rule}"))
                            && error.contains("exactly one cac:PartyLegalEntity")
                            && error.contains("found 0")
                    }),
                    "{account_name} without PartyLegalEntity must trigger {rule}: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn peppol_party_tax_scheme_required_children_are_checked_for_all_party_contexts() {
        // Invoice Buyer: CompanyID is required when PartyTaxScheme is supplied (R214).
        let invoice_buyer_missing_company_id =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE")
                .replace("<cbc:CompanyID>DE987654321</cbc:CompanyID>", "");
        let errors = validate(&invoice_buyer_missing_company_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R214")),
            "Invoice Buyer PartyTaxScheme without CompanyID must trigger R214: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let seller_group = "<cac:PartyTaxScheme>\n                <cbc:CompanyID>DE 123456789</cbc:CompanyID>\n                <cac:TaxScheme>\n                    <cbc:ID>VAT</cbc:ID>\n                </cac:TaxScheme>\n            </cac:PartyTaxScheme>";
        let seller_without_tax_scheme_id = seller_group.replace("<cbc:ID>VAT</cbc:ID>", "");
        let credit_note_seller_missing_tax_scheme_id =
            credit_note.replace(seller_group, &seller_without_tax_scheme_id);
        let errors = validate(&credit_note_seller_missing_tax_scheme_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R154")),
            "CreditNote Seller PartyTaxScheme without TaxScheme/ID must trigger R154: {errors:?}"
        );

        // CreditNote Buyer has no PartyTaxScheme in the base fixture; add one
        // and independently test its required CompanyID and TaxScheme/ID.
        let buyer_group = "<cac:PartyTaxScheme><cbc:CompanyID>DE987654321</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";
        let buyer_account_start = credit_note
            .find("<cac:AccountingCustomerParty>")
            .expect("CreditNote must contain AccountingCustomerParty");
        let buyer_account_end = credit_note[buyer_account_start..]
            .find("</cac:AccountingCustomerParty>")
            .map(|offset| buyer_account_start + offset)
            .expect("AccountingCustomerParty must be closed");
        let buyer_party_start = credit_note[buyer_account_start..buyer_account_end]
            .find("<cac:Party>")
            .map(|offset| buyer_account_start + offset)
            .expect("AccountingCustomerParty must contain Party");
        let buyer_party_end = credit_note[buyer_party_start..buyer_account_end]
            .find("</cac:Party>")
            .map(|offset| buyer_party_start + offset)
            .expect("Buyer Party must be closed");
        let buyer_legal_entity_start = credit_note[buyer_party_start..buyer_party_end]
            .find("<cac:PartyLegalEntity>")
            .map(|offset| buyer_party_start + offset)
            .expect("CreditNote Buyer must contain PartyLegalEntity");

        let mut credit_note_with_buyer_group = credit_note.clone();
        credit_note_with_buyer_group.insert_str(buyer_legal_entity_start, buyer_group);
        assert!(
            credit_note_with_buyer_group[buyer_party_start..buyer_party_end + buyer_group.len()]
                .contains(buyer_group),
            "CreditNote Buyer PartyTaxScheme fixture must be inserted"
        );
        assert_eq!(
            credit_note_with_buyer_group
                [buyer_account_start..buyer_account_end + buyer_group.len()]
                .matches("<cac:PartyTaxScheme>")
                .count(),
            1,
            "only CreditNote Buyer must receive the additional PartyTaxScheme"
        );

        let buyer_without_company_id =
            buyer_group.replace("<cbc:CompanyID>DE987654321</cbc:CompanyID>", "");
        let missing_buyer_company =
            credit_note_with_buyer_group.replace(buyer_group, &buyer_without_company_id);
        let errors = validate(&missing_buyer_company).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R145")),
            "CreditNote Buyer PartyTaxScheme without CompanyID must trigger R145: {errors:?}"
        );

        let buyer_without_tax_scheme_id = buyer_group.replace("<cbc:ID>VAT</cbc:ID>", "");
        let missing_buyer_tax_scheme_id =
            credit_note_with_buyer_group.replace(buyer_group, &buyer_without_tax_scheme_id);
        let errors = validate(&missing_buyer_tax_scheme_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R144")),
            "CreditNote Buyer PartyTaxScheme without TaxScheme/ID must trigger R144: {errors:?}"
        );
    }

    #[test]
    fn peppol_party_name_cardinality_is_checked_for_seller_and_buyer() {
        for (xml, document_kind) in [
            (peppol_invoice_with_endpoint_ids(true, true), "Invoice"),
            (as_peppol_credit_note(VALID_CREDIT_NOTE), "CreditNote"),
        ] {
            for (account_name, party_label) in [
                ("AccountingSupplierParty", "Seller"),
                ("AccountingCustomerParty", "Buyer"),
            ] {
                let account_start = xml
                    .find(&format!("<cac:{account_name}>"))
                    .expect("fixture must contain accounting party");
                let party_start = xml[account_start..]
                    .find("<cac:Party>")
                    .map(|offset| account_start + offset)
                    .expect("accounting party must contain Party");
                let party_end = xml[party_start..]
                    .find("</cac:Party>")
                    .map(|offset| party_start + offset)
                    .expect("Party must be closed")
                    + "</cac:Party>".len();

                // Normalize the fixture to zero direct PartyName groups.
                let mut base_xml = xml.clone();
                loop {
                    let start = base_xml[party_start..party_end]
                        .find("<cac:PartyName>")
                        .map(|offset| party_start + offset);
                    let Some(start) = start else {
                        break;
                    };
                    let end = base_xml[start..party_end]
                        .find("</cac:PartyName>")
                        .map(|offset| start + offset + "</cac:PartyName>".len())
                        .expect("PartyName must be closed");
                    base_xml.replace_range(start..end, "");
                }

                let insert_party_name = |source: &str, group: &str| {
                    let party_end = source[party_start..]
                        .find("</cac:Party>")
                        .map(|offset| party_start + offset)
                        .expect("Party must be closed");
                    let insertion = source[party_start..party_end]
                        .find("<cac:PostalAddress>")
                        .map(|offset| party_start + offset)
                        .expect("Party must contain PostalAddress");
                    let mut result = source.to_owned();
                    result.insert_str(insertion, group);
                    result
                };

                // PartyName is optional (0..1).
                let errors = validate(&base_xml).unwrap();
                assert!(
                    !errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyName"))
                    }),
                    "{document_kind} {party_label} may omit PartyName: {errors:?}"
                );

                // One group with one direct CBC Name is valid.
                let one_name = insert_party_name(
                    &base_xml,
                    "<cac:PartyName><cbc:Name>Trading name</cbc:Name></cac:PartyName>",
                );
                let errors = validate(&one_name).unwrap();
                assert!(
                    !errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyName"))
                    }),
                    "{document_kind} {party_label} may have one valid PartyName: {errors:?}"
                );

                // A second direct PartyName group violates the 0..1 limit.
                let duplicate_groups = insert_party_name(
                    &one_name,
                    "<cac:PartyName><cbc:Name>Second trading name</cbc:Name></cac:PartyName>",
                );
                let errors = validate(&duplicate_groups).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyName"))
                            && error.contains("не более одной группы")
                            && error.contains("найдено 2")
                    }),
                    "{document_kind} {party_label} duplicate PartyName must be rejected: {errors:?}"
                );

                // A supplied PartyName must contain exactly one direct CBC Name.
                let missing_name = insert_party_name(&base_xml, "<cac:PartyName/>");
                let errors = validate(&missing_name).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyName #1"))
                            && error.contains("ровно один cbc:Name")
                            && error.contains("найдено 0")
                    }),
                    "{document_kind} {party_label} PartyName without Name must be rejected: {errors:?}"
                );

                let duplicate_names = insert_party_name(
                    &base_xml,
                    "<cac:PartyName><cbc:Name>One</cbc:Name><cbc:Name>Two</cbc:Name></cac:PartyName>",
                );
                let errors = validate(&duplicate_names).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyName #1"))
                            && error.contains("ровно один cbc:Name")
                            && error.contains("найдено 2")
                    }),
                    "{document_kind} {party_label} duplicate Name must be rejected: {errors:?}"
                );

                // Foreign-namespace and nested Name elements are not direct CBC children.
                let extension_name = insert_party_name(
                    &base_xml,
                    "<cac:PartyName><ext:Name xmlns:ext=\"urn:example:extension\">Extension</ext:Name><ext:Wrapper xmlns:ext=\"urn:example:extension\"><cbc:Name>Nested</cbc:Name></ext:Wrapper></cac:PartyName>",
                );
                let errors = validate(&extension_name).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyName #1"))
                            && error.contains("найдено 0")
                    }),
                    "{document_kind} {party_label} extension/nested Name must not satisfy direct Name cardinality: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn peppol_party_contact_cardinality_is_checked_for_seller_and_buyer() {
        for (xml, document_kind) in [
            (peppol_invoice_with_endpoint_ids(true, true), "Invoice"),
            (as_peppol_credit_note(VALID_CREDIT_NOTE), "CreditNote"),
        ] {
            for (account_name, party_label) in [
                ("AccountingSupplierParty", "Seller"),
                ("AccountingCustomerParty", "Buyer"),
            ] {
                let account_start = xml
                    .find(&format!("<cac:{account_name}>"))
                    .expect("fixture must contain accounting party");
                let party_start = xml[account_start..]
                    .find("<cac:Party>")
                    .map(|offset| account_start + offset)
                    .expect("accounting party must contain Party");
                let party_end = xml[party_start..]
                    .find("</cac:Party>")
                    .map(|offset| party_start + offset)
                    .expect("Party must be closed")
                    + "</cac:Party>".len();

                // Normalize the fixture to zero direct Contact groups.
                let mut base_xml = xml.clone();
                loop {
                    let party_end = base_xml[party_start..]
                        .find("</cac:Party>")
                        .map(|offset| party_start + offset)
                        .expect("Party must be closed");
                    let contact_start = base_xml[party_start..party_end]
                        .find("<cac:Contact>")
                        .map(|offset| party_start + offset);
                    let Some(contact_start) = contact_start else {
                        break;
                    };
                    let contact_end = base_xml[contact_start..party_end]
                        .find("</cac:Contact>")
                        .map(|offset| contact_start + offset + "</cac:Contact>".len())
                        .expect("Contact must be closed");
                    base_xml.replace_range(contact_start..contact_end, "");
                }

                let insert_contact = |source: &str, group: &str| {
                    let current_party_end = source[party_start..]
                        .find("</cac:Party>")
                        .map(|offset| party_start + offset)
                        .expect("Party must be closed");
                    let insertion = source[party_start..current_party_end]
                        .find("<cac:PostalAddress>")
                        .map(|offset| party_start + offset)
                        .expect("Party must contain PostalAddress");
                    let mut result = source.to_owned();
                    result.insert_str(insertion, group);
                    result
                };

                // Contact and all its business terms are optional (0..1).
                let errors = validate(&base_xml).unwrap();
                assert!(
                    !errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:Contact"))
                    }),
                    "{document_kind} {party_label} may omit Contact: {errors:?}"
                );

                // One Contact with any subset of the optional children is valid.
                let one_contact = insert_contact(
                    &base_xml,
                    "<cac:Contact><cbc:Name>Contact person</cbc:Name><cbc:Telephone>12345</cbc:Telephone><cbc:ElectronicMail>contact@example.test</cbc:ElectronicMail></cac:Contact>",
                );
                let errors = validate(&one_contact).unwrap();
                assert!(
                    !errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:Contact"))
                    }),
                    "{document_kind} {party_label} one valid Contact must pass: {errors:?}"
                );

                let duplicate_contact = insert_contact(
                    &one_contact,
                    "<cac:Contact><cbc:Name>Second contact</cbc:Name></cac:Contact>",
                );
                let errors = validate(&duplicate_contact).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:Contact"))
                            && error.contains("не более одной группы")
                            && error.contains("найдено 2")
                    }),
                    "{document_kind} {party_label} duplicate Contact must be rejected: {errors:?}"
                );

                for element in ["Name", "Telephone", "ElectronicMail"] {
                    let duplicate_child = insert_contact(
                        &base_xml,
                        &format!(
                            "<cac:Contact><cbc:{element}>one</cbc:{element}><cbc:{element}>two</cbc:{element}></cac:Contact>"
                        ),
                    );
                    let errors = validate(&duplicate_child).unwrap();
                    assert!(
                        errors.iter().any(|error| {
                            error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                                && error.contains(&format!("{party_label}/cac:Contact #1"))
                                && error.contains(&format!("cbc:{element}"))
                                && error.contains("не более одного")
                                && error.contains("найдено 2")
                        }),
                        "{document_kind} {party_label} duplicate Contact/{element} must be rejected: {errors:?}"
                    );
                }

                // Foreign-namespace and nested elements do not count as direct CBC children.
                let extension_children = insert_contact(
                    &base_xml,
                    "<cac:Contact><ext:Name xmlns:ext=\"urn:example:extension\">Foreign</ext:Name><ext:Wrapper xmlns:ext=\"urn:example:extension\"><cbc:Telephone>Nested</cbc:Telephone></ext:Wrapper></cac:Contact>",
                );
                let errors = validate(&extension_children).unwrap();
                assert!(
                    !errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:Contact"))
                    }),
                    "{document_kind} {party_label} foreign/nested Contact children must not create cardinality errors: {errors:?}"
                );

                // Only direct CBC children count toward the 0..1 limit.
                let direct_and_nested = insert_contact(
                    &base_xml,
                    "<cac:Contact><cbc:Name>one</cbc:Name><ext:Wrapper xmlns:ext=\"urn:example:extension\"><cbc:Name>Nested</cbc:Name></ext:Wrapper></cac:Contact>",
                );
                let direct_and_nested = insert_contact(
                    &direct_and_nested,
                    "<cac:Contact><cbc:Name>two</cbc:Name></cac:Contact>",
                );
                let errors = validate(&direct_and_nested).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:Contact"))
                            && error.contains("не более одной группы")
                            && error.contains("найдено 2")
                    }),
                    "{document_kind} {party_label} duplicate direct Contact groups must be rejected regardless of nested children: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn peppol_party_legal_entity_company_id_is_optional_but_not_repeatable() {
        for (xml, document_kind) in [
            (peppol_invoice_with_endpoint_ids(true, true), "Invoice"),
            (as_peppol_credit_note(VALID_CREDIT_NOTE), "CreditNote"),
        ] {
            for (account_name, party_label) in [
                ("AccountingSupplierParty", "Seller"),
                ("AccountingCustomerParty", "Buyer"),
            ] {
                let account_start = xml
                    .find(&format!("<cac:{account_name}>"))
                    .expect("fixture must contain accounting party");
                let entity_start = xml[account_start..]
                    .find("<cac:PartyLegalEntity>")
                    .map(|offset| account_start + offset)
                    .expect("party must contain PartyLegalEntity");

                // Normalize the fixture so the test starts with zero direct CompanyID
                // elements, regardless of identifiers already present in the sample.
                let mut base_xml = xml.clone();
                loop {
                    let entity_end = base_xml[entity_start..]
                        .find("</cac:PartyLegalEntity>")
                        .map(|offset| entity_start + offset)
                        .expect("PartyLegalEntity must be closed");
                    let company_id_start = base_xml[entity_start..entity_end]
                        .find("<cbc:CompanyID")
                        .map(|offset| entity_start + offset);
                    let Some(company_id_start) = company_id_start else {
                        break;
                    };
                    let opening_end = base_xml[company_id_start..]
                        .find('>')
                        .map(|offset| company_id_start + offset + 1)
                        .expect("CompanyID opening tag must be closed");
                    let company_id_end = base_xml[opening_end..entity_end]
                        .find("</cbc:CompanyID>")
                        .map(|offset| opening_end + offset + "</cbc:CompanyID>".len())
                        .expect("CompanyID element must be closed");
                    base_xml.replace_range(company_id_start..company_id_end, "");
                }

                // Zero CompanyID is valid: the element is optional.
                let errors = validate(&base_xml).unwrap();
                assert!(
                    !errors
                        .iter()
                        .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains("PartyLegalEntity")
                            && error.contains("CompanyID")),
                    "{document_kind} {party_label} may omit CompanyID: {errors:?}"
                );

                let entity_end = base_xml[entity_start..]
                    .find("</cac:PartyLegalEntity>")
                    .map(|offset| entity_start + offset)
                    .expect("PartyLegalEntity must be closed");

                // One direct CBC CompanyID is valid.
                let mut one_company_id = base_xml.clone();
                one_company_id.insert_str(
                    entity_end,
                    "<cbc:CompanyID schemeID=\"0002\">123456</cbc:CompanyID>",
                );
                let errors = validate(&one_company_id).unwrap();
                assert!(
                    !errors
                        .iter()
                        .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains("PartyLegalEntity")
                            && error.contains("CompanyID")),
                    "{document_kind} {party_label} may have one CompanyID: {errors:?}"
                );

                // Two direct CBC CompanyID children violate the 0..1 limit.
                let mut duplicate_company_id = one_company_id.clone();
                let insertion = duplicate_company_id[entity_start..]
                    .find("</cac:PartyLegalEntity>")
                    .map(|offset| entity_start + offset)
                    .expect("PartyLegalEntity must be closed");
                duplicate_company_id.insert_str(
                    insertion,
                    "<cbc:CompanyID schemeID=\"0002\">654321</cbc:CompanyID>",
                );
                let errors = validate(&duplicate_company_id).unwrap();
                assert!(
                    errors
                        .iter()
                        .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyLegalEntity"))
                            && error.contains("at most one cbc:CompanyID")
                            && error.contains("found 2")),
                    "{document_kind} {party_label} duplicate CompanyID must be rejected: {errors:?}"
                );

                // Same local name in another namespace, and a nested CBC
                // descendant, are not direct cbc:CompanyID children.
                let mut extension_company_ids = base_xml.clone();
                extension_company_ids.insert_str(
                    entity_end,
                    "<ext:CompanyID xmlns:ext=\"urn:example:extension\">EXT</ext:CompanyID><ext:Wrapper xmlns:ext=\"urn:example:extension\"><cbc:CompanyID>NESTED</cbc:CompanyID></ext:Wrapper>",
                );
                let errors = validate(&extension_company_ids).unwrap();
                assert!(
                    !errors
                        .iter()
                        .any(|error| error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains("PartyLegalEntity")
                            && error.contains("CompanyID")),
                    "{document_kind} {party_label} extension/nested CompanyID must be ignored: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn peppol_duplicate_party_legal_entities_each_enforce_company_id_cardinality() {
        for (xml, document_kind, seller_rule, buyer_rule) in [
            (
                peppol_invoice_with_endpoint_ids(true, true),
                "Invoice",
                "R221",
                "R211",
            ),
            (
                as_peppol_credit_note(VALID_CREDIT_NOTE),
                "CreditNote",
                "R152",
                "R142",
            ),
        ] {
            for (account_name, party_label, legal_entity_rule) in [
                ("AccountingSupplierParty", "Seller", seller_rule),
                ("AccountingCustomerParty", "Buyer", buyer_rule),
            ] {
                let account_start = xml
                    .find(&format!("<cac:{account_name}>"))
                    .expect("fixture must contain accounting party");
                let account_end = xml[account_start..]
                    .find(&format!("</cac:{account_name}>"))
                    .map(|offset| account_start + offset)
                    .expect("accounting party must be closed");
                let party_close = xml[account_start..account_end]
                    .find("</cac:Party>")
                    .map(|offset| account_start + offset)
                    .expect("accounting party must contain Party");

                let duplicate_legal_entity = concat!(
                    "<cac:PartyLegalEntity>",
                    "<cbc:RegistrationName>Second legal entity</cbc:RegistrationName>",
                    "<cbc:CompanyID schemeID=\"0002\">123456</cbc:CompanyID>",
                    "<cbc:CompanyID schemeID=\"0002\">654321</cbc:CompanyID>",
                    "</cac:PartyLegalEntity>"
                );
                let mut duplicate_groups = xml.clone();
                duplicate_groups.insert_str(party_close, duplicate_legal_entity);

                let errors = validate(&duplicate_groups).unwrap();
                assert!(
                    errors.iter().any(|error| {
                        error.contains(&format!("PEPPOL-EN16931-{legal_entity_rule}"))
                            && error.contains("exactly one cac:PartyLegalEntity")
                            && error.contains("found 2")
                    }),
                    "{document_kind} {party_label} duplicate PartyLegalEntity must be rejected: {errors:?}"
                );
                assert!(
                    errors.iter().any(|error| {
                        error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                            && error.contains(&format!("{party_label}/cac:PartyLegalEntity #2"))
                            && error.contains("at most one cbc:CompanyID")
                            && error.contains("found 2")
                    }),
                    "{document_kind} {party_label} second PartyLegalEntity CompanyID cardinality must be checked: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn peppol_party_identification_cardinality_respects_party_context() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);
        let add_seller_identification = |xml: String, scheme: &str| {
            let identification = format!(
                "<cac:PartyIdentification><cbc:ID schemeID=\"{scheme}\">SELLER-ID</cbc:ID></cac:PartyIdentification>"
            );
            xml.replacen(
                "<cac:PostalAddress>",
                &format!("{identification}<cac:PostalAddress>"),
                1,
            )
        };
        let add_buyer_identification = |xml: String, scheme: &str| {
            let identification = format!(
                "<cac:PartyIdentification><cbc:ID schemeID=\"{scheme}\">BUYER-ID</cbc:ID></cac:PartyIdentification>"
            );
            let customer_start = xml
                .find("<cac:AccountingCustomerParty>")
                .expect("fixture must contain AccountingCustomerParty");
            let insertion = xml[customer_start..]
                .find("<cac:PostalAddress>")
                .map(|offset| customer_start + offset)
                .expect("buyer PostalAddress must exist");
            let mut result = xml;
            result.insert_str(insertion, &identification);
            result
        };

        // Seller PartyIdentification is repeatable (0..n).
        let seller_two =
            add_seller_identification(add_seller_identification(invoice.clone(), "0088"), "SEPA");
        let errors = validate(&seller_two).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingSupplierParty")
                    && error.contains("PartyIdentification")
            }),
            "multiple Seller PartyIdentification groups are permitted: {errors:?}"
        );

        // Buyer PartyIdentification is limited to zero or one group.
        let buyer_two =
            add_buyer_identification(add_buyer_identification(invoice.clone(), "0088"), "9906");
        let errors = validate(&buyer_two).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingCustomerParty")
                    && error.contains("PartyIdentification")
                    && error.contains("не более 1")
            }),
            "multiple Buyer PartyIdentification groups must be rejected: {errors:?}"
        );

        // Payee PartyIdentification is also limited to zero or one group.
        let payee = "<cac:PayeeParty><cac:PartyIdentification><cbc:ID schemeID=\"SEPA\">DE98ZZZ09999999999</cbc:ID></cac:PartyIdentification><cac:PartyIdentification><cbc:ID schemeID=\"0088\">4006381333932</cbc:ID></cac:PartyIdentification><cac:PartyName><cbc:Name>Payee</cbc:Name></cac:PartyName></cac:PayeeParty>";
        let payee_two = invoice.replacen(
            "<cac:PaymentMeans>",
            &format!("{payee}<cac:PaymentMeans>"),
            1,
        );
        let errors = validate(&payee_two).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("PayeeParty")
                    && error.contains("PartyIdentification")
                    && error.contains("не более 1")
            }),
            "multiple Payee PartyIdentification groups must be rejected: {errors:?}"
        );

        // Every PartyIdentification group must contain exactly one cbc:ID.
        let missing_id = invoice.replacen(
            "<cac:PostalAddress>",
            "<cac:PartyIdentification/><cac:PostalAddress>",
            1,
        );
        let errors = validate(&missing_id).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("PartyIdentification #1")
                    && error.contains("ровно один cbc:ID")
            }),
            "PartyIdentification without ID must be rejected: {errors:?}"
        );

        let duplicate_id = invoice.replacen(
            "<cac:PostalAddress>",
            "<cac:PartyIdentification><cbc:ID>one</cbc:ID><cbc:ID>two</cbc:ID></cac:PartyIdentification><cac:PostalAddress>",
            1,
        );
        let errors = validate(&duplicate_id).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("PartyIdentification #1")
                    && error.contains("найдено 2")
            }),
            "PartyIdentification with multiple IDs must be rejected: {errors:?}"
        );
    }

    #[test]
    fn peppol_party_tax_scheme_roles_are_validated_for_seller_and_buyer() {
        let invoice =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE");
        let extra_vat = "<cac:PartyTaxScheme><cbc:CompanyID>FR123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";
        let extra_tax = "<cac:PartyTaxScheme><cbc:CompanyID>DE123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";

        // A single Seller tax registration identifier is permitted without a VAT group.
        let seller_tax_only = invoice.replacen("<cbc:ID>VAT</cbc:ID>", "<cbc:ID>TAX</cbc:ID>", 1);
        let errors = validate(&seller_tax_only).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "a single non-VAT Seller tax registration group is permitted: {errors:?}"
        );

        // If both Seller groups are present, one must be VAT and one non-VAT.
        let seller_vat_and_tax = invoice.replacen(
            "</cac:PartyTaxScheme>",
            &format!("</cac:PartyTaxScheme>{extra_tax}"),
            1,
        );
        let errors = validate(&seller_vat_and_tax).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "Seller may provide one VAT and one tax registration group: {errors:?}"
        );

        let seller_two_vat = invoice.replacen(
            "</cac:PartyTaxScheme>",
            &format!("</cac:PartyTaxScheme>{extra_vat}"),
            1,
        );
        let errors = validate(&seller_two_vat).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "two Seller VAT groups must be rejected: {errors:?}"
        );

        let seller_two_tax = invoice
            .replacen("<cbc:ID>VAT</cbc:ID>", "<cbc:ID>TAX</cbc:ID>", 1)
            .replacen(
                "</cac:PartyTaxScheme>",
                &format!("</cac:PartyTaxScheme>{extra_tax}"),
                1,
            );
        let errors = validate(&seller_two_tax).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "two Seller tax registration groups must be rejected: {errors:?}"
        );

        // Buyer PartyTaxScheme is specifically the VAT identifier group.
        let (before_buyer, buyer_xml) = invoice
            .split_once("<cac:AccountingCustomerParty>")
            .expect("buyer wrapper must exist");
        let buyer_wrong_scheme = format!(
            "{before_buyer}<cac:AccountingCustomerParty>{}",
            buyer_xml.replacen("<cbc:ID>VAT</cbc:ID>", "<cbc:ID>TAX</cbc:ID>", 1)
        );
        let errors = validate(&buyer_wrong_scheme).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "Buyer non-VAT tax scheme must be rejected: {errors:?}"
        );
    }

    #[test]
    fn peppol_party_tax_scheme_rejects_empty_scheme_ids_for_seller_and_buyer() {
        let invoice =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE");

        // An existing but empty Buyer TaxScheme/ID must not bypass the
        // requirement that the Buyer PartyTaxScheme identifies VAT.
        let (before_buyer, buyer_xml) = invoice
            .split_once("<cac:AccountingCustomerParty>")
            .expect("Invoice buyer wrapper must exist");
        let invoice_empty_buyer_id = format!(
            "{before_buyer}<cac:AccountingCustomerParty>{}",
            buyer_xml.replacen("<cbc:ID>VAT</cbc:ID>", "<cbc:ID/>", 1)
        );
        let errors = validate(&invoice_empty_buyer_id).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")
                    && error.contains("TaxScheme/ID должен быть VAT")
            }),
            "Invoice Buyer with an empty TaxScheme/ID must be rejected: {errors:?}"
        );

        // CreditNote's Buyer may have no PartyTaxScheme in the fixture, so
        // add one explicitly and then make its TaxScheme/ID empty.
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let buyer_group = "<cac:PartyTaxScheme><cbc:CompanyID>FR123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID/></cac:TaxScheme></cac:PartyTaxScheme>";
        let (before_buyer, buyer_xml) = credit_note
            .split_once("<cac:AccountingCustomerParty>")
            .expect("CreditNote buyer wrapper must exist");
        let credit_note_empty_buyer_id = format!(
            "{before_buyer}<cac:AccountingCustomerParty>{}",
            buyer_xml.replacen(
                "<cac:PartyLegalEntity>",
                &format!("{buyer_group}<cac:PartyLegalEntity>"),
                1,
            )
        );
        let errors = validate(&credit_note_empty_buyer_id).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")
                    && error.contains("TaxScheme/ID должен быть VAT")
            }),
            "CreditNote Buyer with an empty TaxScheme/ID must be rejected: {errors:?}"
        );

        // Seller's second group must be a real non-VAT registration group;
        // an empty ID cannot silently satisfy the VAT + non-VAT combination.
        let seller_empty_non_vat = invoice.replacen(
            "</cac:PartyTaxScheme>",
            "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>DE123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID/></cac:TaxScheme></cac:PartyTaxScheme>",
            1,
        );
        let errors = validate(&seller_empty_non_vat).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")
                    && error.contains("ровно один VAT identifier")
            }),
            "Seller's empty second TaxScheme/ID must not count as a non-VAT registration: {errors:?}"
        );
    }

    #[test]
    fn peppol_credit_note_party_tax_scheme_roles_are_validated_for_seller_and_buyer() {
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let extra_vat = "<cac:PartyTaxScheme><cbc:CompanyID>FR123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";
        let extra_tax = "<cac:PartyTaxScheme><cbc:CompanyID>DE123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";

        let seller_vat_and_tax = credit_note.replacen(
            "</cac:PartyTaxScheme>",
            &format!("</cac:PartyTaxScheme>{extra_tax}"),
            1,
        );
        let errors = validate(&seller_vat_and_tax).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "CreditNote Seller may provide one VAT and one tax registration group: {errors:?}"
        );

        let seller_two_vat = credit_note.replacen(
            "</cac:PartyTaxScheme>",
            &format!("</cac:PartyTaxScheme>{extra_vat}"),
            1,
        );
        let errors = validate(&seller_two_vat).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "two CreditNote Seller VAT groups must be rejected: {errors:?}"
        );

        let seller_two_tax = credit_note
            .replacen("<cbc:ID>VAT</cbc:ID>", "<cbc:ID>TAX</cbc:ID>", 1)
            .replacen(
                "</cac:PartyTaxScheme>",
                &format!("</cac:PartyTaxScheme>{extra_tax}"),
                1,
            );
        let errors = validate(&seller_two_tax).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "two CreditNote Seller tax registration groups must be rejected: {errors:?}"
        );

        let (before_buyer, buyer_xml) = credit_note
            .split_once("<cac:AccountingCustomerParty>")
            .expect("CreditNote buyer wrapper must exist");
        let buyer_with_non_vat_scheme = format!(
            "{before_buyer}<cac:AccountingCustomerParty>{}",
            buyer_xml.replacen(
                "<cac:PartyLegalEntity>",
                &format!("{extra_tax}<cac:PartyLegalEntity>"),
                1,
            )
        );
        let errors = validate(&buyer_with_non_vat_scheme).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")),
            "CreditNote Buyer non-VAT tax scheme must be rejected: {errors:?}"
        );
    }

    #[test]
    fn peppol_party_tax_scheme_group_cardinality_respects_seller_and_buyer_limits() {
        let extra_tax_scheme = "<cac:PartyTaxScheme><cbc:CompanyID>DE123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";
        let invoice =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE");

        // Seller allows two PartyTaxScheme groups (VAT + tax registration).
        let seller_two = invoice.replacen(
            "</cac:PartyTaxScheme>",
            &format!("</cac:PartyTaxScheme>{extra_tax_scheme}"),
            1,
        );
        let errors = validate(&seller_two).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingSupplierParty")
                    && error.contains("PartyTaxScheme")
            }),
            "two seller PartyTaxScheme groups are permitted: {errors:?}"
        );

        let seller_three = invoice.replacen(
            "</cac:PartyTaxScheme>",
            &format!("</cac:PartyTaxScheme>{extra_tax_scheme}{extra_tax_scheme}"),
            1,
        );
        let errors = validate(&seller_three).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingSupplierParty")
                    && error.contains("PartyTaxScheme")
                    && error.contains("не более 2")
            }),
            "more than two seller PartyTaxScheme groups must be rejected: {errors:?}"
        );

        // Buyer permits only one PartyTaxScheme group.
        let buyer_two = invoice.replacen(
            "<cac:PartyLegalEntity>\n        <cbc:RegistrationName>Kunde AG",
            &format!(
                "{extra_tax_scheme}\n      <cac:PartyLegalEntity>\n        <cbc:RegistrationName>Kunde AG"
            ),
            1,
        );
        let errors = validate(&buyer_two).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingCustomerParty")
                    && error.contains("PartyTaxScheme")
                    && error.contains("не более 1")
            }),
            "more than one buyer PartyTaxScheme group must be rejected: {errors:?}"
        );

        // The same seller limit applies to CreditNote.
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let credit_note_three = credit_note.replacen(
            "</cac:PartyTaxScheme>",
            &format!("</cac:PartyTaxScheme>{extra_tax_scheme}{extra_tax_scheme}"),
            1,
        );
        let errors = validate(&credit_note_three).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingSupplierParty")
                    && error.contains("PartyTaxScheme")
                    && error.contains("не более 2")
            }),
            "CreditNote must enforce the seller PartyTaxScheme limit: {errors:?}"
        );

        // Buyer permits only one PartyTaxScheme group in CreditNote as well.
        let (before_buyer, buyer_xml) = credit_note
            .split_once("<cac:AccountingCustomerParty>")
            .expect("CreditNote buyer wrapper must exist");
        let buyer_tax_scheme = "<cac:PartyTaxScheme><cbc:CompanyID>FR123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";
        let buyer_with_two = format!(
            "{before_buyer}<cac:AccountingCustomerParty>{}",
            buyer_xml.replacen(
                "<cac:PartyLegalEntity>",
                &format!("{buyer_tax_scheme}{buyer_tax_scheme}<cac:PartyLegalEntity>"),
                1,
            )
        );
        let errors = validate(&buyer_with_two).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                    && error.contains("AccountingCustomerParty")
                    && error.contains("PartyTaxScheme")
                    && error.contains("не более 1")
            }),
            "CreditNote Buyer must reject more than one PartyTaxScheme group: {errors:?}"
        );
    }

    #[test]
    fn peppol_seller_party_tax_scheme_groups_validate_each_group_and_scheme() {
        let invoice =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE");
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);

        for (document_kind, xml, company_rule, scheme_rule) in [
            ("Invoice", invoice, "R224", "R223"),
            ("CreditNote", credit_note, "R155", "R154"),
        ] {
            let seller_two_vat_groups = xml.replacen(
                "</cac:PartyTaxScheme>",
                "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>DE111111111</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
                1,
            );
            let errors = validate(&seller_two_vat_groups).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")
                        && error.contains("две группы Seller PartyTaxScheme")
                }),
                "{document_kind}: two Seller VAT groups must be rejected: {errors:?}"
            );

            let seller_two_non_vat_groups = xml
                .replacen("<cbc:ID>VAT</cbc:ID>", "<cbc:ID>TAX</cbc:ID>", 1)
                .replacen(
                    "</cac:PartyTaxScheme>",
                    "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>DE111111111</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
                    1,
                );
            let errors = validate(&seller_two_non_vat_groups).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.starts_with("PEPPOL-STRUCTURE-SEMANTICS:")
                        && error.contains("две группы Seller PartyTaxScheme")
                }),
                "{document_kind}: two Seller non-VAT groups must be rejected: {errors:?}"
            );

            let seller_second_group_missing_company_id = xml.replacen(
                "</cac:PartyTaxScheme>",
                "</cac:PartyTaxScheme><cac:PartyTaxScheme><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
                1,
            );
            let errors = validate(&seller_second_group_missing_company_id).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{company_rule}"))
                        && error.contains("PartyTaxScheme #2")
                        && error.contains("найдено 0")
                }),
                "{document_kind}: missing CompanyID in Seller group #2 must trigger {company_rule}: {errors:?}"
            );

            let seller_second_group_duplicate_company_id = xml.replacen(
                "</cac:PartyTaxScheme>",
                "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>DE111111111</cbc:CompanyID><cbc:CompanyID>DE222222222</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
                1,
            );
            let errors = validate(&seller_second_group_duplicate_company_id).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{company_rule}"))
                        && error.contains("PartyTaxScheme #2")
                        && error.contains("найдено 2")
                }),
                "{document_kind}: duplicate CompanyID in Seller group #2 must trigger {company_rule}: {errors:?}"
            );

            let seller_with_two_tax_schemes = xml.replacen(
                "</cac:TaxScheme>",
                "</cac:TaxScheme><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme>",
                1,
            );
            assert_ne!(
                seller_with_two_tax_schemes, xml,
                "{document_kind}: multiple TaxScheme mutation must change the XML"
            );
            let errors = validate(&seller_with_two_tax_schemes).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                        && error
                            .contains("PartyTaxScheme #1 должен содержать ровно один cac:TaxScheme")
                }),
                "{document_kind}: multiple TaxScheme children must be rejected by UBL structure validation: {errors:?}"
            );

            let seller_tax_scheme_with_duplicate_ids = xml.replacen(
                "<cbc:ID>VAT</cbc:ID>",
                "<cbc:ID>VAT</cbc:ID><cbc:ID>TAX</cbc:ID>",
                1,
            );
            assert_ne!(
                seller_tax_scheme_with_duplicate_ids, xml,
                "{document_kind}: duplicate TaxScheme ID mutation must change the XML"
            );
            let errors = validate(&seller_tax_scheme_with_duplicate_ids).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))
                        && error.contains("PartyTaxScheme #1")
                        && error.contains("найдено 2")
                }),
                "{document_kind}: duplicate TaxScheme ID must trigger {scheme_rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_buyer_party_tax_scheme_children_enforce_cardinality_on_invoice_and_credit_note() {
        let invoice =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE");
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let valid_buyer_group = "<cac:PartyTaxScheme><cbc:CompanyID>FR123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>";

        let mutate_buyer = |document: &str, old: &str, new: &str| -> String {
            let start = document
                .find("<cac:AccountingCustomerParty>")
                .expect("Buyer accounting wrapper must exist");
            let close = "</cac:AccountingCustomerParty>";
            let end = document[start..]
                .find(close)
                .map(|offset| start + offset + close.len())
                .expect("Buyer accounting wrapper must be closed");
            let buyer = &document[start..end];
            let changed_buyer = buyer.replacen(old, new, 1);
            assert_ne!(changed_buyer, buyer, "Buyer mutation must change the XML");
            format!(
                "{}{}{}",
                &document[..start],
                changed_buyer,
                &document[end..]
            )
        };

        for (document_kind, source, buyer_company_id, company_rule, scheme_rule) in [
            ("Invoice", invoice, "DE987654321", "R214", "R213"),
            ("CreditNote", credit_note, "FR123456789", "R145", "R144"),
        ] {
            // CreditNote's valid fixture omits the optional Buyer PartyTaxScheme.
            // Add one so the following mutations exercise the same Schematron context.
            let buyer_with_group = if source.contains("<cac:AccountingCustomerParty>")
                && source
                    .split_once("<cac:AccountingCustomerParty>")
                    .and_then(|(_, tail)| tail.split_once("</cac:AccountingCustomerParty>"))
                    .is_some_and(|(buyer, _)| buyer.contains("<cac:PartyTaxScheme>"))
            {
                source.clone()
            } else {
                mutate_buyer(
                    &source,
                    "<cac:PartyLegalEntity>",
                    &format!("{valid_buyer_group}<cac:PartyLegalEntity>"),
                )
            };

            let buyer_missing_company_id = mutate_buyer(
                &buyer_with_group,
                &format!("<cbc:CompanyID>{buyer_company_id}</cbc:CompanyID>"),
                "",
            );
            let errors = validate(&buyer_missing_company_id).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{company_rule}"))
                        && error.contains("PartyTaxScheme #1")
                        && error.contains("найдено 0")
                }),
                "{document_kind}: missing Buyer CompanyID must trigger {company_rule}: {errors:?}"
            );

            let buyer_duplicate_company_id = mutate_buyer(
                &buyer_with_group,
                &format!("<cbc:CompanyID>{buyer_company_id}</cbc:CompanyID>"),
                &format!(
                    "<cbc:CompanyID>{buyer_company_id}</cbc:CompanyID><cbc:CompanyID>FR987654321</cbc:CompanyID>"
                ),
            );
            let errors = validate(&buyer_duplicate_company_id).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{company_rule}"))
                        && error.contains("PartyTaxScheme #1")
                        && error.contains("найдено 2")
                }),
                "{document_kind}: duplicate Buyer CompanyID must trigger {company_rule}: {errors:?}"
            );

            let buyer_missing_tax_scheme_id =
                mutate_buyer(&buyer_with_group, "<cbc:ID>VAT</cbc:ID>", "");
            let errors = validate(&buyer_missing_tax_scheme_id).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))
                        && error.contains("PartyTaxScheme #1")
                        && error.contains("найдено 0")
                }),
                "{document_kind}: missing Buyer TaxScheme ID must trigger {scheme_rule}: {errors:?}"
            );

            let buyer_duplicate_tax_scheme_id = mutate_buyer(
                &buyer_with_group,
                "<cbc:ID>VAT</cbc:ID>",
                "<cbc:ID>VAT</cbc:ID><cbc:ID>TAX</cbc:ID>",
            );
            let errors = validate(&buyer_duplicate_tax_scheme_id).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))
                        && error.contains("PartyTaxScheme #1")
                        && error.contains("найдено 2")
                }),
                "{document_kind}: duplicate Buyer TaxScheme ID must trigger {scheme_rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_tax_representative_requires_vat_identifier_and_complete_address() {
        let valid_representative = "<cac:TaxRepresentativeParty><cac:PartyName><cbc:Name>Representative</cbc:Name></cac:PartyName><cac:PostalAddress><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress><cac:PartyTaxScheme><cbc:CompanyID>FR932874294</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>";
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:PaymentMeans>",
            &format!("{valid_representative}\n  <cac:PaymentMeans>"),
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.contains("BR-56")
                    || error.contains("BR-CO-09")
                    || ["R261", "R262", "R263", "R264", "R265", "R267", "R268"]
                        .iter()
                        .any(|rule| error.contains(rule))
            }),
            "complete tax representative with valid VAT ID must pass these checks: {errors:?}"
        );

        let missing_party_name_value = xml.replace("<cbc:Name>Representative</cbc:Name>", "");
        let errors = validate(&missing_party_name_value).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxRepresentativeParty #1/cac:PartyName")
                    && error.contains("ровно один cbc:Name")
            }),
            "TaxRepresentativeParty PartyName must contain exactly one Name: {errors:?}"
        );

        let duplicate_party_name_value = xml.replace(
            "<cbc:Name>Representative</cbc:Name>",
            "<cbc:Name>Representative</cbc:Name><cbc:Name>Second</cbc:Name>",
        );
        let errors = validate(&duplicate_party_name_value).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxRepresentativeParty #1/cac:PartyName")
                    && error.contains("ровно один cbc:Name")
            }),
            "TaxRepresentativeParty must reject duplicate PartyName/Name: {errors:?}"
        );

        let duplicate_address_field = xml.replace(
            "<cac:PostalAddress><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode>",
            "<cac:PostalAddress><cbc:StreetName>First</cbc:StreetName><cbc:StreetName>Second</cbc:StreetName><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode>",
        );
        let errors = validate(&duplicate_address_field).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxRepresentativeParty #1/cac:PostalAddress")
                    && error.contains("cbc:StreetName")
            }),
            "TaxRepresentativeParty PostalAddress must reject duplicate singleton fields: {errors:?}"
        );

        let missing_vat_id = xml.replace("<cbc:CompanyID>FR932874294</cbc:CompanyID>", "");
        let errors = validate(&missing_vat_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R264")),
            "missing tax representative CompanyID must trigger R264: {errors:?}"
        );
        assert!(
            errors.iter().any(|error| error.starts_with("BR-56:")),
            "missing VAT identifier must trigger BR-56: {errors:?}"
        );
    }

    #[test]
    fn peppol_tax_representative_tax_scheme_rule_checks_only_tax_scheme_id_cardinality() {
        let representative = "<cac:TaxRepresentativeParty><cac:PartyName><cbc:Name>Representative</cbc:Name></cac:PartyName><cac:PostalAddress><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress><cac:PartyTaxScheme><cbc:CompanyID>FR932874294</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>";
        let invoice = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:PaymentMeans>",
            &format!("{representative}<cac:PaymentMeans>"),
        );
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            &format!("{representative}</ubl:CreditNote>"),
        );

        for (document, rule) in [(&invoice, "R263"), (&credit_note, "R195")] {
            let assert_rule = |xml: String, expected: bool, description: &str| {
                let errors = validate(&xml).unwrap();
                let found = errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}")));
                assert_eq!(
                    found,
                    expected,
                    "{description} must {} {rule}: {errors:?}",
                    if expected { "trigger" } else { "not trigger" }
                );
                errors
            };

            let without_tax_scheme =
                representative.replace("<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>", "");
            let xml = document.replace(representative, &without_tax_scheme);
            let errors = assert_rule(xml, false, "missing TaxScheme group");
            assert!(
                errors.iter().any(|error| error.contains("BR-56")),
                "missing VAT TaxScheme must still fail BR-56: {errors:?}"
            );

            let with_two_tax_schemes = representative.replace(
                "</cac:TaxScheme></cac:PartyTaxScheme>",
                "</cac:TaxScheme><cac:TaxScheme><cbc:ID>OTHER</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
            );
            let xml = document.replace(representative, &with_two_tax_schemes);
            let errors = assert_rule(xml, false, "multiple TaxScheme groups with one ID each");
            assert!(
                errors.iter().any(|error| {
                    error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                        && error.contains("cac:TaxScheme")
                }),
                "TaxScheme group structure must be reported separately from {rule}: {errors:?}"
            );

            let without_id = representative.replace("<cbc:ID>VAT</cbc:ID>", "");
            let xml = document.replace(representative, &without_id);
            assert_rule(xml, true, "TaxScheme with missing ID");

            let with_duplicate_ids = representative.replace(
                "<cbc:ID>VAT</cbc:ID>",
                "<cbc:ID>VAT</cbc:ID><cbc:ID>VAT</cbc:ID>",
            );
            let xml = document.replace(representative, &with_duplicate_ids);
            assert_rule(xml, true, "TaxScheme with duplicate IDs");
        }
    }

    #[test]
    fn peppol_seller_and_buyer_tax_scheme_id_rules_match_each_tax_scheme_context() {
        let invoice =
            peppol_invoice_with_countries("380", "DE123456789", "DE987654321", "DE", "DE");
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let cases = [
            (&invoice, "AccountingSupplierParty", "R223"),
            (&invoice, "AccountingCustomerParty", "R213"),
            (&credit_note, "AccountingSupplierParty", "R154"),
            (&credit_note, "AccountingCustomerParty", "R144"),
        ];

        for (document, account_name, rule) in cases {
            let (before_account, account_xml) = document
                .split_once(&format!("<cac:{account_name}>"))
                .expect("document must contain the selected accounting party");
            let account_xml = if account_name == "AccountingCustomerParty" {
                account_xml.replacen(
                    "<cac:PartyLegalEntity>",
                    "<cac:PartyTaxScheme><cbc:CompanyID>DE987654321</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme><cac:PartyLegalEntity>",
                    1,
                )
            } else {
                account_xml.to_owned()
            };
            let duplicate_tax_scheme = account_xml.replacen(
                "</cac:PartyTaxScheme>",
                "<cac:TaxScheme><cbc:ID>OTHER</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
                1,
            );
            assert_ne!(
                duplicate_tax_scheme, account_xml,
                "{account_name} fixture must contain a PartyTaxScheme/TaxScheme"
            );
            let mutated = format!("{before_account}<cac:{account_name}>{duplicate_tax_scheme}");
            let errors = validate(&mutated).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "multiple TaxScheme groups with one ID each must not trigger {rule}: {errors:?}"
            );
            assert!(
                errors.iter().any(|error| {
                    error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                        && error.contains("cac:TaxScheme")
                }),
                "TaxScheme group structure must be reported separately from {rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_credit_note_tax_representative_checks_all_credit_note_rule_contexts() {
        let representative = "<cac:TaxRepresentativeParty><cac:PartyName><cbc:Name>Representative</cbc:Name></cac:PartyName><cac:PostalAddress><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress><cac:PartyTaxScheme><cbc:CompanyID>FR932874294</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>";
        let base = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            &format!("{representative}</ubl:CreditNote>"),
        );
        assert!(
            base.contains(representative),
            "tax representative fixture must be inserted into the CreditNote root"
        );

        let errors = validate(&base).unwrap();
        assert!(
            !errors.iter().any(|error| {
                ["R193", "R194", "R195", "R196", "R197", "R199", "R200"]
                    .iter()
                    .any(|rule| error.contains(rule))
                    || error.starts_with("BR-56:")
            }),
            "complete CreditNote tax representative must pass its rule set: {errors:?}"
        );

        let cases = [
            (
                "missing PartyName",
                base.replace("<cac:PartyName><cbc:Name>Representative</cbc:Name></cac:PartyName>", ""),
                "R193",
            ),
            (
                "duplicate PartyTaxScheme",
                base.replace(
                    "</cac:PartyTaxScheme></cac:TaxRepresentativeParty>",
                    "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>FR932874294</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>",
                ),
                "R194",
            ),
            (
                "missing TaxScheme ID",
                base.replace("<cbc:ID>VAT</cbc:ID>", ""),
                "R195",
            ),
            (
                "missing CompanyID",
                base.replace("<cbc:CompanyID>FR932874294</cbc:CompanyID>", ""),
                "R196",
            ),
            (
                "missing PostalAddress",
                base.replace("<cac:PostalAddress>", "<cac:RemovedPostalAddress>")
                    .replace("</cac:PostalAddress>", "</cac:RemovedPostalAddress>"),
                "R197",
            ),
            (
                "missing Country",
                base.replace(
                    "<cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country>",
                    "",
                ),
                "R199",
            ),
            (
                "missing country IdentificationCode",
                base.replace(
                    "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
                    "",
                ),
                "R200",
            ),
        ];

        for (description, xml, rule) in cases {
            let errors = validate(&xml).unwrap();
            let expected = format!("PEPPOL-EN16931-{rule}");
            assert!(
                errors.iter().any(|error| error.contains(expected.as_str())),
                "{description} must trigger {rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_credit_note_party_tax_scheme_company_id_is_required_when_group_is_present() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("<cbc:CompanyID>DE 123456789</cbc:CompanyID>", "");
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R155")),
            "CreditNote seller PartyTaxScheme must contain CompanyID: {errors:?}"
        );
    }

    #[test]
    fn peppol_invoice_requires_exactly_one_postal_address_and_country_code_per_party() {
        let missing_seller_address = peppol_invoice_with_endpoint_ids(true, true)
            .replace("<cac:PostalAddress>", "<cac:RemovedPostalAddress>")
            .replace("</cac:PostalAddress>", "</cac:RemovedPostalAddress>");
        let errors = validate(&missing_seller_address).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R225"))
        );

        let missing_buyer_country_code = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country>",
            "<cac:Country><cbc:IdentificationCode/></cac:Country>",
        );
        let errors = validate(&missing_buyer_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R218"))
        );
    }

    #[test]
    fn peppol_credit_note_requires_seller_and_buyer_postal_addresses() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("<cac:PostalAddress>", "<cac:RemovedPostalAddress>")
            .replace("</cac:PostalAddress>", "</cac:RemovedPostalAddress>");
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R156"))
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R146"))
        );
    }

    #[test]
    fn peppol_endpoint_and_vat_cardinality_check_every_accounting_party() {
        let cases = [
            (
                peppol_invoice_with_endpoint_ids(true, true),
                "AccountingCustomerParty",
                "R219",
                "R214",
            ),
            (
                peppol_invoice_with_endpoint_ids(true, true),
                "AccountingSupplierParty",
                "R229",
                "R224",
            ),
            (
                as_peppol_credit_note(VALID_CREDIT_NOTE),
                "AccountingCustomerParty",
                "R150",
                "R145",
            ),
            (
                as_peppol_credit_note(VALID_CREDIT_NOTE),
                "AccountingSupplierParty",
                "R160",
                "R155",
            ),
        ];

        let second_party = concat!(
            "<cac:Party>",
            "<cac:PartyTaxScheme><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
            "</cac:Party>"
        );

        for (xml, account_name, endpoint_rule, company_id_rule) in cases {
            let with_second_party = xml.replace(
                &format!("</cac:{account_name}>"),
                &format!("{second_party}</cac:{account_name}>"),
            );
            let errors = validate(&with_second_party).unwrap();
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{endpoint_rule}"))
                        && error.contains("found 0")
                }),
                "the second {account_name}/Party without EndpointID must trigger {endpoint_rule}: {errors:?}"
            );
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{company_id_rule}"))
                        && error.contains("найдено 0")
                }),
                "the second {account_name}/Party without CompanyID must trigger {company_id_rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_endpoint_id_cardinality_is_exactly_one_for_invoice_and_credit_note() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);
        let duplicate_seller = invoice.replacen(
            "</cac:Party>",
            "<cbc:EndpointID schemeID=\"EM\">seller-duplicate@example.test</cbc:EndpointID></cac:Party>",
            1,
        );
        let errors = validate(&duplicate_seller).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R229")),
            "Invoice Seller must not repeat EndpointID: {errors:?}"
        );

        let (before_buyer, buyer_xml) = invoice
            .split_once("<cac:AccountingCustomerParty>")
            .expect("Invoice Buyer wrapper must exist");
        let duplicate_buyer = format!(
            "{before_buyer}<cac:AccountingCustomerParty>{}",
            buyer_xml.replacen(
                "</cac:Party>",
                "<cbc:EndpointID schemeID=\"EM\">buyer-duplicate@example.test</cbc:EndpointID></cac:Party>",
                1,
            )
        );
        let errors = validate(&duplicate_buyer).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R219")),
            "Invoice Buyer must not repeat EndpointID: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let duplicate_credit_seller = credit_note.replacen(
            "</cac:Party>",
            "<cbc:EndpointID schemeID=\"EM\">seller-duplicate@example.test</cbc:EndpointID></cac:Party>",
            1,
        );
        let errors = validate(&duplicate_credit_seller).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R160")),
            "CreditNote Seller must not repeat EndpointID: {errors:?}"
        );

        let (before_buyer, buyer_xml) = credit_note
            .split_once("<cac:AccountingCustomerParty>")
            .expect("CreditNote Buyer wrapper must exist");
        let duplicate_credit_buyer = format!(
            "{before_buyer}<cac:AccountingCustomerParty>{}",
            buyer_xml.replacen(
                "</cac:Party>",
                "<cbc:EndpointID schemeID=\"EM\">buyer-duplicate@example.test</cbc:EndpointID></cac:Party>",
                1,
            )
        );
        let errors = validate(&duplicate_credit_buyer).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R150")),
            "CreditNote Buyer must not repeat EndpointID: {errors:?}"
        );
    }

    #[test]
    fn peppol_endpoint_id_cardinality_rejects_missing_ids_for_invoice_and_credit_note() {
        let invoice_without_endpoints = peppol_invoice_with_endpoint_ids(false, false);
        let errors = validate(&invoice_without_endpoints).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R219")),
            "Invoice Buyer without EndpointID must trigger R219: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R229")),
            "Invoice Seller without EndpointID must trigger R229: {errors:?}"
        );

        let credit_note_without_endpoints = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace(
                "<cbc:EndpointID schemeID=\"EM\">seller@email.de</cbc:EndpointID>",
                "",
            )
            .replace(
                "<cbc:EndpointID schemeID=\"EM\">buyer@info.de</cbc:EndpointID>",
                "",
            );
        assert!(
            !credit_note_without_endpoints.contains("<cbc:EndpointID"),
            "CreditNote fixture must have both EndpointIDs removed"
        );
        let errors = validate(&credit_note_without_endpoints).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R150")),
            "CreditNote Buyer without EndpointID must trigger R150: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R160")),
            "CreditNote Seller without EndpointID must trigger R160: {errors:?}"
        );
    }

    #[test]
    fn peppol_r010_and_r020_accept_invoice_with_both_endpoint_ids() {
        let xml = peppol_invoice_with_endpoint_ids(true, true);
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("R010") || error.contains("R020")),
            "both endpoint IDs should satisfy R010/R020: {errors:?}"
        );
    }

    #[test]
    fn peppol_r010_and_r020_reject_missing_buyer_or_seller_endpoint_id() {
        let missing_buyer = peppol_invoice_with_endpoint_ids(true, false);
        let errors = validate(&missing_buyer).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R010")),
            "missing buyer EndpointID must trigger R010: {errors:?}"
        );
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R020")),
            "present seller EndpointID must satisfy R020: {errors:?}"
        );

        let missing_seller = peppol_invoice_with_endpoint_ids(false, true);
        let errors = validate(&missing_seller).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R020")),
            "missing seller EndpointID must trigger R020: {errors:?}"
        );
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R010")),
            "present buyer EndpointID must satisfy R010: {errors:?}"
        );
    }

    #[test]
    fn peppol_r008_rejects_empty_and_whitespace_only_leaf_elements() {
        for empty_element in ["<cbc:Note/>", "<cbc:Note> \t\r\n </cbc:Note>"] {
            let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
                "</cbc:InvoiceTypeCode>",
                &format!("</cbc:InvoiceTypeCode>{empty_element}"),
            );
            let errors = validate(&xml).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains("PEPPOL-EN16931-R008")),
                "R008 must reject empty leaf elements: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_r008_accepts_nonempty_leaf_elements() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</cbc:InvoiceTypeCode>",
            "</cbc:InvoiceTypeCode><cbc:Note>Information</cbc:Note>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R008")),
            "R008 must accept non-empty leaf elements: {errors:?}"
        );
    }

    #[test]
    fn r008_is_not_applied_to_non_peppol_profiles() {
        let xml = VALID.replace(
            "</cbc:InvoiceTypeCode>",
            "</cbc:InvoiceTypeCode><cbc:Note/>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R008")),
            "R008 is scoped to the Peppol profile: {errors:?}"
        );
    }

    fn peppol_invoice_with_countries(
        code: &str,
        supplier_vat: &str,
        customer_vat: &str,
        supplier_postal_country: &str,
        customer_postal_country: &str,
    ) -> String {
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace(
                "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
                &format!("<cbc:InvoiceTypeCode>{code}</cbc:InvoiceTypeCode>"),
            )
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                &format!("<cbc:CompanyID>{supplier_vat}</cbc:CompanyID>"),
            )
            .replace(
                "<cbc:PostalZone>10115</cbc:PostalZone>",
                &format!("<cbc:PostalZone>10115</cbc:PostalZone><cac:Country><cbc:IdentificationCode>{supplier_postal_country}</cbc:IdentificationCode></cac:Country>"),
            )
            .replace(
                "<cbc:PostalZone>20095</cbc:PostalZone>",
                &format!("<cbc:PostalZone>20095</cbc:PostalZone><cac:Country><cbc:IdentificationCode>{customer_postal_country}</cbc:IdentificationCode></cac:Country>"),
            );
        xml.replace(
            "<cac:PartyLegalEntity>\n        <cbc:RegistrationName>Kunde AG",
            &format!(
                "<cac:PartyTaxScheme><cbc:CompanyID>{customer_vat}</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>\n      <cac:PartyLegalEntity>\n        <cbc:RegistrationName>Kunde AG"
            ),
        )
    }

    #[test]
    fn peppol_p0112_allows_german_invoice_types_326_384_and_389_by_postal_country() {
        for code in ["326", "384", "389"] {
            let xml = peppol_invoice_with_countries(code, "DE123456789", "DE987654321", "DE", "DE");
            let errors = validate(&xml).unwrap();
            assert!(
                !errors.iter().any(|error| error.contains("P0112")),
                "P0112 must allow {code} for German postal countries: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_p0112_allows_corrected_invoice_for_slovak_parties() {
        let xml = peppol_invoice_with_countries("384", "SK1234567890", "SK9876543210", "SK", "SK");
        let errors = validate(&xml).unwrap();
        assert!(
            !errors.iter().any(|error| error.contains("P0112")),
            "P0112 must allow code 384 for SK-SK: {errors:?}"
        );
    }

    #[test]
    fn peppol_p0112_uses_postal_country_for_german_restrictions() {
        // VAT prefixes alone must not make a non-German postal pair German.
        let xml = peppol_invoice_with_countries("326", "DE123456789", "DE987654321", "FR", "FR");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("P0112")));

        // German postal countries allow 326 even when the buyer VAT ID is absent.
        let xml = peppol_invoice_with_countries("326", "DE123456789", "", "DE", "DE");
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|error| error.contains("P0112")));
    }

    #[test]
    fn peppol_p0112_rejects_restricted_codes_for_non_german_parties() {
        for code in ["326", "389"] {
            let xml =
                peppol_invoice_with_countries(code, "SK1234567890", "SK9876543210", "SK", "SK");
            let errors = validate(&xml).unwrap();
            assert!(
                errors.iter().any(|error| error.contains("P0112")),
                "P0112 must reject {code} for SK-SK: {errors:?}"
            );
        }

        for (supplier, customer) in [
            ("DE123456789", "SK9876543210"),
            ("SK1234567890", "DE987654321"),
        ] {
            let xml = peppol_invoice_with_countries("384", supplier, customer, "FR", "FR");
            let errors = validate(&xml).unwrap();
            assert!(
                errors.iter().any(|error| error.contains("P0112")),
                "P0112 must reject mixed country prefixes: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_p0112_uses_seller_tax_representative_vat_country_fallback() {
        let xml = peppol_invoice_with_countries(
            "384", "", "SK9876543210", "", "",
        )
        .replace(
            "<cac:PaymentMeans>",
            "<cac:TaxRepresentativeParty><cac:PartyTaxScheme><cbc:CompanyID>SK1122334455</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty>\n  <cac:PaymentMeans>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors.iter().any(|error| error.contains("P0112")),
            "P0112 must use the seller tax representative VAT country fallback: {errors:?}"
        );
    }

    #[test]
    fn peppol_p0112_rejects_when_country_fallbacks_are_missing() {
        let xml = peppol_invoice_with_countries("326", "", "", "", "");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("P0112")));
    }

    #[test]
    fn duplicate_invoice_type_code_is_rejected() {
        let xml = VALID.replace(
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode><cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("BR-04") && error.contains("ровно один раз"))
        );
    }

    #[test]
    fn detailed_report_public_counts_and_iterators_match_issue_severities() {
        let report = ValidationReport {
            issues: vec![
                ValidationIssue {
                    severity: ValidationSeverity::Error,
                    code: Some("BR-TEST-1".to_string()),
                    message: "blocking".to_string(),
                },
                ValidationIssue {
                    severity: ValidationSeverity::Warning,
                    code: None,
                    message: "non-blocking".to_string(),
                },
                ValidationIssue {
                    severity: ValidationSeverity::Error,
                    code: None,
                    message: "another blocking".to_string(),
                },
            ],
        };

        assert!(!report.is_valid());
        assert_eq!(report.error_count(), 2);
        assert_eq!(report.warning_count(), 1);
        assert_eq!(report.errors().count(), 2);
        assert_eq!(report.warnings().count(), 1);
        assert!(ValidationReport::default().is_valid());
    }

    #[test]
    fn detailed_api_distinguishes_xml_parse_failure_from_document_errors() {
        assert!(validate_detailed("<Invoice").is_err());

        let report = validate_detailed("<root/>").unwrap();
        assert!(!report.is_valid());
        assert_eq!(report.error_count(), 1);
        assert_eq!(report.warning_count(), 0);
    }

    #[test]
    fn detailed_report_separates_errors_and_warnings_and_preserves_legacy_api() {
        let xml = VALID
            .replace(
                "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
                "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
            )
            .replace(
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
                "",
            );

        let legacy_errors = validate(&xml).unwrap();
        assert!(!legacy_errors.is_empty());

        let report = validate_detailed(&xml).unwrap();
        assert!(!report.is_valid());
        assert_eq!(report.error_count(), legacy_errors.len());
        assert_eq!(report.warning_count(), 1);
        assert!(
            report
                .errors()
                .all(|issue| issue.severity == ValidationSeverity::Error)
        );
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("BR-DE-26"))
        );

        let rendered = validate_js(&xml);
        assert!(rendered.contains("ОШИБКА:"));
        assert!(rendered.contains("ПРЕДУПРЕЖДЕНИЕ: [BR-DE-26]"));
        assert!(rendered.contains("Ошибок:"));
        assert!(rendered.contains("предупреждений: 1"));
    }

    #[test]
    fn detailed_report_extracts_business_rule_codes() {
        assert_eq!(
            extract_rule_code("BR-CL-01: invalid document type"),
            Some("BR-CL-01".to_string())
        );
        assert_eq!(
            extract_rule_code("PEPPOL-EN16931-R120: line total mismatch"),
            Some("PEPPOL-EN16931-R120".to_string())
        );
        assert_eq!(
            extract_rule_code("R205: missing credit note type"),
            Some("R205".to_string())
        );
        for code in [
            "DE-R-023-1",
            "DE-R-023-2",
            "DE-R-024-1",
            "DE-R-024-2",
            "DE-R-025-1",
            "DE-R-025-2",
            "DE-R-023",
            "DE-R-T02",
        ] {
            assert_eq!(
                extract_rule_code(&format!("{code}: German rule violation")),
                Some(code.to_string()),
                "the parser must preserve the complete German rule identifier"
            );
        }
        assert_eq!(extract_rule_code("DE-R-023-"), None);
        assert_eq!(extract_rule_code("DE-R-023-X"), None);
        assert_eq!(extract_rule_code("Generic validation error"), None);
    }

    #[test]
    fn detailed_report_keeps_legacy_errors_and_adds_br_de_26_warning() {
        let xml = VALID.replace(
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
            "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
        );

        // Compatibility API continues to return only blocking findings.
        assert!(validate(&xml).unwrap().is_empty());

        let report = validate_detailed(&xml).unwrap();
        assert!(report.is_valid());
        assert_eq!(report.error_count(), 0);
        assert_eq!(report.warning_count(), 1);
        let warning = report.warnings().next().unwrap();
        assert_eq!(warning.code.as_deref(), Some("BR-DE-26"));
        assert_eq!(warning.severity, ValidationSeverity::Warning);
    }

    #[test]
    fn detailed_report_marks_br_de_26_only_when_xrechnung_is_detected() {
        let xml = VALID
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017",
            )
            .replace(
                "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
                "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
            );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|warning| warning.code.as_deref() == Some("BR-DE-26"))
        );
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
        assert!(
            errors
                .iter()
                .any(|e| e.contains("Переполнение при суммировании"))
        );
    }

    #[test]
    fn third_party_payment_sum_overflow_is_reported() {
        let payment = "<cac:PrepaidPayment><cbc:ID>X</cbc:ID><cbc:PaidAmount currencyID=\"EUR\">92233720368547758.07</cbc:PaidAmount></cac:PrepaidPayment>";
        let xml = VALID
            .replace(
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0</cbc:CustomizationID>",
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0</cbc:CustomizationID>",
            )
            .replace("<cac:TaxTotal>", &format!("{payment}{payment}<cac:TaxTotal>"));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("Переполнение при суммировании сторонних платежей"))
        );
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
        assert!(
            errors
                .iter()
                .any(|e| e.contains("Переполнение при расчёте TaxExclusiveAmount"))
        );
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
        assert!(
            errors
                .iter()
                .any(|e| e.contains("Переполнение при расчёте TaxInclusiveAmount"))
        );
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
        assert!(
            errors
                .iter()
                .any(|e| e.contains("Переполнение при расчёте PayableAmount"))
        );
    }

    #[test]
    fn absent_optional_monetary_fields_are_treated_as_zero() {
        assert!(validate(VALID).unwrap().is_empty());
    }

    #[test]
    fn malformed_optional_monetary_fields_are_reported() {
        let xml = VALID.replace(
            "</cac:LegalMonetaryTotal>",
            "<cbc:AllowanceTotalAmount currencyID=\"EUR\">bad</cbc:AllowanceTotalAmount><cbc:ChargeTotalAmount currencyID=\"EUR\"></cbc:ChargeTotalAmount><cbc:PrepaidAmount currencyID=\"EUR\">oops</cbc:PrepaidAmount><cbc:PayableRoundingAmount currencyID=\"EUR\">x</cbc:PayableRoundingAmount></cac:LegalMonetaryTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("AllowanceTotalAmount")
                    && error.contains("некорректную денежную сумму"))
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("ChargeTotalAmount")
                    && error.contains("некорректную денежную сумму"))
        );
        assert!(errors.iter().any(|error| error.contains("PrepaidAmount")
            && error.contains("некорректную денежную сумму")));
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PayableRoundingAmount")
                    && error.contains("некорректную денежную сумму"))
        );
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("TaxExclusiveAmount (")
                    || error.contains("Сумма к оплате ("))
        );
    }

    #[test]
    fn malformed_extension_prepaid_payment_is_not_ignored() {
        let xml = VALID
            .replace(
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0</cbc:CustomizationID>",
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0</cbc:CustomizationID>",
            )
            .replace(
                "<cac:TaxTotal>",
                "<cac:PrepaidPayment><cbc:ID>X</cbc:ID><cbc:PaidAmount currencyID=\"EUR\">invalid</cbc:PaidAmount></cac:PrepaidPayment><cac:TaxTotal>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PrepaidPayment/PaidAmount")
                    && error.contains("некорректную денежную сумму"))
        );
    }

    #[test]
    fn extension_prepaid_payment_without_paid_amount_is_reported() {
        let xml = VALID
            .replace(
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0</cbc:CustomizationID>",
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0</cbc:CustomizationID>",
            )
            .replace(
                "<cac:TaxTotal>",
                "<cac:PrepaidPayment><cbc:ID>X</cbc:ID></cac:PrepaidPayment><cac:TaxTotal>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("отсутствует обязательный PaidAmount"))
        );
    }

    #[test]
    fn wrong_invoice_namespace_is_rejected() {
        let xml = VALID.replace(
            "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2",
            "urn:example:wrong-invoice",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("пространстве имён UBL Invoice-2"))
        );
    }

    #[test]
    fn wrong_cbc_namespace_is_not_accepted() {
        let xml = VALID.replace(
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
        assert!(
            errors
                .iter()
                .any(|e| e.contains("хотя бы одной строки счёта"))
        );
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
                "</cac:TaxTotal><cac:TaxTotal><cbc:TaxAmount currencyID=\"USD\">20.50</cbc:TaxAmount></cac:TaxTotal>",
            );

        let doc = Document::parse(&xml).unwrap();
        let totals = extract_tax_totals(doc.root_element());

        assert_eq!(totals.len(), 2);
        assert_eq!(totals[0].subtotals.len(), 1);
        assert_eq!(totals[1].subtotals.len(), 0);
        assert_eq!(document_tax_amount(&totals, Some("EUR")), Ok(Some(1900)));
        assert_eq!(document_tax_amount(&totals, Some("USD")), Ok(Some(2050)));
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn tax_percent_decimal_lexical_forms_are_handled() {
        assert!(valid_decimal("19"));
        assert!(valid_decimal("19.5"));
        assert!(valid_decimal(".5"));
        assert!(valid_decimal("19."));
        assert!(valid_decimal("-0.25"));
        assert!(valid_decimal("+1.0"));
        assert!(!valid_decimal("."));
        assert!(!valid_decimal("1.2.3"));
        assert!(!valid_decimal("NaN"));
    }

    #[test]
    fn monetary_amount_with_wrong_currency_is_reported() {
        let xml = VALID.replace(
            "LineExtensionAmount currencyID=\"EUR\">100.00",
            "LineExtensionAmount currencyID=\"USD\">100.00",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("currencyID=USD")));
    }

    #[test]
    fn monetary_amount_without_currency_id_is_reported() {
        let xml = VALID.replace(
            " currencyID=\"EUR\">100.00</cbc:LineExtensionAmount>",
            ">100.00</cbc:LineExtensionAmount>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("отсутствует обязательный атрибут currencyID"))
        );
    }

    #[test]
    fn foreign_extension_amounts_are_ignored_by_currency_validation() {
        let xml = VALID
            .replace(
                "xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\">",
                concat!(
                    "xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\" ",
                    "xmlns:ext=\"urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2\" ",
                    "xmlns:vendor=\"urn:example:vendor-extension\">"
                ),
            )
            .replace(
                "<cbc:CustomizationID>",
                concat!(
                    "<ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent>",
                    "<vendor:Amount>opaque extension value</vendor:Amount>",
                    "</ext:ExtensionContent></ext:UBLExtension></ext:UBLExtensions>",
                    "<cbc:CustomizationID>"
                ),
            );

        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("отсутствует обязательный атрибут currencyID")),
            "foreign extension Amount elements must not be treated as UBL monetary amounts: {errors:?}"
        );
    }

    #[test]
    fn duplicate_foreign_extension_amounts_are_ignored() {
        let xml = VALID
            .replace(
                "xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\">",
                concat!(
                    "xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\" ",
                    "xmlns:ext=\"urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2\" ",
                    "xmlns:vendor=\"urn:example:vendor-extension\">"
                ),
            )
            .replace(
                "<cbc:CustomizationID>",
                concat!(
                    "<ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent>",
                    "<vendor:CustomAmount currencyID=\"EUR\">one</vendor:CustomAmount>",
                    "<vendor:CustomAmount currencyID=\"EUR\">two</vendor:CustomAmount>",
                    "</ext:ExtensionContent></ext:UBLExtension></ext:UBLExtensions>",
                    "<cbc:CustomizationID>"
                ),
            );

        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("повторяется денежный элемент CustomAmount")),
            "foreign extension amounts must not be included in UBL duplicate checks: {errors:?}"
        );
    }

    #[test]
    fn tax_accounting_currency_is_allowed_only_for_document_tax_total() {
        let xml = VALID
            .replace(
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>USD</cbc:TaxCurrencyCode>",
            )
            .replace(
                "</cac:TaxTotal>",
                "</cac:TaxTotal><cac:TaxTotal><cbc:TaxAmount currencyID=\"USD\">20.50</cbc:TaxAmount></cac:TaxTotal>",
            );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|error| error.contains("currencyID=USD")));
    }

    #[test]
    fn peppol_r051_rejects_accounting_currency_on_tax_subtotal_amount() {
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace(
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>USD</cbc:TaxCurrencyCode>",
            )
            .replace(
                "<cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount>",
                "<cbc:TaxAmount currencyID=\"USD\">19.00</cbc:TaxAmount>",
            );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("currencyID=USD")));
    }

    #[test]
    fn peppol_r053_requires_exactly_one_tax_total_with_subtotals() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</cac:TaxTotal>",
            "</cac:TaxTotal><cac:TaxTotal><cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount><cac:TaxSubtotal/></cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R053"))
        );
    }

    #[test]
    fn peppol_r054_requires_one_accounting_tax_total_only_when_tax_currency_exists() {
        let without_tax_currency = peppol_invoice_with_endpoint_ids(true, true);
        let errors = validate(&without_tax_currency).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R054"))
        );

        let missing_accounting_total = without_tax_currency.replace(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>USD</cbc:TaxCurrencyCode>",
        );
        let errors = validate(&missing_accounting_total).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R054"))
        );
    }

    #[test]
    fn peppol_r055_rejects_opposite_tax_amount_signs_and_accepts_zero() {
        let base = peppol_invoice_with_endpoint_ids(true, true)
            .replace(
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
                "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>USD</cbc:TaxCurrencyCode>",
            )
            .replace(
                "</cac:TaxTotal>",
                "</cac:TaxTotal><cac:TaxTotal><cbc:TaxAmount currencyID=\"USD\">-19.00</cbc:TaxAmount></cac:TaxTotal>",
            );
        let errors = validate(&base).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R055"))
        );

        let zero = base.replace(
            "<cbc:TaxAmount currencyID=\"USD\">-19.00</cbc:TaxAmount>",
            "<cbc:TaxAmount currencyID=\"USD\">0.00</cbc:TaxAmount>",
        );
        let errors = validate(&zero).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R055"))
        );
    }

    #[test]
    fn invalid_currency_code_format_is_reported() {
        let xml = VALID.replace(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
            "<cbc:DocumentCurrencyCode>eu1</cbc:DocumentCurrencyCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("некорректный код валюты"))
        );
    }

    #[test]
    fn empty_tax_currency_code_is_reported() {
        let xml = VALID.replace(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode></cbc:TaxCurrencyCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("TaxCurrencyCode присутствует, но пуст"))
        );
    }

    #[test]
    fn peppol_legal_monetary_total_cardinality_uses_document_specific_rules() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);
        let invoice_rules = [
            ("LineExtensionAmount", "R252"),
            ("TaxExclusiveAmount", "R253"),
            ("TaxInclusiveAmount", "R254"),
        ];
        let invoice_valid_errors = validate(&invoice).unwrap();
        for (_, rule) in invoice_rules {
            assert!(
                !invoice_valid_errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "valid Invoice LegalMonetaryTotal must satisfy {rule}: {invoice_valid_errors:?}"
            );
        }
        for (element, rule) in invoice_rules {
            let missing = remove_legal_monetary_total_element(&invoice, element);
            let errors = validate(&missing).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "missing Invoice LegalMonetaryTotal/{element} must trigger {rule}: {errors:?}"
            );

            let duplicate = duplicate_legal_monetary_total_element(&invoice, element);
            let errors = validate(&duplicate).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "duplicate Invoice LegalMonetaryTotal/{element} must trigger {rule}: {errors:?}"
            );
        }

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let credit_note_rules = [
            ("LineExtensionAmount", "R184"),
            ("TaxExclusiveAmount", "R185"),
            ("TaxInclusiveAmount", "R186"),
        ];
        let credit_note_valid_errors = validate(&credit_note).unwrap();
        for (_, rule) in credit_note_rules {
            assert!(
                !credit_note_valid_errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "valid CreditNote LegalMonetaryTotal must satisfy {rule}: {credit_note_valid_errors:?}"
            );
        }
        for (element, rule) in credit_note_rules {
            let missing = remove_legal_monetary_total_element(&credit_note, element);
            let errors = validate(&missing).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "missing CreditNote LegalMonetaryTotal/{element} must trigger {rule}: {errors:?}"
            );

            let duplicate = duplicate_legal_monetary_total_element(&credit_note, element);
            let errors = validate(&duplicate).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "duplicate CreditNote LegalMonetaryTotal/{element} must trigger {rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_legal_monetary_total_cardinality_does_not_apply_to_non_peppol_documents() {
        for (xml, rules) in [
            (
                VALID,
                [
                    ("LineExtensionAmount", "R252"),
                    ("TaxExclusiveAmount", "R253"),
                    ("TaxInclusiveAmount", "R254"),
                ],
            ),
            (
                VALID_CREDIT_NOTE,
                [
                    ("LineExtensionAmount", "R184"),
                    ("TaxExclusiveAmount", "R185"),
                    ("TaxInclusiveAmount", "R186"),
                ],
            ),
        ] {
            for (element, rule) in rules {
                let missing = remove_legal_monetary_total_element(xml, element);
                let errors = validate(&missing).unwrap();
                assert!(
                    !errors
                        .iter()
                        .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                    "non-Peppol document must not trigger {rule} for missing {element}: {errors:?}"
                );

                let duplicate = duplicate_legal_monetary_total_element(xml, element);
                let errors = validate(&duplicate).unwrap();
                assert!(
                    !errors
                        .iter()
                        .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                    "non-Peppol document must not trigger {rule} for duplicate {element}: {errors:?}"
                );
            }

            let missing_total = remove_first_element(xml, "cac:LegalMonetaryTotal");
            let errors = validate(&missing_total).unwrap();
            assert!(
                !errors.iter().any(|error| {
                    rules
                        .iter()
                        .any(|(_, rule)| error.contains(&format!("PEPPOL-EN16931-{rule}")))
                }),
                "missing LegalMonetaryTotal context must not trigger its Peppol assertions: {errors:?}"
            );
        }
    }

    #[test]
    fn duplicate_monetary_total_amount_is_reported() {
        let xml = VALID.replace(
            "</cac:LegalMonetaryTotal>",
            "<cbc:PayableAmount currencyID=\"EUR\">119.00</cbc:PayableAmount></cac:LegalMonetaryTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| {
            error.contains("LegalMonetaryTotal: повторяется денежный элемент PayableAmount")
        }));
    }

    #[test]
    fn duplicate_tax_total_amount_is_reported() {
        let xml = VALID.replace(
            "</cac:TaxTotal>",
            "<cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount></cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("TaxTotal: повторяется денежный элемент TaxAmount"))
        );
    }

    fn assert_ambiguous_profile_skips_peppol_collectors(xml: &str) {
        let document = parse_document(xml).unwrap();
        let root = document.root_element();

        assert!(collect_peppol_common_errors(root).is_empty());
        assert!(collect_peppol_common_warnings(root).is_empty());
        assert!(collect_peppol_billing_reference_warnings(root).is_empty());

        let report = validate_detailed(xml).unwrap();
        assert!(
            report.issues.iter().any(|issue| {
                issue
                    .message
                    .contains("CustomizationID (BT-24) не должен повторяться")
                    || issue
                        .message
                        .contains("ProfileID (BT-23) не должен повторяться")
            }),
            "the duplicate identifier must still be reported: {:#?}",
            report.issues
        );
        assert!(
            report.issues.iter().all(|issue| {
                !issue.code.as_deref().is_some_and(|code| {
                    code.starts_with("PEPPOL-COMMON-")
                        || code.starts_with("NO-R-")
                        || code.starts_with("GR-R-")
                        || code.starts_with("GR-S-")
                        || code.starts_with("IS-R-")
                        || code.starts_with("DE-R-")
                        || code.starts_with("SK-R-")
                })
            }),
            "PEPPOL collectors must not run for an ambiguous profile: {:#?}",
            report.issues
        );
    }

    #[test]
    fn duplicate_customization_id_disables_all_peppol_collectors() {
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace(
                "</cbc:CustomizationID>",
                "</cbc:CustomizationID><cbc:CustomizationID>urn:example:second-profile</cbc:CustomizationID>",
            );
        assert_ambiguous_profile_skips_peppol_collectors(&xml);
    }

    #[test]
    fn duplicate_profile_id_disables_all_peppol_collectors() {
        let xml = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</cbc:ProfileID>",
            "</cbc:ProfileID><cbc:ProfileID>urn:example:second-process</cbc:ProfileID>",
        );
        assert_ambiguous_profile_skips_peppol_collectors(&xml);
    }

    #[test]
    fn duplicate_customization_id_is_reported_and_not_profile_detected() {
        let xml = VALID.replace(
            "</cbc:CustomizationID>",
            "</cbc:CustomizationID><cbc:CustomizationID>urn:example:second-profile</cbc:CustomizationID>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("CustomizationID (BT-24) не должен повторяться"))
        );
    }

    #[test]
    fn duplicate_profile_id_is_reported() {
        let xml = VALID.replace(
            "</cbc:ProfileID>",
            "</cbc:ProfileID><cbc:ProfileID>urn:example:second-process</cbc:ProfileID>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("ProfileID (BT-23) не должен повторяться"))
        );
    }

    #[test]
    fn duplicate_document_currency_code_is_reported() {
        let xml = VALID.replace(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:DocumentCurrencyCode>USD</cbc:DocumentCurrencyCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("DocumentCurrencyCode: элемент не должен повторяться"))
        );
    }

    #[test]
    fn tax_currency_must_differ_from_document_currency() {
        let xml = VALID.replace(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>EUR</cbc:TaxCurrencyCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("TaxCurrencyCode должен отличаться"))
        );
    }

    #[test]
    fn tax_subtotal_reconciliation_skips_mixed_currencies() {
        let xml = VALID.replace(
            "</cac:TaxTotal>",
            "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"USD\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"USD\">18.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("сумма TaxSubtotal TaxAmount"))
        );
    }

    #[test]
    fn tax_subtotal_fields_are_extracted() {
        let xml = VALID.to_string();
        let doc = Document::parse(&xml).unwrap();
        let totals = extract_tax_totals(doc.root_element());
        let subtotal = &totals[0].subtotals[0];

        assert_eq!(
            subtotal.taxable_amount.as_ref().unwrap().amount_cents,
            10_000
        );
        assert_eq!(subtotal.tax_amount.as_ref().unwrap().amount_cents, 1_900);
        assert_eq!(subtotal.category_code.as_deref(), Some("S"));
        assert_eq!(subtotal.percent.as_deref(), Some("19"));
        assert_eq!(subtotal.tax_scheme.as_deref(), Some("VAT"));
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn vat_amount_is_calculated_and_rounded_to_cents() {
        assert_eq!(rounded_vat_cents(10_000, "19"), Some(1_900));
        assert_eq!(rounded_vat_cents(10_000, "19.00"), Some(1_900));
        assert_eq!(rounded_vat_cents(1, "50"), Some(1));
        assert_eq!(rounded_vat_cents(-1, "50"), Some(-1));
        assert_eq!(rounded_vat_cents(1, "49"), Some(0));
        assert_eq!(rounded_vat_cents(10_000, "0"), Some(0));
    }

    #[test]
    fn duplicate_vat_breakdown_for_same_category_and_rate_is_reported() {
        let xml = VALID.replace(
            "</cac:TaxTotal>",
            "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"EUR\">0.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19.00</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("повторяется VAT breakdown"))
        );
    }

    #[test]
    fn peppol_br_48_requires_vat_breakdown_rate_for_invoice_and_credit_note() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true).replace(
            "<cac:TaxCategory>\n        <cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>",
            "<cac:TaxCategory>\n        <cbc:ID>AE</cbc:ID>",
        );
        let invoice_errors = validate(&invoice).unwrap();
        assert!(
            invoice_errors
                .iter()
                .any(|error| error.starts_with("BR-48:")),
            "Peppol Invoice VAT breakdown without Percent must fail BR-48: {invoice_errors:?}"
        );

        let credit_note = as_peppol_credit_note(
            &VALID_CREDIT_NOTE
                .replacen("<cbc:ID>S</cbc:ID>", "<cbc:ID>AE</cbc:ID>", 1)
                .replacen("<cbc:Percent>7</cbc:Percent>", "", 1),
        );
        let credit_note_errors = validate(&credit_note).unwrap();
        assert!(
            credit_note_errors
                .iter()
                .any(|error| error.starts_with("BR-48:")),
            "Peppol CreditNote VAT breakdown without Percent must fail BR-48: {credit_note_errors:?}"
        );
    }

    #[test]
    fn peppol_vat_exemption_reason_presence_rules_cover_invoice_and_credit_note() {
        let invoice_base = peppol_invoice_with_endpoint_ids(true, true);
        let cases = [
            ("E", "BR-E-10"),
            ("AE", "BR-AE-10"),
            ("K", "BR-IC-10"),
            ("G", "BR-G-10"),
            ("O", "BR-O-10"),
        ];

        for (category, rule) in cases {
            let invoice = invoice_base.replace(
                "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>",
                &format!("<cbc:ID>{category}</cbc:ID>\n        <cbc:Percent>0</cbc:Percent>"),
            );
            let invoice_errors = validate(&invoice).unwrap();
            assert!(
                invoice_errors
                    .iter()
                    .any(|error| error.starts_with(&format!("{rule}:"))),
                "Invoice VAT category {category} without exemption reason must fail {rule}: {invoice_errors:?}"
            );

            let credit_note = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
                "<cbc:ID>S</cbc:ID>",
                &format!("<cbc:ID>{category}</cbc:ID>"),
            ));
            let credit_note_errors = validate(&credit_note).unwrap();
            assert!(
                credit_note_errors
                    .iter()
                    .any(|error| error.starts_with(&format!("{rule}:"))),
                "CreditNote VAT category {category} without exemption reason must fail {rule}: {credit_note_errors:?}"
            );
        }
    }

    #[test]
    fn peppol_br_s_10_and_br_z_10_forbid_vat_exemption_reasons() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let with_reason = base.replace(
            "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>",
            "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>\n        <cbc:TaxExemptionReason>Exempt</cbc:TaxExemptionReason>",
        );
        let errors = validate(&with_reason).unwrap();
        assert!(errors.iter().any(|error| error.starts_with("BR-S-10:")));

        let zero_rated = base
            .replace(
                "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>",
                "<cbc:ID>Z</cbc:ID>\n        <cbc:Percent>0</cbc:Percent>\n        <cbc:TaxExemptionReasonCode>VATEX-EU-G</cbc:TaxExemptionReasonCode>",
            );
        let errors = validate(&zero_rated).unwrap();
        assert!(errors.iter().any(|error| error.starts_with("BR-Z-10:")));
    }

    #[test]
    fn peppol_vatex_codes_must_match_their_required_vat_category() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let mappings = [
            ("VATEX-EU-G", "P0104"),
            ("VATEX-EU-O", "P0105"),
            ("VATEX-EU-IC", "P0106"),
            ("VATEX-EU-AE", "P0107"),
            ("VATEX-EU-D", "P0108"),
            ("VATEX-EU-F", "P0109"),
            ("VATEX-EU-I", "P0110"),
            ("VATEX-EU-J", "P0111"),
        ];

        for (code, rule) in mappings {
            let invoice = base.replace(
                "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>",
                &format!(
                    "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>\n        <cbc:TaxExemptionReasonCode>{code}</cbc:TaxExemptionReasonCode>"
                ),
            );
            let errors = validate(&invoice).unwrap();
            assert!(
                errors.iter().any(|error| error.contains(rule)),
                "VATEX code {code} with category S must fail {rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_vatex_category_mapping_is_applied_to_credit_notes() {
        let credit_note = as_peppol_credit_note(
            &VALID_CREDIT_NOTE
                .replace(
                    "<cbc:ID>S</cbc:ID>",
                    "<cbc:ID>S</cbc:ID><cbc:TaxExemptionReasonCode>VATEX-EU-IC</cbc:TaxExemptionReasonCode>",
                ),
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors.iter().any(|error| error.contains("P0106")),
            "CreditNote VATEX-EU-IC must require category K: {errors:?}"
        );
    }

    #[test]
    fn peppol_br_cl_22_accepts_codes_from_the_full_november_2026_vatex_list() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        for code in [
            "VATEX-EU-132-1A",
            "VATEX-FR-CGI261D-1BIS",
            "VATEX-ES-IVA23/24",
            "vatex-eu-132-1a",
        ] {
            let xml = base.replace(
                "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>",
                &format!(
                    "<cbc:ID>E</cbc:ID>\n        <cbc:Percent>0</cbc:Percent>\n        <cbc:TaxExemptionReasonCode>{code}</cbc:TaxExemptionReasonCode>"
                ),
            );
            let errors = validate(&xml).unwrap();
            assert!(
                !errors.iter().any(|error| error.starts_with("BR-CL-22:")),
                "CEF VATEX code {code} should be accepted by BR-CL-22: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_br_cl_22_rejects_unknown_or_whitespace_containing_codes() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        for code in [
            "VATEX-EU-NOT-A-CODE",
            "VATEX-EU-132 1A",
            "VATEX-EU-132-1A VATEX-EU-G",
        ] {
            let xml = base.replace(
                "<cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>",
                &format!(
                    "<cbc:ID>E</cbc:ID>\n        <cbc:Percent>0</cbc:Percent>\n        <cbc:TaxExemptionReasonCode>{code}</cbc:TaxExemptionReasonCode>"
                ),
            );
            let errors = validate(&xml).unwrap();
            assert!(
                errors.iter().any(|error| error.starts_with("BR-CL-22:")),
                "invalid VATEX code {code} must fail BR-CL-22: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_br_cl_22_applies_to_credit_notes() {
        let xml = as_peppol_credit_note(
            &VALID_CREDIT_NOTE.replace(
                "<cbc:ID>S</cbc:ID>",
                "<cbc:ID>E</cbc:ID><cbc:TaxExemptionReasonCode>VATEX-EU-NOT-A-CODE</cbc:TaxExemptionReasonCode>",
            ),
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("BR-CL-22:")),
            "CreditNote VATEX code outside the CEF list must fail BR-CL-22: {errors:?}"
        );
    }

    #[test]
    fn peppol_br_o_11_rejects_not_subject_vat_breakdown_mixed_with_other_categories() {
        let mixed_subtotal = "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"EUR\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>";
        let not_subject = VALID
            .replacen("<cbc:ID>S</cbc:ID>", "<cbc:ID>O</cbc:ID>", 1)
            .replacen("<cbc:Percent>19</cbc:Percent>", "", 1);
        let xml = as_peppol_credit_note(&not_subject.replace(
            "</cac:TaxTotal>",
            &format!("{mixed_subtotal}</cac:TaxTotal>"),
        ));
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.starts_with("BR-O-11:")));
    }

    #[test]
    fn peppol_br_o_11_allows_only_not_subject_vat_breakdown() {
        let xml = as_peppol_credit_note(
            &VALID
                .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>O</cbc:ID>")
                .replace("<cbc:Percent>19</cbc:Percent>", ""),
        );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|error| error.starts_with("BR-O-11:")));
        assert!(
            !errors.iter().any(|error| error.starts_with("BR-48:")),
            "BR-48 must allow category O without Percent: {errors:?}"
        );
    }

    #[test]
    fn wrong_tax_subtotal_tax_amount_is_reported() {
        let xml = VALID.replace(
            "<cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount>",
            "<cbc:TaxAmount currencyID=\"EUR\">18.00</cbc:TaxAmount>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("не соответствует расчёту VAT"))
        );
    }

    #[test]
    fn wrong_taxable_base_is_reported() {
        let xml = VALID.replace(
            "<cbc:TaxableAmount currencyID=\"EUR\">100.00</cbc:TaxableAmount>",
            "<cbc:TaxableAmount currencyID=\"EUR\">99.00</cbc:TaxableAmount>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("не совпадает с рассчитанной налоговой базой"))
        );
    }

    #[test]
    fn equivalent_rate_decimals_form_one_vat_group() {
        let xml = VALID
            .replace(
                "<cbc:Percent>19</cbc:Percent>",
                "<cbc:Percent>19.00</cbc:Percent>",
            )
            .replace(
                "</cac:InvoiceLine>",
                "</cac:InvoiceLine><cac:InvoiceLine><cbc:ID>2</cbc:ID><cbc:InvoicedQuantity unitCode=\"C62\">1</cbc:InvoicedQuantity><cbc:LineExtensionAmount currencyID=\"EUR\">50.00</cbc:LineExtensionAmount><cac:Item><cac:ClassifiedTaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:ClassifiedTaxCategory></cac:Item><cac:Price><cbc:PriceAmount currencyID=\"EUR\">50.00</cbc:PriceAmount></cac:Price></cac:InvoiceLine>",
            )
            .replace(
                "<cbc:TaxableAmount currencyID=\"EUR\">100.00</cbc:TaxableAmount>",
                "<cbc:TaxableAmount currencyID=\"EUR\">150.00</cbc:TaxableAmount>",
            )
            .replace(
                "<cbc:LineExtensionAmount currencyID=\"EUR\">100.00</cbc:LineExtensionAmount>\n    <cbc:TaxExclusiveAmount",
                "<cbc:LineExtensionAmount currencyID=\"EUR\">150.00</cbc:LineExtensionAmount>\n    <cbc:TaxExclusiveAmount",
            )
            .replace(
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">100.00</cbc:TaxExclusiveAmount>",
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">150.00</cbc:TaxExclusiveAmount>",
            )
            .replace(
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">119.00</cbc:TaxInclusiveAmount>",
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">178.50</cbc:TaxInclusiveAmount>",
            )
            .replace(
                "<cbc:PayableAmount currencyID=\"EUR\">119.00</cbc:PayableAmount>",
                "<cbc:PayableAmount currencyID=\"EUR\">178.50</cbc:PayableAmount>",
            )
            .replace(
                "<cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount>",
                "<cbc:TaxAmount currencyID=\"EUR\">28.50</cbc:TaxAmount>",
            );
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn document_allowance_reduces_matching_vat_base() {
        let xml = VALID
            .replace(
                "  <cac:TaxTotal>",
                "  <cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge>\n  <cac:TaxTotal>",
            )
            .replace(
                "<cbc:TaxableAmount currencyID=\"EUR\">100.00</cbc:TaxableAmount>",
                "<cbc:TaxableAmount currencyID=\"EUR\">90.00</cbc:TaxableAmount>",
            )
            .replace(
                "<cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount>",
                "<cbc:TaxAmount currencyID=\"EUR\">17.10</cbc:TaxAmount>",
            )
            .replace(
                "<cbc:LineExtensionAmount currencyID=\"EUR\">100.00</cbc:LineExtensionAmount>\n    <cbc:TaxExclusiveAmount",
                "<cbc:LineExtensionAmount currencyID=\"EUR\">100.00</cbc:LineExtensionAmount>\n    <cbc:AllowanceTotalAmount currencyID=\"EUR\">10.00</cbc:AllowanceTotalAmount>\n    <cbc:TaxExclusiveAmount",
            )
            .replace(
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">100.00</cbc:TaxExclusiveAmount>",
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">90.00</cbc:TaxExclusiveAmount>",
            )
            .replace(
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">119.00</cbc:TaxInclusiveAmount>",
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">107.10</cbc:TaxInclusiveAmount>",
            )
            .replace(
                "<cbc:PayableAmount currencyID=\"EUR\">119.00</cbc:PayableAmount>",
                "<cbc:PayableAmount currencyID=\"EUR\">107.10</cbc:PayableAmount>",
            );
        assert!(
            validate(&xml).unwrap().is_empty(),
            "{:?}",
            validate(&xml).unwrap()
        );
    }

    #[test]
    fn unsupported_vat_category_is_reported() {
        let xml = VALID.replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>X</cbc:ID>");
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("неподдерживаемая VAT-категория: X"))
        );
    }

    #[test]
    fn standard_vat_category_requires_positive_rate() {
        let xml = VALID.replace(
            "<cbc:Percent>19</cbc:Percent>",
            "<cbc:Percent>0</cbc:Percent>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("для VAT-категории S ставка должна быть больше нуля"))
        );
    }

    #[test]
    fn zero_rate_vat_category_rejects_positive_rate() {
        let xml = VALID
            .replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>Z</cbc:ID>")
            .replace(
                "<cbc:Percent>19</cbc:Percent>",
                "<cbc:Percent>5</cbc:Percent>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("для VAT-категории Z ставка должна быть равна нулю"))
        );
    }

    #[test]
    fn not_subject_to_vat_category_forbids_rate() {
        let xml = VALID.replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>O</cbc:ID>");
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("для VAT-категории O ставка Percent не допускается"))
        );
    }

    #[test]
    fn standard_category_requires_rate_on_invoice_line() {
        let xml = VALID.replace("<cbc:Percent>19</cbc:Percent>", "");
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("отсутствует ставка Percent"))
        );
    }

    #[test]
    fn tax_scheme_must_be_vat() {
        let xml = VALID.replace("<cbc:ID>VAT</cbc:ID>", "<cbc:ID>GST</cbc:ID>");
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("TaxScheme/ID должен быть VAT"))
        );
    }

    #[test]
    fn missing_invoice_line_tax_category_is_reported() {
        let xml = VALID.replace(
            "<cac:ClassifiedTaxCategory>\n        <cbc:ID>S</cbc:ID>\n        <cbc:Percent>19</cbc:Percent>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:ClassifiedTaxCategory>",
            "",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("отсутствует Item/ClassifiedTaxCategory"))
        );
    }

    #[test]
    fn document_allowance_charge_requires_vat_category() {
        let xml = VALID.replace(
            "  <cac:TaxTotal>",
            "  <cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount></cac:AllowanceCharge>\n  <cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("Document AllowanceCharge 1: отсутствует TaxCategory"))
        );
    }

    #[test]
    fn invoice_line_allowance_charge_inherits_line_vat_category() {
        let xml = VALID.replace(
            "</cac:InvoiceLine>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount></cac:AllowanceCharge></cac:InvoiceLine>",
        );
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn zero_rate_categories_accept_zero_and_reject_negative_rates() {
        let mut errors = Vec::new();
        validate_tax_category(
            Some("AE"),
            Some("0.00"),
            Some("VAT"),
            "test",
            true,
            &mut errors,
        );
        assert!(errors.is_empty());

        validate_tax_category(
            Some("AE"),
            Some("-0.01"),
            Some("VAT"),
            "test",
            true,
            &mut errors,
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("ставка VAT не может быть отрицательной"))
        );
    }

    #[test]
    fn supported_vat_categories_follow_their_rate_rules() {
        let mut errors = Vec::new();

        for code in ["AE", "E", "G", "K", "Z"] {
            validate_tax_category(
                Some(code),
                Some("0.00"),
                Some("VAT"),
                "test",
                true,
                &mut errors,
            );
        }

        for code in ["L", "M"] {
            validate_tax_category(
                Some(code),
                Some("0"),
                Some("VAT"),
                "test",
                true,
                &mut errors,
            );
            validate_tax_category(
                Some(code),
                Some("5.5"),
                Some("VAT"),
                "test",
                true,
                &mut errors,
            );
        }

        validate_tax_category(Some("O"), None, Some("VAT"), "test", true, &mut errors);
        validate_tax_category(
            Some("S"),
            Some("20"),
            Some("VAT"),
            "test",
            true,
            &mut errors,
        );

        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn italian_split_payment_code_is_not_enabled_without_italian_profile() {
        let mut errors = Vec::new();
        validate_tax_category(Some("B"), Some("0"), Some("VAT"), "test", true, &mut errors);
        assert!(
            errors
                .iter()
                .any(|error| error.contains("неподдерживаемая VAT-категория: B"))
        );
    }

    #[test]
    fn tax_subtotal_amount_mismatch_is_reported() {
        let xml = VALID.replace(
            "</cac:TaxTotal>",
            "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"EUR\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"EUR\">18.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("сумма TaxSubtotal TaxAmount"))
        );
    }

    #[test]
    fn tax_subtotal_required_structure_is_reported() {
        let xml = VALID.replace(
            "</cac:TaxTotal>",
            "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"EUR\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount><cac:TaxCategory><cbc:Percent>invalid-rate</cbc:Percent></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("отсутствует код VAT TaxCategory/ID"))
        );
        assert!(errors.iter().any(|error| error.contains("TaxScheme/ID")));
        assert!(
            errors
                .iter()
                .any(|error| error.contains("некорректная ставка"))
        );
    }

    #[test]
    fn tax_subtotal_sum_overflow_is_reported() {
        let xml = VALID.replace(
            "</cac:TaxTotal>",
            "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"EUR\">1.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"EUR\">92233720368547758.07</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal><cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"EUR\">1.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"EUR\">0.01</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal>",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("переполнение при суммировании TaxSubtotal"))
        );
    }

    #[test]
    fn duplicate_document_currency_tax_totals_are_rejected() {
        let totals = vec![
            TaxTotalData {
                tax_amount: Some(Money {
                    amount_cents: 1900,
                    currency: Some("EUR".to_string()),
                }),
                subtotals: vec![],
            },
            TaxTotalData {
                tax_amount: Some(Money {
                    amount_cents: 1900,
                    currency: Some("EUR".to_string()),
                }),
                subtotals: vec![],
            },
        ];

        assert!(document_tax_amount(&totals, Some("EUR")).is_err());
    }

    #[test]
    fn tax_total_without_currency_is_not_selectable() {
        let totals = vec![TaxTotalData {
            tax_amount: Some(Money {
                amount_cents: 1900,
                currency: None,
            }),
            subtotals: vec![],
        }];

        assert!(document_tax_amount(&totals, Some("EUR")).is_err());
    }

    #[test]
    fn multiple_tax_totals_without_matching_currency_are_ambiguous() {
        let totals = vec![
            TaxTotalData {
                tax_amount: Some(Money {
                    amount_cents: 1900,
                    currency: None,
                }),
                subtotals: vec![],
            },
            TaxTotalData {
                tax_amount: Some(Money {
                    amount_cents: 2050,
                    currency: Some("USD".to_string()),
                }),
                subtotals: vec![],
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
    fn complete_monetary_totals_reconcile_with_allowance_charge_prepaid_and_rounding() {
        let xml = VALID
            .replace(
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">100.00</cbc:TaxExclusiveAmount>",
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">95.00</cbc:TaxExclusiveAmount>",
            )
            .replace(
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">119.00</cbc:TaxInclusiveAmount>",
                "<cbc:TaxInclusiveAmount currencyID=\"EUR\">114.00</cbc:TaxInclusiveAmount>",
            )
            .replace(
                "<cbc:PayableAmount currencyID=\"EUR\">119.00</cbc:PayableAmount>",
                "<cbc:PayableAmount currencyID=\"EUR\">110.01</cbc:PayableAmount>",
            )
            .replace(
                "</cac:LegalMonetaryTotal>",
                "<cbc:AllowanceTotalAmount currencyID=\"EUR\">10.00</cbc:AllowanceTotalAmount><cbc:ChargeTotalAmount currencyID=\"EUR\">5.00</cbc:ChargeTotalAmount><cbc:PrepaidAmount currencyID=\"EUR\">4.00</cbc:PrepaidAmount><cbc:PayableRoundingAmount currencyID=\"EUR\">0.01</cbc:PayableRoundingAmount></cac:LegalMonetaryTotal>",
            );

        assert!(validate(&xml).unwrap().is_empty());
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
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0</cbc:CustomizationID>",
                "<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0</cbc:CustomizationID>",
            )
            .replace(
                "<cac:TaxTotal>",
                "<cac:PrepaidPayment><cbc:ID>X</cbc:ID><cbc:PaidAmount currencyID=\"EUR\">10.00</cbc:PaidAmount><cbc:InstructionID>Payment by third party</cbc:InstructionID></cac:PrepaidPayment><cac:TaxTotal>",
            )
            .replace("\">119.00</cbc:PayableAmount>", "\">129.00</cbc:PayableAmount>");
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn peppol_invoice_enforces_payee_and_payment_group_cardinality() {
        let fragment = concat!(
            "<cac:PayeeParty><cac:PartyLegalEntity/></cac:PayeeParty>",
            "<cac:PaymentMeans>",
            "<cac:PayeeFinancialAccount><cac:FinancialInstitutionBranch/></cac:PayeeFinancialAccount>",
            "<cac:PaymentMandate><cac:PayerFinancialAccount/></cac:PaymentMandate>",
            "</cac:PaymentMeans>",
            "<cac:PaymentTerms/>"
        );
        let xml = peppol_invoice_with_endpoint_ids(true, true)
            .replace("</Invoice>", &format!("{fragment}</Invoice>"));
        let errors = validate(&xml).unwrap();

        for rule in ["R255", "R256", "R257", "R258", "R259", "R260"] {
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "missing expected {rule} cardinality finding: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_credit_note_enforces_payee_and_payment_group_cardinality() {
        let fragment = concat!(
            "<cac:PayeeParty><cac:PartyLegalEntity/></cac:PayeeParty>",
            "<cac:PaymentMeans>",
            "<cac:PayeeFinancialAccount><cac:FinancialInstitutionBranch/></cac:PayeeFinancialAccount>",
            "<cac:PaymentMandate><cac:PayerFinancialAccount/></cac:PaymentMandate>",
            "</cac:PaymentMeans>",
            "<cac:PaymentTerms/>"
        );
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("</ubl:CreditNote>", &format!("{fragment}</ubl:CreditNote>"));
        let errors = validate(&xml).unwrap();

        for rule in ["R187", "R188", "R189", "R190", "R191", "R192"] {
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "missing expected {rule} cardinality finding: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_payee_and_payment_group_cardinality_accepts_exactly_one_child() {
        let fragment = concat!(
            "<cac:PayeeParty>",
            "<cac:PartyName><cbc:Name>Payee</cbc:Name></cac:PartyName>",
            "<cac:PartyLegalEntity><cbc:CompanyID>PAYEE-1</cbc:CompanyID></cac:PartyLegalEntity>",
            "</cac:PayeeParty>",
            "<cac:PaymentMeans>",
            "<cac:PayeeFinancialAccount>",
            "<cbc:ID>ACCOUNT-1</cbc:ID>",
            "<cac:FinancialInstitutionBranch><cbc:ID>BRANCH-1</cbc:ID></cac:FinancialInstitutionBranch>",
            "</cac:PayeeFinancialAccount>",
            "<cac:PaymentMandate><cac:PayerFinancialAccount><cbc:ID>PAYER-1</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>",
            "</cac:PaymentMeans>",
            "<cac:PaymentTerms><cbc:Note>Terms</cbc:Note></cac:PaymentTerms>"
        );

        let invoice = peppol_invoice_with_endpoint_ids(true, true)
            .replace("</Invoice>", &format!("{fragment}</Invoice>"));
        let invoice_errors = validate(&invoice).unwrap();
        for rule in ["R255", "R256", "R257", "R258", "R259", "R260"] {
            assert!(
                !invoice_errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "valid Invoice group must satisfy {rule}: {invoice_errors:?}"
            );
        }

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("</ubl:CreditNote>", &format!("{fragment}</ubl:CreditNote>"));
        let credit_note_errors = validate(&credit_note).unwrap();
        for rule in ["R187", "R188", "R189", "R190", "R191", "R192"] {
            assert!(
                !credit_note_errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "valid CreditNote group must satisfy {rule}: {credit_note_errors:?}"
            );
        }
    }

    #[test]
    fn peppol_payee_and_payment_group_cardinality_rejects_duplicate_children() {
        let fragment = concat!(
            "<cac:PayeeParty>",
            "<cac:PartyName><cbc:Name>Payee A</cbc:Name></cac:PartyName>",
            "<cac:PartyName><cbc:Name>Payee B</cbc:Name></cac:PartyName>",
            "<cac:PartyLegalEntity><cbc:CompanyID>A</cbc:CompanyID><cbc:CompanyID>B</cbc:CompanyID></cac:PartyLegalEntity>",
            "</cac:PayeeParty>",
            "<cac:PaymentMeans>",
            "<cac:PayeeFinancialAccount>",
            "<cbc:ID>ACCOUNT-A</cbc:ID><cbc:ID>ACCOUNT-B</cbc:ID>",
            "<cac:FinancialInstitutionBranch><cbc:ID>BRANCH-A</cbc:ID><cbc:ID>BRANCH-B</cbc:ID></cac:FinancialInstitutionBranch>",
            "</cac:PayeeFinancialAccount>",
            "<cac:PaymentMandate><cac:PayerFinancialAccount><cbc:ID>PAYER-A</cbc:ID><cbc:ID>PAYER-B</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>",
            "</cac:PaymentMeans>",
            "<cac:PaymentTerms><cbc:Note>Terms A</cbc:Note><cbc:Note>Terms B</cbc:Note></cac:PaymentTerms>"
        );

        let invoice = peppol_invoice_with_endpoint_ids(true, true)
            .replace("</Invoice>", &format!("{fragment}</Invoice>"));
        let invoice_errors = validate(&invoice).unwrap();
        for rule in ["R255", "R256", "R257", "R258", "R259", "R260"] {
            assert!(
                invoice_errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "duplicate Invoice child must trigger {rule}: {invoice_errors:?}"
            );
        }

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace("</ubl:CreditNote>", &format!("{fragment}</ubl:CreditNote>"));
        let credit_note_errors = validate(&credit_note).unwrap();
        for rule in ["R187", "R188", "R189", "R190", "R191", "R192"] {
            assert!(
                credit_note_errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "duplicate CreditNote child must trigger {rule}: {credit_note_errors:?}"
            );
        }
    }
    #[test]
    fn tax_subtotal_rejects_missing_and_duplicate_tax_category_structure() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let missing = base
            .replace("<cac:TaxCategory>", "<cac:RemovedTaxCategory>")
            .replace("</cac:TaxCategory>", "</cac:RemovedTaxCategory>");
        let errors = validate(&missing).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxSubtotal должен содержать ровно один cac:TaxCategory")
                    && error.contains("найдено 0")
            }),
            "missing TaxCategory must be rejected: {errors:?}"
        );

        let duplicate = base.replace(
            "</cac:TaxCategory>",
            "</cac:TaxCategory><cac:TaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
        );
        let errors = validate(&duplicate).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxSubtotal должен содержать ровно один cac:TaxCategory")
                    && error.contains("найдено 2")
            }),
            "duplicate TaxCategory must be rejected: {errors:?}"
        );
    }

    #[test]
    fn tax_category_rejects_duplicate_scheme_and_singleton_identifiers() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let duplicate_scheme = base.replace(
            "</cac:TaxCategory>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
        );
        let errors = validate(&duplicate_scheme).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxCategory должен содержать ровно один cac:TaxScheme")
                    && error.contains("найдено 2")
            }),
            "duplicate TaxScheme must be rejected: {errors:?}"
        );

        let duplicate_category_id =
            base.replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>S</cbc:ID><cbc:ID>S</cbc:ID>");
        let errors = validate(&duplicate_category_id).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxCategory допускает не более одного cbc:ID")
            }),
            "duplicate TaxCategory/ID must be rejected: {errors:?}"
        );

        let duplicate_scheme_id = base.replace(
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
        );
        let errors = validate(&duplicate_scheme_id).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("TaxScheme допускает не более одного cbc:ID")
            }),
            "duplicate TaxScheme/ID must be rejected: {errors:?}"
        );
    }

    #[test]
    fn peppol_tax_subtotal_cardinality_covers_invoice_and_credit_note_contexts() {
        let cases = [
            (as_peppol_invoice(VALID), "R270", "R271", "R272"),
            (
                as_peppol_credit_note(VALID_CREDIT_NOTE),
                "R202",
                "R203",
                "R204",
            ),
        ];

        for (xml, scheme_rule, category_rule, taxable_rule) in cases {
            let missing_taxable = remove_first_element(&xml, "cbc:TaxableAmount");
            let errors = validate(&missing_taxable).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{taxable_rule}"))),
                "missing TaxableAmount must trigger {taxable_rule}: {errors:?}"
            );

            let duplicate_taxable = duplicate_first_element(&xml, "cbc:TaxableAmount");
            let errors = validate(&duplicate_taxable).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{taxable_rule}"))),
                "duplicate TaxableAmount must trigger {taxable_rule}: {errors:?}"
            );

            let missing_category_id = xml.replace("<cbc:ID>S</cbc:ID>", "");
            let errors = validate(&missing_category_id).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{category_rule}"))),
                "missing TaxCategory/ID must trigger {category_rule}: {errors:?}"
            );

            let duplicate_category_id =
                xml.replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>S</cbc:ID><cbc:ID>S</cbc:ID>");
            let errors = validate(&duplicate_category_id).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{category_rule}"))),
                "duplicate TaxCategory/ID must trigger {category_rule}: {errors:?}"
            );

            let rewrite_tax_subtotal_scheme_id = |source: &str, replacement: &str| {
                let subtotal_start = source
                    .find("<cac:TaxSubtotal")
                    .expect("fixture must contain root TaxSubtotal");
                let subtotal_content_start = source[subtotal_start..]
                    .find('>')
                    .map(|offset| subtotal_start + offset + 1)
                    .expect("TaxSubtotal opening tag must be closed");
                let subtotal_end = source[subtotal_content_start..]
                    .find("</cac:TaxSubtotal>")
                    .map(|offset| subtotal_content_start + offset)
                    .expect("TaxSubtotal must be closed");
                let category_start = source[subtotal_content_start..subtotal_end]
                    .find("<cac:TaxCategory")
                    .map(|offset| subtotal_content_start + offset)
                    .expect("TaxSubtotal must contain TaxCategory");
                let category_end = source[category_start..subtotal_end]
                    .find("</cac:TaxCategory>")
                    .map(|offset| category_start + offset)
                    .expect("TaxCategory must be closed");
                let scheme_start = source[category_start..category_end]
                    .find("<cac:TaxScheme")
                    .map(|offset| category_start + offset)
                    .expect("TaxCategory must contain TaxScheme");
                let scheme_content_start = source[scheme_start..]
                    .find('>')
                    .map(|offset| scheme_start + offset + 1)
                    .expect("TaxScheme opening tag must be closed");
                let scheme_end = source[scheme_content_start..category_end]
                    .find("</cac:TaxScheme>")
                    .map(|offset| scheme_content_start + offset)
                    .expect("TaxScheme must be closed");
                let id_start = source[scheme_content_start..scheme_end]
                    .find("<cbc:ID")
                    .map(|offset| scheme_content_start + offset)
                    .expect("TaxScheme must contain cbc:ID");
                let id_end = source[id_start..scheme_end]
                    .find("</cbc:ID>")
                    .map(|offset| id_start + offset + "</cbc:ID>".len())
                    .expect("TaxScheme cbc:ID must be closed");
                let mut result = source.to_owned();
                result.replace_range(id_start..id_end, replacement);
                result
            };

            let missing_scheme_id = rewrite_tax_subtotal_scheme_id(&xml, "");
            let errors = validate(&missing_scheme_id).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))),
                "missing TaxScheme/ID must trigger {scheme_rule}: {errors:?}"
            );

            let duplicate_scheme_id =
                rewrite_tax_subtotal_scheme_id(&xml, "<cbc:ID>VAT</cbc:ID><cbc:ID>VAT</cbc:ID>");
            let errors = validate(&duplicate_scheme_id).unwrap();
            assert!(
                errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))),
                "duplicate TaxScheme/ID must trigger {scheme_rule}: {errors:?}"
            );

            let missing_category = xml
                .replace("<cac:TaxCategory>", "<cac:RemovedTaxCategory>")
                .replace("</cac:TaxCategory>", "</cac:RemovedTaxCategory>");
            let errors = validate(&missing_category).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{category_rule}"))),
                "absent TaxCategory is outside the {category_rule} Schematron context: {errors:?}"
            );
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))),
                "absent TaxCategory must not trigger {scheme_rule}: {errors:?}"
            );

            let missing_scheme = xml
                .replace("<cac:TaxScheme>", "<cac:RemovedTaxScheme>")
                .replace("</cac:TaxScheme>", "</cac:RemovedTaxScheme>");
            let errors = validate(&missing_scheme).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))),
                "absent TaxScheme is outside the {scheme_rule} Schematron context: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_tax_subtotal_cardinality_does_not_apply_to_non_peppol_documents() {
        for (xml, rule) in [(VALID, "R272"), (VALID_CREDIT_NOTE, "R204")] {
            let missing_taxable_amount = remove_first_element(xml, "cbc:TaxableAmount");
            let errors = validate(&missing_taxable_amount).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                "non-Peppol document must not trigger {rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_tax_subtotal_cardinality_checks_each_root_subtotal_independently() {
        let xml = peppol_invoice_with_endpoint_ids(true, true);
        let additional_subtotal = concat!(
            "<cac:TaxSubtotal>",
            "<cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
            "</cac:TaxCategory></cac:TaxSubtotal>"
        );
        let xml = xml.replace(
            "</cac:TaxTotal>",
            &format!("{additional_subtotal}</cac:TaxTotal>"),
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R272")),
            "the second root TaxSubtotal must be checked independently: {errors:?}"
        );
    }

    #[test]
    fn delivery_cardinality_differs_between_ubl_and_peppol_profiles() {
        let peppol_invoice = peppol_invoice_with_endpoint_ids(true, true);
        let repeated_peppol_invoice =
            peppol_invoice.replace("</Invoice>", "<cac:Delivery/><cac:Delivery/></Invoice>");
        let errors = validate(&repeated_peppol_invoice).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PEPPOL-STRUCTURE-CARDINALITY")
                    && error.contains("cac:Delivery")
                    && error.contains("найдено 2")
            }),
            "Peppol Invoice must reject repeated Delivery groups: {errors:?}"
        );

        let repeated_ubl_invoice =
            VALID.replace("</Invoice>", "<cac:Delivery/><cac:Delivery/></Invoice>");
        let errors = validate(&repeated_ubl_invoice).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-STRUCTURE-CARDINALITY")),
            "base UBL/XRechnung syntax permits repeated Delivery groups: {errors:?}"
        );

        let peppol_credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery/><cac:Delivery/></ubl:CreditNote>",
        );
        let errors = validate(&peppol_credit_note).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PEPPOL-STRUCTURE-CARDINALITY")
                    && error.contains("cac:Delivery")
                    && error.contains("найдено 2")
            }),
            "Peppol CreditNote must reject repeated Delivery groups: {errors:?}"
        );

        let duplicate_location = peppol_invoice.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation/><cac:DeliveryLocation/></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_location).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("Delivery допускает не более одного cac:DeliveryLocation")
            }),
            "duplicate DeliveryLocation must be rejected: {errors:?}"
        );

        let duplicate_address = peppol_invoice.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address/><cac:Address/></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_address).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("DeliveryLocation допускает не более одного cac:Address")
            }),
            "duplicate DeliveryLocation/Address must be rejected: {errors:?}"
        );
    }

    #[test]
    fn peppol_delivery_address_enforces_country_and_child_cardinality() {
        let base = peppol_invoice_with_endpoint_ids(true, true);

        let missing_country = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address/></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&missing_country).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R237")),
            "Peppol Invoice Delivery Address must contain exactly one Country: {errors:?}"
        );

        let duplicate_country = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_country).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R237")),
            "duplicate Delivery Address Country must be rejected: {errors:?}"
        );

        let missing_country_code = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:Country/></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&missing_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R238")),
            "Delivery Address Country must contain one IdentificationCode: {errors:?}"
        );

        let duplicate_country_code = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R238")),
            "Delivery Address Country must reject duplicate IdentificationCode: {errors:?}"
        );

        let duplicate_optional_child = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cbc:StreetName>One</cbc:StreetName><cbc:StreetName>Two</cbc:StreetName><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_optional_child).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("Delivery/cac:DeliveryLocation/cac:Address")
                    && error.contains("cbc:StreetName")
            }),
            "duplicate optional Delivery Address child must be rejected: {errors:?}"
        );

        let duplicate_location_id = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cbc:ID>LOC-1</cbc:ID><cbc:ID>LOC-2</cbc:ID><cac:Address><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_location_id).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("DeliveryLocation") && error.contains("не более одного cbc:ID")
            }),
            "DeliveryLocation must not repeat ID: {errors:?}"
        );

        let duplicate_address_line = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:AddressLine><cbc:Line>One</cbc:Line></cac:AddressLine><cac:AddressLine><cbc:Line>Two</cbc:Line></cac:AddressLine><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_address_line).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("Delivery Address допускает не более одного cac:AddressLine")
            }),
            "Delivery Address must not repeat AddressLine: {errors:?}"
        );

        let duplicate_line = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:AddressLine><cbc:Line>One</cbc:Line><cbc:Line>Two</cbc:Line></cac:AddressLine><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_line).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("Delivery Address/cac:AddressLine")
                    && error.contains("ровно один cbc:Line")
            }),
            "Delivery AddressLine must not repeat Line: {errors:?}"
        );

        let missing_address_line_value = base.replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:AddressLine/></cac:Address></cac:DeliveryLocation></cac:Delivery></Invoice>",
        );
        let errors = validate(&missing_address_line_value).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("Delivery Address/cac:AddressLine")
                    && error.contains("ровно один cbc:Line")
            }),
            "AddressLine must contain exactly one Line: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address/></cac:DeliveryLocation></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R181")),
            "Peppol CreditNote Delivery Address must contain exactly one Country: {errors:?}"
        );

        let credit_note_missing_country_code = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:Country/></cac:Address></cac:DeliveryLocation></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&credit_note_missing_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R182")),
            "CreditNote Delivery Address Country must contain one IdentificationCode: {errors:?}"
        );

        let credit_note_duplicate_country = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&credit_note_duplicate_country).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R181")),
            "duplicate CreditNote Delivery Address Country must be rejected: {errors:?}"
        );

        let credit_note_duplicate_country_code = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&credit_note_duplicate_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R182")),
            "duplicate CreditNote Delivery Address IdentificationCode must be rejected: {errors:?}"
        );

        let credit_note_valid_delivery = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryLocation><cac:Address><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation><cac:DeliveryParty><cac:PartyName><cbc:Name>Delivery recipient</cbc:Name></cac:PartyName></cac:DeliveryParty></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&credit_note_valid_delivery).unwrap();
        assert!(
            !errors.iter().any(|error| {
                ["R181", "R182", "R183"]
                    .iter()
                    .any(|rule| error.contains(&format!("PEPPOL-EN16931-{rule}")))
            }),
            "valid CreditNote Delivery groups must pass R181/R182/R183: {errors:?}"
        );
    }

    #[test]
    fn peppol_delivery_party_requires_exactly_one_party_name() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryParty/></cac:Delivery></Invoice>",
        );
        let errors = validate(&invoice).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R239")),
            "Peppol Invoice DeliveryParty must contain one PartyName: {errors:?}"
        );

        let duplicate_invoice = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</Invoice>",
            "<cac:Delivery><cac:DeliveryParty><cac:PartyName/><cac:PartyName/></cac:DeliveryParty></cac:Delivery></Invoice>",
        );
        let errors = validate(&duplicate_invoice).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R239")),
            "duplicate DeliveryParty PartyName must be rejected: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryParty/></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&credit_note).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R183")),
            "Peppol CreditNote DeliveryParty must contain one PartyName: {errors:?}"
        );

        let duplicate_credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:Delivery><cac:DeliveryParty><cac:PartyName/><cac:PartyName/></cac:DeliveryParty></cac:Delivery></ubl:CreditNote>",
        );
        let errors = validate(&duplicate_credit_note).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R183")),
            "duplicate CreditNote DeliveryParty PartyName must be rejected: {errors:?}"
        );
    }

    #[test]
    fn tax_groups_reject_invalid_parent_contexts() {
        let base = peppol_invoice_with_endpoint_ids(true, true);
        let misplaced_subtotal = base.replace(
            "</Invoice>",
            "<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount></cac:TaxSubtotal></Invoice>",
        );
        let errors = validate(&misplaced_subtotal).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains(
                    "TaxSubtotal должен быть непосредственным дочерним элементом cac:TaxTotal или cac:WithholdingTaxTotal",
                )
            }),
            "TaxSubtotal outside TaxTotal must be rejected: {errors:?}"
        );

        let misplaced_party_tax_scheme = base.replace(
            "</Invoice>",
            "<cac:PartyTaxScheme><cbc:CompanyID>DE123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></Invoice>",
        );
        let errors = validate(&misplaced_party_tax_scheme).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PartyTaxScheme должен быть непосредственным дочерним элементом")
            }),
            "PartyTaxScheme outside Party context must be rejected: {errors:?}"
        );

        let wrong_namespace_subtotal_parent = base.replace(
            "</Invoice>",
            r#"<bad:TaxTotal xmlns:bad="urn:wrong"><cac:TaxSubtotal><cbc:TaxAmount currencyID="EUR">0.00</cbc:TaxAmount></cac:TaxSubtotal></bad:TaxTotal></Invoice>"#,
        );
        let errors = validate(&wrong_namespace_subtotal_parent).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains(
                    "TaxSubtotal должен быть непосредственным дочерним элементом cac:TaxTotal или cac:WithholdingTaxTotal",
                )
            }),
            "TaxSubtotal under a same-local-name parent in a foreign namespace must be rejected: {errors:?}"
        );

        let wrong_namespace_party_parent = base.replace(
            "</Invoice>",
            r#"<bad:Party xmlns:bad="urn:wrong"><cac:PartyTaxScheme><cbc:CompanyID>DE123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></bad:Party></Invoice>"#,
        );
        let errors = validate(&wrong_namespace_party_parent).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("PartyTaxScheme должен быть непосредственным дочерним элементом")
            }),
            "PartyTaxScheme under a same-local-name Party in a foreign namespace must be rejected: {errors:?}"
        );

        let line_level_delivery =
            VALID.replacen("</cac:InvoiceLine>", "<cac:Delivery/></cac:InvoiceLine>", 1);
        let errors = validate(&line_level_delivery).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("cac:Delivery должен быть дочерним элементом")),
            "UBL InvoiceLine may contain Delivery groups: {errors:?}"
        );

        let credit_line_tax_total = VALID_CREDIT_NOTE.replacen(
            "</cac:CreditNoteLine>",
            "<cac:TaxTotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount></cac:TaxTotal></cac:CreditNoteLine>",
            1,
        );
        let errors = validate(&credit_line_tax_total).unwrap();
        assert!(
            !errors.iter().any(
                |error| error.contains("cac:TaxTotal имеет недопустимый родительский контекст")
            ),
            "UBL CreditNoteLine may contain TaxTotal: {errors:?}"
        );

        let root_withholding_tax_total = base.replace(
            "</Invoice>",
            "<cac:WithholdingTaxTotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount></cac:WithholdingTaxTotal></Invoice>",
        );
        let errors = validate(&root_withholding_tax_total).unwrap();
        let has_invalid_withholding_parent = errors.iter().any(|error| {
            error.contains("UBL-STRUCTURE-PARENT:") && error.contains("WithholdingTaxTotal")
        });
        assert!(
            !has_invalid_withholding_parent,
            "UBL 2.1 Invoice may contain a document-level WithholdingTaxTotal: {errors:?}"
        );

        let credit_line_withholding = VALID_CREDIT_NOTE.replacen(
            "</cac:CreditNoteLine>",
            "<cac:WithholdingTaxTotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount></cac:WithholdingTaxTotal></cac:CreditNoteLine>",
            1,
        );
        let errors = validate(&credit_line_withholding).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("cac:WithholdingTaxTotal имеет недопустимый родительский контекст")
            }),
            "UBL 2.1 CreditNoteLine does not define WithholdingTaxTotal: {errors:?}"
        );

        let line_level_tax_total = base.replacen(
            "</cac:InvoiceLine>",
            "<cac:TaxTotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount></cac:TaxTotal></cac:InvoiceLine>",
            1,
        );
        let errors = validate(&line_level_tax_total).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.contains("cac:TaxTotal имеет недопустимый родительский контекст")
            }),
            "InvoiceLine may contain a TaxTotal in UBL 2.1: {errors:?}"
        );

        let item_price_extension_tax_total = VALID.replacen(
            "</cac:InvoiceLine>",
            "<cac:ItemPriceExtension><cbc:Amount currencyID=\"EUR\">100.00</cbc:Amount><cac:TaxTotal><cbc:TaxAmount currencyID=\"EUR\">19.00</cbc:TaxAmount></cac:TaxTotal></cac:ItemPriceExtension></cac:InvoiceLine>",
            1,
        );
        let errors = validate(&item_price_extension_tax_total).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.contains("cac:TaxTotal имеет недопустимый родительский контекст")
            }),
            "UBL ItemPriceExtension may contain a TaxTotal: {errors:?}"
        );

        let allowance_tax_total = VALID.replace(
            "</Invoice>",
            "<cac:AllowanceCharge><cac:TaxTotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount></cac:TaxTotal></cac:AllowanceCharge></Invoice>",
        );
        let errors = validate(&allowance_tax_total).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.contains("cac:TaxTotal имеет недопустимый родительский контекст")
            }),
            "UBL AllowanceCharge may contain a TaxTotal: {errors:?}"
        );

        let line_level_withholding_tax = base.replacen(
            "</cac:InvoiceLine>",
            concat!(
                "<cac:WithholdingTaxTotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount>",
                "<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount>",
                "<cac:TaxCategory><cbc:ID>IRF</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>",
                "</cac:TaxSubtotal></cac:WithholdingTaxTotal></cac:InvoiceLine>"
            ),
            1,
        );
        let errors = validate(&line_level_withholding_tax).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.contains("UBL-STRUCTURE-PARENT:")
                    && (error.contains("WithholdingTaxTotal") || error.contains("TaxSubtotal"))
            }),
            "InvoiceLine/WithholdingTaxTotal/TaxSubtotal is a valid UBL 2.1 structure: {errors:?}"
        );

        let misplaced_tax_total = base.replacen(
            "</cac:Party>",
            "<cac:TaxTotal><cbc:TaxAmount currencyID=\"EUR\">0.00</cbc:TaxAmount></cac:TaxTotal></cac:Party>",
            1,
        );
        let errors = validate(&misplaced_tax_total).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("cac:TaxTotal имеет недопустимый родительский контекст")
            }),
            "TaxTotal nested under Party must be rejected: {errors:?}"
        );

        let misplaced_delivery = base.replacen("</cac:Party>", "<cac:Delivery/></cac:Party>", 1);
        let errors = validate(&misplaced_delivery).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("cac:Delivery должен быть дочерним элементом корня Invoice/CreditNote или строки документа")
            }),
            "Delivery nested under Party must be rejected: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let misplaced_credit_note_delivery =
            credit_note.replacen("</cac:Party>", "<cac:Delivery/></cac:Party>", 1);
        let errors = validate(&misplaced_credit_note_delivery).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains("cac:Delivery должен быть дочерним элементом корня Invoice/CreditNote или строки документа")
            }),
            "CreditNote Delivery nested under Party must be rejected: {errors:?}"
        );

        let misplaced_representative =
            base.replace("</cac:Party>", "<cac:TaxRepresentativeParty/></cac:Party>");
        let errors = validate(&misplaced_representative).unwrap();
        assert!(
            errors.iter().any(|error| {
                error.contains(
                    "TaxRepresentativeParty должен быть непосредственным дочерним элементом корня",
                )
            }),
            "TaxRepresentativeParty outside document root must be rejected: {errors:?}"
        );
    }

    #[test]
    fn peppol_rejects_line_level_delivery_but_base_ubl_allows_it() {
        let peppol_invoice = peppol_invoice_with_endpoint_ids(true, true).replacen(
            "</cac:InvoiceLine>",
            "<cac:Delivery/><cac:Delivery/></cac:InvoiceLine>",
            1,
        );
        let errors = validate(&peppol_invoice).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("UBL-CR-550:")),
            "Peppol InvoiceLine Delivery must be rejected: {errors:?}"
        );

        let peppol_credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replacen(
            "</cac:CreditNoteLine>",
            "<cac:Delivery/></cac:CreditNoteLine>",
            1,
        );
        let errors = validate(&peppol_credit_note).unwrap();
        assert!(
            errors.iter().any(|error| error.starts_with("UBL-CR-550:")),
            "Peppol CreditNoteLine Delivery must be rejected: {errors:?}"
        );

        let generic_ubl_invoice =
            VALID.replacen("</cac:InvoiceLine>", "<cac:Delivery/></cac:InvoiceLine>", 1);
        let errors = validate(&generic_ubl_invoice).unwrap();
        assert!(
            !errors.iter().any(|error| error.starts_with("UBL-CR-550:")),
            "base UBL InvoiceLine Delivery must remain accepted: {errors:?}"
        );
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
fn parse_cents_accepts_xml_schema_decimal_sign_and_trailing_point() {
    assert_eq!(parse_cents("+1.00"), Some(100));
    assert_eq!(parse_cents("1."), Some(100));
    assert_eq!(parse_cents("-1."), Some(-100));
}

#[test]
fn parse_cents_rejects_invalid_decimal_lexical_forms() {
    for value in ["", ".50", "--1.00", "1.000", "1.2.3", " 1.00 ", "١.٠٠"] {
        assert_eq!(
            parse_cents(value),
            None,
            "accepted invalid amount: {value:?}"
        );
    }
}

#[test]
fn fmt_i64_boundaries() {
    assert_eq!(fmt(i64::MAX), "92233720368547758.07");
    assert_eq!(fmt(i64::MIN), "-92233720368547758.08");
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_reference_period_tests {
    use super::*;

    test_fixture!(VALID, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn edit_first_line(xml: &str, line_element: &str, edit: impl FnOnce(&str) -> String) -> String {
        let opening = format!("<cac:{line_element}>");
        let start = xml.find(&opening).expect("line opening tag must exist");
        let closing = format!("</cac:{line_element}>");
        let end_start = xml[start..]
            .find(&closing)
            .expect("line closing tag must exist")
            + start;
        let end = end_start + closing.len();
        format!("{}{}{}", &xml[..start], edit(&xml[start..end]), &xml[end..])
    }

    fn remove_first_element(xml: &str, element: &str) -> String {
        let opening = format!("<{element}");
        let start = xml.find(&opening).expect("element opening tag must exist");
        let opening_end = xml[start..]
            .find('>')
            .expect("element start tag must close")
            + start
            + 1;
        let closing = format!("</{element}>");
        let closing_start = xml[opening_end..]
            .find(&closing)
            .expect("element closing tag must exist")
            + opening_end;
        let end = closing_start + closing.len();
        format!("{}{}", &xml[..start], &xml[end..])
    }

    fn duplicate_first_element(xml: &str, element: &str) -> String {
        let opening = format!("<{element}");
        let start = xml.find(&opening).expect("element opening tag must exist");
        let opening_end = xml[start..]
            .find('>')
            .expect("element start tag must close")
            + start
            + 1;
        let closing = format!("</{element}>");
        let closing_start = xml[opening_end..]
            .find(&closing)
            .expect("element closing tag must exist")
            + opening_end;
        let end = closing_start + closing.len();
        let fragment = &xml[start..end];
        format!("{}{}{}", &xml[..end], fragment, &xml[end..])
    }

    fn as_peppol_invoice(xml: &str) -> String {
        xml.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    fn as_peppol_credit_note(xml: &str) -> String {
        xml.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    fn peppol_invoice_with_endpoint_ids(seller: bool, buyer: bool) -> String {
        let xml = VALID
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace("<cac:Item>", "<cac:Item><cbc:Name>Test item</cbc:Name>");
        let seller_endpoint = if seller {
            "<cbc:EndpointID schemeID=\"EM\">seller@example.test</cbc:EndpointID>\n      "
        } else {
            ""
        };
        let buyer_endpoint = if buyer {
            "<cbc:EndpointID schemeID=\"EM\">buyer@example.test</cbc:EndpointID>\n      "
        } else {
            ""
        };
        xml.replace(
            "<cac:AccountingSupplierParty>\n    <cac:Party>\n",
            &format!("<cac:AccountingSupplierParty>\n    <cac:Party>\n      {seller_endpoint}"),
        )
        .replace(
            "<cac:AccountingCustomerParty>\n    <cac:Party>\n",
            &format!("<cac:AccountingCustomerParty>\n    <cac:Party>\n      {buyer_endpoint}"),
        )
        .replace(
            "</cac:PostalAddress>",
            "<cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country>\n      </cac:PostalAddress>",
        )
    }

    #[test]
    fn peppol_r061_requires_mandate_reference_for_direct_debit_invoice_and_credit_note() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true)
            .replace(
                "</Invoice>",
                "<cac:PaymentMeans><cbc:PaymentMeansCode>59</cbc:PaymentMeansCode></cac:PaymentMeans></Invoice>",
            );
        let invoice_errors = validate(&invoice).unwrap();
        assert!(
            invoice_errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R061"))
        );

        let invoice_with_mandate = invoice.replace(
            "</cac:PaymentMeans>",
            "<cac:PaymentMandate><cbc:ID>MANDATE-001</cbc:ID></cac:PaymentMandate></cac:PaymentMeans>",
        );
        let mandate_errors = validate(&invoice_with_mandate).unwrap();
        assert!(
            !mandate_errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R061"))
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            "<cac:PaymentMeans><cbc:PaymentMeansCode>49</cbc:PaymentMeansCode></cac:PaymentMeans></ubl:CreditNote>",
        );
        let credit_note_errors = validate(&credit_note).unwrap();
        assert!(
            credit_note_errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R061"))
        );
    }

    #[test]
    fn peppol_r080_rejects_multiple_project_references_on_invoice_and_credit_note() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</Invoice>",
            concat!(
                "<cac:AdditionalDocumentReference><cbc:ID>P-1</cbc:ID><cbc:DocumentTypeCode>50</cbc:DocumentTypeCode></cac:AdditionalDocumentReference>",
                "<cac:AdditionalDocumentReference><cbc:ID>P-2</cbc:ID><cbc:DocumentTypeCode>50</cbc:DocumentTypeCode></cac:AdditionalDocumentReference>",
                "</Invoice>"
            ),
        );
        assert!(
            validate(&invoice)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R080"))
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</ubl:CreditNote>",
            concat!(
                "<cac:AdditionalDocumentReference><cbc:ID>P-1</cbc:ID><cbc:DocumentTypeCode>50</cbc:DocumentTypeCode></cac:AdditionalDocumentReference>",
                "<cac:AdditionalDocumentReference><cbc:ID>P-2</cbc:ID><cbc:DocumentTypeCode>50</cbc:DocumentTypeCode></cac:AdditionalDocumentReference>",
                "</ubl:CreditNote>"
            ),
        );
        assert!(
            validate(&credit_note)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R080"))
        );
    }

    #[test]
    fn peppol_allowance_charge_tax_cardinality_is_exact_for_invoice_and_credit_note() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);
        let missing_category = invoice.replace(
            "</Invoice>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount></cac:AllowanceCharge></Invoice>",
        );
        let errors = validate(&missing_category).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R231")),
            "Invoice AllowanceCharge must contain one TaxCategory: {errors:?}"
        );

        let duplicate_category = invoice.replace(
            "</Invoice>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge></Invoice>",
        );
        let errors = validate(&duplicate_category).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R231")),
            "Invoice AllowanceCharge must reject duplicate TaxCategory: {errors:?}"
        );

        let missing_category_id = invoice.replace(
            "</Invoice>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount><cac:TaxCategory><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge></Invoice>",
        );
        let errors = validate(&missing_category_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R234")),
            "Invoice AllowanceCharge TaxCategory must contain one ID: {errors:?}"
        );

        let duplicate_category_id = invoice.replace(
            "</Invoice>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge></Invoice>",
        );
        let errors = validate(&duplicate_category_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R234")),
            "Invoice AllowanceCharge TaxCategory must reject duplicate IDs: {errors:?}"
        );

        let missing_scheme_id = invoice.replace(
            "</Invoice>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme/></cac:TaxCategory></cac:AllowanceCharge></Invoice>",
        );
        let errors = validate(&missing_scheme_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R233")),
            "Invoice AllowanceCharge TaxScheme must contain one ID: {errors:?}"
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let missing_credit_category = credit_note.replace(
            "</ubl:CreditNote>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount></cac:AllowanceCharge></ubl:CreditNote>",
        );
        let errors = validate(&missing_credit_category).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R162")),
            "CreditNote AllowanceCharge must contain one TaxCategory: {errors:?}"
        );
    }

    #[test]
    fn peppol_allowance_tax_category_and_scheme_cardinality_covers_both_documents() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);

        let valid_category = "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>";
        let missing_category_id = "<cac:TaxCategory><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>";
        let duplicate_category_id = "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>";
        let missing_scheme_id = "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme/></cac:TaxCategory>";
        let duplicate_scheme_id = "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>";
        let allowance = |categories: &str| {
            format!(
                "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">0.00</cbc:Amount>{categories}</cac:AllowanceCharge>"
            )
        };
        let append = |base: &str, closing: &str, fragment: &str| {
            base.replace(closing, &format!("{fragment}{closing}"))
        };

        for (document, closing, category_rule, scheme_rule, id_rule) in [
            (&invoice, "</Invoice>", "R231", "R233", "R234"),
            (&credit_note, "</ubl:CreditNote>", "R162", "R164", "R165"),
        ] {
            let valid = append(document, closing, &allowance(valid_category));
            let valid_errors = validate(&valid).unwrap();
            for rule in [category_rule, scheme_rule, id_rule] {
                assert!(
                    !valid_errors
                        .iter()
                        .any(|error| error.contains(&format!("PEPPOL-EN16931-{rule}"))),
                    "{rule} must accept exactly one child: {valid_errors:?}"
                );
            }

            let missing_category = append(document, closing, &allowance(""));
            assert!(
                validate(&missing_category)
                    .unwrap()
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{category_rule}"))),
                "{category_rule} must reject a missing TaxCategory"
            );

            let duplicate_categories = append(
                document,
                closing,
                &allowance(&format!("{valid_category}{valid_category}")),
            );
            assert!(
                validate(&duplicate_categories)
                    .unwrap()
                    .iter()
                    .any(|error| error.contains(&format!("PEPPOL-EN16931-{category_rule}"))),
                "{category_rule} must reject duplicate TaxCategory children"
            );

            for (fragment, description) in [
                (missing_category_id, "missing TaxCategory/ID"),
                (duplicate_category_id, "duplicate TaxCategory/ID"),
            ] {
                let xml = append(document, closing, &allowance(fragment));
                assert!(
                    validate(&xml)
                        .unwrap()
                        .iter()
                        .any(|error| error.contains(&format!("PEPPOL-EN16931-{id_rule}"))),
                    "{id_rule} must reject {description}"
                );
            }

            for (fragment, description) in [
                (missing_scheme_id, "missing TaxScheme/ID"),
                (duplicate_scheme_id, "duplicate TaxScheme/ID"),
            ] {
                let xml = append(document, closing, &allowance(fragment));
                assert!(
                    validate(&xml)
                        .unwrap()
                        .iter()
                        .any(|error| error.contains(&format!("PEPPOL-EN16931-{scheme_rule}"))),
                    "{scheme_rule} must reject {description}"
                );
            }
        }
    }

    #[test]
    fn peppol_invoice_line_item_cardinality_covers_nested_groups() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);

        let missing_price = edit_first_line(&invoice, "InvoiceLine", |line| {
            remove_first_element(line, "cac:Price")
        });
        let errors = validate(&missing_price).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R249"))
        );

        let duplicate_price = edit_first_line(&invoice, "InvoiceLine", |line| {
            duplicate_first_element(line, "cac:Price")
        });
        let errors = validate(&duplicate_price).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R249"))
        );

        let missing_quantity = edit_first_line(&invoice, "InvoiceLine", |line| {
            remove_first_element(line, "cbc:InvoicedQuantity")
        });
        let errors = validate(&missing_quantity).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R250"))
        );

        let duplicate_quantity = edit_first_line(&invoice, "InvoiceLine", |line| {
            duplicate_first_element(line, "cbc:InvoicedQuantity")
        });
        let errors = validate(&duplicate_quantity).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R250"))
        );

        let missing_item_name = edit_first_line(&invoice, "InvoiceLine", |line| {
            remove_first_element(line, "cbc:Name")
        });
        let errors = validate(&missing_item_name).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R248"))
        );

        let duplicate_item_name = edit_first_line(&invoice, "InvoiceLine", |line| {
            duplicate_first_element(line, "cbc:Name")
        });
        let errors = validate(&duplicate_item_name).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R248"))
        );

        let duplicate_classified_category = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace(
                "</cac:ClassifiedTaxCategory>",
                "</cac:ClassifiedTaxCategory><cac:ClassifiedTaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:ClassifiedTaxCategory>",
            )
        });
        let errors = validate(&duplicate_classified_category).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R242"))
        );

        let missing_tax_scheme_id = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace("<cbc:ID>VAT</cbc:ID>", "")
        });
        let errors = validate(&missing_tax_scheme_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R244"))
        );

        let duplicate_tax_scheme_id = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace(
                "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
                "<cac:TaxScheme><cbc:ID>VAT</cbc:ID><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
            )
        });
        let errors = validate(&duplicate_tax_scheme_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R244"))
        );

        let missing_category_id = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace("<cbc:ID>S</cbc:ID>", "")
        });
        let errors = validate(&missing_category_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R245"))
        );

        let duplicate_category_id = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>S</cbc:ID><cbc:ID>S</cbc:ID>")
        });
        let errors = validate(&duplicate_category_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R245"))
        );

        let missing_property_value = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace(
                "</cac:Item>",
                "<cac:AdditionalItemProperty><cbc:Name>Colour</cbc:Name></cac:AdditionalItemProperty></cac:Item>",
            )
        });
        let errors = validate(&missing_property_value).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R241"))
        );

        let duplicate_property_value = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace(
                "</cac:Item>",
                "<cac:AdditionalItemProperty><cbc:Value>Red</cbc:Value><cbc:Value>Blue</cbc:Value></cac:AdditionalItemProperty></cac:Item>",
            )
        });
        let errors = validate(&duplicate_property_value).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R241"))
        );

        let missing_classification_code = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace("</cac:Item>", "<cac:CommodityClassification/></cac:Item>")
        });
        let errors = validate(&missing_classification_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R246"))
        );

        let missing_origin_country_code = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace("</cac:Item>", "<cac:OriginCountry/></cac:Item>")
        });
        let errors = validate(&missing_origin_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R247"))
        );
    }

    #[test]
    fn peppol_credit_note_line_item_cardinality_covers_required_groups() {
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);

        let missing_item = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            remove_first_element(line, "cac:Item")
        });
        let errors = validate(&missing_item).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R168"))
        );

        let missing_price = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            remove_first_element(line, "cac:Price")
        });
        let errors = validate(&missing_price).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R177"))
        );

        let missing_quantity = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            remove_first_element(line, "cbc:CreditedQuantity")
        });
        let errors = validate(&missing_quantity).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R178"))
        );

        let missing_line_amount = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            remove_first_element(line, "cbc:LineExtensionAmount")
        });
        let errors = validate(&missing_line_amount).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R179"))
        );

        let missing_classified_category = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            remove_first_element(line, "cac:ClassifiedTaxCategory")
        });
        let errors = validate(&missing_classified_category).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R170"))
        );

        let missing_property_value = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace(
                "</cac:Item>",
                "<cac:AdditionalItemProperty><cbc:Name>Colour</cbc:Name></cac:AdditionalItemProperty></cac:Item>",
            )
        });
        let errors = validate(&missing_property_value).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R169"))
        );

        let missing_tax_scheme_id = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace("<cbc:ID>VAT</cbc:ID>", "")
        });
        let errors = validate(&missing_tax_scheme_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R172"))
        );

        let missing_category_id = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace("<cbc:ID>S</cbc:ID>", "")
        });
        let errors = validate(&missing_category_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R173"))
        );

        let missing_classification_code = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace("</cac:Item>", "<cac:CommodityClassification/></cac:Item>")
        });
        let errors = validate(&missing_classification_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R174"))
        );

        let missing_origin_country_code = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace("</cac:Item>", "<cac:OriginCountry/></cac:Item>")
        });
        let errors = validate(&missing_origin_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R175"))
        );

        let missing_item_name = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            remove_first_element(line, "cbc:Name")
        });
        let errors = validate(&missing_item_name).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R176"))
        );
    }

    #[test]
    fn peppol_invoice_line_cardinality_covers_missing_and_duplicate_nested_contexts() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true);

        let missing_classified_category = edit_first_line(&invoice, "InvoiceLine", |line| {
            remove_first_element(line, "cac:ClassifiedTaxCategory")
        });
        let errors = validate(&missing_classified_category).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R242")),
            "InvoiceLine Item without ClassifiedTaxCategory must trigger R242: {errors:?}"
        );

        let duplicate_classification_code = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace(
                "</cac:Item>",
                "<cac:CommodityClassification><cbc:ItemClassificationCode>ABC</cbc:ItemClassificationCode><cbc:ItemClassificationCode>DEF</cbc:ItemClassificationCode></cac:CommodityClassification></cac:Item>",
            )
        });
        let errors = validate(&duplicate_classification_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R246")),
            "CommodityClassification with duplicate ItemClassificationCode must trigger R246: {errors:?}"
        );

        let duplicate_origin_country_code = edit_first_line(&invoice, "InvoiceLine", |line| {
            line.replace(
                "</cac:Item>",
                "<cac:OriginCountry><cbc:IdentificationCode>DE</cbc:IdentificationCode><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:OriginCountry></cac:Item>",
            )
        });
        let errors = validate(&duplicate_origin_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R247")),
            "OriginCountry with duplicate IdentificationCode must trigger R247: {errors:?}"
        );

        let errors = validate(&invoice).unwrap();
        assert!(
            !errors.iter().any(|error| {
                error.contains("PEPPOL-EN16931-R246") || error.contains("PEPPOL-EN16931-R247")
            }),
            "Absent optional CommodityClassification and OriginCountry contexts must not trigger R246/R247: {errors:?}"
        );
    }

    #[test]
    fn peppol_credit_note_line_cardinality_rejects_duplicate_children() {
        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE);

        let duplicate_item = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            duplicate_first_element(line, "cac:Item")
        });
        let errors = validate(&duplicate_item).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R168")),
            "Duplicate CreditNoteLine Item must trigger R168: {errors:?}"
        );

        let duplicate_property_value = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace(
                "</cac:Item>",
                "<cac:AdditionalItemProperty><cbc:Value>Red</cbc:Value><cbc:Value>Blue</cbc:Value></cac:AdditionalItemProperty></cac:Item>",
            )
        });
        let errors = validate(&duplicate_property_value).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R169")),
            "AdditionalItemProperty with duplicate Value must trigger R169: {errors:?}"
        );

        let duplicate_classified_category = edit_first_line(
            &credit_note,
            "CreditNoteLine",
            |line| {
                line.replace(
                    "</cac:Item>",
                    "<cac:ClassifiedTaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:ClassifiedTaxCategory></cac:Item>",
                )
            },
        );
        let errors = validate(&duplicate_classified_category).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R170")),
            "Duplicate ClassifiedTaxCategory must trigger R170: {errors:?}"
        );

        let duplicate_tax_scheme_id = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace(
                "<cbc:ID>VAT</cbc:ID>",
                "<cbc:ID>VAT</cbc:ID><cbc:ID>VAT</cbc:ID>",
            )
        });
        let errors = validate(&duplicate_tax_scheme_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R172")),
            "Duplicate ClassifiedTaxCategory TaxScheme ID must trigger R172: {errors:?}"
        );

        let duplicate_category_id = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            line.replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>S</cbc:ID><cbc:ID>S</cbc:ID>")
        });
        let errors = validate(&duplicate_category_id).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R173")),
            "Duplicate ClassifiedTaxCategory ID must trigger R173: {errors:?}"
        );

        let duplicate_classification_code = edit_first_line(
            &credit_note,
            "CreditNoteLine",
            |line| {
                line.replace(
                    "</cac:Item>",
                    "<cac:CommodityClassification><cbc:ItemClassificationCode>ABC</cbc:ItemClassificationCode><cbc:ItemClassificationCode>DEF</cbc:ItemClassificationCode></cac:CommodityClassification></cac:Item>",
                )
            },
        );
        let errors = validate(&duplicate_classification_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R174")),
            "Duplicate ItemClassificationCode must trigger R174: {errors:?}"
        );

        let duplicate_origin_country_code = edit_first_line(
            &credit_note,
            "CreditNoteLine",
            |line| {
                line.replace(
                    "</cac:Item>",
                    "<cac:OriginCountry><cbc:IdentificationCode>DE</cbc:IdentificationCode><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:OriginCountry></cac:Item>",
                )
            },
        );
        let errors = validate(&duplicate_origin_country_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R175")),
            "Duplicate OriginCountry IdentificationCode must trigger R175: {errors:?}"
        );

        let duplicate_item_name = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            duplicate_first_element(line, "cbc:Name")
        });
        let errors = validate(&duplicate_item_name).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R176")),
            "Duplicate Item Name must trigger R176: {errors:?}"
        );

        let duplicate_price = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            duplicate_first_element(line, "cac:Price")
        });
        let errors = validate(&duplicate_price).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R177")),
            "Duplicate CreditNoteLine Price must trigger R177: {errors:?}"
        );

        let duplicate_quantity = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            duplicate_first_element(line, "cbc:CreditedQuantity")
        });
        let errors = validate(&duplicate_quantity).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R178")),
            "Duplicate CreditedQuantity must trigger R178: {errors:?}"
        );

        let duplicate_line_amount = edit_first_line(&credit_note, "CreditNoteLine", |line| {
            duplicate_first_element(line, "cbc:LineExtensionAmount")
        });
        let errors = validate(&duplicate_line_amount).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R179")),
            "Duplicate CreditNoteLine LineExtensionAmount must trigger R179: {errors:?}"
        );
    }

    #[test]
    fn peppol_r100_and_r101_validate_invoice_and_credit_note_line_document_references() {
        let invoice_multiple = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</cac:InvoiceLine>",
            concat!(
                "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode></cac:DocumentReference>",
                "<cac:DocumentReference><cbc:ID>OBJ-2</cbc:ID><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode></cac:DocumentReference>",
                "</cac:InvoiceLine>"
            ),
        );
        assert!(
            validate(&invoice_multiple)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R100"))
        );

        let invoice_wrong_type = peppol_invoice_with_endpoint_ids(true, true).replace(
            "</cac:InvoiceLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID><cbc:DocumentTypeCode>380</cbc:DocumentTypeCode></cac:DocumentReference></cac:InvoiceLine>",
        );
        assert!(
            validate(&invoice_wrong_type)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R101"))
        );

        let credit_note_wrong_type = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "</cac:CreditNoteLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID><cbc:DocumentTypeCode>380</cbc:DocumentTypeCode></cac:DocumentReference></cac:CreditNoteLine>",
        );
        assert!(
            validate(&credit_note_wrong_type)
                .unwrap()
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R101"))
        );
    }

    #[test]
    fn peppol_external_reference_uri_cardinality_is_exactly_one() {
        let invoice_base = peppol_invoice_with_endpoint_ids(true, true);
        let valid_invoice_uri = invoice_base.replace(
            "</Invoice>",
            "<cac:AdditionalDocumentReference><cbc:ID>SUPPORT-1</cbc:ID><cac:Attachment><cac:ExternalReference><cbc:URI>https://one.example</cbc:URI></cac:ExternalReference></cac:Attachment></cac:AdditionalDocumentReference></Invoice>",
        );
        let errors = validate(&valid_invoice_uri).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R230")),
            "Invoice ExternalReference with one URI must be accepted: {errors:?}"
        );

        let missing_invoice_uri = invoice_base.replace(
            "</Invoice>",
            "<cac:AdditionalDocumentReference><cbc:ID>SUPPORT-1</cbc:ID><cac:Attachment><cac:ExternalReference/></cac:Attachment></cac:AdditionalDocumentReference></Invoice>",
        );
        let errors = validate(&missing_invoice_uri).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R230")),
            "Invoice ExternalReference must contain exactly one URI: {errors:?}"
        );

        let duplicate_invoice_uri = invoice_base.replace(
            "</Invoice>",
            "<cac:AdditionalDocumentReference><cbc:ID>SUPPORT-1</cbc:ID><cac:Attachment><cac:ExternalReference><cbc:URI>https://one.example</cbc:URI><cbc:URI>https://two.example</cbc:URI></cac:ExternalReference></cac:Attachment></cac:AdditionalDocumentReference></Invoice>",
        );
        let errors = validate(&duplicate_invoice_uri).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R230")),
            "Invoice ExternalReference must reject duplicate URI: {errors:?}"
        );

        let credit_base = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let valid_credit_uri = credit_base.replace(
            "</ubl:CreditNote>",
            "<cac:AdditionalDocumentReference><cbc:ID>SUPPORT-1</cbc:ID><cac:Attachment><cac:ExternalReference><cbc:URI>https://one.example</cbc:URI></cac:ExternalReference></cac:Attachment></cac:AdditionalDocumentReference></ubl:CreditNote>",
        );
        let errors = validate(&valid_credit_uri).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R161")),
            "CreditNote ExternalReference with one URI must be accepted: {errors:?}"
        );

        let missing_credit_uri = credit_base.replace(
            "</ubl:CreditNote>",
            "<cac:AdditionalDocumentReference><cbc:ID>SUPPORT-1</cbc:ID><cac:Attachment><cac:ExternalReference/></cac:Attachment></cac:AdditionalDocumentReference></ubl:CreditNote>",
        );
        let errors = validate(&missing_credit_uri).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R161")),
            "CreditNote ExternalReference must contain exactly one URI: {errors:?}"
        );

        let duplicate_credit_uri = credit_base.replace(
            "</ubl:CreditNote>",
            "<cac:AdditionalDocumentReference><cbc:ID>SUPPORT-1</cbc:ID><cac:Attachment><cac:ExternalReference><cbc:URI>https://one.example</cbc:URI><cbc:URI>https://two.example</cbc:URI></cac:ExternalReference></cac:Attachment></cac:AdditionalDocumentReference></ubl:CreditNote>",
        );
        let errors = validate(&duplicate_credit_uri).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R161")),
            "CreditNote ExternalReference must reject duplicate URI: {errors:?}"
        );
    }

    #[test]
    fn peppol_external_reference_uri_cardinality_does_not_apply_to_non_peppol_documents() {
        let documents = [
            (VALID, "</Invoice>", "R230"),
            (VALID_CREDIT_NOTE, "</ubl:CreditNote>", "R161"),
        ];

        for (xml, root_close, rule) in documents {
            let missing_uri = xml.replace(
                root_close,
                &format!(
                    "<cac:AdditionalDocumentReference><cac:Attachment><cac:ExternalReference/></cac:Attachment></cac:AdditionalDocumentReference>{root_close}"
                ),
            );
            assert_ne!(missing_uri, xml, "test fixture root must be replaced");
            let errors = validate(&missing_uri).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| { error.starts_with(&format!("PEPPOL-EN16931-{rule}:")) }),
                "non-Peppol document must not trigger {rule} for a missing URI: {errors:?}"
            );

            let duplicate_uri = xml.replace(
                root_close,
                &format!(
                    "<cac:AdditionalDocumentReference><cac:Attachment><cac:ExternalReference><cbc:URI>https://one.example</cbc:URI><cbc:URI>https://two.example</cbc:URI></cac:ExternalReference></cac:Attachment></cac:AdditionalDocumentReference>{root_close}"
                ),
            );
            assert_ne!(duplicate_uri, xml, "test fixture root must be replaced");
            let errors = validate(&duplicate_uri).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| { error.starts_with(&format!("PEPPOL-EN16931-{rule}:")) }),
                "non-Peppol document must not trigger {rule} for duplicate URIs: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_billing_reference_cardinality_uses_document_specific_rules() {
        let invoice_base = peppol_invoice_with_endpoint_ids(true, true);
        let missing_invoice_reference =
            invoice_base.replace("</Invoice>", "<cac:BillingReference/></Invoice>");
        let errors = validate(&missing_invoice_reference).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R235")),
            "Invoice BillingReference must emit R235 when InvoiceDocumentReference is missing: {errors:?}"
        );

        let duplicate_invoice_references = invoice_base.replace(
            "</Invoice>",
            "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-1</cbc:ID></cac:InvoiceDocumentReference><cac:InvoiceDocumentReference><cbc:ID>INV-2</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference></Invoice>",
        );
        let errors = validate(&duplicate_invoice_references).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R235")),
            "Invoice BillingReference must emit R235 for duplicate InvoiceDocumentReference: {errors:?}"
        );

        let valid_invoice_reference = invoice_base.replace(
            "</Invoice>",
            "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-1</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference></Invoice>",
        );
        let errors = validate(&valid_invoice_reference).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R235")),
            "Invoice BillingReference with exactly one InvoiceDocumentReference must pass R235: {errors:?}"
        );

        let credit_base = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let missing_credit_reference = credit_base.replace(
            "</ubl:CreditNote>",
            "<cac:BillingReference/></ubl:CreditNote>",
        );
        let errors = validate(&missing_credit_reference).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R166")),
            "CreditNote BillingReference must emit R166 when InvoiceDocumentReference is missing: {errors:?}"
        );

        let duplicate_credit_references = credit_base.replace(
            "</ubl:CreditNote>",
            "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-1</cbc:ID></cac:InvoiceDocumentReference><cac:InvoiceDocumentReference><cbc:ID>INV-2</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference></ubl:CreditNote>",
        );
        let errors = validate(&duplicate_credit_references).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R166")),
            "CreditNote BillingReference must emit R166 for duplicate InvoiceDocumentReference: {errors:?}"
        );

        let valid_credit_reference = credit_base.replace(
            "</ubl:CreditNote>",
            "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-1</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference></ubl:CreditNote>",
        );
        let errors = validate(&valid_credit_reference).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R166")),
            "CreditNote BillingReference with exactly one InvoiceDocumentReference must pass R166: {errors:?}"
        );
    }

    #[test]
    fn peppol_line_document_reference_requires_exactly_one_document_type_code() {
        let invoice_base = peppol_invoice_with_endpoint_ids(true, true);
        let missing_invoice_code = invoice_base.replace(
            "</cac:InvoiceLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID></cac:DocumentReference></cac:InvoiceLine>",
        );
        let errors = validate(&missing_invoice_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R240")),
            "Invoice DocumentReference must contain one DocumentTypeCode: {errors:?}"
        );

        let duplicate_invoice_code = invoice_base.replace(
            "</cac:InvoiceLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode></cac:DocumentReference></cac:InvoiceLine>",
        );
        let errors = validate(&duplicate_invoice_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R240")),
            "Invoice DocumentReference must reject duplicate DocumentTypeCode: {errors:?}"
        );

        let credit_base = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let missing_credit_code = credit_base.replace(
            "</cac:CreditNoteLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID></cac:DocumentReference></cac:CreditNoteLine>",
        );
        let errors = validate(&missing_credit_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R167")),
            "CreditNote DocumentReference must contain one DocumentTypeCode: {errors:?}"
        );

        let duplicate_credit_code = credit_base.replace(
            "</cac:CreditNoteLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode></cac:DocumentReference></cac:CreditNoteLine>",
        );
        let errors = validate(&duplicate_credit_code).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R167")),
            "CreditNote DocumentReference must reject duplicate DocumentTypeCode: {errors:?}"
        );

        let valid_invoice_reference = invoice_base.replace(
            "</cac:InvoiceLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode></cac:DocumentReference></cac:InvoiceLine>",
        );
        let errors = validate(&valid_invoice_reference).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R240")),
            "Invoice DocumentReference with exactly one DocumentTypeCode must pass R240: {errors:?}"
        );

        let valid_credit_reference = credit_base.replace(
            "</cac:CreditNoteLine>",
            "<cac:DocumentReference><cbc:ID>OBJ-1</cbc:ID><cbc:DocumentTypeCode>130</cbc:DocumentTypeCode></cac:DocumentReference></cac:CreditNoteLine>",
        );
        let errors = validate(&valid_credit_reference).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R167")),
            "CreditNote DocumentReference with exactly one DocumentTypeCode must pass R167: {errors:?}"
        );

        let errors = validate(&invoice_base).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R240")),
            "Invoice without a DocumentReference must not trigger R240: {errors:?}"
        );

        let errors = validate(&credit_base).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R167")),
            "CreditNote without a DocumentReference must not trigger R167: {errors:?}"
        );
    }

    #[test]
    fn peppol_r110_and_r111_enforce_line_period_inside_document_period() {
        let invoice = peppol_invoice_with_endpoint_ids(true, true)
            .replace(
                "<cac:AccountingSupplierParty>",
                "<cac:InvoicePeriod><cbc:StartDate>2026-01-01</cbc:StartDate><cbc:EndDate>2026-01-31</cbc:EndDate></cac:InvoicePeriod><cac:AccountingSupplierParty>",
            )
            .replace(
                "</cac:InvoiceLine>",
                "<cac:InvoicePeriod><cbc:StartDate>2025-12-31</cbc:StartDate><cbc:EndDate>2026-02-01</cbc:EndDate></cac:InvoicePeriod></cac:InvoiceLine>",
            );
        let errors = validate(&invoice).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R110"))
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R111"))
        );

        let valid_invoice = invoice
            .replace(
                "<cbc:StartDate>2025-12-31</cbc:StartDate>",
                "<cbc:StartDate>2026-01-01</cbc:StartDate>",
            )
            .replace(
                "<cbc:EndDate>2026-02-01</cbc:EndDate>",
                "<cbc:EndDate>2026-01-31</cbc:EndDate>",
            );
        let valid_errors = validate(&valid_invoice).unwrap();
        assert!(
            !valid_errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R110")
                    || error.contains("PEPPOL-EN16931-R111"))
        );

        let credit_note = as_peppol_credit_note(VALID_CREDIT_NOTE)
            .replace(
                "<cac:AccountingSupplierParty>",
                "<cac:InvoicePeriod><cbc:StartDate>2026-01-01</cbc:StartDate><cbc:EndDate>2026-01-31</cbc:EndDate></cac:InvoicePeriod><cac:AccountingSupplierParty>",
            )
            .replace(
                "</cac:CreditNoteLine>",
                "<cac:InvoicePeriod><cbc:StartDate>2025-12-31</cbc:StartDate><cbc:EndDate>2026-02-01</cbc:EndDate></cac:InvoicePeriod></cac:CreditNoteLine>",
            );
        let credit_note_errors = validate(&credit_note).unwrap();
        assert!(
            credit_note_errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R110"))
        );
        assert!(
            credit_note_errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R111"))
        );
    }
}

#[cfg(all(test, test_fixtures_available))]
mod xrechnung_extension_fields_tests {
    use super::*;

    test_fixture!(VALID, "../test.xml");
    const STANDARD_ID: &str =
        "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0";
    const EXTENSION_ID: &str = "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0";

    fn as_extension(xml: &str) -> String {
        xml.replace(STANDARD_ID, EXTENSION_ID)
    }

    fn third_party_payment(id: &str, amount: &str, description: &str) -> String {
        format!(
            "<cac:PrepaidPayment><cbc:ID>{id}</cbc:ID><cbc:PaidAmount currencyID=\"EUR\">{amount}</cbc:PaidAmount><cbc:InstructionID>{description}</cbc:InstructionID></cac:PrepaidPayment>"
        )
    }

    fn sub_invoice_line(vat: &str) -> String {
        format!(
            "<cac:SubInvoiceLine><cbc:ID>1.1</cbc:ID><cbc:LineExtensionAmount currencyID=\"EUR\">100.00</cbc:LineExtensionAmount><cac:Item><cbc:Name>Sub item</cbc:Name>{vat}</cac:Item></cac:SubInvoiceLine>"
        )
    }

    fn valid_sub_line_vat() -> &'static str {
        "<cac:ClassifiedTaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>19</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:ClassifiedTaxCategory>"
    }

    #[test]
    fn valid_third_party_payment_has_all_required_fields() {
        let xml = as_extension(&VALID.replace(
            "<cac:TaxTotal>",
            &format!(
                "{}<cac:TaxTotal>",
                third_party_payment("Rent", "10.00", "Payment made by third party")
            ),
        ))
        .replace(
            "<cbc:PayableAmount currencyID=\"EUR\">119.00</cbc:PayableAmount>",
            "<cbc:PayableAmount currencyID=\"EUR\">129.00</cbc:PayableAmount>",
        );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DEX-")));
    }

    #[test]
    fn third_party_payment_requires_type() {
        let payment = "<cac:PrepaidPayment><cbc:PaidAmount currencyID=\"EUR\">10.00</cbc:PaidAmount><cbc:InstructionID>Payment by third party</cbc:InstructionID></cac:PrepaidPayment>";
        let xml =
            as_extension(&VALID.replace("<cac:TaxTotal>", &format!("{payment}<cac:TaxTotal>")));
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DEX-10:")));
    }

    #[test]
    fn third_party_payment_requires_description() {
        let payment = "<cac:PrepaidPayment><cbc:ID>Rent</cbc:ID><cbc:PaidAmount currencyID=\"EUR\">10.00</cbc:PaidAmount></cac:PrepaidPayment>";
        let xml =
            as_extension(&VALID.replace("<cac:TaxTotal>", &format!("{payment}<cac:TaxTotal>")));
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DEX-12:")));
    }

    #[test]
    fn third_party_payment_amount_requires_at_most_two_decimals() {
        let xml = as_extension(&VALID.replace(
            "<cac:TaxTotal>",
            &format!(
                "{}<cac:TaxTotal>",
                third_party_payment("Rent", "10.001", "Payment by third party")
            ),
        ));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("PaidAmount") && e.contains("некорректную денежную сумму"))
        );
    }

    #[test]
    fn third_party_payment_currency_must_match_invoice_currency() {
        let payment = "<cac:PrepaidPayment><cbc:ID>Rent</cbc:ID><cbc:PaidAmount currencyID=\"USD\">10.00</cbc:PaidAmount><cbc:InstructionID>Payment by third party</cbc:InstructionID></cac:PrepaidPayment>";
        let xml =
            as_extension(&VALID.replace("<cac:TaxTotal>", &format!("{payment}<cac:TaxTotal>")));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("PaidAmount") && e.contains("currencyID=USD"))
        );
    }

    #[test]
    fn sub_invoice_line_requires_exactly_one_vat_information_group() {
        let xml = as_extension(&VALID.replace(
            "<cac:InvoiceLine>",
            &format!("<cac:InvoiceLine>{}", sub_invoice_line("")),
        ));
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DEX-03:")));
    }

    #[test]
    fn sub_invoice_line_with_two_vat_groups_is_rejected() {
        let vat = valid_sub_line_vat();
        let xml = as_extension(&VALID.replace(
            "<cac:InvoiceLine>",
            &format!(
                "<cac:InvoiceLine>{}",
                sub_invoice_line(&format!("{vat}{vat}"))
            ),
        ));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|e| e.starts_with("BR-DEX-03:") && e.contains("найдено: 2"))
        );
    }

    #[test]
    fn sub_invoice_line_with_one_valid_vat_group_passes_extension_rule() {
        let xml = as_extension(&VALID.replace(
            "<cac:InvoiceLine>",
            &format!(
                "<cac:InvoiceLine>{}",
                sub_invoice_line(valid_sub_line_vat())
            ),
        ));
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DEX-03:")));
    }

    #[test]
    fn sub_invoice_line_extension_rules_do_not_apply_to_standard_profile() {
        let xml = VALID.replace(
            "<cac:InvoiceLine>",
            &format!("<cac:InvoiceLine>{}", sub_invoice_line("")),
        );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DEX-")));
    }
}

#[cfg(all(test, test_fixtures_available))]
mod xrechnung_conditional_fields_tests {
    use super::*;

    test_fixture!(VALID_XRECHNUNG, "../test.xml");

    #[test]
    fn delivery_address_requires_city_and_postcode() {
        let xml = VALID_XRECHNUNG.replace(
            "  <cac:PaymentMeans>",
            "  <cac:Delivery><cac:DeliveryLocation><cac:Address><cbc:StreetName>Main Street</cbc:StreetName></cac:Address></cac:DeliveryLocation></cac:Delivery>\n  <cac:PaymentMeans>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-10:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-11:")));
    }

    #[test]
    fn delivery_without_address_does_not_trigger_delivery_city_rules() {
        let xml = VALID_XRECHNUNG.replace(
            "  <cac:PaymentMeans>",
            "  <cac:Delivery><cbc:ActualDeliveryDate>2026-12-10</cbc:ActualDeliveryDate></cac:Delivery>\n  <cac:PaymentMeans>",
        );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-10:")));
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-11:")));
    }

    #[test]
    fn credit_transfer_requires_payee_financial_account() {
        let xml = VALID_XRECHNUNG.replace(
            "<cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>",
            "",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-23-a:")));
    }

    #[test]
    fn credit_transfer_rejects_card_and_direct_debit_groups() {
        let xml = VALID_XRECHNUNG.replace(
            "</cac:PayeeFinancialAccount>",
            "</cac:PayeeFinancialAccount>\n    <cac:CardAccount/>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-23-b:")));
    }

    #[test]
    fn card_payment_requires_card_group() {
        let xml = VALID_XRECHNUNG.replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
            "<cbc:PaymentMeansCode>48</cbc:PaymentMeansCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-24-a:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-24-b:")));
    }

    #[test]
    fn card_payment_with_only_card_group_passes_payment_group_rules() {
        let xml = VALID_XRECHNUNG
            .replace(
                "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
                "<cbc:PaymentMeansCode>48</cbc:PaymentMeansCode>",
            )
            .replace(
                "<cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>",
                "<cac:CardAccount/>",
            );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-24-")));
    }

    #[test]
    fn direct_debit_requires_mandate_and_identifiers() {
        let xml = VALID_XRECHNUNG.replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
            "<cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-25-a:")));
    }

    #[test]
    fn direct_debit_requires_creditor_identifier_and_debited_account() {
        let xml = VALID_XRECHNUNG.replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n    <cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>",
            "<cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>\n    <cac:PaymentMandate><cbc:ID>MANDATE-123</cbc:ID><cac:PayerFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>\n    <cac:PayeeFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayeeFinancialAccount>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-25-b:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-30:")));
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-31:")));
    }

    #[test]
    fn valid_direct_debit_groups_pass() {
        let xml = VALID_XRECHNUNG
            .replace(
                "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n    <cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>",
                "<cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>\n    <cac:PaymentMandate><cbc:ID>MANDATE-123</cbc:ID><cac:PayerFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>",
            )
            .replace(
                "<cac:PartyTaxScheme>",
                "<cac:PartyIdentification><cbc:ID schemeID=\"SEPA\">DE98ZZZ09999999999</cbc:ID></cac:PartyIdentification>\n      <cac:PartyTaxScheme>",
            );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-25-")));
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-30:")));
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-31:")));
    }

    #[test]
    fn payee_party_sepa_identifier_satisfies_br_de_30() {
        let xml = VALID_XRECHNUNG
            .replace(
                "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n    <cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>",
                "<cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>\n    <cac:PaymentMandate><cbc:ID>MANDATE-123</cbc:ID><cac:PayerFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>",
            )
            .replace(
                "  <cac:TaxTotal>",
                "  <cac:PayeeParty><cac:PartyIdentification><cbc:ID schemeID=\"SEPA\">DE98ZZZ09999999999</cbc:ID></cac:PartyIdentification></cac:PayeeParty>\n  <cac:TaxTotal>",
            );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-30:")));
    }

    #[test]
    fn direct_debit_rejects_card_group() {
        let xml = VALID_XRECHNUNG.replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n    <cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>",
            "<cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>\n    <cac:PaymentMandate><cbc:ID>MANDATE-123</cbc:ID><cac:PayerFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>\n    <cac:CardAccount/>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-25-b:")));
    }

    #[test]
    fn conditional_xrechnung_rules_do_not_apply_to_generic_en16931() {
        let xml = VALID_XRECHNUNG
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017",
            )
            .replace(
                "<cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>",
                "",
            );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-")));
    }
}

#[cfg(all(test, test_fixtures_available))]
mod xrechnung_mandatory_fields_tests {
    use super::*;

    test_fixture!(VALID_XRECHNUNG, "../test.xml");

    #[test]
    fn complete_xrechnung_standard_mandatory_fields_pass() {
        assert!(validate(VALID_XRECHNUNG).unwrap().is_empty());
    }

    #[test]
    fn missing_seller_city_and_postcode_are_reported() {
        let xml = VALID_XRECHNUNG
            .replace("<cbc:CityName>Berlin</cbc:CityName>", "")
            .replace("<cbc:PostalZone>10115</cbc:PostalZone>", "");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-3:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-4:")));
    }

    #[test]
    fn missing_seller_contact_fields_are_reported_individually() {
        let xml = VALID_XRECHNUNG
            .replace("<cbc:Name>Accounts</cbc:Name>", "")
            .replace("<cbc:Telephone>+49 30 123456</cbc:Telephone>", "")
            .replace(
                "<cbc:ElectronicMail>accounts@example.de</cbc:ElectronicMail>",
                "",
            );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-5:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-6:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-7:")));
    }

    #[test]
    fn missing_seller_contact_group_is_reported() {
        let xml = VALID_XRECHNUNG.replace(
            "<cac:Contact>\n        <cbc:Name>Accounts</cbc:Name>\n        <cbc:Telephone>+49 30 123456</cbc:Telephone>\n        <cbc:ElectronicMail>accounts@example.de</cbc:ElectronicMail>\n      </cac:Contact>\n",
            "",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-2:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-5:")));
    }

    #[test]
    fn missing_buyer_city_and_postcode_are_reported() {
        let xml = VALID_XRECHNUNG
            .replace("<cbc:CityName>Hamburg</cbc:CityName>", "")
            .replace("<cbc:PostalZone>20095</cbc:PostalZone>", "");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-8:")));
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-9:")));
    }

    #[test]
    fn missing_payment_instructions_are_reported() {
        let xml = VALID_XRECHNUNG.replace(
            "  <cac:PaymentMeans>\n    <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n    <cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>\n  </cac:PaymentMeans>\n",
            "",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-1:")));
    }

    #[test]
    fn payment_instructions_without_payment_means_code_are_reported() {
        let xml = VALID_XRECHNUNG.replace("<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>", "");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-1:")));
    }

    #[test]
    fn seller_tax_identifier_is_required_for_relevant_vat_categories() {
        let xml = VALID_XRECHNUNG.replace(
            "<cac:PartyTaxScheme>\n        <cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>\n",
            "",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-16:")));
    }

    #[test]
    fn tax_representative_satisfies_br_de_16_without_seller_tax_id() {
        let xml = VALID_XRECHNUNG
            .replace(
                "<cac:PartyTaxScheme>\n        <cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>\n",
                "",
            )
            .replace(
                "  <cac:TaxTotal>",
                "  <cac:TaxRepresentativeParty/>\n  <cac:TaxTotal>",
            );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-16:")));
    }

    #[test]
    fn br_de_rules_do_not_apply_to_generic_en16931_profile() {
        let xml = VALID_XRECHNUNG.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017",
        );
        let errors = validate(&xml).unwrap();
        assert!(!errors.iter().any(|e| e.starts_with("BR-DE-")));
    }

    #[test]
    fn xrechnung_extension_inherits_mandatory_standard_fields() {
        let xml = VALID_XRECHNUNG
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0",
            )
            .replace("<cbc:CityName>Berlin</cbc:CityName>", "");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|e| e.starts_with("BR-DE-3:")));
    }
}

#[cfg(all(test, test_fixtures_available))]
mod kosit_official_fixtures_tests {
    use super::*;

    const STANDARD_01_01: &str = include_str!("../tests/fixtures/kosit/01.01a-INVOICE_ubl.xml");
    const EXTENSION_04_01: &str = include_str!("../tests/fixtures/kosit/04.01a-INVOICE_ubl.xml");
    const EXTENSION_04_02: &str = include_str!("../tests/fixtures/kosit/04.02a-INVOICE_ubl.xml");
    const EXTENSION_05_01: &str = include_str!("../tests/fixtures/kosit/05.01a-INVOICE_ubl.xml");

    fn assert_official_fixture_is_accepted(name: &str, xml: &str) {
        let errors =
            validate(xml).unwrap_or_else(|error| panic!("{name}: XML parsing failed: {error}"));
        assert!(
            errors.is_empty(),
            "{name}: official positive KoSIT fixture was rejected:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn accepts_kosit_standard_business_case_01_01() {
        assert_official_fixture_is_accepted("01.01a-INVOICE_ubl.xml", STANDARD_01_01);
    }

    #[test]
    fn detailed_report_emits_br_dex_02_as_warning_for_subline_mismatch() {
        let xml = EXTENSION_04_01.replacen(
            "<cbc:LineExtensionAmount currencyID=\"EUR\">335.79</cbc:LineExtensionAmount>",
            "<cbc:LineExtensionAmount currencyID=\"EUR\">335.80</cbc:LineExtensionAmount>",
            1,
        );
        assert_ne!(xml, EXTENSION_04_01, "fixture mutation must match exactly");

        let report = validate_detailed(&xml).unwrap();
        assert!(
            report.is_valid(),
            "BR-DEX-02 is non-blocking: {:#?}",
            report.issues
        );
        assert_eq!(report.error_count(), 0);
        let warnings: Vec<&ValidationIssue> = report
            .warnings()
            .filter(|warning| warning.code.as_deref() == Some("BR-DEX-02"))
            .collect();
        assert!(!warnings.is_empty(), "expected BR-DEX-02 warning");
        assert!(
            warnings
                .iter()
                .all(|warning| warning.severity == ValidationSeverity::Warning)
        );
    }

    #[test]
    fn accepts_kosit_extension_sub_invoice_case_04_01() {
        assert_official_fixture_is_accepted("04.01a-INVOICE_ubl.xml", EXTENSION_04_01);
    }

    #[test]
    fn accepts_kosit_extension_sub_invoice_case_04_02() {
        assert_official_fixture_is_accepted("04.02a-INVOICE_ubl.xml", EXTENSION_04_02);
    }

    #[test]
    fn accepts_kosit_extension_third_party_payment_case_05_01() {
        assert_official_fixture_is_accepted("05.01a-INVOICE_ubl.xml", EXTENSION_05_01);
    }
}

#[cfg(all(test, test_fixtures_available))]
mod kosit_derived_negative_fixture_tests {
    use super::*;

    const MISSING_BUYER_REFERENCE: &str =
        include_str!("../tests/fixtures/kosit/negative/negative-01-missing-buyer-reference.xml");
    const MISSING_PAYMENT_MEANS: &str =
        include_str!("../tests/fixtures/kosit/negative/negative-02-missing-payment-means.xml");
    const MISSING_SELLER_CONTACT: &str =
        include_str!("../tests/fixtures/kosit/negative/negative-03-missing-seller-contact.xml");

    fn assert_fixture_rejected(name: &str, xml: &str, expected_error: &str) {
        let errors =
            validate(xml).unwrap_or_else(|error| panic!("{name}: XML parsing failed: {error}"));
        assert!(
            errors.iter().any(|error| error.contains(expected_error)),
            "{name}: expected error containing {expected_error:?}, got:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn rejects_missing_buyer_reference_br_de_15() {
        assert_fixture_rejected(
            "negative-01-missing-buyer-reference.xml",
            MISSING_BUYER_REFERENCE,
            "BR-DE-15",
        );
    }

    #[test]
    fn rejects_missing_payment_instructions_br_de_1() {
        assert_fixture_rejected(
            "negative-02-missing-payment-means.xml",
            MISSING_PAYMENT_MEANS,
            "BR-DE-1",
        );
    }

    #[test]
    fn rejects_missing_seller_contact_br_de_2() {
        assert_fixture_rejected(
            "negative-03-missing-seller-contact.xml",
            MISSING_SELLER_CONTACT,
            "BR-DE-2",
        );
    }
}

#[cfg(all(test, test_fixtures_available))]
mod credit_note_tests {
    use super::*;

    test_fixture!(VALID, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn as_peppol_invoice(xml: &str) -> String {
        xml.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    fn as_peppol_credit_note(xml: &str) -> String {
        xml.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    #[test]
    fn accepts_ubl_credit_note_and_reuses_vat_and_total_validation() {
        assert!(
            validate(VALID_CREDIT_NOTE).unwrap().is_empty(),
            "valid derived CreditNote should pass"
        );
    }

    #[test]
    fn peppol_r007_rejects_unapproved_credit_note_business_process() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE).replace(
            "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0",
            "urn:example:unapproved-process",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R007")),
            "unknown Peppol process identifier must trigger R007 on CreditNote: {errors:?}"
        );
    }

    #[test]
    fn peppol_r007_accepts_temporary_french_credit_note_business_processes() {
        for profile_id in [
            "urn:peppol:france:billing:regulated",
            "urn:peppol:france:billing:non-regulated",
        ] {
            let xml = as_peppol_credit_note(VALID_CREDIT_NOTE)
                .replace("urn:fdc:peppol.eu:2017:poacc:billing:01:1.0", profile_id);
            let errors = validate(&xml).unwrap();
            assert!(
                !errors
                    .iter()
                    .any(|error| error.contains("PEPPOL-EN16931-R007")),
                "approved French process {profile_id} must satisfy R007 on CreditNote: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_r010_and_r020_accept_credit_note_with_both_endpoint_ids() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE);
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("R010") || error.contains("R020")),
            "both credit-note endpoint IDs should satisfy R010/R020: {errors:?}"
        );
    }

    #[test]
    fn peppol_r010_and_r020_reject_missing_credit_note_endpoint_ids() {
        let missing_buyer = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
            "<cbc:EndpointID schemeID=\"EM\">buyer@info.de</cbc:EndpointID>",
            "",
        ));
        let errors = validate(&missing_buyer).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R010")),
            "missing buyer EndpointID must trigger R010 on CreditNote: {errors:?}"
        );
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R020")),
            "present seller EndpointID must satisfy R020 on CreditNote: {errors:?}"
        );

        let missing_seller = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
            "<cbc:EndpointID schemeID=\"EM\">seller@email.de</cbc:EndpointID>",
            "",
        ));
        let errors = validate(&missing_seller).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R020")),
            "missing seller EndpointID must trigger R020 on CreditNote: {errors:?}"
        );
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R010")),
            "present buyer EndpointID must satisfy R010 on CreditNote: {errors:?}"
        );
    }

    #[test]
    fn peppol_r008_rejects_empty_credit_note_elements() {
        let xml = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
            "</cbc:CreditNoteTypeCode>",
            "</cbc:CreditNoteTypeCode><cbc:Note/>",
        ));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R008")),
            "R008 must reject empty leaf elements in CreditNote: {errors:?}"
        );
    }

    #[test]
    fn accepts_peppol_credit_note_profile() {
        let xml = as_peppol_credit_note(VALID_CREDIT_NOTE);
        assert!(
            validate(&xml).unwrap().is_empty(),
            "valid Peppol UBL CreditNote should pass"
        );
    }

    #[test]
    fn accepts_peppol_credit_note_with_purchase_order_reference_outside_germany() {
        // Generic Peppol R003 allows an OrderReference alternative. German
        // domestic DE-R-015 intentionally requires BuyerReference specifically.
        let non_german = VALID_CREDIT_NOTE
            .replace(
                "<cbc:BuyerReference>04011000-12345-03</cbc:BuyerReference>",
                "<cac:OrderReference><cbc:ID>PO-2026-001</cbc:ID></cac:OrderReference>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>FR</cbc:IdentificationCode>",
            );
        let xml = as_peppol_credit_note(&non_german);
        assert!(
            validate(&xml).unwrap().is_empty(),
            "outside German domestic context, Peppol R003 allows an OrderReference alternative"
        );
    }

    #[test]
    fn peppol_credit_note_rejects_type_code_outside_profile_subset() {
        let xml = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
            "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
            "<cbc:CreditNoteTypeCode>261</cbc:CreditNoteTypeCode>",
        ));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-P0101")),
            "Peppol profile-specific type-code subset must be enforced: {errors:?}"
        );
    }

    #[test]
    fn peppol_credit_note_accepts_all_five_profile_type_codes() {
        const ALLOWED_CODES: &[&str] = &["381", "396", "81", "83", "532"];
        for code in ALLOWED_CODES {
            let xml = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
                "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
                &format!("<cbc:CreditNoteTypeCode>{code}</cbc:CreditNoteTypeCode>"),
            ));
            let errors = validate(&xml).unwrap();
            assert!(
                !errors.iter().any(|error| error.contains("P0101")),
                "Peppol CreditNoteTypeCode {code} must be accepted: {errors:?}"
            );
        }
    }

    #[test]
    fn xrechnung_credit_note_line_price_finding_is_non_blocking() {
        let xml =
            VALID_CREDIT_NOTE.replace(">288.79</cbc:PriceAmount>", ">280.00</cbc:PriceAmount>");
        let errors = validate(&xml).unwrap();
        assert!(
            errors.is_empty(),
            "KoSIT treats R120 as non-blocking in the XRechnung scenario: {errors:?}"
        );
    }

    #[test]
    fn rejects_credit_note_with_wrong_root_namespace() {
        let xml = VALID_CREDIT_NOTE.replace(
            "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2",
            INVOICE_NS,
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("CreditNote-2")));
    }

    #[test]
    fn requires_credit_note_type_code() {
        let xml =
            VALID_CREDIT_NOTE.replace("<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>", "");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("BT-3")));
    }

    #[test]
    fn rejects_invoice_type_code_380_in_credit_note() {
        let xml = VALID_CREDIT_NOTE.replace(
            "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
            "<cbc:CreditNoteTypeCode>380</cbc:CreditNoteTypeCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("BR-CL-01")));
    }

    #[test]
    fn rejects_corrected_invoice_code_384_in_credit_note() {
        let xml = VALID_CREDIT_NOTE.replace(
            "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
            "<cbc:CreditNoteTypeCode>384</cbc:CreditNoteTypeCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("BR-CL-01")));
    }

    #[test]
    fn accepts_every_en16931_credit_note_type_code() {
        const ALLOWED_CODES: &[&str] = &[
            "81", "83", "261", "262", "296", "308", "381", "396", "420", "458", "502", "503", "532",
        ];

        for code in ALLOWED_CODES {
            let xml = VALID_CREDIT_NOTE.replace(
                "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
                &format!("<cbc:CreditNoteTypeCode>{code}</cbc:CreditNoteTypeCode>"),
            );
            let errors = validate(&xml).unwrap();
            assert!(
                !errors.iter().any(|error| error.contains("BR-CL-01")),
                "EN 16931 CreditNoteTypeCode {code} must be accepted; errors: {errors:?}"
            );
        }
    }

    #[test]
    fn rejects_duplicate_credit_note_type_code() {
        let xml = VALID_CREDIT_NOTE.replace(
            "</cbc:CreditNoteTypeCode>",
            "</cbc:CreditNoteTypeCode><cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("R205")));
    }

    #[test]
    fn requires_at_least_one_credit_note_line() {
        let xml = VALID_CREDIT_NOTE
            .replace("<cac:CreditNoteLine>", "<cac:RemovedCreditNoteLine>")
            .replace("</cac:CreditNoteLine>", "</cac:RemovedCreditNoteLine>");
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("CreditNoteLine")));
    }

    #[test]
    fn credit_note_381_does_not_require_preceding_invoice_reference() {
        assert!(
            validate(VALID_CREDIT_NOTE).unwrap().is_empty(),
            "commercial CreditNote code 381 may omit BG-3"
        );
    }

    #[test]
    fn accepts_one_preceding_invoice_reference() {
        let xml = VALID_CREDIT_NOTE.replace(
            "    <cac:AccountingSupplierParty>",
            "    <cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-2026-001</cbc:ID><cbc:IssueDate>2026-01-15</cbc:IssueDate></cac:InvoiceDocumentReference></cac:BillingReference>\n    <cac:AccountingSupplierParty>",
        );
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn accepts_multiple_preceding_invoice_references() {
        let xml = VALID_CREDIT_NOTE.replace(
            "    <cac:AccountingSupplierParty>",
            "    <cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-001</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference>\n    <cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-002</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference>\n    <cac:AccountingSupplierParty>",
        );
        assert!(validate(&xml).unwrap().is_empty());
    }

    #[test]
    fn rejects_billing_reference_without_invoice_document_reference() {
        let xml = VALID_CREDIT_NOTE.replace(
            "    <cac:AccountingSupplierParty>",
            "    <cac:BillingReference/>\n    <cac:AccountingSupplierParty>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("BG-3")));
    }

    #[test]
    fn rejects_billing_reference_without_preceding_invoice_id() {
        let xml = VALID_CREDIT_NOTE.replace(
            "    <cac:AccountingSupplierParty>",
            "    <cac:BillingReference><cac:InvoiceDocumentReference><cbc:IssueDate>2026-01-15</cbc:IssueDate></cac:InvoiceDocumentReference></cac:BillingReference>\n    <cac:AccountingSupplierParty>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("BT-25")));
    }

    #[test]
    fn rejects_multiple_invoice_document_references_in_one_billing_reference() {
        let xml = VALID_CREDIT_NOTE.replace(
            "    <cac:AccountingSupplierParty>",
            "    <cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-001</cbc:ID></cac:InvoiceDocumentReference><cac:InvoiceDocumentReference><cbc:ID>INV-002</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference>\n    <cac:AccountingSupplierParty>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("BG-3")));
    }

    #[test]
    fn rejects_duplicate_preceding_invoice_ids_inside_reference() {
        let xml = VALID_CREDIT_NOTE.replace(
            "    <cac:AccountingSupplierParty>",
            "    <cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-001</cbc:ID><cbc:ID>INV-002</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference>\n    <cac:AccountingSupplierParty>",
        );
        let errors = validate(&xml).unwrap();
        assert!(errors.iter().any(|error| error.contains("BT-25")));
    }

    #[test]
    fn xrechnung_extension_is_not_applied_to_credit_note() {
        let xml = VALID_CREDIT_NOTE.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0",
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors.iter().any(
                |error| error.contains("does not support") || error.contains("не поддерживает")
            )
        );
        assert!(!errors.iter().any(|error| error.starts_with("BR-DEX-")));
    }

    #[test]
    fn credit_note_accepts_negative_monetary_values_without_sign_inversion() {
        let xml = as_peppol_credit_note(
            &VALID_CREDIT_NOTE
                .replacen(
                    "<cbc:CreditedQuantity unitCode=\"XPP\">1</cbc:CreditedQuantity>",
                    "<cbc:CreditedQuantity unitCode=\"XPP\">-1</cbc:CreditedQuantity>",
                    1,
                )
                .replace(">22.04</cbc:TaxAmount>", ">-18.39</cbc:TaxAmount>")
                .replace(
                    ">314.86</cbc:TaxableAmount>",
                    ">-262.72</cbc:TaxableAmount>",
                )
                .replace(
                    ">314.86</cbc:LineExtensionAmount>",
                    ">-262.72</cbc:LineExtensionAmount>",
                )
                .replace(
                    ">314.86</cbc:TaxExclusiveAmount>",
                    ">-262.72</cbc:TaxExclusiveAmount>",
                )
                .replace(
                    ">336.9</cbc:TaxInclusiveAmount>",
                    ">-281.11</cbc:TaxInclusiveAmount>",
                )
                .replace(">336.9</cbc:PayableAmount>", ">-281.11</cbc:PayableAmount>")
                .replace(
                    ">288.79</cbc:LineExtensionAmount>",
                    ">-288.79</cbc:LineExtensionAmount>",
                ),
        );
        let errors = validate(&xml).unwrap();
        assert!(
            errors.is_empty(),
            "CreditNote amount signs must be preserved without forced inversion: {errors:?}"
        );
    }

    #[test]
    fn credit_note_accepts_fractional_quantity_and_base_quantity_without_leading_zero() {
        let xml = as_peppol_credit_note(
            &VALID_CREDIT_NOTE
                .replacen(
                    "<cbc:CreditedQuantity unitCode=\"XPP\">1</cbc:CreditedQuantity>",
                    "<cbc:CreditedQuantity unitCode=\"XPP\">.5</cbc:CreditedQuantity>",
                    1,
                )
                .replacen(
                    "<cbc:PriceAmount currencyID=\"EUR\">288.79</cbc:PriceAmount>",
                    "<cbc:PriceAmount currencyID=\"EUR\">288.79</cbc:PriceAmount><cbc:BaseQuantity>.5</cbc:BaseQuantity>",
                    1,
                ),
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R120")),
            "valid XML decimal values .5 must be parsed as one half: {errors:?}"
        );
    }

    #[test]
    fn credit_note_rejects_line_amount_inconsistent_with_quantity_and_price() {
        let xml = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
            ">288.79</cbc:LineExtensionAmount>",
            ">280.00</cbc:LineExtensionAmount>",
        ));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R120"))
        );
    }

    #[test]
    fn credit_note_line_discount_is_included_in_line_net_amount() {
        let xml = as_peppol_credit_note(
            &VALID_CREDIT_NOTE
                .replace(
                    "<cbc:PriceAmount currencyID=\"EUR\">288.79</cbc:PriceAmount>",
                "<cbc:PriceAmount currencyID=\"EUR\">300.00</cbc:PriceAmount>",
            )
            .replace(
                "<cbc:PriceAmount currencyID=\"EUR\">300.00</cbc:PriceAmount>\n        </cac:Price>\n    </cac:CreditNoteLine>",
                    "<cbc:PriceAmount currencyID=\"EUR\">300.00</cbc:PriceAmount>\n        </cac:Price>\n        <cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID=\"EUR\">11.21</cbc:Amount></cac:AllowanceCharge>\n    </cac:CreditNoteLine>",
                ),
        );
        let errors = validate(&xml).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R120")),
            "line discount should reconcile with BT-131: {errors:?}"
        );
    }

    #[test]
    fn credit_note_rejects_zero_price_base_quantity() {
        let xml = as_peppol_credit_note(&VALID_CREDIT_NOTE.replace(
            "<cbc:PriceAmount currencyID=\"EUR\">288.79</cbc:PriceAmount>",
            "<cbc:PriceAmount currencyID=\"EUR\">288.79</cbc:PriceAmount><cbc:BaseQuantity>0</cbc:BaseQuantity>",
        ));
        let errors = validate(&xml).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R121"))
        );
    }

    #[test]
    fn peppol_r130_requires_price_base_quantity_unit_to_match_invoice_quantity() {
        let mismatch = VALID.replace(
            "<cbc:PriceAmount currencyID=\"EUR\">100.00</cbc:PriceAmount>",
            "<cbc:PriceAmount currencyID=\"EUR\">100.00</cbc:PriceAmount><cbc:BaseQuantity unitCode=\"KGM\">1</cbc:BaseQuantity>",
        )
        .replace(
            "<cbc:InvoicedQuantity unitCode=\"C62\">",
            "<cbc:InvoicedQuantity unitCode=\"EA\">",
        );
        let errors = validate(&as_peppol_invoice(&mismatch)).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R130"))
        );

        let matching = mismatch.replace("unitCode=\"KGM\"", "unitCode=\"EA\"");
        let errors = validate(&as_peppol_invoice(&matching)).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R130"))
        );
    }

    #[test]
    fn peppol_r130_requires_price_base_quantity_unit_to_match_credit_note_quantity() {
        let mismatch = VALID_CREDIT_NOTE.replace(
            "<cbc:PriceAmount currencyID=\"EUR\">288.79</cbc:PriceAmount>",
            "<cbc:PriceAmount currencyID=\"EUR\">288.79</cbc:PriceAmount><cbc:BaseQuantity unitCode=\"KGM\">1</cbc:BaseQuantity>",
        ).replace(
            "<cbc:CreditedQuantity unitCode=\"XPP\">",
            "<cbc:CreditedQuantity unitCode=\"EA\">",
        );
        let errors = validate(&as_peppol_credit_note(&mismatch)).unwrap();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R130"))
        );

        let matching = mismatch.replace("unitCode=\"KGM\"", "unitCode=\"EA\"");
        let errors = validate(&as_peppol_credit_note(&matching)).unwrap();
        assert!(
            !errors
                .iter()
                .any(|error| error.contains("PEPPOL-EN16931-R130"))
        );
    }

    #[test]
    fn credit_note_document_allowances_charges_prepaid_and_rounding_reconcile() {
        let allowances_and_charges = concat!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator>",
            "<cbc:Amount currencyID=\"EUR\">10.00</cbc:Amount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>7</cbc:Percent>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge>",
            "<cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator>",
            "<cbc:Amount currencyID=\"EUR\">5.00</cbc:Amount>",
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>7</cbc:Percent>",
            "<cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:AllowanceCharge>"
        );
        let xml = VALID_CREDIT_NOTE
            .replace(
                "<cac:TaxTotal>",
                &format!("{allowances_and_charges}<cac:TaxTotal>"),
            )
            .replace(">314.86</cbc:TaxableAmount>", ">309.86</cbc:TaxableAmount>")
            .replace(">22.04</cbc:TaxAmount>", ">21.69</cbc:TaxAmount>")
            .replace(
                "<cbc:TaxExclusiveAmount currencyID=\"EUR\">314.86</cbc:TaxExclusiveAmount>",
                "<cbc:AllowanceTotalAmount currencyID=\"EUR\">10.00</cbc:AllowanceTotalAmount><cbc:ChargeTotalAmount currencyID=\"EUR\">5.00</cbc:ChargeTotalAmount><cbc:TaxExclusiveAmount currencyID=\"EUR\">309.86</cbc:TaxExclusiveAmount>",
            )
            .replace(">336.9</cbc:TaxInclusiveAmount>", ">331.55</cbc:TaxInclusiveAmount>")
            .replace(
                "<cbc:PayableAmount currencyID=\"EUR\">336.9</cbc:PayableAmount>",
                "<cbc:PrepaidAmount currencyID=\"EUR\">10.00</cbc:PrepaidAmount><cbc:PayableRoundingAmount currencyID=\"EUR\">0.01</cbc:PayableRoundingAmount><cbc:PayableAmount currencyID=\"EUR\">321.56</cbc:PayableAmount>",
            );
        let errors = validate(&xml).unwrap();
        assert!(
            errors.is_empty(),
            "CreditNote allowance, charge, prepaid and rounding totals should reconcile: {errors:?}"
        );
    }

    #[test]
    fn credit_note_tax_mismatch_is_reported() {
        let xml = VALID_CREDIT_NOTE.replace(
            "<cbc:TaxAmount currencyID=\"EUR\">22.04</cbc:TaxAmount>",
            "<cbc:TaxAmount currencyID=\"EUR\">23.04</cbc:TaxAmount>",
        );
        let errors = validate(&xml).unwrap();
        assert!(!errors.is_empty());
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_german_contact_and_direct_debit_rule_tests {
    use super::*;

    test_fixture!(VALID_XRECHNUNG, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn german_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    fn german_peppol_invoice() -> String {
        VALID_XRECHNUNG
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            )
    }

    fn german_peppol_direct_debit_invoice() -> String {
        german_peppol_invoice().replace(
            "<cac:PaymentMeans>\n    <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n    <cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>\n  </cac:PaymentMeans>",
            "<cac:PaymentMeans>\n    <cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>\n    <cac:PaymentMandate><cbc:ID>MANDATE-123</cbc:ID><cac:PayerFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>\n  </cac:PaymentMeans>",
        )
    }

    fn add_seller_sepa_creditor_identifier(xml: String) -> String {
        xml.replacen(
            "<cac:PartyLegalEntity>",
            "<cac:PartyIdentification><cbc:ID schemeID=\"SEPA\">DE98ZZZ09999999999</cbc:ID></cac:PartyIdentification>\n      <cac:PartyLegalEntity>",
            1,
        )
    }

    fn add_external_document_uri(xml: String, uri: &str, root_close: &str) -> String {
        let reference = format!(
            "<cac:AdditionalDocumentReference><cbc:ID>SUPPORT-URL-1</cbc:ID><cac:Attachment><cac:ExternalReference><cbc:URI>{uri}</cbc:URI></cac:ExternalReference></cac:Attachment></cac:AdditionalDocumentReference>"
        );
        xml.replace(root_close, &format!("{reference}{root_close}"))
    }

    #[test]
    fn de_r_027_warns_for_fewer_than_three_telephone_digits_without_blocking() {
        let xml = german_peppol_invoice().replace(
            "<cbc:Telephone>+49 30 123456</cbc:Telephone>",
            "<cbc:Telephone>12</cbc:Telephone>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-027"))
        );
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-027"))
        );
    }

    #[test]
    fn de_r_027_accepts_three_or_more_digits() {
        let xml = german_peppol_invoice().replace(
            "<cbc:Telephone>+49 30 123456</cbc:Telephone>",
            "<cbc:Telephone>+49 (0)30</cbc:Telephone>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-027"))
        );
    }

    #[test]
    fn de_r_028_warns_for_invalid_email_without_blocking() {
        for email in [
            "accounts@@example.de",
            "accounts@.example.de",
            "accounts@example.",
        ] {
            let xml = german_peppol_invoice().replace(
                "<cbc:ElectronicMail>accounts@example.de</cbc:ElectronicMail>",
                &format!("<cbc:ElectronicMail>{email}</cbc:ElectronicMail>"),
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(
                report
                    .warnings()
                    .any(|issue| issue.code.as_deref() == Some("DE-R-028")),
                "{email}"
            );
            assert!(
                !report
                    .errors()
                    .any(|issue| issue.code.as_deref() == Some("DE-R-028"))
            );
        }
    }

    #[test]
    fn de_r_028_accepts_email_matching_the_published_expression() {
        let xml = german_peppol_invoice().replace("accounts@example.de", "billing.team@example.de");
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-028"))
        );
    }

    #[test]
    fn de_r_030_requires_sepa_creditor_identifier_when_direct_debit_is_present() {
        let xml = german_peppol_direct_debit_invoice();
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-030"))
        );
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-031"))
        );
    }

    #[test]
    fn de_r_030_accepts_seller_or_payee_sepa_identifier() {
        let xml = add_seller_sepa_creditor_identifier(german_peppol_direct_debit_invoice());
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-030"))
        );
    }

    #[test]
    fn de_r_031_requires_payer_financial_account_identifier() {
        let xml = add_seller_sepa_creditor_identifier(german_peppol_direct_debit_invoice())
            .replace(
                "<cac:PayerFinancialAccount><cbc:ID>DE02120300000000202051</cbc:ID></cac:PayerFinancialAccount>",
                "<cac:PayerFinancialAccount/>",
            );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-030"))
        );
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-031"))
        );
    }

    #[test]
    fn de_r_030_and_r_031_apply_to_german_credit_notes() {
        let base = german_peppol_credit_note();
        let payment = r#"<cac:PaymentMeans>
            <cbc:PaymentMeansCode>59</cbc:PaymentMeansCode>
            <cac:PaymentMandate><cbc:ID>MANDATE-CN-001</cbc:ID></cac:PaymentMandate>
        </cac:PaymentMeans>"#;
        let xml = base.replace("</ubl:CreditNote>", &format!("{payment}</ubl:CreditNote>"));
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-030"))
        );
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-031"))
        );
    }

    #[test]
    fn de_r_027_and_r_028_warn_on_german_credit_notes() {
        let xml = german_peppol_credit_note()
            .replace(
                "<cbc:Telephone>+49 1234-5678</cbc:Telephone>",
                "<cbc:Telephone>12</cbc:Telephone>",
            )
            .replace(
                "<cbc:ElectronicMail>seller@email.de</cbc:ElectronicMail>",
                "<cbc:ElectronicMail>seller@@email.de</cbc:ElectronicMail>",
            );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-027"))
        );
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("DE-R-028"))
        );
    }

    #[test]
    fn de_r_030_and_r_031_do_not_apply_outside_german_domestic_context() {
        let xml = german_peppol_direct_debit_invoice()
            .replace(
                "<cbc:CityName>Hamburg</cbc:CityName>\n        <cbc:PostalZone>20095</cbc:PostalZone>\n      <cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country>",
                "<cbc:CityName>Amsterdam</cbc:CityName>\n        <cbc:PostalZone>1012</cbc:PostalZone>\n      <cac:Country><cbc:IdentificationCode>NL</cbc:IdentificationCode></cac:Country>",
            );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .errors()
                .any(|issue| matches!(issue.code.as_deref(), Some("DE-R-030" | "DE-R-031")))
        );
    }
    #[test]
    fn de_r_t02_rejects_relative_or_invalid_scheme_urls_on_german_invoices() {
        for uri in [
            "www.example.de/invoice.pdf",
            "/documents/invoice.pdf",
            "//example.de/invoice.pdf",
            "1https://example.de/invoice.pdf",
            "a:document.pdf",
        ] {
            let xml = add_external_document_uri(german_peppol_invoice(), uri, "</Invoice>");
            let report = validate_detailed(&xml).unwrap();
            assert!(
                report
                    .errors()
                    .any(|issue| issue.code.as_deref() == Some("DE-R-T02")),
                "{uri}"
            );
        }
    }

    #[test]
    fn de_r_t02_accepts_absolute_urls_and_normalizes_xml_whitespace() {
        for uri in [
            "https://example.de/documents/invoice.pdf",
            "ftp://example.de/invoice.pdf",
            "urn:example:invoice:123",
            "  https://example.de/invoice.pdf  ",
        ] {
            let xml = add_external_document_uri(german_peppol_invoice(), uri, "</Invoice>");
            let report = validate_detailed(&xml).unwrap();
            assert!(
                !report
                    .errors()
                    .any(|issue| issue.code.as_deref() == Some("DE-R-T02")),
                "{uri}"
            );
        }
    }

    #[test]
    fn de_r_t02_applies_to_german_credit_notes() {
        let xml = add_external_document_uri(
            german_peppol_credit_note(),
            "relative/document.pdf",
            "</ubl:CreditNote>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-T02"))
        );
    }

    #[test]
    fn de_r_t02_does_not_apply_outside_german_domestic_peppol_context() {
        let non_german = add_external_document_uri(
            german_peppol_invoice().replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>NL</cbc:IdentificationCode>",
            ),
            "relative/document.pdf",
            "</Invoice>",
        );
        let report = validate_detailed(&non_german).unwrap();
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-T02"))
        );

        let non_peppol = add_external_document_uri(
            VALID_XRECHNUNG.to_string(),
            "relative/document.pdf",
            "</Invoice>",
        );
        let report = validate_detailed(&non_peppol).unwrap();
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("DE-R-T02"))
        );
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_danish_rules_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn danish_peppol_invoice() -> String {
        VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>DK</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            )
    }

    fn danish_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>DK</cbc:IdentificationCode>",
            )
    }

    fn remove_customer_party(xml: String) -> String {
        let start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain AccountingCustomerParty");
        let closing = "</cac:AccountingCustomerParty>";
        let end = xml[start..]
            .find(closing)
            .expect("fixture must close AccountingCustomerParty")
            + start
            + closing.len();
        format!("{}{}", &xml[..start], &xml[end..])
    }

    fn danish_peppol_invoice_with_buyer_nl() -> String {
        let mut xml = danish_peppol_invoice();
        let country_tag = "<cbc:IdentificationCode>DK</cbc:IdentificationCode>";
        let first_country = xml.find(country_tag).unwrap();
        let second_country = xml[first_country + country_tag.len()..]
            .find(country_tag)
            .map(|offset| first_country + country_tag.len() + offset)
            .unwrap();
        xml.replace_range(
            second_country..second_country + country_tag.len(),
            "<cbc:IdentificationCode>NL</cbc:IdentificationCode>",
        );
        xml
    }

    fn danish_peppol_credit_note_with_buyer_nl() -> String {
        let mut xml = danish_peppol_credit_note();
        let country_tag = "<cbc:IdentificationCode>DK</cbc:IdentificationCode>";
        let first_country = xml.find(country_tag).unwrap();
        let second_country = xml[first_country + country_tag.len()..]
            .find(country_tag)
            .map(|offset| first_country + country_tag.len() + offset)
            .unwrap();
        xml.replace_range(
            second_country..second_country + country_tag.len(),
            "<cbc:IdentificationCode>NL</cbc:IdentificationCode>",
        );
        xml
    }

    fn add_second_legal_entity_company_id(
        mut xml: String,
        party_group: &str,
        scheme: Option<&str>,
    ) -> String {
        let group_start = xml
            .find(&format!("<cac:{party_group}>"))
            .expect("party group must exist");
        let party_end = xml[group_start..]
            .find("</cac:Party>")
            .map(|offset| group_start + offset)
            .expect("Party must close");
        let entity_start = xml[group_start..party_end]
            .find("<cac:PartyLegalEntity>")
            .map(|offset| group_start + offset)
            .expect("first PartyLegalEntity must exist");
        let entity_end = xml[entity_start..party_end]
            .find("</cac:PartyLegalEntity>")
            .map(|offset| entity_start + offset + "</cac:PartyLegalEntity>".len())
            .expect("first PartyLegalEntity must close");

        // Make the first legal-entity group contain no CompanyID, then put
        // the identifier in the second repeated group.
        if let Some(company_start) = xml[entity_start..entity_end].find("<cbc:CompanyID") {
            let company_start = entity_start + company_start;
            let company_end = xml[company_start..entity_end]
                .find("</cbc:CompanyID>")
                .map(|offset| company_start + offset + "</cbc:CompanyID>".len())
                .expect("CompanyID must close");
            xml.replace_range(company_start..company_end, "");
        }

        let insertion = xml[group_start..]
            .find("</cac:PartyLegalEntity>")
            .map(|offset| group_start + offset + "</cac:PartyLegalEntity>".len())
            .expect("first PartyLegalEntity must remain");
        let scheme_attribute = scheme
            .map(|value| format!(" schemeID=\"{value}\""))
            .unwrap_or_default();
        let second = format!(
            "<cac:PartyLegalEntity><cbc:CompanyID{scheme_attribute}>12345678</cbc:CompanyID></cac:PartyLegalEntity>"
        );
        xml.insert_str(insertion, &second);
        xml
    }

    fn add_seller_company_id_with_scheme(xml: String, scheme: Option<&str>) -> String {
        let scheme_attribute = scheme
            .map(|value| format!(" schemeID=\"{value}\""))
            .unwrap_or_default();
        let company_id = format!("<cbc:CompanyID{scheme_attribute}>12345678</cbc:CompanyID>");
        xml.replacen(
            "</cac:PartyLegalEntity>",
            &format!("{company_id}</cac:PartyLegalEntity>"),
            1,
        )
    }

    fn add_seller_party_identification(xml: String, scheme: Option<&str>) -> String {
        let scheme_attribute = scheme
            .map(|value| format!(" schemeID=\"{value}\""))
            .unwrap_or_default();
        let identification = format!(
            "<cac:PartyIdentification><cbc:ID{scheme_attribute}>SELLER-123</cbc:ID></cac:PartyIdentification>"
        );
        xml.replacen(
            "<cac:PostalAddress>",
            &format!("{identification}<cac:PostalAddress>"),
            1,
        )
    }

    fn add_buyer_company_id_with_scheme(xml: String, scheme: Option<&str>) -> String {
        let scheme_attribute = scheme
            .map(|value| format!(" schemeID=\"{value}\""))
            .unwrap_or_default();
        let company_id = format!("<cbc:CompanyID{scheme_attribute}>12345678</cbc:CompanyID>");
        let customer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain AccountingCustomerParty");
        let insertion = xml[customer_start..]
            .find("</cac:PartyLegalEntity>")
            .map(|offset| customer_start + offset)
            .expect("buyer PartyLegalEntity must exist");
        let mut result = xml;
        result.insert_str(insertion, &company_id);
        result
    }

    fn with_payable_amount(xml: String, amount: &str) -> String {
        let start = xml
            .find("<cbc:PayableAmount")
            .expect("fixture must contain PayableAmount");
        let text_start = xml[start..].find('>').unwrap() + start + 1;
        let text_end = xml[text_start..]
            .find("</cbc:PayableAmount>")
            .map(|offset| text_start + offset)
            .expect("PayableAmount must be closed");
        let mut result = xml;
        result.replace_range(text_start..text_end, amount);
        result
    }

    fn add_buyer_party_identification(xml: String, scheme: Option<&str>) -> String {
        let scheme_attribute = scheme
            .map(|value| format!(" schemeID=\"{value}\""))
            .unwrap_or_default();
        let identification = format!(
            "<cac:PartyIdentification><cbc:ID{scheme_attribute}>BUYER-123</cbc:ID></cac:PartyIdentification>"
        );
        let customer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain AccountingCustomerParty");
        let insertion = xml[customer_start..]
            .find("<cac:PostalAddress>")
            .map(|offset| customer_start + offset)
            .expect("buyer PostalAddress must exist");
        let mut result = xml;
        result.insert_str(insertion, &identification);
        result
    }

    fn add_seller_cvr(xml: String) -> String {
        xml.replacen(
            "</cac:PartyLegalEntity>",
            "<cbc:CompanyID>12345678</cbc:CompanyID></cac:PartyLegalEntity>",
            1,
        )
    }

    fn with_classification(xml: String, list_id: &str, version: Option<&str>) -> String {
        let version_attribute = version
            .map(|value| format!(" listVersionID=\"{value}\""))
            .unwrap_or_default();
        let classification = format!(
            "<cac:CommodityClassification><cbc:ItemClassificationCode listID=\"{list_id}\"{version_attribute}>12345678</cbc:ItemClassificationCode></cac:CommodityClassification>"
        );
        xml.replacen("<cac:Item>", &format!("<cac:Item>{classification}"), 1)
    }

    fn with_allowance_charge(xml: String, reason_code: &str, reason: Option<&str>) -> String {
        let reason = reason
            .map(|value| format!("<cbc:AllowanceChargeReason>{value}</cbc:AllowanceChargeReason>"))
            .unwrap_or_default();
        let allowance = format!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:AllowanceChargeReasonCode>{reason_code}</cbc:AllowanceChargeReasonCode>{reason}<cbc:Amount currencyID=\"EUR\">1.00</cbc:Amount></cac:AllowanceCharge>"
        );
        if xml.contains("</Invoice>") {
            xml.replace("</Invoice>", &format!("{allowance}</Invoice>"))
        } else {
            xml.replace(
                "</ubl:CreditNote>",
                &format!("{allowance}</ubl:CreditNote>"),
            )
        }
    }

    fn with_line_allowance_charge(xml: String, reason_code: &str, reason: Option<&str>) -> String {
        let reason = reason
            .map(|value| format!("<cbc:AllowanceChargeReason>{value}</cbc:AllowanceChargeReason>"))
            .unwrap_or_default();
        let allowance = format!(
            "<cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:AllowanceChargeReasonCode>{reason_code}</cbc:AllowanceChargeReasonCode>{reason}<cbc:Amount currencyID=\"EUR\">1.00</cbc:Amount></cac:AllowanceCharge>"
        );
        xml.replacen("<cac:Item>", &format!("{allowance}<cac:Item>"), 1)
    }

    fn with_payment_means(xml: String, replacement: &str) -> String {
        let start = xml
            .find("<cac:PaymentMeans>")
            .expect("fixture must contain PaymentMeans");
        let closing = "</cac:PaymentMeans>";
        let end = xml[start..]
            .find(closing)
            .expect("fixture must close PaymentMeans")
            + start
            + closing.len();
        format!("{}{}{}", &xml[..start], replacement, &xml[end..])
    }

    fn payment_means_49(mandate_id: Option<&str>, payer_account_id: Option<&str>) -> String {
        let mandate = match (mandate_id, payer_account_id) {
            (None, None) => "<cac:PaymentMandate/>".to_string(),
            (Some(mandate), None) => {
                format!("<cac:PaymentMandate><cbc:ID>{mandate}</cbc:ID></cac:PaymentMandate>")
            }
            (None, Some(account)) => format!(
                "<cac:PaymentMandate><cac:PayerFinancialAccount><cbc:ID>{account}</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>"
            ),
            (Some(mandate), Some(account)) => format!(
                "<cac:PaymentMandate><cbc:ID>{mandate}</cbc:ID><cac:PayerFinancialAccount><cbc:ID>{account}</cbc:ID></cac:PayerFinancialAccount></cac:PaymentMandate>"
            ),
        };
        format!(
            "<cac:PaymentMeans><cbc:PaymentMeansCode>49</cbc:PaymentMeansCode>{mandate}</cac:PaymentMeans>"
        )
    }

    fn with_payment_code_id_and_account(
        xml: String,
        code: &str,
        payment_id: &str,
        account_id: &str,
    ) -> String {
        xml.replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
            &format!(
                "<cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode><cbc:PaymentID>{payment_id}</cbc:PaymentID>"
            ),
        )
        .replace(
            "<cbc:ID>DE02120300000000202051</cbc:ID>",
            &format!("<cbc:ID>{account_id}</cbc:ID>"),
        )
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    #[test]
    fn dk_r_002_requires_seller_cvr_for_danish_supplier_only() {
        let missing = danish_peppol_invoice();
        let report = validate_detailed(&missing).unwrap();
        assert!(has_error(&report, "DK-R-002"));

        let present = add_seller_cvr(danish_peppol_invoice());
        let report = validate_detailed(&present).unwrap();
        assert!(!has_error(&report, "DK-R-002"));

        let credit_note = danish_peppol_credit_note().replace(
            "<cbc:CompanyID>[HRA-Eintrag]</cbc:CompanyID>",
            "<cbc:CompanyID> </cbc:CompanyID>",
        );
        let report = validate_detailed(&credit_note).unwrap();
        assert!(has_error(&report, "DK-R-002"));

        let mut cross_border_buyer = danish_peppol_invoice();
        let country_tag = "<cbc:IdentificationCode>DK</cbc:IdentificationCode>";
        let first_country = cross_border_buyer.find(country_tag).unwrap();
        let second_country = cross_border_buyer[first_country + country_tag.len()..]
            .find(country_tag)
            .map(|offset| first_country + country_tag.len() + offset)
            .unwrap();
        cross_border_buyer.replace_range(
            second_country..second_country + country_tag.len(),
            "<cbc:IdentificationCode>NL</cbc:IdentificationCode>",
        );
        let report = validate_detailed(&cross_border_buyer).unwrap();
        assert!(has_error(&report, "DK-R-002"));

        let missing_buyer = remove_customer_party(danish_peppol_invoice());
        let report = validate_detailed(&missing_buyer).unwrap();
        assert!(has_error(&report, "DK-R-002"));
    }

    #[test]
    fn dk_r_016_rejects_negative_payable_amount_only_on_domestic_credit_notes() {
        let negative = with_payable_amount(danish_peppol_credit_note(), "-1.00");
        let report = validate_detailed(&negative).unwrap();
        assert!(has_error(&report, "DK-R-016"));

        let zero = with_payable_amount(danish_peppol_credit_note(), "0.00");
        let report = validate_detailed(&zero).unwrap();
        assert!(!has_error(&report, "DK-R-016"));

        let positive = with_payable_amount(danish_peppol_credit_note(), "1.00");
        let report = validate_detailed(&positive).unwrap();
        assert!(!has_error(&report, "DK-R-016"));

        let cross_border = with_payable_amount(danish_peppol_credit_note_with_buyer_nl(), "-1.00");
        let report = validate_detailed(&cross_border).unwrap();
        assert!(!has_error(&report, "DK-R-016"));

        let invoice = with_payable_amount(danish_peppol_invoice(), "-1.00");
        let report = validate_detailed(&invoice).unwrap();
        assert!(!has_error(&report, "DK-R-016"));
    }

    #[test]
    fn dk_r_017_requires_buyer_company_id_scheme_0184_when_present() {
        let missing_company_id = danish_peppol_invoice();
        let report = validate_detailed(&missing_company_id).unwrap();
        assert!(!has_error(&report, "DK-R-017"));

        let missing_scheme = add_buyer_company_id_with_scheme(danish_peppol_invoice(), None);
        let report = validate_detailed(&missing_scheme).unwrap();
        assert!(has_error(&report, "DK-R-017"));

        let wrong_scheme = add_buyer_company_id_with_scheme(danish_peppol_invoice(), Some("9906"));
        let report = validate_detailed(&wrong_scheme).unwrap();
        assert!(has_error(&report, "DK-R-017"));

        let valid_scheme = add_buyer_company_id_with_scheme(danish_peppol_invoice(), Some("0184"));
        let report = validate_detailed(&valid_scheme).unwrap();
        assert!(!has_error(&report, "DK-R-017"));

        let whitespace_scheme =
            add_buyer_company_id_with_scheme(danish_peppol_invoice(), Some(" 0184 "));
        let report = validate_detailed(&whitespace_scheme).unwrap();
        assert!(!has_error(&report, "DK-R-017"));
    }

    #[test]
    fn dk_r_017_applies_to_credit_notes_but_not_cross_border_transactions() {
        let credit_note =
            add_buyer_company_id_with_scheme(danish_peppol_credit_note(), Some("9906"));
        let report = validate_detailed(&credit_note).unwrap();
        assert!(has_error(&report, "DK-R-017"));

        let cross_border =
            add_buyer_company_id_with_scheme(danish_peppol_invoice_with_buyer_nl(), Some("9906"));
        let report = validate_detailed(&cross_border).unwrap();
        assert!(!has_error(&report, "DK-R-017"));
    }

    #[test]
    fn dk_r_013_requires_scheme_id_on_supplier_and_buyer_party_identifications() {
        let seller_missing = add_seller_party_identification(danish_peppol_invoice(), None);
        let report = validate_detailed(&seller_missing).unwrap();
        assert!(has_error(&report, "DK-R-013"));

        let buyer_missing = add_buyer_party_identification(danish_peppol_invoice(), None);
        let report = validate_detailed(&buyer_missing).unwrap();
        assert!(has_error(&report, "DK-R-013"));

        let valid = add_buyer_party_identification(
            add_seller_party_identification(danish_peppol_invoice(), Some("0184")),
            Some("0088"),
        );
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "DK-R-013"));

        let whitespace_scheme =
            add_seller_party_identification(danish_peppol_invoice(), Some("   "));
        let report = validate_detailed(&whitespace_scheme).unwrap();
        assert!(has_error(&report, "DK-R-013"));
    }

    #[test]
    fn dk_r_013_applies_to_credit_notes_but_not_cross_border_documents() {
        let credit_note = add_seller_party_identification(danish_peppol_credit_note(), None);
        let report = validate_detailed(&credit_note).unwrap();
        assert!(has_error(&report, "DK-R-013"));

        let cross_border =
            add_seller_party_identification(danish_peppol_invoice_with_buyer_nl(), None);
        let report = validate_detailed(&cross_border).unwrap();
        assert!(!has_error(&report, "DK-R-013"));
    }

    #[test]
    fn repeated_party_legal_entities_are_all_considered_for_company_ids() {
        let seller_second = add_second_legal_entity_company_id(
            danish_peppol_invoice(),
            "AccountingSupplierParty",
            Some("9906"),
        );
        let report = validate_detailed(&seller_second).unwrap();
        assert!(!has_error(&report, "DK-R-002"));
        assert!(has_error(&report, "DK-R-014"));

        let seller_second_valid = add_second_legal_entity_company_id(
            danish_peppol_invoice(),
            "AccountingSupplierParty",
            Some("0184"),
        );
        let report = validate_detailed(&seller_second_valid).unwrap();
        assert!(!has_error(&report, "DK-R-002"));
        assert!(!has_error(&report, "DK-R-014"));

        let buyer_second = add_second_legal_entity_company_id(
            danish_peppol_invoice(),
            "AccountingCustomerParty",
            Some("9906"),
        );
        let report = validate_detailed(&buyer_second).unwrap();
        assert!(has_error(&report, "DK-R-017"));
    }

    #[test]
    fn dk_r_014_requires_scheme_0184_only_when_seller_company_id_exists() {
        let missing_company_id = danish_peppol_invoice();
        let report = validate_detailed(&missing_company_id).unwrap();
        assert!(!has_error(&report, "DK-R-014"));

        let missing_scheme = add_seller_company_id_with_scheme(danish_peppol_invoice(), None);
        let report = validate_detailed(&missing_scheme).unwrap();
        assert!(has_error(&report, "DK-R-014"));

        let wrong_scheme = add_seller_company_id_with_scheme(danish_peppol_invoice(), Some("9906"));
        let report = validate_detailed(&wrong_scheme).unwrap();
        assert!(has_error(&report, "DK-R-014"));

        let valid_scheme = add_seller_company_id_with_scheme(danish_peppol_invoice(), Some("0184"));
        let report = validate_detailed(&valid_scheme).unwrap();
        assert!(!has_error(&report, "DK-R-014"));
    }

    #[test]
    fn dk_r_014_applies_to_cross_border_credit_note_and_normalizes_scheme_id() {
        let valid_credit_note = danish_peppol_credit_note_with_buyer_nl().replace(
            "<cbc:CompanyID>[HRA-Eintrag]</cbc:CompanyID>",
            "<cbc:CompanyID schemeID=\" 0184 \">12345678</cbc:CompanyID>",
        );
        let report = validate_detailed(&valid_credit_note).unwrap();
        assert!(!has_error(&report, "DK-R-014"));

        let invalid_credit_note = danish_peppol_credit_note_with_buyer_nl().replace(
            "<cbc:CompanyID>[HRA-Eintrag]</cbc:CompanyID>",
            "<cbc:CompanyID schemeID=\"0184X\">12345678</cbc:CompanyID>",
        );
        let report = validate_detailed(&invalid_credit_note).unwrap();
        assert!(has_error(&report, "DK-R-014"));
    }

    #[test]
    fn dk_r_003_requires_one_of_the_published_unspsc_versions() {
        let invalid = with_classification(danish_peppol_invoice(), "TST", Some("19.04.01"));
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "DK-R-003"));

        for version in ["19.05.01", "19.0501", "26.08.01", "26.0801"] {
            let xml = with_classification(danish_peppol_invoice(), "TST", Some(version));
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "DK-R-003"), "{version}");
        }

        let non_tst = with_classification(danish_peppol_invoice(), "UNSPSC", Some("19.04.01"));
        let report = validate_detailed(&non_tst).unwrap();
        assert!(!has_error(&report, "DK-R-003"));
    }

    #[test]
    fn dk_r_003_applies_to_credit_note_lines() {
        let xml = with_classification(danish_peppol_credit_note(), "TST", Some("18.01"));
        let report = validate_detailed(&xml).unwrap();
        assert!(has_error(&report, "DK-R-003"));
    }

    #[test]
    fn dk_r_004_validates_non_vat_allowance_charge_reason_syntax() {
        for reason in [None, Some("12"), Some("#1234"), Some("1234#")] {
            let xml = with_allowance_charge(danish_peppol_invoice(), "ZZZ", reason);
            let report = validate_detailed(&xml).unwrap();
            assert!(has_error(&report, "DK-R-004"), "{reason:?}");
        }

        for reason in [
            "1234",
            "0000",
            "9999",
            "+001",
            "tax#reason",
            "VAT#non-deductible",
        ] {
            let xml = with_allowance_charge(danish_peppol_invoice(), "ZZZ", Some(reason));
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "DK-R-004"), "{reason}");
        }

        let other_reason_code = with_allowance_charge(danish_peppol_invoice(), "ABC", None);
        let report = validate_detailed(&other_reason_code).unwrap();
        assert!(!has_error(&report, "DK-R-004"));
    }

    #[test]
    fn dk_r_004_applies_to_credit_note_line_level_allowances() {
        let xml = with_line_allowance_charge(danish_peppol_credit_note(), "ZZZ", None);
        let report = validate_detailed(&xml).unwrap();
        assert!(has_error(&report, "DK-R-004"));
    }

    #[test]
    fn dk_r_005_enforces_the_allowed_payment_code_list_on_invoices_only() {
        let invalid = danish_peppol_invoice().replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
            "<cbc:PaymentMeansCode>30</cbc:PaymentMeansCode>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "DK-R-005"));

        for code in [
            "1", "10", "31", "42", "48", "49", "50", "58", "59", "93", "97",
        ] {
            let xml = danish_peppol_invoice().replace(
                "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
                &format!("<cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode>"),
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "DK-R-005"), "{code}");
        }

        let credit_note = danish_peppol_credit_note().replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
            "<cbc:PaymentMeansCode>30</cbc:PaymentMeansCode>",
        );
        let report = validate_detailed(&credit_note).unwrap();
        assert!(!has_error(&report, "DK-R-005"));
    }

    #[test]
    fn dk_r_006_requires_account_and_registration_account_for_codes_31_and_42() {
        for code in ["31", "42"] {
            let missing = danish_peppol_invoice().replace(
                "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
                &format!("<cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode>"),
            );
            let report = validate_detailed(&missing).unwrap();
            assert!(has_error(&report, "DK-R-006"), "{code}");

            let with_branch = missing.replace(
                "</cac:PayeeFinancialAccount>",
                "<cac:FinancialInstitutionBranch><cbc:ID>1234</cbc:ID></cac:FinancialInstitutionBranch></cac:PayeeFinancialAccount>",
            );
            let report = validate_detailed(&with_branch).unwrap();
            assert!(!has_error(&report, "DK-R-006"), "{code}");
        }
    }

    #[test]
    fn dk_r_007_requires_mandate_and_payer_account_for_code_49() {
        let missing = with_payment_means(danish_peppol_invoice(), &payment_means_49(None, None));
        let report = validate_detailed(&missing).unwrap();
        assert!(has_error(&report, "DK-R-007"));

        let missing_account = with_payment_means(
            danish_peppol_invoice(),
            &payment_means_49(Some("MANDATE-49"), None),
        );
        let report = validate_detailed(&missing_account).unwrap();
        assert!(has_error(&report, "DK-R-007"));

        let valid = with_payment_means(
            danish_peppol_invoice(),
            &payment_means_49(Some("MANDATE-49"), Some("1234567890")),
        );
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "DK-R-007"));
    }

    #[test]
    fn dk_r_008_validates_giro_payment_id_prefix_and_account_digits() {
        for (payment_id, account_id) in [
            ("01#", "1234567"),
            ("04#1234567890123456", "12345678"),
            ("15#1234567890123456", "7654321"),
        ] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "50",
                payment_id,
                account_id,
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(
                !has_error(&report, "DK-R-008"),
                "{payment_id} / {account_id}"
            );
        }

        for (payment_id, account_id) in [
            ("00#1234567890123456", "1234567"),
            ("01#", "123456"),
            ("01#", "123456A"),
            ("01#", " 1234567 "),
        ] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "50",
                payment_id,
                account_id,
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(
                has_error(&report, "DK-R-008"),
                "{payment_id} / {account_id}"
            );
        }
    }

    #[test]
    fn dk_r_009_requires_sixteen_character_instruction_id_for_giro_04_and_15_prefixes() {
        for payment_id in ["04#1234567890123456", "15#1234567890123456"] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "50",
                payment_id,
                "12345678",
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "DK-R-009"), "{payment_id}");
        }

        for payment_id in ["04#123456789012345", "15#12345678901234567"] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "50",
                payment_id,
                "12345678",
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(has_error(&report, "DK-R-009"), "{payment_id}");
        }
    }

    #[test]
    fn dk_r_010_validates_fik_prefix_and_eight_character_account() {
        for payment_id in ["71#123456789012345", "73#", "75#1234567890123456"] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "93",
                payment_id,
                "12345678",
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "DK-R-010"), "{payment_id}");
        }

        let non_numeric_eight_character_account =
            with_payment_code_id_and_account(danish_peppol_invoice(), "93", "73#", "ABCDEFGH");
        let report = validate_detailed(&non_numeric_eight_character_account).unwrap();
        assert!(!has_error(&report, "DK-R-010"));

        for (payment_id, account_id) in [
            ("70#123456789012345", "12345678"),
            ("71#123456789012345", "1234567"),
            ("71#123456789012345", "123456789"),
        ] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "93",
                payment_id,
                account_id,
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(
                has_error(&report, "DK-R-010"),
                "{payment_id} / {account_id}"
            );
        }
    }

    #[test]
    fn dk_r_011_validates_instruction_id_length_for_fik_71_and_75_prefixes() {
        for payment_id in [
            "71#123456789012345",
            "71#1234567890123456",
            "75#123456789012345",
            "75#1234567890123456",
        ] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "93",
                payment_id,
                "12345678",
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "DK-R-011"), "{payment_id}");
        }

        for payment_id in ["71#12345678901234", "75#12345678901234567"] {
            let xml = with_payment_code_id_and_account(
                danish_peppol_invoice(),
                "93",
                payment_id,
                "12345678",
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(has_error(&report, "DK-R-011"), "{payment_id}");
        }

        let three_digit_prefix =
            with_payment_code_id_and_account(danish_peppol_invoice(), "93", "73#", "12345678");
        let report = validate_detailed(&three_digit_prefix).unwrap();
        assert!(!has_error(&report, "DK-R-011"));
    }

    #[test]
    fn dk_r_007_to_r_011_are_invoice_only_and_domestic_only() {
        let credit_note =
            with_payment_code_id_and_account(danish_peppol_credit_note(), "50", "invalid", "123");
        let report = validate_detailed(&credit_note).unwrap();
        for code in ["DK-R-007", "DK-R-008", "DK-R-009", "DK-R-010", "DK-R-011"] {
            assert!(!has_error(&report, code), "{code}");
        }

        let mut cross_border =
            with_payment_code_id_and_account(danish_peppol_invoice(), "50", "invalid", "123");
        let country_tag = "<cbc:IdentificationCode>DK</cbc:IdentificationCode>";
        let first_country = cross_border.find(country_tag).unwrap();
        let second_country = cross_border[first_country + country_tag.len()..]
            .find(country_tag)
            .map(|offset| first_country + country_tag.len() + offset)
            .unwrap();
        cross_border.replace_range(
            second_country..second_country + country_tag.len(),
            "<cbc:IdentificationCode>NL</cbc:IdentificationCode>",
        );
        let report = validate_detailed(&cross_border).unwrap();
        for code in ["DK-R-007", "DK-R-008", "DK-R-009", "DK-R-010", "DK-R-011"] {
            assert!(!has_error(&report, code), "{code}");
        }
    }

    #[test]
    fn dk_rules_do_not_apply_outside_danish_domestic_peppol_scope() {
        let non_danish = danish_peppol_invoice().replace(
            "<cbc:IdentificationCode>DK</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
        );
        let report = validate_detailed(&non_danish).unwrap();
        for code in ["DK-R-002", "DK-R-003", "DK-R-004", "DK-R-005", "DK-R-006"] {
            assert!(!has_error(&report, code), "{code}");
        }

        let non_peppol = VALID_INVOICE.to_string();
        let report = validate_detailed(&non_peppol).unwrap();
        for code in ["DK-R-002", "DK-R-003", "DK-R-004", "DK-R-005", "DK-R-006"] {
            assert!(!has_error(&report, code), "{code}");
        }
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_greek_supplier_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn greek_peppol_invoice() -> String {
        VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>GR</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            )
    }

    fn greek_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
                "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>GR</cbc:IdentificationCode>",
            )
    }

    fn with_seller_party_name(xml: String, name: &str) -> String {
        let party_start = xml
            .find("<cac:AccountingSupplierParty>")
            .expect("fixture must contain supplier party");
        let insertion = xml[party_start..]
            .find("<cac:PostalAddress>")
            .map(|offset| party_start + offset)
            .expect("supplier PostalAddress must exist");
        let mut result = xml;
        result.insert_str(
            insertion,
            &format!("<cac:PartyName><cbc:Name>{name}</cbc:Name></cac:PartyName>"),
        );
        result
    }

    fn with_seller_endpoint_id(xml: String, scheme_id: &str, value: &str) -> String {
        let seller_start = xml
            .find("<cac:AccountingSupplierParty>")
            .expect("fixture must contain seller party");
        let insertion = xml[seller_start..]
            .find("<cac:PostalAddress>")
            .map(|offset| seller_start + offset)
            .expect("seller PostalAddress must exist");
        let mut result = xml;
        result.insert_str(
            insertion,
            &format!("<cbc:EndpointID schemeID=\"{scheme_id}\">{value}</cbc:EndpointID>"),
        );
        result
    }

    fn with_buyer_endpoint_id(xml: String, scheme_id: &str, value: &str) -> String {
        let buyer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain buyer party");
        let insertion = xml[buyer_start..]
            .find("<cac:PostalAddress>")
            .map(|offset| buyer_start + offset)
            .expect("buyer PostalAddress must exist");
        let mut result = xml;
        result.insert_str(
            insertion,
            &format!("<cbc:EndpointID schemeID=\"{scheme_id}\">{value}</cbc:EndpointID>"),
        );
        result
    }

    fn remove_seller_vat_id(xml: String) -> String {
        xml.replace("<cbc:CompanyID>EL123456783</cbc:CompanyID>", "")
    }

    fn add_second_seller_vat_id(xml: String) -> String {
        let seller_start = xml
            .find("<cac:AccountingSupplierParty>")
            .expect("fixture must contain seller party");
        let insertion = xml[seller_start..]
            .find("<cac:PostalAddress>")
            .map(|offset| seller_start + offset)
            .expect("seller PostalAddress must exist");
        let mut result = xml;
        result.insert_str(
            insertion,
            "<cac:PartyTaxScheme><cbc:CompanyID>EL123456783</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );
        result
    }

    fn with_seller_vat_id(xml: String, value: &str) -> String {
        xml.replace(
            "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
            &format!("<cbc:CompanyID>{value}</cbc:CompanyID>"),
        )
    }

    fn with_invoice_url_reference(xml: String, uri: Option<&str>) -> String {
        let uri_element = uri
            .map(|value| format!("<cbc:URI>{value}</cbc:URI>"))
            .unwrap_or_default();
        let reference = format!(
            "<cac:AdditionalDocumentReference><cbc:ID>URL-1</cbc:ID><cbc:DocumentDescription>##INVOICE|URL##</cbc:DocumentDescription><cac:Attachment><cac:ExternalReference>{uri_element}</cac:ExternalReference></cac:Attachment></cac:AdditionalDocumentReference>"
        );
        if xml.contains("</Invoice>") {
            xml.replacen("</Invoice>", &format!("{reference}</Invoice>"), 1)
        } else if xml.contains("</ubl:Invoice>") {
            xml.replacen("</ubl:Invoice>", &format!("{reference}</ubl:Invoice>"), 1)
        } else if xml.contains("</CreditNote>") {
            xml.replacen("</CreditNote>", &format!("{reference}</CreditNote>"), 1)
        } else {
            xml.replacen(
                "</ubl:CreditNote>",
                &format!("{reference}</ubl:CreditNote>"),
                1,
            )
        }
    }

    fn with_mark_reference(xml: String, id: Option<&str>) -> String {
        let id_element = id
            .map(|value| format!("<cbc:ID>{value}</cbc:ID>"))
            .unwrap_or_default();
        let reference = format!(
            "<cac:AdditionalDocumentReference>{id_element}<cbc:DocumentDescription>##M.AR.K##</cbc:DocumentDescription></cac:AdditionalDocumentReference>"
        );
        if xml.contains("</Invoice>") {
            xml.replacen("</Invoice>", &format!("{reference}</Invoice>"), 1)
        } else if xml.contains("</ubl:Invoice>") {
            xml.replacen("</ubl:Invoice>", &format!("{reference}</ubl:Invoice>"), 1)
        } else if xml.contains("</CreditNote>") {
            xml.replacen("</CreditNote>", &format!("{reference}</CreditNote>"), 1)
        } else {
            xml.replacen(
                "</ubl:CreditNote>",
                &format!("{reference}</ubl:CreditNote>"),
                1,
            )
        }
    }

    fn with_buyer_party_name(xml: String, name: &str) -> String {
        let customer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain buyer party");
        let insertion = xml[customer_start..]
            .find("<cac:PostalAddress>")
            .map(|offset| customer_start + offset)
            .expect("buyer PostalAddress must exist");
        let mut result = xml;
        result.insert_str(
            insertion,
            &format!("<cac:PartyName><cbc:Name>{name}</cbc:Name></cac:PartyName>"),
        );
        result
    }

    fn with_buyer_vat_id(xml: String, value: &str) -> String {
        let customer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain buyer party");
        let insertion = xml[customer_start..]
            .find("<cac:PostalAddress>")
            .map(|offset| customer_start + offset)
            .expect("buyer PostalAddress must exist");
        let mut result = xml;
        result.insert_str(
            insertion,
            &format!(
                "<cac:PartyTaxScheme><cbc:CompanyID>{value}</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>"
            ),
        );
        result
    }

    fn with_buyer_postal_country(xml: String, country: &str) -> String {
        let customer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain buyer party");
        let country_start = xml[customer_start..]
            .find("<cbc:IdentificationCode>GR</cbc:IdentificationCode>")
            .map(|offset| customer_start + offset)
            .expect("buyer Greek country must exist");
        let old = "<cbc:IdentificationCode>GR</cbc:IdentificationCode>";
        let mut result = xml;
        result.replace_range(
            country_start..country_start + old.len(),
            &format!("<cbc:IdentificationCode>{country}</cbc:IdentificationCode>"),
        );
        result
    }

    fn with_seller_postal_country(xml: String, country: &str) -> String {
        let seller_start = xml
            .find("<cac:AccountingSupplierParty>")
            .expect("fixture must contain seller party");
        let country_start = xml[seller_start..]
            .find("<cbc:IdentificationCode>GR</cbc:IdentificationCode>")
            .map(|offset| seller_start + offset)
            .expect("seller Greek country must exist");
        let old = "<cbc:IdentificationCode>GR</cbc:IdentificationCode>";
        let mut result = xml;
        result.replace_range(
            country_start..country_start + old.len(),
            &format!("<cbc:IdentificationCode>{country}</cbc:IdentificationCode>"),
        );
        result
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    #[test]
    fn gr_r_009_requires_supplier_endpoint_scheme_9933_and_valid_tin() {
        let valid = with_seller_endpoint_id(greek_peppol_invoice(), "9933", "123456783");
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "GR-R-009"));

        let wrong_scheme = with_seller_endpoint_id(greek_peppol_invoice(), "9923", "123456783");
        let report = validate_detailed(&wrong_scheme).unwrap();
        assert!(has_error(&report, "GR-R-009"));

        let invalid_tin = with_seller_endpoint_id(greek_peppol_invoice(), "9933", "123456784");
        let report = validate_detailed(&invalid_tin).unwrap();
        assert!(has_error(&report, "GR-R-009"));

        let unnormalized_value =
            with_seller_endpoint_id(greek_peppol_invoice(), "9933", " 123456783");
        let report = validate_detailed(&unnormalized_value).unwrap();
        assert!(has_error(&report, "GR-R-009"));
    }

    #[test]
    fn gr_r_009_applies_to_credit_notes_and_not_other_profiles() {
        let credit_note = greek_peppol_credit_note().replace(
            "<cbc:EndpointID schemeID=\"EM\">seller@email.de</cbc:EndpointID>",
            "<cbc:EndpointID schemeID=\"9933\">123456783</cbc:EndpointID>",
        );
        let report = validate_detailed(&credit_note).unwrap();
        assert!(!has_error(&report, "GR-R-009"));

        let non_greek = VALID_INVOICE.to_string();
        let non_greek = with_seller_endpoint_id(non_greek, "EM", "seller@email.de");
        let report = validate_detailed(&non_greek).unwrap();
        assert!(!has_error(&report, "GR-R-009"));
    }

    #[test]
    fn gr_r_010_requires_buyer_endpoint_scheme_9933_and_valid_tin_for_greek_receiver() {
        let valid = with_buyer_endpoint_id(greek_peppol_invoice(), "9933", "123456783");
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "GR-R-010"));

        let wrong_scheme = with_buyer_endpoint_id(greek_peppol_invoice(), "EM", "123456783");
        let report = validate_detailed(&wrong_scheme).unwrap();
        assert!(has_error(&report, "GR-R-010"));

        let invalid_tin = with_buyer_endpoint_id(greek_peppol_invoice(), "9933", "123456784");
        let report = validate_detailed(&invalid_tin).unwrap();
        assert!(has_error(&report, "GR-R-010"));

        let cross_border = with_buyer_postal_country(
            with_buyer_endpoint_id(greek_peppol_invoice(), "EM", "buyer@email.de"),
            "DE",
        );
        let report = validate_detailed(&cross_border).unwrap();
        assert!(!has_error(&report, "GR-R-010"));
    }

    #[test]
    fn gr_r_010_applies_to_credit_notes() {
        let credit_note = greek_peppol_credit_note().replace(
            "<cbc:EndpointID schemeID=\"EM\">buyer@info.de</cbc:EndpointID>",
            "<cbc:EndpointID schemeID=\"9933\">123456783</cbc:EndpointID>",
        );
        let report = validate_detailed(&credit_note).unwrap();
        assert!(!has_error(&report, "GR-R-010"));
    }

    #[test]
    fn gr_s_011_warns_when_seller_vat_registration_number_is_not_exactly_one_valid_id() {
        let missing = remove_seller_vat_id(greek_peppol_invoice());
        let report = validate_detailed(&missing).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-011"))
        );
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("GR-S-011"))
        );

        let duplicate = add_second_seller_vat_id(greek_peppol_invoice());
        let report = validate_detailed(&duplicate).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-011"))
        );

        let valid = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(
            !valid
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-011"))
        );
    }

    #[test]
    fn gr_s_011_warns_on_credit_notes_and_preserves_raw_company_id_xpath_semantics() {
        let valid = validate_detailed(&greek_peppol_credit_note()).unwrap();
        assert!(
            !valid
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-011"))
        );

        for company_id in ["el123456783", " EL123456783", "EL123456784"] {
            let xml = greek_peppol_credit_note().replace(
                "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
                &format!("<cbc:CompanyID>{company_id}</cbc:CompanyID>"),
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(
                report
                    .warnings()
                    .any(|issue| issue.code.as_deref() == Some("GR-S-011")),
                "{company_id}"
            );
            assert!(!has_error(&report, "GR-S-011"));
        }
    }

    #[test]
    fn gr_s_008_1_warns_for_zero_or_multiple_invoice_urls_on_credit_notes() {
        let missing = validate_detailed(&greek_peppol_credit_note()).unwrap();
        assert!(
            missing
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-008-1"))
        );
        assert!(!has_error(&missing, "GR-S-008-1"));

        let one = with_invoice_url_reference(
            greek_peppol_credit_note(),
            Some("https://example.gr/credit-note/1"),
        );
        let report = validate_detailed(&one).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-008-1"))
        );

        let two = with_invoice_url_reference(
            with_invoice_url_reference(
                greek_peppol_credit_note(),
                Some("https://example.gr/credit-note/1"),
            ),
            Some("https://example.gr/credit-note/2"),
        );
        let report = validate_detailed(&two).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-008-1"))
        );
        assert!(!has_error(&report, "GR-S-008-1"));
    }

    #[test]
    fn gr_r_008_2_allows_zero_or_one_invoice_url_and_rejects_duplicates() {
        let zero = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(!has_error(&zero, "GR-R-008-2"));

        let one = with_invoice_url_reference(
            greek_peppol_invoice(),
            Some("https://example.gr/invoice/1"),
        );
        let report = validate_detailed(&one).unwrap();
        assert!(!has_error(&report, "GR-R-008-2"));

        let two = with_invoice_url_reference(
            with_invoice_url_reference(greek_peppol_invoice(), Some("https://example.gr/1")),
            Some("https://example.gr/2"),
        );
        let document = Document::parse(&two).unwrap();
        let root = document.root_element();
        let supplier = find_path(root, &["AccountingSupplierParty", "Party"]).unwrap();
        assert_eq!(party_postal_country(supplier).as_deref(), Some("GR"));
        assert_eq!(
            root.children()
                .filter(|node| {
                    node.tag_name().name() == "AdditionalDocumentReference"
                        && child(*node, "DocumentDescription")
                            .map(xml_node_string_value)
                            .as_deref()
                            == Some("##INVOICE|URL##")
                })
                .count(),
            2
        );
        let report = validate_detailed(&two).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.message.contains("GR-R-008-2")),
            "{:?}",
            report.issues
        );

        let credit_note = with_invoice_url_reference(
            with_invoice_url_reference(greek_peppol_credit_note(), Some("https://example.gr/1")),
            Some("https://example.gr/2"),
        );
        let parsed = Document::parse(&credit_note).unwrap();
        let root = parsed.root_element();
        let supplier = find_path(root, &["AccountingSupplierParty", "Party"]).unwrap();
        assert_eq!(party_postal_country(supplier).as_deref(), Some("GR"));
        let report = validate_detailed(&credit_note).unwrap();
        assert!(has_error(&report, "GR-R-008-2"));
    }

    #[test]
    fn gr_r_008_2_requires_seller_postal_country_gr() {
        let non_gr_postal = with_seller_postal_country(greek_peppol_invoice(), "DE");
        let two = with_invoice_url_reference(
            with_invoice_url_reference(non_gr_postal, Some("https://example.gr/1")),
            Some("https://example.gr/2"),
        );
        let report = validate_detailed(&two).unwrap();
        assert!(!has_error(&report, "GR-R-008-2"));
    }

    #[test]
    fn gr_r_008_3_requires_nonempty_normalized_uri_for_each_invoice_url_reference() {
        let missing_uri = with_invoice_url_reference(greek_peppol_invoice(), None);
        let report = validate_detailed(&missing_uri).unwrap();
        assert!(has_error(&report, "GR-R-008-3"));

        let whitespace_uri = with_invoice_url_reference(greek_peppol_invoice(), Some(" \t\r\n "));
        let report = validate_detailed(&whitespace_uri).unwrap();
        assert!(has_error(&report, "GR-R-008-3"));

        let valid_uri = with_invoice_url_reference(
            greek_peppol_invoice(),
            Some(" https://example.gr/invoice/1 \n"),
        );
        let report = validate_detailed(&valid_uri).unwrap();
        assert!(!has_error(&report, "GR-R-008-3"));

        let no_postal_gr = with_seller_postal_country(greek_peppol_invoice(), "DE");
        let valid_without_postal_gr =
            with_invoice_url_reference(no_postal_gr, Some("https://example.gr/invoice/1"));
        let report = validate_detailed(&valid_without_postal_gr).unwrap();
        assert!(!has_error(&report, "GR-R-008-3"));
    }

    #[test]
    fn gr_s_008_1_is_a_nonblocking_recommendation_for_exactly_one_invoice_url() {
        let missing = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(!has_error(&missing, "GR-S-008-1"));
        assert!(
            missing
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-008-1"))
        );

        let one = with_invoice_url_reference(greek_peppol_invoice(), Some("https://example.gr/1"));
        let report = validate_detailed(&one).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-008-1"))
        );

        let non_greek = validate_detailed(&VALID_INVOICE.to_string()).unwrap();
        assert!(
            !non_greek
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("GR-S-008-1"))
        );
    }

    #[test]
    fn gr_r_004_1_requires_exactly_one_mark_reference_and_r_004_2_checks_positive_prefix() {
        let missing = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(has_error(&missing, "GR-R-004-1"));

        let valid = with_mark_reference(greek_peppol_invoice(), Some("123456"));
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "GR-R-004-1"));
        assert!(!has_error(&report, "GR-R-004-2"));

        let invalid = with_mark_reference(greek_peppol_invoice(), Some("0"));
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "GR-R-004-2"));

        // The official regex has no end anchor, so a positive first digit
        // followed by non-digits still matches its published expression.
        let xpath_prefix_match = with_mark_reference(greek_peppol_invoice(), Some("1ABC"));
        let report = validate_detailed(&xpath_prefix_match).unwrap();
        assert!(!has_error(&report, "GR-R-004-2"));

        let duplicate = with_mark_reference(
            with_mark_reference(greek_peppol_invoice(), Some("1")),
            Some("2"),
        );
        let report = validate_detailed(&duplicate).unwrap();
        assert!(has_error(&report, "GR-R-004-1"));
    }

    #[test]
    fn gr_r_004_rules_apply_to_credit_notes_and_require_seller_postal_gr() {
        let credit_note = with_mark_reference(greek_peppol_credit_note(), Some("123"));
        let parsed = Document::parse(&credit_note).unwrap();
        let root = parsed.root_element();
        let supplier = find_path(root, &["AccountingSupplierParty", "Party"]).unwrap();
        assert_eq!(party_postal_country(supplier).as_deref(), Some("GR"));
        assert_eq!(supplier_country(root, supplier).as_deref(), Some("EL"));
        let report = validate_detailed(&credit_note).unwrap();
        assert!(!has_error(&report, "GR-R-004-1"));
        assert!(!has_error(&report, "GR-R-004-2"));

        let non_gr_postal = with_seller_postal_country(greek_peppol_invoice(), "DE");
        let report = validate_detailed(&non_gr_postal).unwrap();
        assert!(!has_error(&report, "GR-R-004-1"));
        assert!(!has_error(&report, "GR-R-004-2"));
    }

    #[test]
    fn gr_r_005_requires_buyer_party_name_using_raw_string_length() {
        let missing = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(has_error(&missing, "GR-R-005"));

        let present = with_buyer_party_name(greek_peppol_invoice(), "Buyer SA");
        let report = validate_detailed(&present).unwrap();
        assert!(!has_error(&report, "GR-R-005"));

        let whitespace = with_buyer_party_name(greek_peppol_invoice(), "   ");
        let report = validate_detailed(&whitespace).unwrap();
        assert!(!has_error(&report, "GR-R-005"));

        let non_greek = with_buyer_party_name(VALID_INVOICE.to_string(), "");
        let report = validate_detailed(&non_greek).unwrap();
        assert!(!has_error(&report, "GR-R-005"));
    }

    #[test]
    fn gr_r_006_requires_exactly_one_valid_el_buyer_vat_id_for_greek_receiver() {
        let missing = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(has_error(&missing, "GR-R-006"));

        let valid = with_buyer_vat_id(greek_peppol_invoice(), "EL123456783");
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "GR-R-006"));

        let wrong_prefix = with_buyer_vat_id(greek_peppol_invoice(), "GR123456783");
        let report = validate_detailed(&wrong_prefix).unwrap();
        assert!(has_error(&report, "GR-R-006"));

        let invalid_tin = with_buyer_vat_id(greek_peppol_invoice(), "EL123456784");
        let report = validate_detailed(&invalid_tin).unwrap();
        assert!(has_error(&report, "GR-R-006"));

        let duplicate = with_buyer_vat_id(
            with_buyer_vat_id(greek_peppol_invoice(), "EL123456783"),
            "EL123456783",
        );
        let report = validate_detailed(&duplicate).unwrap();
        assert!(has_error(&report, "GR-R-006"));

        let cross_border = with_buyer_postal_country(greek_peppol_invoice(), "DE");
        let report = validate_detailed(&cross_border).unwrap();
        assert!(!has_error(&report, "GR-R-006"));
    }

    #[test]
    fn gr_r_006_applies_to_greek_credit_notes() {
        let xml = greek_peppol_credit_note().replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>GR</cbc:IdentificationCode>",
        );
        let valid = with_buyer_vat_id(xml, "EL123456783");
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "GR-R-006"));

        let invalid = with_buyer_vat_id(
            greek_peppol_credit_note().replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>GR</cbc:IdentificationCode>",
            ),
            "EL123456784",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "GR-R-006"));
    }

    #[test]
    fn gr_r_002_requires_supplier_party_name_but_uses_raw_string_length() {
        let missing = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(has_error(&missing, "GR-R-002"));

        let present = with_seller_party_name(greek_peppol_invoice(), "Greek Supplier Ltd");
        let report = validate_detailed(&present).unwrap();
        assert!(!has_error(&report, "GR-R-002"));

        let whitespace = with_seller_party_name(greek_peppol_invoice(), "   ");
        let report = validate_detailed(&whitespace).unwrap();
        assert!(!has_error(&report, "GR-R-002"));
    }

    #[test]
    fn gr_r_002_applies_to_credit_notes_and_only_greek_senders() {
        let missing = greek_peppol_credit_note().replace(
            "<cbc:Name>[Seller trading name]</cbc:Name>",
            "<cbc:Name></cbc:Name>",
        );
        let report = validate_detailed(&missing).unwrap();
        assert!(has_error(&report, "GR-R-002"));

        let non_greek = VALID_INVOICE.to_string();
        let report = validate_detailed(&non_greek).unwrap();
        assert!(!has_error(&report, "GR-R-002"));
    }

    #[test]
    fn gr_r_003_validates_el_prefix_and_greek_tin_checksum() {
        let valid = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(!has_error(&valid, "GR-R-003"));

        let wrong_prefix = with_seller_vat_id(greek_peppol_invoice(), "123456783");
        let report = validate_detailed(&wrong_prefix).unwrap();
        assert!(has_error(&report, "GR-R-003"));

        let invalid_checksum = with_seller_vat_id(greek_peppol_invoice(), "EL123456784");
        let report = validate_detailed(&invalid_checksum).unwrap();
        assert!(has_error(&report, "GR-R-003"));

        // The published TinVerification function checks the first nine
        // codepoints and does not impose an additional string-length limit.
        let trailing_characters = with_seller_vat_id(greek_peppol_invoice(), "EL123456783X");
        let report = validate_detailed(&trailing_characters).unwrap();
        assert!(!has_error(&report, "GR-R-003"));
    }

    #[test]
    fn gr_r_003_uses_normalized_tax_scheme_id_and_does_not_require_a_vat_id() {
        let normalized_scheme =
            greek_peppol_invoice().replace("<cbc:ID>VAT</cbc:ID>", "<cbc:ID> VAT </cbc:ID>");
        let report = validate_detailed(&normalized_scheme).unwrap();
        assert!(!has_error(&report, "GR-R-003"));

        let no_vat_scheme =
            greek_peppol_invoice().replace("<cbc:ID>VAT</cbc:ID>", "<cbc:ID>OTHER</cbc:ID>");
        let report = validate_detailed(&no_vat_scheme).unwrap();
        assert!(!has_error(&report, "GR-R-003"));

        let no_company_id =
            greek_peppol_invoice().replace("<cbc:CompanyID>EL123456783</cbc:CompanyID>", "");
        let report = validate_detailed(&no_company_id).unwrap();
        assert!(!has_error(&report, "GR-R-003"));
    }

    #[test]
    fn gr_r_003_applies_to_credit_notes() {
        let invalid = greek_peppol_credit_note().replace(
            "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
            "<cbc:CompanyID>EL123456784</cbc:CompanyID>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "GR-R-003"));
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_greek_invoice_id_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    const GREEK_INVOICE_ID: &str = "123456783|10/12/2026|1|4|A|B";
    const GREEK_CREDIT_NOTE_ID: &str = "123456783|04/04/2016|1|4|A|B";

    fn greek_peppol_invoice() -> String {
        VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace("<cbc:ID>RE-2026-001</cbc:ID>", &format!("<cbc:ID>{GREEK_INVOICE_ID}</cbc:ID>"))
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>GR</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            )
    }

    fn greek_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:ID>123456XX</cbc:ID>",
                &format!("<cbc:ID>{GREEK_CREDIT_NOTE_ID}</cbc:ID>"),
            )
            .replace(
                "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
                "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>GR</cbc:IdentificationCode>",
            )
    }

    fn with_root_invoice_id(xml: String, invoice_id: &str) -> String {
        let start = xml.find("<cbc:ID>").expect("document ID must exist");
        let text_start = start + "<cbc:ID>".len();
        let text_end = xml[text_start..]
            .find("</cbc:ID>")
            .map(|offset| text_start + offset)
            .expect("document ID must close");
        let mut result = xml;
        result.replace_range(text_start..text_end, invoice_id);
        result
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    #[test]
    fn greek_invoice_id_requires_six_segments_only_for_greek_senders() {
        let valid = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(!has_error(&valid, "GR-R-001-1"));

        let invalid_id = with_root_invoice_id(greek_peppol_invoice(), "123456783|10/12/2026|1|4|A");
        let invalid = validate_detailed(&invalid_id).unwrap();
        assert!(has_error(&invalid, "GR-R-001-1"));

        let non_greek = VALID_INVOICE.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        );
        let non_greek = with_root_invoice_id(non_greek, "one|two|three");
        let report = validate_detailed(&non_greek).unwrap();
        for code in [
            "GR-R-001-1",
            "GR-R-001-2",
            "GR-R-001-3",
            "GR-R-001-4",
            "GR-R-001-6",
            "GR-R-001-7",
        ] {
            assert!(!has_error(&report, code), "{code}");
        }
    }

    #[test]
    fn greek_invoice_id_first_segment_requires_valid_tin_matching_supplier_or_tax_representative() {
        let valid = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(!has_error(&valid, "GR-R-001-2"));

        let mismatch = with_root_invoice_id(greek_peppol_invoice(), "000000000|10/12/2026|1|4|A|B");
        let report = validate_detailed(&mismatch).unwrap();
        assert!(has_error(&report, "GR-R-001-2"));

        let invalid_checksum = greek_peppol_invoice().replace(
            "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
            "<cbc:CompanyID>EL123456784</cbc:CompanyID>",
        );
        let invalid_checksum =
            with_root_invoice_id(invalid_checksum, "123456784|10/12/2026|1|4|A|B");
        let report = validate_detailed(&invalid_checksum).unwrap();
        assert!(has_error(&report, "GR-R-001-2"));

        let tax_representative = greek_peppol_invoice()
            .replace(
                "<cbc:CompanyID>EL123456783</cbc:CompanyID>",
                "<cbc:CompanyID>123456783</cbc:CompanyID>",
            )
            .replace(
                "</Invoice>",
                "<cac:TaxRepresentativeParty><cac:PartyTaxScheme><cbc:CompanyID>EL123456783</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty></Invoice>",
            );
        let report = validate_detailed(&tax_representative).unwrap();
        assert!(!has_error(&report, "GR-R-001-2"));
    }

    #[test]
    fn greek_invoice_id_date_segment_must_match_issue_date() {
        let valid = validate_detailed(&greek_peppol_invoice()).unwrap();
        assert!(!has_error(&valid, "GR-R-001-3"));

        for date in ["11/12/2026", "10-12-2026", "10/11/2026", "10/12/2025"] {
            let id = format!("123456783|{date}|1|4|A|B");
            let xml = with_root_invoice_id(greek_peppol_invoice(), &id);
            let report = validate_detailed(&xml).unwrap();
            assert!(has_error(&report, "GR-R-001-3"), "{date}");
        }
    }

    #[test]
    fn greek_invoice_id_third_segment_must_be_a_nonnegative_integer() {
        for value in ["0", "1", "42", "+001", "-0"] {
            let id = format!("123456783|10/12/2026|{value}|4|A|B");
            let report =
                validate_detailed(&with_root_invoice_id(greek_peppol_invoice(), &id)).unwrap();
            assert!(!has_error(&report, "GR-R-001-4"), "{value}");
        }

        for value in ["", "-1", "1.5", "NaN", "1e2"] {
            let id = format!("123456783|10/12/2026|{value}|4|A|B");
            let report =
                validate_detailed(&with_root_invoice_id(greek_peppol_invoice(), &id)).unwrap();
            assert!(has_error(&report, "GR-R-001-4"), "{value}");
        }
    }

    #[test]
    fn greek_invoice_id_fifth_and_sixth_segments_must_be_nonempty_without_trimming() {
        for id in ["123456783|10/12/2026|1|4||B", "123456783|10/12/2026|1|4|A|"] {
            let report =
                validate_detailed(&with_root_invoice_id(greek_peppol_invoice(), id)).unwrap();
            assert!(has_error(
                &report,
                if id.ends_with("||B") {
                    "GR-R-001-6"
                } else {
                    "GR-R-001-7"
                }
            ));
        }

        let whitespace_segments = "123456783|10/12/2026|1|4| | ";
        let report = validate_detailed(&with_root_invoice_id(
            greek_peppol_invoice(),
            whitespace_segments,
        ))
        .unwrap();
        assert!(!has_error(&report, "GR-R-001-6"));
        assert!(!has_error(&report, "GR-R-001-7"));
    }

    #[test]
    fn greek_invoice_id_rules_apply_to_credit_notes() {
        let valid = validate_detailed(&greek_peppol_credit_note()).unwrap();
        assert!(!has_error(&valid, "GR-R-001-1"));
        assert!(!has_error(&valid, "GR-R-001-2"));
        assert!(!has_error(&valid, "GR-R-001-3"));

        let invalid_id = with_root_invoice_id(greek_peppol_credit_note(), "123456783|04/04/2016|1");
        let report = validate_detailed(&invalid_id).unwrap();
        assert!(has_error(&report, "GR-R-001-1"));
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_icelandic_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn icelandic_peppol_invoice() -> String {
        let mut xml = VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                "<cbc:CompanyID>IS123456789</cbc:CompanyID>",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>IS</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            );
        xml = xml.replacen(
            "<cac:PostalAddress>",
            "<cac:PostalAddress><cbc:StreetName>Seller Street</cbc:StreetName>",
            1,
        );
        let buyer_start = xml.find("<cac:AccountingCustomerParty>").unwrap();
        let buyer_address = xml[buyer_start..].find("<cac:PostalAddress>").unwrap() + buyer_start;
        xml.insert_str(
            buyer_address + "<cac:PostalAddress>".len(),
            "<cbc:StreetName>Buyer Street</cbc:StreetName>",
        );
        xml
    }

    fn icelandic_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
                "<cbc:CompanyID>IS123456789</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>IS</cbc:IdentificationCode>",
            )
    }

    fn append_to_document_root(xml: String, fragment: &str) -> String {
        if xml.contains("</Invoice>") {
            xml.replacen("</Invoice>", &format!("{fragment}</Invoice>"), 1)
        } else {
            xml.replacen(
                "</ubl:CreditNote>",
                &format!("{fragment}</ubl:CreditNote>"),
                1,
            )
        }
    }

    fn with_payment_means(xml: String, code: &str, account_id: Option<&str>) -> String {
        let account = account_id
            .map(|value| format!("<cac:PayeeFinancialAccount><cbc:ID>{value}</cbc:ID></cac:PayeeFinancialAccount>"))
            .unwrap_or_default();
        append_to_document_root(
            xml,
            &format!(
                "<cac:PaymentMeans><cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode>{account}</cac:PaymentMeans>"
            ),
        )
    }

    fn with_eindagi(xml: String, id: Option<&str>) -> String {
        let id_element = id
            .map(|value| format!("<cbc:ID>{value}</cbc:ID>"))
            .unwrap_or_default();
        append_to_document_root(
            xml,
            &format!(
                "<cac:AdditionalDocumentReference>{id_element}<cbc:DocumentDescription>EINDAGI</cbc:DocumentDescription></cac:AdditionalDocumentReference>"
            ),
        )
    }

    fn with_due_date(xml: String, date: &str) -> String {
        append_to_document_root(xml, &format!("<cbc:DueDate>{date}</cbc:DueDate>"))
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    fn add_seller_kennitala(xml: String, scheme_id: &str) -> String {
        xml.replacen(
            "</cac:PartyLegalEntity>",
            &format!(
                "</cac:PartyLegalEntity><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"{scheme_id}\">1234567890</cbc:CompanyID></cac:PartyLegalEntity>"
            ),
            1,
        )
    }

    fn add_buyer_kennitala(xml: String, scheme_id: &str) -> String {
        let buyer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain buyer");
        let insertion = xml[buyer_start..]
            .find("</cac:PartyLegalEntity>")
            .map(|offset| buyer_start + offset + "</cac:PartyLegalEntity>".len())
            .expect("buyer PartyLegalEntity must exist");
        let mut result = xml;
        result.insert_str(
            insertion,
            &format!(
                "<cac:PartyLegalEntity><cbc:CompanyID schemeID=\"{scheme_id}\">1234567890</cbc:CompanyID></cac:PartyLegalEntity>"
            ),
        );
        result
    }

    fn change_buyer_country(xml: String, country: &str) -> String {
        let buyer_start = xml
            .find("<cac:AccountingCustomerParty>")
            .expect("fixture must contain buyer");
        let old = "<cbc:IdentificationCode>IS</cbc:IdentificationCode>";
        let country_start = xml[buyer_start..]
            .find(old)
            .map(|offset| buyer_start + offset)
            .expect("buyer Icelandic country must exist");
        let mut result = xml;
        result.replace_range(
            country_start..country_start + old.len(),
            &format!("<cbc:IdentificationCode>{country}</cbc:IdentificationCode>"),
        );
        result
    }

    #[test]
    fn is_r_002_requires_seller_legal_identifier_scheme_0196() {
        let missing = validate_detailed(&icelandic_peppol_invoice()).unwrap();
        assert!(has_error(&missing, "IS-R-002"));

        let valid = add_seller_kennitala(icelandic_peppol_invoice(), "0196");
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "IS-R-002"));

        let wrong_scheme = add_seller_kennitala(icelandic_peppol_invoice(), "9906");
        let report = validate_detailed(&wrong_scheme).unwrap();
        assert!(has_error(&report, "IS-R-002"));
    }

    #[test]
    fn is_r_002_and_is_r_003_apply_to_credit_notes() {
        let valid = add_seller_kennitala(icelandic_peppol_credit_note(), "0196");
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "IS-R-002"));
        assert!(!has_error(&report, "IS-R-003"));
    }

    #[test]
    fn is_r_003_requires_seller_street_and_postal_zone_elements() {
        let missing_street = icelandic_peppol_invoice()
            .replace("<cbc:StreetName>Seller Street</cbc:StreetName>", "");
        let report = validate_detailed(&missing_street).unwrap();
        assert!(has_error(&report, "IS-R-003"));

        let missing_postal =
            icelandic_peppol_invoice().replace("<cbc:PostalZone>10115</cbc:PostalZone>", "");
        let report = validate_detailed(&missing_postal).unwrap();
        assert!(has_error(&report, "IS-R-003"));

        let empty_elements = icelandic_peppol_invoice()
            .replace(
                "<cbc:StreetName>Seller Street</cbc:StreetName>",
                "<cbc:StreetName></cbc:StreetName>",
            )
            .replace(
                "<cbc:PostalZone>10115</cbc:PostalZone>",
                "<cbc:PostalZone></cbc:PostalZone>",
            );
        let report = validate_detailed(&empty_elements).unwrap();
        assert!(!has_error(&report, "IS-R-003"));
    }

    #[test]
    fn is_r_004_and_is_r_005_require_buyer_kennitala_and_address_only_for_is_is() {
        let missing_id = validate_detailed(&icelandic_peppol_invoice()).unwrap();
        assert!(has_error(&missing_id, "IS-R-004"));
        assert!(!has_error(&missing_id, "IS-R-005"));

        let valid_id = add_buyer_kennitala(icelandic_peppol_invoice(), "0196");
        let report = validate_detailed(&valid_id).unwrap();
        assert!(!has_error(&report, "IS-R-004"));

        let missing_street =
            icelandic_peppol_invoice().replace("<cbc:StreetName>Buyer Street</cbc:StreetName>", "");
        let report = validate_detailed(&missing_street).unwrap();
        assert!(has_error(&report, "IS-R-005"));

        let cross_border = change_buyer_country(icelandic_peppol_invoice(), "NO");
        let report = validate_detailed(&cross_border).unwrap();
        assert!(!has_error(&report, "IS-R-004"));
        assert!(!has_error(&report, "IS-R-005"));
        assert!(has_error(&report, "IS-R-002"));
        assert!(!has_error(&report, "IS-R-003"));
    }

    #[test]
    fn is_r_006_requires_12_character_account_for_payment_code_9() {
        let valid = with_payment_means(icelandic_peppol_invoice(), "9", Some("123456789012"));
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "IS-R-006"));

        let whitespace_normalized =
            with_payment_means(icelandic_peppol_invoice(), "9", Some(" 123456789012 "));
        let report = validate_detailed(&whitespace_normalized).unwrap();
        assert!(!has_error(&report, "IS-R-006"));

        let non_numeric = with_payment_means(icelandic_peppol_invoice(), "9", Some("ABCDEFGHIJKL"));
        let report = validate_detailed(&non_numeric).unwrap();
        assert!(!has_error(&report, "IS-R-006"));

        let missing = with_payment_means(icelandic_peppol_invoice(), "9", None);
        let report = validate_detailed(&missing).unwrap();
        assert!(has_error(&report, "IS-R-006"));

        let short = with_payment_means(icelandic_peppol_invoice(), "9", Some("12345678901"));
        let report = validate_detailed(&short).unwrap();
        assert!(has_error(&report, "IS-R-006"));
    }

    #[test]
    fn is_r_007_requires_12_character_account_for_payment_code_42() {
        let valid = with_payment_means(icelandic_peppol_invoice(), "42", Some("123456789012"));
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "IS-R-007"));

        let missing = with_payment_means(icelandic_peppol_invoice(), "42", None);
        let report = validate_detailed(&missing).unwrap();
        assert!(has_error(&report, "IS-R-007"));

        let short = with_payment_means(icelandic_peppol_invoice(), "42", Some("12345678901"));
        let report = validate_detailed(&short).unwrap();
        assert!(has_error(&report, "IS-R-007"));

        let credit_note =
            with_payment_means(icelandic_peppol_credit_note(), "42", Some("123456789012"));
        let report = validate_detailed(&credit_note).unwrap();
        assert!(!has_error(&report, "IS-R-007"));
    }

    #[test]
    fn is_r_008_requires_eindagi_id_to_be_a_valid_iso_date() {
        let valid = with_eindagi(icelandic_peppol_invoice(), Some("2024-02-29"));
        let report = validate_detailed(&valid).unwrap();
        assert!(!has_error(&report, "IS-R-008"));

        let invalid_calendar_date = with_eindagi(icelandic_peppol_invoice(), Some("2023-02-29"));
        let report = validate_detailed(&invalid_calendar_date).unwrap();
        assert!(has_error(&report, "IS-R-008"));

        let invalid_format = with_eindagi(icelandic_peppol_invoice(), Some("2024/02/29"));
        let report = validate_detailed(&invalid_format).unwrap();
        assert!(has_error(&report, "IS-R-008"));

        let missing_id = with_eindagi(icelandic_peppol_invoice(), None);
        let report = validate_detailed(&missing_id).unwrap();
        assert!(has_error(&report, "IS-R-008"));

        let no_eindagi = validate_detailed(&icelandic_peppol_invoice()).unwrap();
        assert!(!has_error(&no_eindagi, "IS-R-008"));
    }

    #[test]
    fn is_r_009_requires_due_date_when_eindagi_reference_exists() {
        let missing_due_date = with_eindagi(icelandic_peppol_invoice(), Some("2024-03-02"));
        let report = validate_detailed(&missing_due_date).unwrap();
        assert!(has_error(&report, "IS-R-009"));

        let due_date = with_due_date(
            with_eindagi(icelandic_peppol_invoice(), Some("2024-03-02")),
            "2024-03-01",
        );
        let report = validate_detailed(&due_date).unwrap();
        assert!(!has_error(&report, "IS-R-009"));

        let empty_but_present_due_date = with_due_date(
            with_eindagi(icelandic_peppol_invoice(), Some("2024-03-02")),
            "",
        );
        let report = validate_detailed(&empty_but_present_due_date).unwrap();
        assert!(!has_error(&report, "IS-R-009"));

        let no_eindagi = with_due_date(icelandic_peppol_invoice(), "2024-03-01");
        let report = validate_detailed(&no_eindagi).unwrap();
        assert!(!has_error(&report, "IS-R-009"));
    }

    #[test]
    fn is_r_010_requires_eindagi_on_or_after_due_date() {
        let same_date = with_due_date(
            with_eindagi(icelandic_peppol_invoice(), Some("2024-03-01")),
            "2024-03-01",
        );
        let report = validate_detailed(&same_date).unwrap();
        assert!(!has_error(&report, "IS-R-010"));

        let later_date = with_due_date(
            with_eindagi(icelandic_peppol_invoice(), Some("2024-03-02")),
            "2024-03-01",
        );
        let report = validate_detailed(&later_date).unwrap();
        assert!(!has_error(&report, "IS-R-010"));

        let earlier_date = with_due_date(
            with_eindagi(icelandic_peppol_invoice(), Some("2024-02-29")),
            "2024-03-01",
        );
        let report = validate_detailed(&earlier_date).unwrap();
        assert!(has_error(&report, "IS-R-010"));
    }

    #[test]
    fn is_r_001_is_a_nonblocking_warning_for_non_380_or_381_type_codes() {
        let valid = validate_detailed(&icelandic_peppol_invoice()).unwrap();
        assert!(
            !valid
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("IS-R-001"))
        );

        let invalid = icelandic_peppol_invoice().replace(
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
            "<cbc:InvoiceTypeCode>389</cbc:InvoiceTypeCode>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(
            report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("IS-R-001"))
        );
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("IS-R-001"))
        );

        let credit_note = icelandic_peppol_credit_note();
        let report = validate_detailed(&credit_note).unwrap();
        assert!(
            !report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("IS-R-001"))
        );
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_italian_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn italian_peppol_invoice() -> String {
        let mut xml = VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                "<cbc:CompanyID>IT123456789</cbc:CompanyID>",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>IT</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            );
        xml = xml.replacen(
            "<cac:PostalAddress>",
            "<cac:PostalAddress><cbc:StreetName>Via Roma 1</cbc:StreetName>",
            1,
        );
        xml
    }

    fn italian_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
                "<cbc:CompanyID>IT123456789</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>IT</cbc:IdentificationCode>",
            )
    }

    fn add_non_vat_seller_company_id(
        xml: String,
        tax_scheme: &str,
        company_id: Option<&str>,
    ) -> String {
        let company = company_id
            .map(|value| format!("<cbc:CompanyID>{value}</cbc:CompanyID>"))
            .unwrap_or_default();
        let group = format!(
            "<cac:PartyTaxScheme>{company}<cac:TaxScheme><cbc:ID>{tax_scheme}</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>"
        );
        let seller_start = xml
            .find("<cac:AccountingSupplierParty>")
            .expect("fixture must contain seller");
        let insertion = xml[seller_start..]
            .find("</cac:Party>")
            .map(|offset| seller_start + offset)
            .expect("seller Party must exist");
        let mut result = xml;
        result.insert_str(insertion, &group);
        result
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    #[test]
    fn it_r_001_validates_non_vat_company_id_length_and_character_set() {
        let no_non_vat = validate_detailed(&italian_peppol_invoice()).unwrap();
        assert!(!has_error(&no_non_vat, "IT-R-001"));

        for value in [
            "1234567890",
            "abc12345678",
            "ABCD-12345678",
            "ABCDEFGHIJKLMNOPQ",
        ] {
            let xml = add_non_vat_seller_company_id(italian_peppol_invoice(), "TAX", Some(value));
            let report = validate_detailed(&xml).unwrap();
            assert!(has_error(&report, "IT-R-001"), "{value}");
        }

        for value in ["ABC12345678", "ABCDEFGHIJKLMNOP", " ABC12345678 "] {
            let xml = add_non_vat_seller_company_id(italian_peppol_invoice(), "TAX", Some(value));
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "IT-R-001"), "{value}");
        }

        let missing_id = add_non_vat_seller_company_id(italian_peppol_invoice(), "TAX", None);
        let report = validate_detailed(&missing_id).unwrap();
        assert!(has_error(&report, "IT-R-001"));

        let normalized_vat = add_non_vat_seller_company_id(italian_peppol_invoice(), " VAT ", None);
        let report = validate_detailed(&normalized_vat).unwrap();
        assert!(!has_error(&report, "IT-R-001"));
    }

    #[test]
    fn it_r_001_applies_to_credit_notes() {
        let xml = add_non_vat_seller_company_id(italian_peppol_credit_note(), "TAX", Some("123"));
        let report = validate_detailed(&xml).unwrap();
        assert!(has_error(&report, "IT-R-001"));
    }

    #[test]
    fn it_r_002_to_it_r_004_require_seller_address_elements() {
        let missing_street =
            italian_peppol_invoice().replace("<cbc:StreetName>Via Roma 1</cbc:StreetName>", "");
        let report = validate_detailed(&missing_street).unwrap();
        assert!(has_error(&report, "IT-R-002"));

        let missing_city =
            italian_peppol_invoice().replace("<cbc:CityName>Berlin</cbc:CityName>", "");
        let report = validate_detailed(&missing_city).unwrap();
        assert!(has_error(&report, "IT-R-003"));

        let missing_postal =
            italian_peppol_invoice().replace("<cbc:PostalZone>10115</cbc:PostalZone>", "");
        let report = validate_detailed(&missing_postal).unwrap();
        assert!(has_error(&report, "IT-R-004"));

        let empty_elements = italian_peppol_invoice()
            .replace(
                "<cbc:StreetName>Via Roma 1</cbc:StreetName>",
                "<cbc:StreetName></cbc:StreetName>",
            )
            .replace(
                "<cbc:CityName>Berlin</cbc:CityName>",
                "<cbc:CityName></cbc:CityName>",
            )
            .replace(
                "<cbc:PostalZone>10115</cbc:PostalZone>",
                "<cbc:PostalZone></cbc:PostalZone>",
            );
        let report = validate_detailed(&empty_elements).unwrap();
        for code in ["IT-R-002", "IT-R-003", "IT-R-004"] {
            assert!(!has_error(&report, code), "{code}");
        }
    }

    #[test]
    fn it_r_002_to_it_r_004_apply_to_credit_notes_and_only_italian_sellers() {
        let credit_note = italian_peppol_credit_note();
        let report = validate_detailed(&credit_note).unwrap();
        for code in ["IT-R-002", "IT-R-003", "IT-R-004"] {
            assert!(!has_error(&report, code), "{code}");
        }

        let non_italian = italian_peppol_invoice()
            .replace(
                "<cbc:CompanyID>IT123456789</cbc:CompanyID>",
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>IT</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            );
        let non_italian = add_non_vat_seller_company_id(non_italian, "TAX", Some("123"));
        let report = validate_detailed(&non_italian).unwrap();
        for code in ["IT-R-001", "IT-R-002", "IT-R-003", "IT-R-004"] {
            assert!(!has_error(&report, code), "{code}");
        }
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_netherlands_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn dutch_peppol_invoice() -> String {
        VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                "<cbc:CompanyID>NL123456789B01</cbc:CompanyID>",
            )
            .replace(
                "<cac:PostalAddress>",
                "<cac:PostalAddress><cbc:StreetName>Main Street 1</cbc:StreetName>",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>NL</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            )
            .replace(
                "<cbc:RegistrationName>Muster GmbH</cbc:RegistrationName>",
                "<cbc:RegistrationName>Muster GmbH</cbc:RegistrationName><cbc:CompanyID schemeID=\"0106\">12345678</cbc:CompanyID>",
            )
            .replace(
                "<cbc:RegistrationName>Kunde AG</cbc:RegistrationName>",
                "<cbc:RegistrationName>Kunde AG</cbc:RegistrationName><cbc:CompanyID schemeID=\"0190\">12345678901234567890</cbc:CompanyID>",
            )
    }

    fn dutch_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
                "<cbc:CompanyID>NL123456789B01</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>NL</cbc:IdentificationCode>",
            )
            .replace(
                "<cbc:CompanyID>[HRA-Eintrag]</cbc:CompanyID>",
                "<cbc:CompanyID schemeID=\"0106\">12345678</cbc:CompanyID>",
            )
            .replace(
                "<cbc:RegistrationName>[Buyer name]</cbc:RegistrationName>",
                "<cbc:RegistrationName>[Buyer name]</cbc:RegistrationName><cbc:CompanyID schemeID=\"0190\">12345678901234567890</cbc:CompanyID>",
            )
            .replace(
                "<cac:AccountingSupplierParty>",
                "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-2026-001</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference><cac:OrderReference><cbc:ID>PO-2026-001</cbc:ID></cac:OrderReference><cac:AccountingSupplierParty>",
            )
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    #[test]
    fn nl_r_001_to_nl_r_009_accept_a_valid_dutch_invoice() {
        let report = validate_detailed(&dutch_peppol_invoice()).unwrap();
        for code in [
            "NL-R-001", "NL-R-002", "NL-R-003", "NL-R-004", "NL-R-005", "NL-R-006", "NL-R-007",
            "NL-R-008", "NL-R-009",
        ] {
            assert!(!has_error(&report, code), "unexpected {code}: {report:?}");
        }
    }

    #[test]
    fn nl_r_001_requires_invoice_reference_only_for_dutch_credit_notes() {
        let missing_reference = dutch_peppol_credit_note().replace(
            "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>INV-2026-001</cbc:ID></cac:InvoiceDocumentReference></cac:BillingReference>",
            "",
        );
        let report = validate_detailed(&missing_reference).unwrap();
        assert!(has_error(&report, "NL-R-001"));

        let invoice = dutch_peppol_invoice();
        let report = validate_detailed(&invoice).unwrap();
        assert!(!has_error(&report, "NL-R-001"));
    }

    #[test]
    fn nl_r_002_and_nl_r_004_require_address_elements_for_selected_parties() {
        let missing_seller_street =
            dutch_peppol_invoice().replace("<cbc:StreetName>Main Street 1</cbc:StreetName>", "");
        let report = validate_detailed(&missing_seller_street).unwrap();
        assert!(has_error(&report, "NL-R-002"));

        let missing_buyer_city =
            dutch_peppol_invoice().replace("<cbc:CityName>Hamburg</cbc:CityName>", "");
        let report = validate_detailed(&missing_buyer_city).unwrap();
        assert!(has_error(&report, "NL-R-004"));

        let empty_elements = dutch_peppol_invoice()
            .replace(
                "<cbc:StreetName>Main Street 1</cbc:StreetName>",
                "<cbc:StreetName/>",
            )
            .replace("<cbc:CityName>Berlin</cbc:CityName>", "<cbc:CityName/>")
            .replace(
                "<cbc:PostalZone>10115</cbc:PostalZone>",
                "<cbc:PostalZone/>",
            );
        let report = validate_detailed(&empty_elements).unwrap();
        assert!(!has_error(&report, "NL-R-002"));
    }

    #[test]
    fn nl_r_003_and_nl_r_005_require_an_allowed_scheme_and_nonempty_id() {
        let invalid_seller_scheme = dutch_peppol_invoice()
            .replace("schemeID=\"0106\">12345678", "schemeID=\"0000\">12345678");
        let report = validate_detailed(&invalid_seller_scheme).unwrap();
        assert!(has_error(&report, "NL-R-003"));

        let empty_seller_id = dutch_peppol_invoice().replace(
            "<cbc:CompanyID schemeID=\"0106\">12345678</cbc:CompanyID>",
            "<cbc:CompanyID schemeID=\"0106\"> </cbc:CompanyID>",
        );
        let report = validate_detailed(&empty_seller_id).unwrap();
        assert!(has_error(&report, "NL-R-003"));

        let invalid_buyer_scheme = dutch_peppol_invoice().replace(
            "schemeID=\"0190\">12345678901234567890",
            "schemeID=\"0000\">12345678901234567890",
        );
        let report = validate_detailed(&invalid_buyer_scheme).unwrap();
        assert!(has_error(&report, "NL-R-005"));
    }

    #[test]
    fn nl_r_006_requires_address_elements_for_a_dutch_tax_representative() {
        let xml = dutch_peppol_invoice().replace(
            "</cac:AccountingCustomerParty>",
            "</cac:AccountingCustomerParty><cac:TaxRepresentativeParty><cac:PartyTaxScheme><cbc:CompanyID>NL123456789B01</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme><cac:PostalAddress><cbc:StreetName>Rep Street</cbc:StreetName><cbc:CityName>Utrecht</cbc:CityName><cac:Country><cbc:IdentificationCode>NL</cbc:IdentificationCode></cac:Country></cac:PostalAddress></cac:TaxRepresentativeParty>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(has_error(&report, "NL-R-006"));
    }

    #[test]
    fn nl_r_007_uses_invoice_and_credit_note_payable_sign_exceptions() {
        let invoice_without_payment = dutch_peppol_invoice().replace(
            "<cac:PaymentMeans>\n    <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n    <cac:PayeeFinancialAccount>\n      <cbc:ID>DE02120300000000202051</cbc:ID>\n    </cac:PayeeFinancialAccount>\n  </cac:PaymentMeans>",
            "",
        );
        let report = validate_detailed(&invoice_without_payment).unwrap();
        assert!(has_error(&report, "NL-R-007"));

        let negative_invoice = invoice_without_payment.replace(
            "<cbc:PayableAmount currencyID=\"EUR\">119.00</cbc:PayableAmount>",
            "<cbc:PayableAmount currencyID=\"EUR\">-119.00</cbc:PayableAmount>",
        );
        let report = validate_detailed(&negative_invoice).unwrap();
        assert!(!has_error(&report, "NL-R-007"));

        let credit_note_without_payment = dutch_peppol_credit_note().replace(
            "<cac:PaymentMeans>\n        <cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>\n        <cac:PayeeFinancialAccount>\n            <!-- dies ist eine nicht existerende aber valide IBAN als test dummy -->\n            <cbc:ID>DE79000000001234567890</cbc:ID>\n        </cac:PayeeFinancialAccount>\n    </cac:PaymentMeans>",
            "",
        );
        let report = validate_detailed(&credit_note_without_payment).unwrap();
        assert!(!has_error(&report, "NL-R-007"));

        let negative_credit_note = credit_note_without_payment.replace(
            "<cbc:PayableAmount currencyID=\"EUR\">336.9</cbc:PayableAmount>",
            "<cbc:PayableAmount currencyID=\"EUR\">-336.9</cbc:PayableAmount>",
        );
        let report = validate_detailed(&negative_credit_note).unwrap();
        assert!(has_error(&report, "NL-R-007"));
    }

    #[test]
    fn nl_r_008_allows_only_the_six_payment_means_codes_for_nl_buyers() {
        for code in ["30", "48", "49", "57", "58", "59"] {
            let xml = dutch_peppol_invoice().replace(
                "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
                &format!("<cbc:PaymentMeansCode> {code} </cbc:PaymentMeansCode>"),
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_error(&report, "NL-R-008"), "{code}");
        }

        let invalid = dutch_peppol_invoice().replace(
            "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
            "<cbc:PaymentMeansCode>31</cbc:PaymentMeansCode>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "NL-R-008"));
    }

    #[test]
    fn nl_r_009_requires_document_order_reference_when_line_reference_exists() {
        let missing_order = dutch_peppol_credit_note().replace(
            "<cac:OrderReference><cbc:ID>PO-2026-001</cbc:ID></cac:OrderReference>",
            "",
        );
        let report = validate_detailed(&missing_order).unwrap();
        assert!(has_error(&report, "NL-R-009"));

        let no_line_reference = dutch_peppol_credit_note().replace(
            "<cac:OrderLineReference>\n            <cbc:LineID>6171175.1</cbc:LineID>\n        </cac:OrderLineReference>",
            "",
        );
        let report = validate_detailed(&no_line_reference).unwrap();
        assert!(!has_error(&report, "NL-R-009"));
    }

    #[test]
    fn dutch_rules_do_not_apply_to_non_dutch_sellers_or_xrechnung() {
        let non_dutch = dutch_peppol_invoice()
            .replace(
                "<cbc:CompanyID>NL123456789B01</cbc:CompanyID>",
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>NL</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            );
        let report = validate_detailed(&non_dutch).unwrap();
        for code in [
            "NL-R-001", "NL-R-002", "NL-R-003", "NL-R-004", "NL-R-005", "NL-R-006", "NL-R-007",
            "NL-R-008", "NL-R-009",
        ] {
            assert!(!has_error(&report, code), "{code}");
        }
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_swedish_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn swedish_peppol_invoice() -> String {
        let mut xml = VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                "<cbc:CompanyID>SE556016068001</cbc:CompanyID>",
            )
            .replace(
                "<cbc:RegistrationName>Muster GmbH</cbc:RegistrationName>",
                "<cbc:CompanyID>5560160680</cbc:CompanyID><cbc:RegistrationName>Muster GmbH</cbc:RegistrationName>",
            )
            .replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>SE</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            );
        xml = xml.replace(
            "<cbc:Percent>19</cbc:Percent>",
            "<cbc:Percent>25</cbc:Percent>",
        );
        xml
    }

    fn swedish_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
                "<cbc:CompanyID>SE556016068001</cbc:CompanyID>",
            )
            .replace(
                "<cbc:CompanyID>[HRA-Eintrag]</cbc:CompanyID>",
                "<cbc:CompanyID>5560160680</cbc:CompanyID>",
            )
            .replace(
                "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
                "<cbc:IdentificationCode>SE</cbc:IdentificationCode>",
            )
    }

    fn with_swedish_payment_means(xml: &str, account_id: &str, branch_id: &str) -> String {
        let replacement = format!(
            "<cac:PaymentMeans><cbc:PaymentMeansCode>30</cbc:PaymentMeansCode><cac:PayeeFinancialAccount><cbc:ID>{account_id}</cbc:ID><cac:FinancialInstitutionBranch><cbc:ID>{branch_id}</cbc:ID></cac:FinancialInstitutionBranch></cac:PayeeFinancialAccount></cac:PaymentMeans>"
        );
        let start = xml.find("<cac:PaymentMeans>").unwrap();
        let end =
            xml[start..].find("</cac:PaymentMeans>").unwrap() + start + "</cac:PaymentMeans>".len();
        format!("{}{}{}", &xml[..start], replacement, &xml[end..])
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    fn has_warning(report: &ValidationReport, code: &str) -> bool {
        report
            .warnings()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    #[test]
    fn se_r_001_to_r_004_and_se_r_013_validate_swedish_identifiers() {
        let xml = swedish_peppol_invoice();
        let document = parse_document(&xml).unwrap();
        let root = document.root_element();
        let supplier = find_path(root, &["AccountingSupplierParty", "Party"]).unwrap();
        assert!(
            is_swedish_postal_party(supplier),
            "seller country path: {:?}; XML contains SE country: {}",
            find_path(
                supplier,
                &["PostalAddress", "Country", "IdentificationCode"],
            )
            .map(xml_node_string_value),
            xml.contains("<cbc:IdentificationCode>SE</cbc:IdentificationCode>")
        );
        let profile = detect_profile(
            optional_text(root, &["CustomizationID"]).as_deref(),
            optional_text(root, &["ProfileID"]).as_deref(),
        );
        assert!(
            matches!(
                profile,
                ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
            ),
            "unexpected profile: {profile:?}"
        );
        let valid = validate_detailed(&xml).unwrap();
        for code in ["SE-R-001", "SE-R-002", "SE-R-003", "SE-R-004", "SE-R-013"] {
            assert!(!has_error(&valid, code), "unexpected {code}");
        }

        let bad_vat_length = swedish_peppol_invoice().replace(
            "<cbc:CompanyID>SE556016068001</cbc:CompanyID>",
            "<cbc:CompanyID>SE55601606800</cbc:CompanyID>",
        );
        let report = validate_detailed(&bad_vat_length).unwrap();
        assert!(has_error(&report, "SE-R-001"));

        let normalized_vat = swedish_peppol_invoice().replace(
            "<cbc:CompanyID>SE556016068001</cbc:CompanyID>",
            "<cbc:CompanyID>SE556016068001 </cbc:CompanyID>",
        );
        let report = validate_detailed(&normalized_vat).unwrap();
        assert!(!has_error(&report, "SE-R-001"));

        let bad_vat_digits = swedish_peppol_invoice().replace(
            "<cbc:CompanyID>SE556016068001</cbc:CompanyID>",
            "<cbc:CompanyID>SE55601606A001</cbc:CompanyID>",
        );
        let report = validate_detailed(&bad_vat_digits).unwrap();
        assert!(has_error(&report, "SE-R-002"));

        let non_numeric_org = swedish_peppol_invoice().replace(
            "<cbc:CompanyID>5560160680</cbc:CompanyID>",
            "<cbc:CompanyID>55601606A0</cbc:CompanyID>",
        );
        let report = validate_detailed(&non_numeric_org).unwrap();
        assert!(has_error(&report, "SE-R-003"));

        let wrong_org_length = swedish_peppol_invoice().replace(
            "<cbc:CompanyID>5560160680</cbc:CompanyID>",
            "<cbc:CompanyID>556016068</cbc:CompanyID>",
        );
        let report = validate_detailed(&wrong_org_length).unwrap();
        assert!(has_error(&report, "SE-R-004"));

        let bad_check_digit = swedish_peppol_invoice().replace(
            "<cbc:CompanyID>5560160680</cbc:CompanyID>",
            "<cbc:CompanyID>5560160681</cbc:CompanyID>",
        );
        let report = validate_detailed(&bad_check_digit).unwrap();
        assert!(has_error(&report, "SE-R-013"));
    }

    #[test]
    fn swedish_organisation_number_rule_applies_to_credit_notes() {
        let invalid = swedish_peppol_credit_note().replace(
            "<cbc:CompanyID>5560160680</cbc:CompanyID>",
            "<cbc:CompanyID>5560160681</cbc:CompanyID>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "SE-R-013"));
    }

    #[test]
    fn se_r_005_requires_the_exact_f_tax_registration_text() {
        let base = swedish_peppol_invoice();
        let approved = base.replace(
            "</cac:PartyTaxScheme>",
            "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID> Godkänd för F-skatt </cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );
        let report = validate_detailed(&approved).unwrap();
        assert!(!has_error(&report, "SE-R-005"));

        let rejected = base.replace(
            "</cac:PartyTaxScheme>",
            "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>NOT APPROVED</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );
        let report = validate_detailed(&rejected).unwrap();
        assert!(has_error(&report, "SE-R-005"));
    }

    #[test]
    fn se_r_006_is_limited_to_domestic_swedish_standard_vat_categories() {
        let invalid_rate = swedish_peppol_invoice().replace(
            "<cbc:Percent>25</cbc:Percent>",
            "<cbc:Percent>19</cbc:Percent>",
        );
        let report = validate_detailed(&invalid_rate).unwrap();
        assert!(has_error(&report, "SE-R-006"));

        let cross_border = invalid_rate.replace(
            "<cbc:IdentificationCode>SE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
        );
        let report = validate_detailed(&cross_border).unwrap();
        assert!(!has_error(&report, "SE-R-006"));

        let non_standard_category =
            invalid_rate.replace("<cbc:ID>S</cbc:ID>", "<cbc:ID>E</cbc:ID>");
        let report = validate_detailed(&non_standard_category).unwrap();
        assert!(!has_error(&report, "SE-R-006"));
    }

    #[test]
    fn se_r_007_to_r_010_are_non_blocking_payment_warnings() {
        let plusgiro = with_swedish_payment_means(&swedish_peppol_invoice(), "ABCD", "SE:PLUSGIRO");
        let document = parse_document(&plusgiro).unwrap();
        let root = document.root_element();
        let payment_means = find_path(root, &["PaymentMeans"]).unwrap();
        assert_eq!(
            optional_text(payment_means, &["PaymentMeansCode"]).as_deref(),
            Some("30")
        );
        assert_eq!(
            optional_text(
                payment_means,
                &["PayeeFinancialAccount", "FinancialInstitutionBranch", "ID"],
            )
            .as_deref(),
            Some("SE:PLUSGIRO")
        );
        assert_eq!(
            optional_text(payment_means, &["PayeeFinancialAccount", "ID"]).as_deref(),
            Some("ABCD")
        );
        let warnings = collect_peppol_billing_reference_warnings(root);
        assert!(
            warnings
                .iter()
                .any(|issue| issue.code.as_deref() == Some("SE-R-007")),
            "Swedish payment warnings: {warnings:?}"
        );
        let report = validate_detailed(&plusgiro).unwrap();
        assert!(has_warning(&report, "SE-R-007"));
        assert!(!has_warning(&report, "SE-R-010"));
        assert!(!has_error(&report, "SE-R-007"));

        let bankgiro = with_swedish_payment_means(&swedish_peppol_invoice(), "ABC", "SE:BANKGIRO");
        let report = validate_detailed(&bankgiro).unwrap();
        assert!(has_warning(&report, "SE-R-008"));
        assert!(has_warning(&report, "SE-R-009"));
        assert!(!has_error(&report, "SE-R-008"));
        assert!(!has_error(&report, "SE-R-009"));

        let valid_plusgiro =
            with_swedish_payment_means(&swedish_peppol_invoice(), "123456", "SE:PLUSGIRO");
        let report = validate_detailed(&valid_plusgiro).unwrap();
        assert!(!has_warning(&report, "SE-R-007"));
        assert!(!has_warning(&report, "SE-R-010"));
    }

    #[test]
    fn se_r_011_and_se_r_012_do_not_emit_warnings_for_false_schematron_tests() {
        for code in ["50", "56", "31"] {
            let xml = swedish_peppol_invoice().replace(
                "<cbc:PaymentMeansCode>58</cbc:PaymentMeansCode>",
                &format!("<cbc:PaymentMeansCode>{code}</cbc:PaymentMeansCode>"),
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_warning(&report, "SE-R-011"), "{code}");
            assert!(!has_warning(&report, "SE-R-012"), "{code}");
        }
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_norwegian_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn norwegian_peppol_invoice() -> String {
        VALID_INVOICE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
                "<cbc:CompanyID>NO745707327MVA</cbc:CompanyID>",
            )
    }

    fn norwegian_peppol_credit_note() -> String {
        VALID_CREDIT_NOTE
            .replace(
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
                "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
            )
            .replace(
                "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
                "<cbc:CompanyID>NO745707327MVA</cbc:CompanyID>",
            )
    }

    fn has_error(report: &ValidationReport, code: &str) -> bool {
        report
            .errors()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    fn has_warning(report: &ValidationReport, code: &str) -> bool {
        report
            .warnings()
            .any(|issue| issue.code.as_deref() == Some(code))
    }

    #[test]
    fn no_r_001_validates_norwegian_vat_format_and_mod11() {
        let valid = validate_detailed(&norwegian_peppol_invoice()).unwrap();
        assert!(!has_error(&valid, "NO-R-001"), "{valid:?}");

        for invalid_id in [
            "NO745707328MVA",
            "NO74570732MVA",
            "NO745707327",
            "NO000000000MVA",
            "NO745707327mva",
            "NOABCDEFGHMVA",
            "NO74570732XMVA",
        ] {
            let xml = norwegian_peppol_invoice().replace("NO745707327MVA", invalid_id);
            let report = validate_detailed(&xml).unwrap();
            assert!(has_error(&report, "NO-R-001"), "{invalid_id}: {report:?}");
        }
    }

    #[test]
    fn no_r_001_is_applied_to_credit_notes_too() {
        let invalid = norwegian_peppol_credit_note().replace("NO745707327MVA", "NO745707328MVA");
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_error(&report, "NO-R-001"), "{report:?}");
    }

    #[test]
    fn no_r_001_does_not_require_a_vat_id_or_reject_non_no_ids_by_itself() {
        let no_vat_group = norwegian_peppol_invoice()
            .replace(
                "<cac:PartyTaxScheme>\n        <cbc:CompanyID>NO745707327MVA</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>\n      </cac:PartyTaxScheme>",
                "",
            )
            .replace(
                "<cac:PostalAddress>",
                "<cac:PostalAddress><cac:Country><cbc:IdentificationCode>NO</cbc:IdentificationCode></cac:Country>",
            );
        assert!(!no_vat_group.contains("NO745707327MVA"));
        let report = validate_detailed(&no_vat_group).unwrap();
        assert!(!has_error(&report, "NO-R-001"), "{report:?}");
    }

    #[test]
    fn no_r_002_is_a_non_blocking_warning_for_invoice_and_credit_note() {
        for xml in [norwegian_peppol_invoice(), norwegian_peppol_credit_note()] {
            let report = validate_detailed(&xml).unwrap();
            assert!(has_warning(&report, "NO-R-002"), "{report:?}");
            assert!(!has_error(&report, "NO-R-002"), "{report:?}");
        }
    }

    #[test]
    fn no_r_002_accepts_exact_normalized_tax_scheme_company_id() {
        for xml in [
            norwegian_peppol_invoice().replace(
                "</cac:PartyTaxScheme>",
                "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID> Foretaksregisteret </cbc:CompanyID><cac:TaxScheme><cbc:ID> TAX </cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
            ),
            norwegian_peppol_credit_note().replace(
                "</cac:PartyTaxScheme>",
                "</cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>Foretaksregisteret</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
            ),
        ] {
            let report = validate_detailed(&xml).unwrap();
            assert!(!has_warning(&report, "NO-R-002"), "{report:?}");
        }
    }

    #[test]
    fn no_r_002_does_not_apply_to_non_norwegian_sellers() {
        let xml = VALID_INVOICE.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(!has_warning(&report, "NO-R-002"), "{report:?}");
    }
}

#[cfg(all(test, test_fixtures_available))]
mod peppol_common_rule_tests {
    use super::*;

    test_fixture!(VALID_INVOICE, "../test.xml");
    test_fixture!(
        VALID_CREDIT_NOTE,
        "../tests/fixtures/kosit/derived-credit-note-01.xml"
    );

    fn peppol_invoice() -> String {
        VALID_INVOICE.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    fn peppol_credit_note() -> String {
        VALID_CREDIT_NOTE.replace(
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
    }

    #[test]
    fn legacy_and_detailed_apis_return_the_same_peppol_blocking_findings() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0151\">123</cbc:EndpointID>",
        );

        let legacy_errors = validate(&xml).expect("legacy API should parse the invoice");
        let report = validate_detailed(&xml).expect("detailed API should parse the invoice");
        let mut detailed_errors: Vec<String> =
            report.errors().map(|issue| issue.message.clone()).collect();

        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R050")),
            "the invalid ABN must produce a blocking common-rule finding: {report:?}"
        );

        let mut legacy_sorted = legacy_errors.clone();
        legacy_sorted.sort();
        detailed_errors.sort();
        assert_eq!(
            detailed_errors, legacy_sorted,
            "legacy and detailed APIs must expose the same blocking findings"
        );

        let unique_messages: std::collections::HashSet<&str> = report
            .errors()
            .map(|issue| issue.message.as_str())
            .collect();
        assert_eq!(
            unique_messages.len(),
            report.error_count(),
            "the detailed report must not duplicate identical blocking findings"
        );

        let wasm_output = validate_js(&xml);
        assert!(
            wasm_output.contains("ОШИБКА: [PEPPOL-COMMON-R050]"),
            "the WASM text API must render the same blocking common-rule finding: {wasm_output}"
        );
        assert!(
            wasm_output.contains(&format!("Ошибок: {}", report.error_count())),
            "the WASM text API error count must match the detailed report: {wasm_output}"
        );
    }

    fn has_r058_warning(xml: &str) -> bool {
        validate_detailed(xml)
            .unwrap()
            .warnings()
            .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R058"))
    }

    fn has_r059_warning(xml: &str) -> bool {
        validate_detailed(xml)
            .unwrap()
            .warnings()
            .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R059"))
    }

    fn has_r062_warning(xml: &str) -> bool {
        validate_detailed(xml)
            .unwrap()
            .warnings()
            .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R062"))
    }

    #[test]
    fn peppol_common_r044_accepts_six_ascii_alphanumeric_characters() {
        for value in ["ABC123", "ab0123", "A1B2C3", "  Ab1234  "] {
            let normalized = normalize_xml_space(value);
            assert!(is_valid_codice_ipa(&normalized), "{value:?}");
        }

        for value in [
            "",
            "ABCDE",
            "ABCDEFG",
            "ABC-12",
            "AB 123",
            "ÄBC123",
            "１２３４５６",
        ] {
            let normalized = normalize_xml_space(value);
            assert!(!is_valid_codice_ipa(&normalized), "{value:?}");
        }
    }

    #[test]
    fn peppol_common_r044_preserves_nbsp_but_normalizes_xml_whitespace() {
        let xml_whitespace_value = normalize_xml_space(" \tABC123\r\n ");
        assert_eq!(xml_whitespace_value, "ABC123");
        assert!(is_valid_codice_ipa(&xml_whitespace_value));

        let nbsp_value = "\u{00A0}ABC123\u{00A0}";
        let normalized_nbsp_value = normalize_xml_space(nbsp_value);
        assert_eq!(normalized_nbsp_value, nbsp_value);
        assert!(!is_valid_codice_ipa(&normalized_nbsp_value));
    }

    #[test]
    fn peppol_common_r044_checks_three_contexts_on_invoice_as_warning() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0201\">bad!</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0201\">ABCDE</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID=\"0201\">ABCDEFG</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );

        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R044"))
                .count(),
            3,
            "EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID must be checked"
        );
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R044")),
            "R044 must remain warning-only"
        );
    }

    #[test]
    fn peppol_common_r044_applies_to_credit_note_and_accepts_normalized_values() {
        let mut invalid = peppol_credit_note();
        let seller_close = invalid.find("</cac:Party>").expect("seller Party exists");
        invalid.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0201\">IPA-1</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0201\">ABCDE</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID=\"0201\">ABCDEFG</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R044"))
                .count(),
            3,
            "CreditNote must check all three official contexts: {report:?}"
        );

        let mut valid = peppol_credit_note();
        let seller_close = valid.find("</cac:Party>").expect("seller Party exists");
        valid.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0201\"> \tAb12c3\n </cbc:EndpointID>",
        );
        let report = validate_detailed(&valid).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R044")),
            "XML normalize-space and lowercase ASCII letters must be accepted: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r044_ignores_other_schemes_and_contexts() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0202\">BAD!</cbc:EndpointID><cbc:ID schemeID=\"0201\">BAD!</cbc:ID>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R044")),
            "R044 must ignore other schemes and IDs outside PartyIdentification: {report:?}"
        );

        let mut selected_company_id = xml;
        let seller_close = selected_company_id
            .find("</cac:Party>")
            .expect("seller Party exists");
        selected_company_id.insert_str(
            seller_close,
            "<cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0201\">BAD!</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let selected_report = validate_detailed(&selected_company_id).unwrap();
        assert!(
            selected_report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R044")),
            "The Schematron context selects CompanyID without a PartyTaxScheme restriction"
        );
    }

    #[test]
    fn peppol_common_r045_reproduces_official_check_cf_formats() {
        for value in [
            "12345678901",
            "+1234567890",
            "-1234567890",
            "RSSMRA85T10A562S",
            "RSSMRA85T10A562A",
            "rssmra85t10a562s",
            "ABCDEF+1A23XYZ4Q",
            "ABCDEF 1A23XYZ4Q",
            "RSSMRA85T10!@#2S",
        ] {
            assert!(
                is_valid_codice_fiscale(value),
                "official checkCF should accept {value:?}"
            );
        }

        for value in [
            "1234567890",
            "1234567890A",
            "１２３４５６７８９０１",
            "RSSMRA85T10A562",
            "RSSMRA85T10A562Sx",
            "123MRA85T10A562S",
            "RSSMRA8AT10A562S",
            "RSSMRA85110A562S",
            "RSSMRA85T1AA562S",
            "RSSMRA85T10A56AS",
            "RSSMRA85T10A5621",
        ] {
            assert!(
                !is_valid_codice_fiscale(value),
                "official checkCF should reject {value:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r045_uses_xml_normalize_space_and_preserves_nbsp() {
        let xml_whitespace = normalize_xml_space(" \t12345678901\r\n ");
        assert_eq!(xml_whitespace, "12345678901");
        assert!(is_valid_codice_fiscale(&xml_whitespace));

        let nbsp_value = "\u{00A0}12345678901\u{00A0}";
        let normalized_nbsp = normalize_xml_space(nbsp_value);
        assert_eq!(normalized_nbsp, nbsp_value);
        assert!(!is_valid_codice_fiscale(&normalized_nbsp));

        // NBSP is not XML whitespace. It remains at position 12, where the
        // upstream castable-as-xs:string predicate accepts any string value.
        let nbsp_in_unconstrained_positions = "RSSMRA85T10\u{00A0}!#2S";
        assert!(is_valid_codice_fiscale(nbsp_in_unconstrained_positions));

        let mut valid_xml = peppol_invoice();
        let seller_close = valid_xml.find("</cac:Party>").expect("seller Party exists");
        valid_xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0210\"> \t12345678901\r\n </cbc:EndpointID>",
        );
        let valid_report = validate_detailed(&valid_xml).unwrap();
        assert!(
            !valid_report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R045")),
            "normalize-space XML whitespace should be accepted: {valid_report:?}"
        );

        let mut invalid_xml = peppol_invoice();
        let seller_close = invalid_xml
            .find("</cac:Party>")
            .expect("seller Party exists");
        invalid_xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0210\">\u{00A0}12345678901\u{00A0}</cbc:EndpointID>",
        );
        let nbsp_report = validate_detailed(&invalid_xml).unwrap();
        assert!(
            nbsp_report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R045")),
            "NBSP must not be stripped by normalize-space(): {nbsp_report:?}"
        );
    }

    #[test]
    fn peppol_common_r045_checks_three_contexts_on_invoice_and_credit_note_as_warning() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(
                seller_close,
                "<cbc:EndpointID schemeID=\"0210\">1234567890A</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0210\">RSSMRA85T10A5621</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0210\">bad</cbc:CompanyID></cac:PartyLegalEntity>",
            );

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R045"))
                    .count(),
                3,
                "{document_type} must warn for EndpointID, PartyIdentification/ID, and CompanyID: {report:?}"
            );
            assert!(
                !report
                    .errors()
                    .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R045")),
                "R045 must remain warning-only for {document_type}: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r045_ignores_other_schemes_and_unmatched_ids() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0201\">bad!</cbc:EndpointID><cbc:ID schemeID=\"0210\">bad</cbc:ID><cac:PartyIdentification><cbc:ID schemeID=\"0201\">bad</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0201\">bad</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R045")),
            "R045 must ignore other schemes and ID outside PartyIdentification: {report:?}"
        );

        let mut selected_company_id = xml;
        let seller_close = selected_company_id
            .find("</cac:Party>")
            .expect("seller Party exists");
        selected_company_id.insert_str(
            seller_close,
            "<cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0210\">bad</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let selected_report = validate_detailed(&selected_company_id).unwrap();
        assert!(
            selected_report
                .warnings()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R045")),
            "The official context selects CompanyID without a PartyTaxScheme restriction"
        );
    }

    #[test]
    fn peppol_common_r046_checks_endpoint_id_only_on_invoice_and_credit_note_as_warning() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(
                seller_close,
                r#"<cbc:EndpointID schemeID="9907">1234567890A</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="9907">bad</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="9907">bad</cbc:CompanyID></cac:PartyLegalEntity>"#,
            );

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R046"))
                    .count(),
                1,
                "{document_type} must warn only for EndpointID: {report:?}"
            );
            assert!(
                !report
                    .errors()
                    .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R046")),
                "R046 must remain warning-only for {document_type}: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r046_reuses_check_cf_and_normalizes_xml_whitespace() {
        for value in ["12345678901", "RSSMRA85T10A562S"] {
            assert!(is_valid_codice_fiscale(value));
        }

        let mut valid_xml = peppol_invoice();
        let seller_close = valid_xml.find("</cac:Party>").expect("seller Party exists");
        valid_xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="9907"> 	12345678901
 </cbc:EndpointID>"#,
        );
        let valid_report = validate_detailed(&valid_xml).unwrap();
        assert!(
            !valid_report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R046")),
            "R046 must use normalize-space() before checkCF: {valid_report:?}"
        );
    }

    #[test]
    fn peppol_common_r046_ignores_other_schemes_and_non_endpoint_contexts() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0210">bad</cbc:EndpointID><cbc:EndpointID schemeID="9906">bad</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="9907">bad</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="9907">bad</cbc:CompanyID></cac:PartyLegalEntity>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R046")),
            "R046 must select only EndpointID with schemeID 9907: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r047_reproduces_official_check_piva_se_it() {
        assert!(is_valid_italian_vat_code("IT12345678903"));
        assert!(is_valid_italian_vat_code("it12345678903"));
        assert!(!is_valid_italian_vat_code("IT12345678904"));
        assert!(!is_valid_italian_vat_code("IT1234567890"));
        assert!(!is_valid_italian_vat_code("IT1234567890A"));
        // The published helper returns true for values without an IT/it prefix.
        assert!(is_valid_italian_vat_code("DE123"));
        assert!(is_valid_italian_vat_code("iT12345678904"));
    }

    #[test]
    fn peppol_common_r047_checks_three_identifier_contexts_on_invoice_and_credit_note_as_warning() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(
                seller_close,
                r#"<cbc:EndpointID schemeID="0211">IT12345678904</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0211">IT12345678904</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="0211">IT12345678904</cbc:CompanyID></cac:PartyLegalEntity>"#,
            );

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R047"))
                    .count(),
                3,
                "{document_type} must warn for all three official contexts: {report:?}"
            );
            assert!(
                !report
                    .errors()
                    .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R047")),
                "R047 must remain warning-only for {document_type}: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r047_normalizes_xml_whitespace_and_accepts_non_italian_prefixes() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0211">  IT12345678903
 </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0211">DE-not-an-Italian-number</cbc:ID></cac:PartyIdentification>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R047")),
            "R047 must normalize outer XML whitespace and preserve the official non-IT bypass: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r047_ignores_other_schemes_and_unmatched_identifier_paths() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0210">IT12345678904</cbc:EndpointID><cbc:EndpointID schemeID="9906">IT12345678904</cbc:EndpointID><cac:AccountingContact><cbc:ID schemeID="0211">IT12345678904</cbc:ID></cac:AccountingContact>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R047")),
            "R047 must ignore other schemes and ID outside PartyIdentification: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r049_reproduces_official_swedish_organization_number_check() {
        assert!(is_valid_swedish_organisation_number("5560160680"));
        assert!(!is_valid_swedish_organisation_number("5560160681"));
        assert!(!is_valid_swedish_organisation_number("556016068"));
        // The shared national-rule helper checks the first ten digits; R049's
        // separate assertion additionally enforces an exact ten-character length.
        assert!(!is_valid_swedish_organisation_number("55601606A0"));
        assert!(!is_valid_swedish_organisation_number(" 5560160680 "));
    }

    #[test]
    fn peppol_common_r049_checks_all_three_contexts_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0007">5560160681</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0007">5560160681</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="0007">5560160681</cbc:CompanyID></cac:PartyLegalEntity>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R049"))
                    .count(),
                6,
                "{document_type} must reject invalid values in all three official contexts: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R049"))
                    .count(),
                0,
                "R049 must be fatal, not warning-only: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r049_rejects_non_ten_digit_and_non_numeric_values() {
        for invalid in ["556016068", "55601606800", "55601606A0"] {
            let mut xml = peppol_invoice();
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(
                seller_close,
                &format!(r#"<cbc:EndpointID schemeID="0007">{invalid}</cbc:EndpointID>"#),
            );
            let report = validate_detailed(&xml).unwrap();
            assert!(
                report
                    .errors()
                    .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R049")),
                "R049 must reject {invalid:?}: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r049_accepts_valid_values_and_normalizes_xml_whitespace() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0007\"> \t5560160680\r\n </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0007\">5560160680</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0007\">5560160680</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R049")),
            "valid Swedish organization numbers, including XML whitespace around the value, must pass: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r049_ignores_other_schemes_and_unmatched_identifier_paths() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0211">5560160681</cbc:EndpointID><cbc:EndpointID schemeID="0007">5560160681</cbc:EndpointID><cac:AccountingContact><cbc:ID schemeID="0007">5560160681</cbc:ID></cac:AccountingContact>"#,
        );
        // Remove the selected EndpointID so this case tests only excluded contexts.
        xml = xml.replace(
            r#"<cbc:EndpointID schemeID="0007">5560160681</cbc:EndpointID>"#,
            "",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R049")),
            "R049 must ignore other schemes and ID outside PartyIdentification: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r050_reproduces_official_australian_abn_mod89_check() {
        assert!(is_valid_australian_business_number("51824753556"));
        assert!(is_valid_australian_business_number("53004085616"));
        assert!(!is_valid_australian_business_number("51824753557"));
        assert!(!is_valid_australian_business_number("01824753556"));
        assert!(!is_valid_australian_business_number("5182475355"));
        assert!(!is_valid_australian_business_number("5182475355A"));
        assert!(!is_valid_australian_business_number(" 51824753556 "));
    }

    #[test]
    fn peppol_common_r050_checks_all_three_contexts_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0151">51824753557</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0151">51824753557</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="0151">51824753557</cbc:CompanyID></cac:PartyLegalEntity>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R050"))
                    .count(),
                6,
                "{document_type} must reject invalid ABNs in all three official contexts: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R050"))
                    .count(),
                0,
                "R050 must be fatal, not warning-only: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r050_accepts_valid_abns_and_normalizes_xml_whitespace() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0151\"> \t51824753556\r\n </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0151\">53004085616</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0151\">51824753556</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R050")),
            "valid ABNs, including XML whitespace around the value, must pass: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r050_rejects_wrong_length_non_numeric_and_bad_checksum_values() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0151">5182475355</cbc:EndpointID><cbc:EndpointID schemeID="0151">5182475355A</cbc:EndpointID><cbc:EndpointID schemeID="0151">51824753557</cbc:EndpointID>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R050"))
                .count(),
            3,
            "R050 must reject wrong length, non-numeric input, and invalid MOD-89 checksum: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r050_ignores_other_schemes_and_unmatched_identifier_paths() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0211">51824753557</cbc:EndpointID><cac:AccountingContact><cbc:ID schemeID="0151">51824753557</cbc:ID></cac:AccountingContact>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R050")),
            "R050 must ignore other schemes and ID outside PartyIdentification: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r052_rejects_wrong_length_and_non_ascii_digits() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        for invalid in [
            "123456789",
            "12345678901",
            "12345678A0",
            "１２３４５６７８９０",
        ] {
            xml.insert_str(
                seller_close,
                &format!(r#"<cbc:EndpointID schemeID="0096">{invalid}</cbc:EndpointID>"#),
            );
        }
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R052"))
                .count(),
            4,
            "R052 must reject wrong lengths and non-ASCII/non-numeric values: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r052_checks_all_three_official_paths_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0096">123456789A</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0096">123456789A</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0096">123456789A</cbc:CompanyID></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R052"))
                    .count(),
                6,
                "{document_type} must reject invalid values in all three official paths: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R052"))
                    .count(),
                0,
                "R052 must be fatal: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r052_accepts_valid_values_and_does_not_apply_a_checksum() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0096">0000000000</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0096">1234567890</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0096">9876543210</cbc:CompanyID></cac:PartyTaxScheme>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R052")),
            "R052 is a ten-digit format check only; it has no checksum: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r052_does_not_normalize_whitespace_or_check_unmatched_paths() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0096"> 123456789</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0096">123456789 </cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="0096">123456789A</cbc:CompanyID></cac:PartyLegalEntity><cac:AccountingContact><cbc:ID schemeID="0096">123456789A</cbc:ID></cac:AccountingContact><cbc:EndpointID schemeID="0151">123456789A</cbc:EndpointID>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R052"))
                .count(),
            2,
            "R052 must reject raw whitespace in selected paths, but ignore CompanyID outside PartyTaxScheme, unmatched ID, and other schemes: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r054_rejects_wrong_length_and_non_ascii_digits() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        for invalid in ["1234567", "123456789", "1234567A", "１２３４５６７８"] {
            xml.insert_str(
                seller_close,
                &format!(r#"<cbc:EndpointID schemeID="0106">{invalid}</cbc:EndpointID>"#),
            );
        }
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R054"))
                .count(),
            4,
            "R054 must reject wrong lengths and non-ASCII/non-numeric values: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r054_checks_all_three_official_paths_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0106">1234567A</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0106">1234567A</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0106">1234567A</cbc:CompanyID></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);
            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R054"))
                    .count(),
                6,
                "{document_type} must reject invalid values in all three official paths: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R054"))
                    .count(),
                0,
                "R054 must be fatal: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r054_accepts_eight_digits_and_normalizes_xml_whitespace() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0106">  00001234&#x9;</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0106">12345678</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0106">87654321</cbc:CompanyID></cac:PartyTaxScheme>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R054")),
            "R054 must normalize leading/trailing XML whitespace and accept any eight digits: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r054_whitespace_and_context_scope() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0106"> 12345678 </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0106">1234 5678</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="0106">12345678A</cbc:CompanyID></cac:PartyLegalEntity><cac:AccountingContact><cbc:ID schemeID="0106">12345678A</cbc:ID></cac:AccountingContact><cbc:EndpointID schemeID="0198">12345678A</cbc:EndpointID>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R054"))
                .count(),
            1,
            "R054 must accept outer whitespace, reject internal whitespace, and ignore unmatched contexts and schemes: {report:?}"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R054"))
                .count(),
            0,
            "R054 violations must be fatal: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r055_rejects_wrong_length_and_non_ascii_digits() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        for invalid in [
            "1234567890123456789",
            "123456789012345678901",
            "1234567890123456789A",
            "１２３４５６７８９０１２３４５６７８９０",
        ] {
            xml.insert_str(
                seller_close,
                &format!(r#"<cbc:EndpointID schemeID="0190">{invalid}</cbc:EndpointID>"#),
            );
        }
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R055"))
                .count(),
            4,
            "R055 must reject wrong lengths and non-ASCII/non-numeric values: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r055_checks_all_three_official_paths_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0190">1234567890123456789A</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0190">1234567890123456789A</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0190">1234567890123456789A</cbc:CompanyID></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);
            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R055"))
                    .count(),
                6,
                "{document_type} must reject invalid values in all three official paths: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R055"))
                    .count(),
                0,
                "R055 must be fatal: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r055_accepts_twenty_digits_and_normalizes_xml_whitespace() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0190">  00001234567890123456&#x9;</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0190">12345678901234567890</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0190">98765432109876543210</cbc:CompanyID></cac:PartyTaxScheme>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R055")),
            "R055 must normalize leading/trailing XML whitespace and accept any twenty digits: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r055_whitespace_and_context_scope() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0190"> 12345678901234567890 </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0190">1234567890 1234567890</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="0190">1234567890123456789A</cbc:CompanyID></cac:PartyLegalEntity><cac:AccountingContact><cbc:ID schemeID="0190">1234567890123456789A</cbc:ID></cac:AccountingContact><cbc:EndpointID schemeID="0106">1234567890123456789A</cbc:EndpointID>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R055"))
                .count(),
            1,
            "R055 must accept outer whitespace, reject internal whitespace, and ignore unmatched contexts and schemes: {report:?}"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R055"))
                .count(),
            0,
            "R055 violations must be fatal: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r057_checks_all_three_official_paths_for_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0217">12345678901</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0217">12345678901</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0217">12345678901</cbc:CompanyID></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_start = xml
                .find("<cac:AccountingCustomerParty>")
                .expect("customer party group exists");
            let customer_close = xml[customer_start..]
                .find("</cac:Party>")
                .map(|offset| customer_start + offset)
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R057"))
                    .count(),
                6,
                "{document_type}: all three official paths for seller and customer must be validated: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R057"))
                    .count(),
                0,
                "R057 violations are fatal: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r057_rejects_non_twelve_digit_and_non_ascii_values() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        for invalid in [
            "12345678901",
            "1234567890123",
            "12345678901A",
            "１２３４５６７８９０１２",
        ] {
            xml.insert_str(
                seller_close,
                &format!(r#"<cbc:EndpointID schemeID="0217">{invalid}</cbc:EndpointID>"#),
            );
        }
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R057"))
                .count(),
            4,
            "R057 requires exactly twelve ASCII digits: {report:?}"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R057"))
                .count(),
            0,
            "R057 violations are fatal: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r057_accepts_twelve_digits_and_normalizes_xml_whitespace() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0217"> &#x9;001234567890 </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0217">123456789012</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0217">000000000001</cbc:CompanyID></cac:PartyTaxScheme>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R057")),
            "R057 accepts twelve ASCII digits, including leading zeroes, after XML normalize-space(): {report:?}"
        );
    }

    #[test]
    fn peppol_common_r057_ignores_other_schemes_and_unmatched_identifier_contexts() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0190">INVALID</cbc:EndpointID><cac:PartyLegalEntity><cbc:CompanyID schemeID="0217">INVALID</cbc:CompanyID></cac:PartyLegalEntity><cac:AccountingContact><cbc:ID schemeID="0217">INVALID</cbc:ID></cac:AccountingContact><cac:PartyIdentification><cbc:ID schemeID="0190">INVALID</cbc:ID></cac:PartyIdentification>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R057")),
            "R057 must not validate other schemes or paths outside the published XPath: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r056_1_rejects_invalid_dutch_vat_formats() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        for invalid in [
            "BE123456789B12",
            "nl123456789B12",
            "NL12345678B12",
            "NL123456789B1",
            "NL123456789C12",
            "NL１２３４５６７８９B12",
        ] {
            xml.insert_str(
                seller_close,
                &format!(r#"<cbc:EndpointID schemeID="9944">{invalid}</cbc:EndpointID>"#),
            );
        }
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-1"))
                .count(),
            6,
            "R056-1 must reject wrong prefixes, case, lengths, separators, and non-ASCII digits: {report:?}"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-1"))
                .count(),
            0,
            "R056-1 violations must be fatal: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r056_1_checks_all_three_official_paths_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="9944">NL12345678B12</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="9944">NL12345678B12</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="9944">NL12345678B12</cbc:CompanyID></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-1"))
                    .count(),
                6,
                "{document_type} must reject invalid values in all three official paths for seller and customer: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-1"))
                    .count(),
                0,
                "R056-1 must be fatal: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r056_2_checks_vat_party_tax_scheme_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let invalid_vat_group = r#"<cac:PartyTaxScheme><cbc:CompanyID>NL12345678B12</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, invalid_vat_group);
            let customer_start = xml
                .find("<cac:AccountingCustomerParty>")
                .expect("customer party group exists");
            let customer_close = xml[customer_start..]
                .find("</cac:Party>")
                .map(|offset| customer_start + offset)
                .expect("customer Party exists");
            xml.insert_str(customer_close, invalid_vat_group);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-2"))
                    .count(),
                2,
                "{document_type}: seller and customer VAT CompanyID values starting with NL must be checked: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-2"))
                    .count(),
                0,
                "R056-2 is fatal: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r056_2_accepts_exact_format_and_normalizes_xml_whitespace() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cac:PartyTaxScheme><cbc:CompanyID> &#x9;NL000000000B00 </cbc:CompanyID><cac:TaxScheme><cbc:ID> VAT </cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-2")),
            "R056-2 accepts any value in the exact format and applies XML normalize-space() to CompanyID and TaxScheme/ID: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r056_2_rejects_bad_nl_values_but_ignores_non_nl_and_non_vat_contexts() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cac:PartyTaxScheme><cbc:CompanyID>NL123456789B1</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>NL123456789B12</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme><cac:PartyTaxScheme><cbc:CompanyID>DE123456789</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme><cac:PartyLegalEntity><cbc:CompanyID>NL123456789B1</cbc:CompanyID></cac:PartyLegalEntity>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-2"))
                .count(),
            1,
            "only the malformed NL-prefixed CompanyID in a VAT PartyTaxScheme is selected: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r056_1_accepts_valid_dutch_vat_and_normalizes_xml_whitespace() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="9944">  NL123456789B12&#x9;</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="9944">NL000000000B00</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="9944">NL987654321B99</cbc:CompanyID></cac:PartyTaxScheme>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-1")),
            "R056-1 checks the format only, accepts all matching digit values, and normalizes outer XML whitespace: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r056_1_rejects_internal_whitespace_and_ignores_unmatched_contexts() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="9944"> NL123456789B12 </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="9944">NL123 456789B12</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="9944">INVALID</cbc:CompanyID></cac:PartyLegalEntity><cac:AccountingContact><cbc:ID schemeID="9944">INVALID</cbc:ID></cac:AccountingContact><cbc:EndpointID schemeID="0190">INVALID</cbc:EndpointID>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-1"))
                .count(),
            1,
            "R056-1 must accept outer whitespace, reject internal whitespace, and ignore unmatched contexts and schemes: {report:?}"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R056-1"))
                .count(),
            0,
            "R056-1 violations must be fatal: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r053_rejects_wrong_prefix_length_and_non_ascii_digits() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        for invalid in [
            "SE12345678",
            "dk12345678",
            "DK1234567",
            "DK123456789",
            "DK1234567A",
            "DK１２３４５６７８",
        ] {
            xml.insert_str(
                seller_close,
                &format!(r#"<cbc:EndpointID schemeID="0198">{invalid}</cbc:EndpointID>"#),
            );
        }
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R053"))
                .count(),
            6,
            "R053 must reject wrong prefixes, lengths, and non-ASCII/non-numeric values: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r053_checks_all_three_official_paths_on_invoice_and_credit_note_as_fatal() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0198">DK12345678</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0198">DK00000000</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0198">DK87654321</cbc:CompanyID></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R053"))
                    .count(),
                0,
                "{document_type} must accept valid values in all three official paths: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R053"))
                    .count(),
                0,
                "R053 must be fatal, not a warning: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r053_rejects_invalid_values_in_all_three_paths_for_both_documents() {
        for (document_type, mut xml) in [
            ("Invoice", peppol_invoice()),
            ("CreditNote", peppol_credit_note()),
        ] {
            let identifiers = r#"<cbc:EndpointID schemeID="0198">DK1234567A</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0198">SE12345678</cbc:ID></cac:PartyIdentification><cac:PartyTaxScheme><cbc:CompanyID schemeID="0198">DK1234567</cbc:CompanyID></cac:PartyTaxScheme>"#;
            let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
            xml.insert_str(seller_close, identifiers);
            let customer_close = xml
                .find("</cac:Party>")
                .map(|first| first + "</cac:Party>".len())
                .and_then(|start| {
                    xml[start..]
                        .find("</cac:Party>")
                        .map(|offset| start + offset)
                })
                .expect("customer Party exists");
            xml.insert_str(customer_close, identifiers);

            let report = validate_detailed(&xml).unwrap();
            assert_eq!(
                report
                    .errors()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R053"))
                    .count(),
                6,
                "{document_type} must reject all six invalid identifiers: {report:?}"
            );
            assert_eq!(
                report
                    .warnings()
                    .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R053"))
                    .count(),
                0,
                "R053 violations must be fatal: {report:?}"
            );
        }
    }

    #[test]
    fn peppol_common_r053_does_not_normalize_whitespace_or_check_unmatched_paths() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            r#"<cbc:EndpointID schemeID="0198"> DK1234567</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0198">DK12345678 </cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID="0198">SE12345678</cbc:CompanyID></cac:PartyLegalEntity><cac:AccountingContact><cbc:ID schemeID="0198">SE12345678</cbc:ID></cac:AccountingContact><cbc:EndpointID schemeID="0096">1234567890</cbc:EndpointID>"#,
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R053"))
                .count(),
            2,
            "R053 must reject raw whitespace in selected paths, but ignore CompanyID outside PartyTaxScheme, unmatched ID, and other schemes: {report:?}"
        );
    }

    #[test]
    fn peppol_common_r043_validates_belgian_enterprise_number_format_and_mod97() {
        assert!(is_valid_belgian_enterprise_number("0123456749"));
        assert!(is_valid_belgian_enterprise_number("1123456770"));
        assert!(!is_valid_belgian_enterprise_number("0123456750"));
        assert!(!is_valid_belgian_enterprise_number("2123456749"));
        assert!(!is_valid_belgian_enterprise_number("123456749"));
        assert!(!is_valid_belgian_enterprise_number("012345674"));
        assert!(!is_valid_belgian_enterprise_number("01234567A9"));
        assert!(!is_valid_belgian_enterprise_number(" 0123456749 "));
        assert!(!is_valid_belgian_enterprise_number(""));
    }

    #[test]
    fn peppol_common_r043_checks_all_three_contexts_and_is_fatal() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0208\">0123456750</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0208\">2123456749</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0208\">012345674</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R043"))
                .count(),
            3,
            "EndpointID, PartyIdentification/ID, and CompanyID must all be checked"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R043"))
                .count(),
            0
        );
    }

    #[test]
    fn peppol_common_r043_checks_credit_note_and_ignores_other_schemes_and_contexts() {
        let mut invalid = peppol_credit_note();
        let seller_close = invalid.find("</cac:Party>").expect("seller Party exists");
        invalid.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0208\">0123456750</cbc:EndpointID>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R043")),
            "{report:?}"
        );

        let mut unrelated_scheme = peppol_invoice();
        let seller_close = unrelated_scheme
            .find("</cac:Party>")
            .expect("seller Party exists");
        unrelated_scheme.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0209\">0123456750</cbc:EndpointID>",
        );
        let report = validate_detailed(&unrelated_scheme).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R043")),
            "{report:?}"
        );

        let mut unrelated_context = peppol_invoice();
        let seller_close = unrelated_context
            .find("</cac:Party>")
            .expect("seller Party exists");
        unrelated_context.insert_str(
            seller_close,
            "<cbc:ID schemeID=\"0208\">0123456750</cbc:ID>",
        );
        let report = validate_detailed(&unrelated_context).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R043")),
            "{report:?}"
        );
    }

    #[test]
    fn peppol_common_r043_accepts_valid_number_in_all_three_contexts() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0208\"> 0123456749 </cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0208\">1123456770</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0208\">0123456749</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R043")),
            "{report:?}"
        );
    }

    #[test]
    fn peppol_common_r042_accepts_only_the_two_published_cvr_formats() {
        assert!(is_valid_danish_cvr_format("12345678"));
        assert!(is_valid_danish_cvr_format("DK12345678"));
        assert!(!is_valid_danish_cvr_format("DK1234567"));
        assert!(!is_valid_danish_cvr_format("DK123456789"));
        assert!(!is_valid_danish_cvr_format("1234567"));
        assert!(!is_valid_danish_cvr_format("123456789"));
        assert!(!is_valid_danish_cvr_format("DK1234ABCD"));
        assert!(!is_valid_danish_cvr_format("dk12345678"));
        assert!(!is_valid_danish_cvr_format(" DK12345678"));
        assert!(!is_valid_danish_cvr_format("12345678 "));
        assert!(!is_valid_danish_cvr_format(""));
    }

    #[test]
    fn peppol_common_r042_checks_all_three_contexts_and_is_fatal() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0184\">DK1234567</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0184\">1234567</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0184\">DK12345678X</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R042"))
                .count(),
            3,
            "EndpointID, PartyIdentification/ID, and CompanyID must all be checked"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R042"))
                .count(),
            0
        );
    }

    #[test]
    fn peppol_common_r042_checks_credit_note_and_ignores_other_schemes() {
        let mut invalid = peppol_credit_note();
        let seller_close = invalid.find("</cac:Party>").expect("seller Party exists");
        invalid.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0184\">DK1234567</cbc:EndpointID>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R042")),
            "{report:?}"
        );

        let mut unrelated_scheme = peppol_invoice();
        let seller_close = unrelated_scheme
            .find("</cac:Party>")
            .expect("seller Party exists");
        unrelated_scheme.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0185\">DK1234567</cbc:EndpointID>",
        );
        let report = validate_detailed(&unrelated_scheme).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R042")),
            "{report:?}"
        );

        let mut unrelated_context = peppol_invoice();
        let seller_close = unrelated_context
            .find("</cac:Party>")
            .expect("seller Party exists");
        unrelated_context.insert_str(seller_close, "<cbc:ID schemeID=\"0184\">DK1234567</cbc:ID>");
        let report = validate_detailed(&unrelated_context).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R042")),
            "{report:?}"
        );
    }

    #[test]
    fn peppol_common_r042_accepts_both_formats_in_all_identifier_contexts() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0184\">DK12345678</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0184\">12345678</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0184\">DK87654321</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R042")),
            "{report:?}"
        );
    }

    #[test]
    fn peppol_common_r041_validates_norwegian_mod11_number() {
        assert!(is_valid_norwegian_organization_number("745707327"));
        assert!(!is_valid_norwegian_organization_number("745707328"));
        assert!(!is_valid_norwegian_organization_number("74570732"));
        assert!(!is_valid_norwegian_organization_number("7457073270"));
        assert!(!is_valid_norwegian_organization_number("74570732A"));
        assert!(!is_valid_norwegian_organization_number("000000000"));
    }

    #[test]
    fn peppol_common_r041_checks_all_three_contexts_and_is_fatal() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0192\">745707328</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0192\">745707328</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0192\">745707328</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R041"))
                .count(),
            3,
            "EndpointID, PartyIdentification/ID, and CompanyID must all be checked"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R041"))
                .count(),
            0
        );
    }

    #[test]
    fn peppol_common_r041_checks_credit_note_and_ignores_other_schemes() {
        let mut invalid = peppol_credit_note();
        let seller_close = invalid.find("</cac:Party>").expect("seller Party exists");
        invalid.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0192\">745707328</cbc:EndpointID>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R041")),
            "{report:?}"
        );

        let mut unrelated = peppol_invoice();
        let seller_close = unrelated.find("</cac:Party>").expect("seller Party exists");
        unrelated.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0193\">745707328</cbc:EndpointID>",
        );
        let report = validate_detailed(&unrelated).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| { issue.code.as_deref() == Some("PEPPOL-COMMON-R041") }),
            "{report:?}"
        );

        let mut valid = peppol_invoice();
        let seller_close = valid.find("</cac:Party>").expect("seller Party exists");
        valid.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0192\"> 745707327 </cbc:EndpointID>",
        );
        let report = validate_detailed(&valid).unwrap();
        assert!(
            !report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R041")),
            "{report:?}"
        );
    }

    #[test]
    fn peppol_common_r040_validates_gln_length_digits_and_gs1_check_digit() {
        assert!(is_valid_gln("4006381333931"));
        assert!(is_valid_gln(" 4006381333931 "));
        assert!(!is_valid_gln("4006381333932"));
        assert!(!is_valid_gln("400638133393"));
        assert!(!is_valid_gln("40063813339310"));
        assert!(!is_valid_gln("40063813339A1"));
        assert!(!is_valid_gln(""));

        // A second known valid GLN exercises a different check digit.
        assert!(is_valid_gln("9506000134352"));
    }

    #[test]
    fn peppol_common_r040_checks_all_three_contexts_and_is_fatal() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0088\">4006381333932</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0088\">4006381333932</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0088\">4006381333932</cbc:CompanyID></cac:PartyLegalEntity>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .errors()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R040"))
                .count(),
            3,
            "EndpointID, PartyIdentification/ID, and CompanyID must all be checked"
        );
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R040"))
                .count(),
            0
        );
    }

    #[test]
    fn peppol_common_r040_checks_credit_note_and_ignores_other_schemes() {
        let mut invalid = peppol_credit_note();
        let seller_close = invalid.find("</cac:Party>").expect("seller Party exists");
        invalid.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0088\">4006381333932</cbc:EndpointID>",
        );
        let report = validate_detailed(&invalid).unwrap();
        assert!(
            report
                .errors()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R040"))
        );

        let mut unrelated = peppol_invoice();
        let seller_close = unrelated.find("</cac:Party>").expect("seller Party exists");
        unrelated.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0089\">4006381333932</cbc:EndpointID>",
        );
        let report = validate_detailed(&unrelated).unwrap();
        assert!(
            !report
                .issues
                .iter()
                .any(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R040"))
        );
    }

    #[test]
    fn peppol_common_r059_validates_mod11_and_legal_form_type() {
        assert!(is_valid_luxembourg_matricule("19912345672"));
        assert!(!is_valid_luxembourg_matricule("19912345673"));
        assert!(!is_valid_luxembourg_matricule("19919345672"));
        assert!(!is_valid_luxembourg_matricule("1991234567"));
        assert!(!is_valid_luxembourg_matricule("19912A45672"));
        assert!(!is_valid_luxembourg_matricule("1991234567x"));

        // Legal form 24 permits the published alternative check digit.
        assert!(is_valid_luxembourg_matricule("19912412345"));
        assert!(is_valid_luxembourg_matricule("19912412346"));
        assert!(!is_valid_luxembourg_matricule("19912412347"));
    }

    #[test]
    fn peppol_common_r059_checks_all_identifier_contexts_and_warns_only() {
        let mut xml = peppol_invoice();
        let seller_close = xml.find("</cac:Party>").expect("seller Party exists");
        xml.insert_str(
            seller_close,
            "<cbc:EndpointID schemeID=\"0240\">19912345673</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID=\"0240\">19912345673</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:CompanyID schemeID=\"0240\">19912345673</cbc:CompanyID></cac:PartyLegalEntity><cac:PartyTaxScheme><cbc:CompanyID schemeID=\"0240\">19912345673</cbc:CompanyID><cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );
        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R059"))
                .count(),
            4,
            "EndpointID, PartyIdentification/ID, and both CompanyID occurrences must be checked"
        );
        assert!(
            !report.issues.iter().any(|issue| {
                issue.code.as_deref() == Some("PEPPOL-COMMON-R059")
                    && issue.severity == ValidationSeverity::Error
            }),
            "R059 is a warning in the 2026-Q4 release"
        );
    }

    #[test]
    fn peppol_common_r059_checks_buyer_and_credit_note() {
        let mut invoice = peppol_invoice();
        let buyer_start = invoice.find("<cac:AccountingCustomerParty>").unwrap();
        let buyer_close = invoice[buyer_start..]
            .find("</cac:Party>")
            .map(|offset| buyer_start + offset)
            .expect("buyer Party exists");
        invoice.insert_str(
            buyer_close,
            "<cac:PartyIdentification><cbc:ID schemeID=\"0240\">19912345673</cbc:ID></cac:PartyIdentification>",
        );
        assert!(
            has_r059_warning(&invoice),
            "buyer identifier must be checked"
        );

        let credit_note = peppol_credit_note().replace(
            "</cac:Party>",
            "<cbc:EndpointID schemeID=\"0240\">19912345673</cbc:EndpointID></cac:Party>",
        );
        assert!(
            has_r059_warning(&credit_note),
            "CreditNote identifier must be checked"
        );
    }

    #[test]
    fn peppol_common_r058_checks_luxembourg_seller_vat_on_invoice() {
        let valid = peppol_invoice().replace(
            "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
            "<cbc:CompanyID>LU12345613</cbc:CompanyID>",
        );
        assert!(!has_r058_warning(&valid), "valid LU VAT must pass");

        let invalid = valid.replace("LU12345613", "LU12345614");
        let report = validate_detailed(&invalid).unwrap();
        assert!(has_r058_warning(&invalid), "invalid check digit must warn");
        assert!(
            !report.issues.iter().any(|issue| {
                issue.code.as_deref() == Some("PEPPOL-COMMON-R058")
                    && issue.severity == ValidationSeverity::Error
            }),
            "R058 must not be a blocking error in the 2026-Q4 release"
        );
    }

    #[test]
    fn peppol_common_r058_checks_buyer_and_tax_representative_vat() {
        let mut xml = peppol_invoice();
        let buyer_end = xml
            .find("</cac:AccountingCustomerParty>")
            .expect("buyer party exists");
        let buyer_party_end = xml[..buyer_end]
            .rfind("</cac:Party>")
            .expect("buyer Party exists");
        xml.insert_str(
            buyer_party_end,
            "<cac:PartyTaxScheme><cbc:CompanyID>LU12345614</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );
        xml = xml.replace(
            "</Invoice>",
            "<cac:TaxRepresentativeParty><cac:PartyTaxScheme><cbc:CompanyID>LU12345615</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty></Invoice>",
        );

        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R058"))
                .count(),
            2,
            "buyer and tax representative identifiers must both be checked"
        );
    }

    #[test]
    fn peppol_common_r058_checks_credit_note_and_normalizes_outer_xml_space() {
        let valid = peppol_credit_note().replace(
            "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
            "<cbc:CompanyID> lu12345613 </cbc:CompanyID>",
        );
        assert!(
            !has_r058_warning(&valid),
            "normalized lowercase valid VAT must pass"
        );

        let invalid = valid.replace("lu12345613", "lu12345614");
        assert!(
            has_r058_warning(&invalid),
            "CreditNote invalid VAT must warn"
        );
    }

    #[test]
    fn peppol_common_r062_validates_format_and_mod97() {
        assert!(is_valid_belgian_vat("BE0123456749"));
        assert!(is_valid_belgian_vat("be0123456749"));
        assert!(is_valid_belgian_vat(" BE0123456749 "));
        assert!(!is_valid_belgian_vat("BE0123456750"));
        assert!(!is_valid_belgian_vat("BE2123456749"));
        assert!(!is_valid_belgian_vat("BE123456749"));
        assert!(!is_valid_belgian_vat("BE012345674"));
        assert!(!is_valid_belgian_vat("BE01234567A9"));
        assert!(!is_valid_belgian_vat("0123456749"));
    }

    #[test]
    fn peppol_common_r062_checks_seller_buyer_and_tax_representative_warning_only() {
        let mut xml = peppol_invoice().replace(
            "<cbc:CompanyID>DE123456789</cbc:CompanyID>",
            "<cbc:CompanyID>BE0123456750</cbc:CompanyID>",
        );
        let buyer_end = xml
            .find("</cac:AccountingCustomerParty>")
            .expect("buyer party exists");
        let buyer_party_end = xml[..buyer_end]
            .rfind("</cac:Party>")
            .expect("buyer Party exists");
        xml.insert_str(
            buyer_party_end,
            "<cac:PartyTaxScheme><cbc:CompanyID>be0123456750</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>",
        );
        xml = xml.replace(
            "</Invoice>",
            "<cac:TaxRepresentativeParty><cac:PartyTaxScheme><cbc:CompanyID>BE0123456750</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme></cac:TaxRepresentativeParty></Invoice>",
        );

        let report = validate_detailed(&xml).unwrap();
        assert_eq!(
            report
                .warnings()
                .filter(|issue| issue.code.as_deref() == Some("PEPPOL-COMMON-R062"))
                .count(),
            3,
            "seller, buyer, and tax representative VAT identifiers must be checked"
        );
        assert!(
            !report.issues.iter().any(|issue| {
                issue.code.as_deref() == Some("PEPPOL-COMMON-R062")
                    && issue.severity == ValidationSeverity::Error
            }),
            "R062 is warning-only in the 2026-Q4 release"
        );
    }

    #[test]
    fn peppol_common_r062_checks_credit_note_and_excludes_non_vat_scheme() {
        let invalid = peppol_credit_note().replace(
            "<cbc:CompanyID>DE 123456789</cbc:CompanyID>",
            "<cbc:CompanyID> BE0123456750 </cbc:CompanyID>",
        );
        assert!(
            has_r062_warning(&invalid),
            "CreditNote invalid VAT must warn"
        );

        let excluded = peppol_invoice().replace(
            "<cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
            "<cbc:CompanyID>BE0123456750</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme>",
        );
        assert!(
            !has_r062_warning(&excluded),
            "BE CompanyID under a non-VAT tax scheme is outside R062"
        );
    }

    #[test]
    fn peppol_common_r058_only_checks_vat_tax_scheme() {
        let xml = peppol_invoice().replace(
            "<cbc:CompanyID>DE123456789</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>",
            "<cbc:CompanyID>LU12345614</cbc:CompanyID>\n        <cac:TaxScheme><cbc:ID>TAX</cbc:ID></cac:TaxScheme>",
        );
        assert!(!has_r058_warning(&xml), "non-VAT TaxScheme is outside R058");
    }
    #[test]
    fn peppol_postal_address_presence_is_checked_for_both_parties_and_documents() {
        for (xml, document_kind) in [
            (peppol_invoice(), "Invoice"),
            (peppol_credit_note(), "CreditNote"),
        ] {
            for (account_name, party_label, rule) in [
                (
                    "AccountingSupplierParty",
                    "Seller",
                    if document_kind == "Invoice" {
                        "R225"
                    } else {
                        "R156"
                    },
                ),
                (
                    "AccountingCustomerParty",
                    "Buyer",
                    if document_kind == "Invoice" {
                        "R215"
                    } else {
                        "R146"
                    },
                ),
            ] {
                let account_start = xml
                    .find(&format!("<cac:{account_name}>"))
                    .expect("fixture must contain accounting party");
                let account_end = xml[account_start..]
                    .find(&format!("</cac:{account_name}>"))
                    .map(|offset| account_start + offset)
                    .expect("accounting party must be closed");
                let group_start = xml[account_start..account_end]
                    .find("<cac:PostalAddress>")
                    .map(|offset| account_start + offset)
                    .expect("party must contain PostalAddress");
                let group_end = xml[group_start..account_end]
                    .find("</cac:PostalAddress>")
                    .map(|offset| group_start + offset + "</cac:PostalAddress>".len())
                    .expect("PostalAddress must be closed");

                let mut missing_address = xml.clone();
                missing_address.replace_range(group_start..group_end, "");
                let errors = validate(&missing_address).unwrap();
                let matching: Vec<_> = errors
                    .iter()
                    .filter(|error| error.contains(&format!("PEPPOL-EN16931-{rule}")))
                    .collect();
                assert_eq!(
                    matching.len(),
                    1,
                    "{document_kind} {party_label} missing PostalAddress must produce exactly one rule finding: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn peppol_accounting_party_postal_cardinality_covers_all_invoice_and_credit_note_rules() {
        let valid = r#"<cac:Party xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"><cac:PostalAddress><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:PostalAddress></cac:Party>"#;
        let postal_address = "<cac:PostalAddress><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:PostalAddress>";
        let country =
            "<cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country>";
        let identification_code = "<cbc:IdentificationCode>DE</cbc:IdentificationCode>";

        let validate_for_rules = |xml: &str,
                                  party_label: &str,
                                  postal_rule: &str,
                                  country_rule: &str,
                                  code_rule: &str| {
            let document = parse_document(xml).expect("test Party XML must parse");
            let mut errors = Vec::new();
            validate_party_postal_address_cardinality(
                document.root_element(),
                party_label,
                postal_rule,
                country_rule,
                code_rule,
                None,
                &mut errors,
            );
            errors
        };

        for (document_kind, party_label, postal_rule, country_rule, code_rule) in [
            ("Invoice", "Seller", "R225", "R227", "R228"),
            ("Invoice", "Buyer", "R215", "R217", "R218"),
            ("CreditNote", "Seller", "R156", "R158", "R159"),
            ("CreditNote", "Buyer", "R146", "R148", "R149"),
        ] {
            assert!(
                validate_for_rules(valid, party_label, postal_rule, country_rule, code_rule)
                    .is_empty(),
                "{document_kind} {party_label}: one PostalAddress/Country/IdentificationCode must pass"
            );

            let missing_address = valid.replace(postal_address, "");
            let errors = validate_for_rules(
                &missing_address,
                party_label,
                postal_rule,
                country_rule,
                code_rule,
            );
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{postal_rule}"))
                        && error.contains("found 0")
                }),
                "{document_kind} {party_label}: missing PostalAddress must trigger {postal_rule}: {errors:?}"
            );

            let duplicate_address =
                valid.replace("</cac:Party>", &format!("{postal_address}</cac:Party>"));
            let errors = validate_for_rules(
                &duplicate_address,
                party_label,
                postal_rule,
                country_rule,
                code_rule,
            );
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{postal_rule}"))
                        && error.contains("found 2")
                }),
                "{document_kind} {party_label}: duplicate PostalAddress must trigger {postal_rule}: {errors:?}"
            );

            let missing_country = valid.replace(country, "");
            let errors = validate_for_rules(
                &missing_country,
                party_label,
                postal_rule,
                country_rule,
                code_rule,
            );
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{country_rule}"))
                        && error.contains("found 0")
                }),
                "{document_kind} {party_label}: missing Country must trigger {country_rule}: {errors:?}"
            );

            let duplicate_country = valid.replace(
                "</cac:PostalAddress>",
                "<cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
            );
            let errors = validate_for_rules(
                &duplicate_country,
                party_label,
                postal_rule,
                country_rule,
                code_rule,
            );
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{country_rule}"))
                        && error.contains("found 2")
                }),
                "{document_kind} {party_label}: duplicate Country must trigger {country_rule}: {errors:?}"
            );

            let missing_code = valid.replace(identification_code, "");
            let errors = validate_for_rules(
                &missing_code,
                party_label,
                postal_rule,
                country_rule,
                code_rule,
            );
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{code_rule}"))
                        && error.contains("found 0")
                }),
                "{document_kind} {party_label}: missing IdentificationCode must trigger {code_rule}: {errors:?}"
            );

            let duplicate_code = valid.replace(
                "</cac:Country>",
                "<cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country>",
            );
            let errors = validate_for_rules(
                &duplicate_code,
                party_label,
                postal_rule,
                country_rule,
                code_rule,
            );
            assert!(
                errors.iter().any(|error| {
                    error.contains(&format!("PEPPOL-EN16931-{code_rule}"))
                        && error.contains("found 2")
                }),
                "{document_kind} {party_label}: duplicate IdentificationCode must trigger {code_rule}: {errors:?}"
            );
        }
    }

    #[test]
    fn peppol_accounting_party_postal_cardinality_does_not_apply_to_non_peppol_documents() {
        let mutate_account = |xml: &str, account_name: &str, mutation: &str| {
            let account_open = format!("<cac:{account_name}>");
            let account_start = xml
                .find(&account_open)
                .expect("accounting party wrapper must exist");
            let account_close = format!("</cac:{account_name}>");
            let account_end = account_start
                + xml[account_start..]
                    .find(&account_close)
                    .expect("accounting party wrapper must close")
                + account_close.len();
            let account = &xml[account_start..account_end];
            let changed = match mutation {
                "duplicate-address" => account.replacen(
                    "</cac:PostalAddress>",
                    "</cac:PostalAddress><cac:PostalAddress><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
                    1,
                ),
                "missing-country" => {
                    if account.contains("<cac:Country>") {
                        account
                            .replacen("<cac:Country>", "<cac:RemovedCountry>", 1)
                            .replacen("</cac:Country>", "</cac:RemovedCountry>", 1)
                    } else {
                        account.to_owned()
                    }
                }
                "duplicate-country-code" => account.replacen(
                    "</cac:PostalAddress>",
                    "<cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
                    1,
                ),
                _ => panic!("unknown postal mutation"),
            };
            if mutation != "missing-country" || account.contains("<cac:Country>") {
                assert_ne!(
                    changed, account,
                    "postal mutation must change the selected party"
                );
            }
            format!(
                "{}{}{}",
                &xml[..account_start],
                changed,
                &xml[account_end..]
            )
        };

        let documents = [
            (
                VALID_INVOICE,
                "Invoice",
                [
                    ("AccountingSupplierParty", "R225", "R227", "R228"),
                    ("AccountingCustomerParty", "R215", "R217", "R218"),
                ],
            ),
            (
                VALID_CREDIT_NOTE,
                "CreditNote",
                [
                    ("AccountingSupplierParty", "R156", "R158", "R159"),
                    ("AccountingCustomerParty", "R146", "R148", "R149"),
                ],
            ),
        ];

        for (xml, document_kind, parties) in documents {
            for (account_name, postal_rule, country_rule, code_rule) in parties {
                for (mutation, rule) in [
                    ("duplicate-address", postal_rule),
                    ("missing-country", country_rule),
                    ("duplicate-country-code", code_rule),
                ] {
                    let mutated = mutate_account(xml, account_name, mutation);
                    let errors = validate(&mutated).unwrap();
                    assert!(
                        !errors
                            .iter()
                            .any(|error| { error.starts_with(&format!("PEPPOL-EN16931-{rule}:")) }),
                        "non-Peppol {document_kind} {account_name} must not trigger {rule} for {mutation}: {errors:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn peppol_party_postal_address_and_country_cardinality_is_checked() {
        let valid = r#"<cac:Party xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"><cac:PostalAddress><cbc:StreetName>Main Street</cbc:StreetName><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:PostalAddress></cac:Party>"#;
        let validate_party = |xml: &str| {
            let document = parse_document(xml).expect("test XML must parse");
            let mut errors = Vec::new();
            validate_party_postal_address_cardinality(
                document.root_element(),
                "Seller",
                "R225",
                "R227",
                "R228",
                None,
                &mut errors,
            );
            errors
        };

        assert!(
            validate_party(valid).is_empty(),
            "one PostalAddress, Country, and IdentificationCode must pass"
        );

        let missing_address = r#"<cac:Party xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"/>"#;
        assert!(
            validate_party(missing_address)
                .iter()
                .any(|error| error.contains("R225") && error.contains("found 0")),
            "missing PostalAddress must be rejected"
        );

        let duplicate_address = valid.replace(
            "</cac:Party>",
            "<cac:PostalAddress><cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country></cac:PostalAddress></cac:Party>",
        );
        assert!(
            validate_party(&duplicate_address)
                .iter()
                .any(|error| error.contains("R225") && error.contains("found 2")),
            "duplicate PostalAddress must be rejected"
        );

        let missing_country = valid.replace(
            "<cac:Country><cbc:IdentificationCode>DE</cbc:IdentificationCode></cac:Country>",
            "",
        );
        assert!(
            validate_party(&missing_country)
                .iter()
                .any(|error| error.contains("R227") && error.contains("found 0")),
            "missing Country must be rejected"
        );

        let duplicate_country = valid.replace(
            "</cac:PostalAddress>",
            "<cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
        );
        assert!(
            validate_party(&duplicate_country)
                .iter()
                .any(|error| error.contains("R227") && error.contains("found 2")),
            "duplicate Country must be rejected"
        );

        let missing_country_code =
            valid.replace("<cbc:IdentificationCode>DE</cbc:IdentificationCode>", "");
        assert!(
            validate_party(&missing_country_code)
                .iter()
                .any(|error| error.contains("R228") && error.contains("found 0")),
            "missing IdentificationCode must be rejected"
        );

        let empty_country_code = valid.replace(
            "<cbc:IdentificationCode>DE</cbc:IdentificationCode>",
            "<cbc:IdentificationCode>  </cbc:IdentificationCode>",
        );
        assert!(
            validate_party(&empty_country_code)
                .iter()
                .any(|error| error.contains("R228") && error.contains("non-empty")),
            "empty IdentificationCode must be rejected"
        );

        let duplicate_country_code = valid.replace(
            "</cac:Country>",
            "<cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country>",
        );
        assert!(
            validate_party(&duplicate_country_code)
                .iter()
                .any(|error| error.contains("R228") && error.contains("found 2")),
            "duplicate IdentificationCode must be rejected"
        );

        let duplicate_optional_field = valid.replace(
            "</cac:PostalAddress>",
            "<cbc:StreetName>Second Street</cbc:StreetName></cac:PostalAddress>",
        );
        assert!(
            validate_party(&duplicate_optional_field)
                .iter()
                .any(|error| error.contains("PostalAddress") && error.contains("cbc:StreetName")),
            "duplicate optional address fields must be rejected"
        );

        let invalid_address_line = valid.replace(
            "</cac:PostalAddress>",
            "<cac:AddressLine><cbc:Other>not a Line</cbc:Other></cac:AddressLine></cac:PostalAddress>",
        );
        assert!(
            validate_party(&invalid_address_line)
                .iter()
                .any(|error| error.contains("AddressLine") && error.contains("cbc:Line")),
            "AddressLine without one direct CBC Line must be rejected"
        );

        let validate_tax_representative = |xml: &str, credit_note: bool| {
            let document = parse_document(xml).expect("test XML must parse");
            let mut errors = Vec::new();
            validate_party_postal_address_cardinality(
                document.root_element(),
                "TaxRepresentativeParty",
                if credit_note { "R197" } else { "R265" },
                if credit_note { "R199" } else { "R267" },
                if credit_note { "R200" } else { "R268" },
                None,
                &mut errors,
            );
            errors
        };

        // AddressLine is optional (0..1); when present, its Line child is 1..1.
        assert!(
            validate_tax_representative(valid, false).is_empty(),
            "Invoice TaxRepresentativeParty may omit AddressLine"
        );
        assert!(
            validate_tax_representative(valid, true).is_empty(),
            "CreditNote TaxRepresentativeParty may omit AddressLine"
        );

        let missing_line = valid.replace(
            "</cac:PostalAddress>",
            "<cac:AddressLine/></cac:PostalAddress>",
        );
        for credit_note in [false, true] {
            let errors = validate_tax_representative(&missing_line, credit_note);
            assert!(
                errors.iter().any(|error| {
                    error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                        && error.contains("ровно один cbc:Line")
                        && error.contains("найдено 0")
                }),
                "AddressLine without Line must be reported as UBL structure cardinality: {errors:?}"
            );
        }

        let duplicate_line = valid.replace(
            "</cac:PostalAddress>",
            "<cac:AddressLine><cbc:Line>One</cbc:Line><cbc:Line>Two</cbc:Line></cac:AddressLine></cac:PostalAddress>",
        );
        for credit_note in [false, true] {
            let errors = validate_tax_representative(&duplicate_line, credit_note);
            assert!(
                errors.iter().any(|error| {
                    error.starts_with("UBL-STRUCTURE-CARDINALITY:")
                        && error.contains("ровно один cbc:Line")
                        && error.contains("найдено 2")
                }),
                "duplicate Line children must be reported as UBL structure cardinality: {errors:?}"
            );
        }

        let duplicate_address_line = valid.replace(
            "</cac:PostalAddress>",
            "<cac:AddressLine><cbc:Line>One</cbc:Line></cac:AddressLine><cac:AddressLine><cbc:Line>Two</cbc:Line></cac:AddressLine></cac:PostalAddress>",
        );
        let errors = validate_tax_representative(&duplicate_address_line, false);
        assert!(
            errors.iter().any(|error| {
                error.contains("не более одной cac:AddressLine") && error.contains("найдено 2")
            }),
            "AddressLine cardinality 0..1 must reject duplicate groups: {errors:?}"
        );
    }
}
