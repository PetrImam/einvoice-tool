use einvoice_tool::{
    ProfileDetection, ProfileKind, ValidationIssue, ValidationReport, ValidationSeverity,
    detect_profile, validate, validate_detailed, validate_js,
};

const VALID_INVOICE: &str = include_str!(concat!(env!("OUT_DIR"), "/test.xml"));

#[test]
fn public_profile_detection_types_and_function_are_accessible() {
    let result = detect_profile(Some("urn:cen.eu:en16931:2017"), Some("urn:example:process"));
    assert_eq!(result, ProfileDetection::Detected(ProfileKind::En16931));
}

#[test]
fn public_report_types_and_helpers_are_accessible() {
    let report = ValidationReport {
        issues: vec![
            ValidationIssue {
                severity: ValidationSeverity::Error,
                code: Some("BR-TEST-1".to_string()),
                message: "blocking finding".to_string(),
            },
            ValidationIssue {
                severity: ValidationSeverity::Warning,
                code: None,
                message: "non-blocking finding".to_string(),
            },
        ],
    };

    assert!(!report.is_valid());
    assert_eq!(report.error_count(), 1);
    assert_eq!(report.warning_count(), 1);
    assert_eq!(report.errors().count(), 1);
    assert_eq!(report.warnings().count(), 1);
}

#[test]
fn legacy_and_detailed_apis_keep_warning_compatibility() {
    let xml = VALID_INVOICE.replace(
        "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
        "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
    );

    assert!(validate(&xml).unwrap().is_empty());

    let report = validate_detailed(&xml).unwrap();
    assert!(report.is_valid());
    assert_eq!(report.error_count(), 0);
    assert_eq!(report.warning_count(), 1);
    assert_eq!(
        report
            .warnings()
            .next()
            .and_then(|issue| issue.code.as_deref()),
        Some("BR-DE-26")
    );
}

#[test]
fn legacy_api_includes_fatal_peppol_common_errors() {
    let xml = VALID_INVOICE
        .replace(
            "urn:xeinkauf.de:kosit:xrechnung_3.0",
            "urn:fdc:peppol.eu:2017:poacc:billing:3.0",
        )
        .replacen(
            "</cac:Party>",
            "<cac:PartyIdentification><cbc:ID schemeID=\"0217\">123</cbc:ID></cac:PartyIdentification></cac:Party>",
            1,
        );

    let legacy_errors = validate(&xml).unwrap();
    let report = validate_detailed(&xml).unwrap();
    let detailed_errors: Vec<&str> = report
        .errors()
        .map(|issue| issue.message.as_str())
        .collect();
    let legacy_messages: Vec<&str> = legacy_errors.iter().map(String::as_str).collect();

    assert!(
        legacy_errors
            .iter()
            .any(|message| message.contains("PEPPOL-COMMON-R057"))
    );
    assert_eq!(legacy_messages, detailed_errors);
}

#[test]
fn detailed_api_preserves_errors_and_warnings_together() {
    let xml = VALID_INVOICE
        .replace(
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
            "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
        )
        .replace(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
            "",
        );

    let legacy_errors = validate(&xml).unwrap();
    let report = validate_detailed(&xml).unwrap();

    assert!(!legacy_errors.is_empty());
    assert!(!report.is_valid());
    assert_eq!(report.error_count(), legacy_errors.len());
    assert_eq!(report.warning_count(), 1);
}

#[test]
fn parsing_errors_and_document_validation_errors_are_distinct() {
    assert!(validate("<Invoice").is_err());
    assert!(validate_detailed("<Invoice").is_err());

    let report = validate_detailed("<root/>").unwrap();
    assert!(!report.is_valid());
    assert_eq!(report.error_count(), 1);
    assert_eq!(report.warning_count(), 0);
}

#[test]
fn wasm_text_api_exposes_warning_severity_and_counts() {
    let xml = VALID_INVOICE.replace(
        "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
        "<cbc:InvoiceTypeCode>384</cbc:InvoiceTypeCode>",
    );
    let rendered = validate_js(&xml);

    assert!(rendered.contains("ПРЕДУПРЕЖДЕНИЕ: [BR-DE-26]"));
    assert!(rendered.contains("Ошибок: 0; предупреждений: 1"));
}
