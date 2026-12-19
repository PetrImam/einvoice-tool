/// Supported UBL billing profiles recognized by the validator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    /// Generic EN 16931 UBL syntax binding.
    En16931,
    /// German XRechnung CIUS 3.0.
    XRechnungStandard,
    /// German XRechnung Extension 3.0.
    XRechnungExtension,
    /// Peppol BIS Billing 3.0.
    PeppolBisBilling3,
}

/// Result of identifying the BT-24 / BT-23 identifier pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileDetection {
    /// Both identifiers form one of the supported profiles.
    Detected(ProfileKind),
    /// BT-24 is absent or empty.
    MissingCustomizationId,
    /// BT-23 is absent or empty.
    MissingProfileId,
    /// BT-24 is not one of the supported customization identifiers.
    UnsupportedCustomizationId(String),
    /// More than one BT-24 element was found.
    DuplicateCustomizationId,
    /// More than one BT-23 element was found.
    DuplicateProfileId,
    /// The identifiers are individually recognized but do not form a supported pair.
    MismatchedIdentifiers,
}

const EN16931_CUSTOMIZATION_ID: &str = "urn:cen.eu:en16931:2017";
const XR_STANDARD_CUSTOMIZATION_ID: &str =
    "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0";
const XR_EXTENSION_CUSTOMIZATION_ID: &str = "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0#conformant#urn:xeinkauf.de:kosit:extension:xrechnung_3.0";
pub(super) const PEPPOL_CUSTOMIZATION_ID: &str =
    "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0";
const PEPPOL_BILLING_PROFILE_ID: &str = "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0";
const PEPPOL_BILLING_WITH_RESPONSE_PROFILE_ID: &str = "urn:peppol:bis:billing_with_response";
const PEPPOL_FRANCE_REGULATED_PROFILE_ID: &str = "urn:peppol:france:billing:regulated";
const PEPPOL_FRANCE_NON_REGULATED_PROFILE_ID: &str = "urn:peppol:france:billing:non-regulated";

pub(super) fn is_peppol_profile_id(value: &str) -> bool {
    matches!(
        value,
        PEPPOL_BILLING_PROFILE_ID
            | PEPPOL_BILLING_WITH_RESPONSE_PROFILE_ID
            | PEPPOL_FRANCE_REGULATED_PROFILE_ID
            | PEPPOL_FRANCE_NON_REGULATED_PROFILE_ID
    )
}

/// Identifies a supported UBL profile from its BT-24 and BT-23 values.
///
/// Surrounding whitespace is trimmed. For generic EN 16931 and XRechnung,
/// the CustomizationID selects the profile and any non-empty ProfileID is
/// accepted. Peppol Billing 3.0 additionally requires ProfileID to match one
/// of its supported process identifiers, including the two temporary French
/// regulated and non-regulated identifiers introduced for the November 2026
/// release.
pub fn detect_profile(
    customization_id: Option<&str>,
    profile_id: Option<&str>,
) -> ProfileDetection {
    let Some(customization_id) = customization_id.map(str::trim).filter(|v| !v.is_empty()) else {
        return ProfileDetection::MissingCustomizationId;
    };
    let Some(profile_id) = profile_id.map(str::trim).filter(|v| !v.is_empty()) else {
        return ProfileDetection::MissingProfileId;
    };

    match customization_id {
        EN16931_CUSTOMIZATION_ID => ProfileDetection::Detected(ProfileKind::En16931),
        XR_STANDARD_CUSTOMIZATION_ID => ProfileDetection::Detected(ProfileKind::XRechnungStandard),
        XR_EXTENSION_CUSTOMIZATION_ID => {
            ProfileDetection::Detected(ProfileKind::XRechnungExtension)
        }
        PEPPOL_CUSTOMIZATION_ID
            if profile_id == PEPPOL_BILLING_PROFILE_ID
                || profile_id == PEPPOL_BILLING_WITH_RESPONSE_PROFILE_ID
                || profile_id == PEPPOL_FRANCE_REGULATED_PROFILE_ID
                || profile_id == PEPPOL_FRANCE_NON_REGULATED_PROFILE_ID =>
        {
            ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
        }
        PEPPOL_CUSTOMIZATION_ID => ProfileDetection::MismatchedIdentifiers,
        _ => ProfileDetection::UnsupportedCustomizationId(customization_id.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XR_PROFILE: &str = "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0";

    #[test]
    fn detects_generic_en16931_profile() {
        assert_eq!(
            detect_profile(Some(EN16931_CUSTOMIZATION_ID), Some(XR_PROFILE)),
            ProfileDetection::Detected(ProfileKind::En16931)
        );
    }

    #[test]
    fn detects_xrechnung_standard_using_exact_identifier() {
        assert_eq!(
            detect_profile(Some(XR_STANDARD_CUSTOMIZATION_ID), Some(XR_PROFILE)),
            ProfileDetection::Detected(ProfileKind::XRechnungStandard)
        );
    }

    #[test]
    fn detects_xrechnung_extension_using_exact_identifier() {
        assert_eq!(
            detect_profile(Some(XR_EXTENSION_CUSTOMIZATION_ID), Some(XR_PROFILE)),
            ProfileDetection::Detected(ProfileKind::XRechnungExtension)
        );
    }

    #[test]
    fn detects_peppol_billing_profile() {
        assert_eq!(
            detect_profile(
                Some(PEPPOL_CUSTOMIZATION_ID),
                Some(PEPPOL_BILLING_PROFILE_ID)
            ),
            ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
        );
        assert_eq!(
            detect_profile(
                Some(PEPPOL_CUSTOMIZATION_ID),
                Some(PEPPOL_BILLING_WITH_RESPONSE_PROFILE_ID)
            ),
            ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
        );
    }

    #[test]
    fn detects_temporary_french_peppol_billing_profiles() {
        for profile_id in [
            PEPPOL_FRANCE_REGULATED_PROFILE_ID,
            PEPPOL_FRANCE_NON_REGULATED_PROFILE_ID,
        ] {
            assert_eq!(
                detect_profile(Some(PEPPOL_CUSTOMIZATION_ID), Some(profile_id)),
                ProfileDetection::Detected(ProfileKind::PeppolBisBilling3)
            );
        }
    }

    #[test]
    fn missing_identifiers_are_distinguished() {
        assert_eq!(
            detect_profile(None, None),
            ProfileDetection::MissingCustomizationId
        );
        assert_eq!(
            detect_profile(Some(XR_STANDARD_CUSTOMIZATION_ID), None),
            ProfileDetection::MissingProfileId
        );
    }

    #[test]
    fn unsupported_customization_is_not_misclassified_by_substring() {
        assert_eq!(
            detect_profile(
                Some("urn:example:extension:xrechnung_3.0"),
                Some(XR_PROFILE)
            ),
            ProfileDetection::UnsupportedCustomizationId(
                "urn:example:extension:xrechnung_3.0".to_string()
            )
        );
    }

    #[test]
    fn mismatched_peppol_identifiers_are_rejected() {
        assert_eq!(
            detect_profile(Some(PEPPOL_CUSTOMIZATION_ID), Some("urn:example:other")),
            ProfileDetection::MismatchedIdentifiers
        );
    }

    #[test]
    fn identifier_comparison_trims_xml_whitespace_only() {
        assert_eq!(
            detect_profile(
                Some(&format!(" {XR_STANDARD_CUSTOMIZATION_ID}\n")),
                Some(XR_PROFILE)
            ),
            ProfileDetection::Detected(ProfileKind::XRechnungStandard)
        );
    }
}
