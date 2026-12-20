# Validation scope

This document describes the validator's implemented scope, not the complete
requirements of EN 16931, XRechnung, or Peppol BIS Billing. A detected profile
does not mean that every rule belonging to that profile is implemented.

## Document syntax

| Document | Supported |
| --- | --- |
| UBL Invoice | Yes |
| UBL CreditNote | Yes |
| XRechnung Extension with UBL Invoice | Selected rules |
| XRechnung Extension with UBL CreditNote | No; rejected as unsupported |
| Factur-X / ZUGFeRD (CII) | No |
| Polish KSeF FA(3) | No |

## Recognized profiles

Profile identification reads both BT-24 (CustomizationID) and BT-23
(ProfileID):

- Generic EN 16931 UBL syntax binding.
- XRechnung 3.0 Standard.
- XRechnung 3.0 Extension.
- Peppol BIS Billing 3.0, including the standard Billing 01 and Billing with
  Response identifiers and the two temporary French regulated/non-regulated
  process identifiers introduced in the November 2026 release.

Surrounding XML whitespace is trimmed. The CustomizationID must match a
supported syntax/profile identifier. A non-empty ProfileID is required for
generic EN 16931 and XRechnung profiles, but those profiles do not restrict it
to a fixed process-identifier allowlist. Peppol Billing additionally requires
one of its approved ProfileID values. During document validation, missing,
duplicate, unsupported, and mismatched identifiers are distinguished.
Recognition is not a certification claim.

## Implemented validation areas

### General UBL and monetary checks

- Required document identifiers, dates, currency, parties, and line structures.
- UBL namespace and document-root checks for Invoice and CreditNote.
- Monetary totals and reconciliation of line totals, document allowances and
  charges, tax-exclusive/tax-inclusive totals, prepaid amounts, rounding, and
  payable amount.
- Decimal/integer monetary arithmetic with checked operations; no binary
  floating-point arithmetic for monetary calculations.
- Monetary currency attributes and document/tax currency consistency.
- Duplicate monetary elements and duplicate VAT breakdown groups.

### VAT

The implemented VAT category set is AE, E, S, Z, G, O, K, L, and M. Checks
cover category/rate consistency, TaxScheme identifiers, line and
document-level allowance/charge VAT data, VAT breakdown calculations, and
taxable-base reconciliation by category and normalized rate.

This is not a complete validation of every VAT exemption reason code, national
VAT deviation, or external code list.

### XRechnung Standard and Extension

Implemented mandatory and conditional rule groups include:

- BR-DE-1 through BR-DE-9 and BR-DE-16.
- BR-DE-10 and BR-DE-11 for delivery address data when supplied.
- BR-DE-23 through BR-DE-25 for payment-means compatibility.
- BR-DE-30 and BR-DE-31 for direct-debit identifiers.
- Extension BR-DEX-03 for SubInvoiceLine VAT information.
- Extension BR-DEX-10 through BR-DEX-14 for third-party payment data,
  precision, and currency.

The XRechnung Extension checks apply to UBL Invoice only. They are not applied
to CreditNote as though the Extension syntax binding supported it.

### Peppol BIS Billing 3.0

Profile-specific checks include the supported InvoiceTypeCode and
CreditNoteTypeCode subsets, buyer-reference/order-reference alternatives,
and the UBL Invoice country restrictions in PEPPOL-EN16931-P0112. The DE/DE
condition uses each party's postal-address country. The country fallback used
for the SK/SK condition checks the seller VAT prefix, then seller tax
representative VAT prefix, then seller postal country; for the buyer it checks
the buyer VAT prefix, then buyer postal country. Codes 326 and 389 require
DE/DE; code 384 permits DE/DE or SK/SK. This country restriction is implemented
for Peppol UBL Invoice only. PEPPOL-EN16931-R010 and R020 also require the
buyer and seller Party/EndpointID elements on both UBL Invoice and UBL
CreditNote. PEPPOL-EN16931-R008 also rejects every leaf element whose text
content is empty or consists only of XML whitespace on both document types;
container elements with child elements are not treated as empty. R008 is
scoped to the detected Peppol profile. PEPPOL-EN16931-R007 is enforced through
exact profile detection: the approved Billing 01 and Billing with Response
ProfileID values and the two temporary French regulated/non-regulated process
identifiers are recognized with the Peppol Billing CustomizationID; an unknown
process identifier is reported as R007 for Invoice and CreditNote. R002 limits
document-level cbc:Note to one, except when both seller and buyer postal
countries are Germany; it applies to Invoice and CreditNote and does not count
notes nested inside other groups.

- R061 requires a PaymentMandate reference for direct-debit PaymentMeans codes
  49 and 59 on Invoice and CreditNote. R080 permits at most one document-level
  AdditionalDocumentReference with DocumentTypeCode 50 (project reference).
- R100 limits each InvoiceLine/CreditNoteLine to one DocumentReference; R101
  requires a supplied line DocumentReference to use DocumentTypeCode 130
  (Invoice line object).
- R110/R111 require supplied line-period start/end dates to remain within the
  corresponding document-level InvoicePeriod boundaries. Date comparisons
  are applied when both compared values are valid YYYY-MM-DD calendar dates.
- R120 reconciles each InvoiceLine/CreditNoteLine LineExtensionAmount against
  quantity × net price / price base quantity plus line charges minus line
  allowances, using the official 0.02 tolerance. R121 requires a supplied
  Price/BaseQuantity to be greater than zero. R130 requires a supplied
  Price/BaseQuantity unitCode to match the corresponding line quantity unitCode
  when that quantity is present. These checks apply to Peppol Invoice and
  CreditNote.

R040 checks document- and line-level
AllowanceCharge calculations with the official 0.02 tolerance; R041/R042
require BaseAmount and MultiplierFactorNumeric together; R043 validates
ChargeIndicator on document- and line-level groups. R044 rejects charges in
Price/AllowanceCharge, and R046 reconciles PriceAmount to BaseAmount minus
Amount when a gross price is supplied. The R040-R046 rules are applied to
Peppol Invoice and CreditNote only.
The following currency and tax-total rules are also implemented for Peppol
UBL Invoice and UBL CreditNote:

- R051 requires currencyID on monetary amount elements to match
  DocumentCurrencyCode. TaxCurrencyCode is permitted only on the separate
  root-level TaxTotal without TaxSubtotal (BT-111), not on the tax breakdown
  TaxTotal or its TaxSubtotal amounts.
- R053 requires exactly one root-level TaxTotal containing TaxSubtotal.
- R054 requires exactly one root-level TaxTotal without TaxSubtotal when
  TaxCurrencyCode is present, and none when it is absent.
- R055 requires the document-currency VAT total and accounting-currency VAT
  total to have the same operational sign. Zero is treated as non-negative
  and non-positive, matching the official XPath comparison.

Peppol party tax identifier checks also include:

- Seller and buyer PartyTaxScheme CompanyID and TaxScheme/ID cardinality when
  those optional groups are supplied (Invoice and CreditNote).
- Tax representative party name, VAT PartyTaxScheme, CompanyID, postal address,
  country, and country identification-code cardinality when BG-11 is supplied.
- BR-56: a supplied tax representative must include a VAT-scheme CompanyID.
- BR-CO-09: VAT identifiers for seller, buyer, and tax representative must begin
  with a prefix from the exact country-prefix set in the November 2026 rule;
  Greece may additionally use EL.

Peppol UBL structural-cardinality checks are also applied to selected business
groups on Invoice and CreditNote:

- Seller and Buyer PartyName groups are optional but limited to one; each
  supplied group must contain exactly one Name. Contact is optional and limited
  to one, with at most one Name, Telephone, and ElectronicMail.
- Seller and Buyer each require exactly one PartyLegalEntity and RegistrationName;
  CompanyID is limited to zero or one. Each party requires exactly one
  PostalAddress, Country, and Country/IdentificationCode.
- PartyIdentification permits 0..n Seller groups and at most one Buyer or Payee
  group; every supplied group must contain exactly one ID.
- PartyTaxScheme permits at most two Seller groups and one Buyer group. Each
  supplied group must contain exactly one TaxScheme/ID and one CompanyID.
- A supplied TaxRepresentativeParty is checked for its required PartyName,
  PartyTaxScheme, CompanyID, PostalAddress, Country, and IdentificationCode
  cardinalities, in addition to BR-56.
- A supplied PayeeParty must contain exactly one PartyName; each supplied
  PayeeParty/PartyLegalEntity must contain exactly one CompanyID. Each supplied
  PayeeFinancialAccount and FinancialInstitutionBranch must contain exactly
  one ID; each supplied PaymentMandate/PayerFinancialAccount must contain
  exactly one ID; each supplied PaymentTerms must contain exactly one Note.
  These last checks implement PEPPOL-EN16931-R187–R192 for CreditNote and
  R255–R260 for Invoice.

The validator also implements all **120 active inferred-cardinality assertions
(PEPPOL-EN16931-R141–R276)** in the November 2026 / 2026-Q4 UBL Schematron for
both Invoice and CreditNote. Inactive, retired, or non-applicable identifiers
in that numeric range are not treated as active requirements. This
cardinality coverage does not imply complete coverage of other Peppol rules.

- BR-O-11: a VAT breakdown using category O (not subject to VAT) cannot be combined with another VAT-category breakdown. Applied to Peppol UBL Invoice and CreditNote, and only to VAT TaxScheme breakdowns.
- BR-48: each VAT TaxSubtotal using TaxScheme VAT must contain a VAT rate (Percent), except category O. Applied to Peppol UBL Invoice and CreditNote.
- BR-S-10/BR-Z-10 prohibit VAT exemption reason code/text on VAT breakdown categories S and Z. BR-E-10, BR-AE-10, BR-IC-10, BR-G-10, and BR-O-10 require a reason code or reason text on categories E, AE, K, G, and O respectively.
- BR-CL-22 validates each VAT breakdown TaxExemptionReasonCode against the exact November 2026 CEF VATEX code list, including EU, French, and Spanish national codes. It follows the official rule's case-insensitive, normalized exact-token comparison and rejects internal whitespace or multiple codes in one value. The check is scoped to VAT TaxSubtotal breakdowns for Invoice and CreditNote.
- PEPPOL-EN16931-P0104 through P0111 enforce the November 2026 VATEX code/category mappings: VATEX-EU-G → G, VATEX-EU-O → O, VATEX-EU-IC → K, VATEX-EU-AE → AE, and VATEX-EU-D/F/I/J → E. These checks remain scoped to VAT TaxSubtotal breakdowns for Invoice and CreditNote. The validator does not determine whether the underlying transaction is legally exempt and does not semantically interpret free-text exemption reasons.

These checks cover only the currently encoded subset of Peppol rules.

The selected Dutch national rules NL-R-001–NL-R-009 are also implemented for Peppol UBL:
NL-R-001 requires an invoice reference on a Dutch-supplier CreditNote; NL-R-002
requires seller street, city, and postal-zone elements; NL-R-003 requires each
existing seller legal CompanyID to use scheme 0106 or 0190 and contain a
non-empty value. For NL/NL transactions, NL-R-004 and NL-R-005 apply the
corresponding address and legal-identifier checks to the buyer. NL-R-006 checks
street, city, and postal-zone elements on each existing Dutch tax-representative
address. NL-R-007 requires PaymentMeans when the payable amount represents a
customer-to-supplier payment, respecting the Invoice/CreditNote sign exceptions.
NL-R-008 restricts each supplied payment means code to 30, 48, 49, 57, 58, or
59 for NL/NL transactions. NL-R-009 requires a document-level OrderReference/ID
when an order-line LineID is supplied. These are selected national checks, not
complete Dutch or Peppol conformance.

The selected Norwegian national rules NO-R-001 and NO-R-002 are also implemented
for Peppol UBL Invoice and CreditNote. NO-R-001 validates a supplied VAT
PartyTaxScheme CompanyID when it begins with NO: the complete value must match
NO + nine digits + MVA, and the nine-digit organization number must pass the
official MOD-11 check. In accordance with the published XPath, this assertion
does not itself require a VAT identifier to be present or reject a non-NO VAT
identifier. NO-R-002 emits a non-blocking warning unless a supplier
PartyTaxScheme has normalized TaxScheme/ID TAX and normalized CompanyID
Foretaksregisteret. The warning does not invalidate the document. These are
selected national checks, not full Norwegian or Peppol conformance.


Conditional VAT identifier rules from the November 2026 EN 16931 UBL rule set are
also checked for Peppol Invoice and CreditNote documents:

- BR-S-02/-03/-04, BR-Z-02/-03/-04, and BR-E-02/-03/-04 require a seller
  tax identifier (VAT or another tax registration identifier), or a tax
  representative VAT identifier, when the corresponding VAT category occurs
  on a line, document allowance, or document charge.
- BR-AE-02/-03/-04 (reverse charge) require a seller tax identifier or tax
  representative VAT identifier, and either a buyer VAT identifier or buyer
  legal registration identifier.
- BR-IC-02/-03/-04 (intra-community supply) require seller VAT or tax
  representative VAT and buyer VAT identifiers.
- BR-G-02/-03/-04 (export) require seller VAT or tax representative VAT.
- BR-O-02/-03/-04 (not subject to VAT) prohibit seller, buyer, and tax
  representative VAT identifiers when category O is used.
- A VAT category triggers these checks only when its TaxScheme/ID is VAT.
  Line-level and document-level allowance/charge categories are checked
  separately. Other exemption reason, national, and legal requirements remain
  outside this selected implementation scope.

### PEPPOL-COMMON identifier rules

The following November 2026 / 2026-Q4 UBL PEPPOL-COMMON rules are implemented.
Fatal findings are blocking errors; warning findings are advisory and appear
only in the detailed report. The scheme identifiers below are a concise
index; the precise XML selector for each rule is not interchangeable with
another rule using the same scheme.

| Rule | Identifier / check summary | Severity |
| --- | --- | --- |
| R040 | 0088 — 13-digit GLN with GS1 check digit | Fatal |
| R041 | 0192 — 9-digit Norwegian organization number with MOD-11 | Fatal |
| R042 | 0184 — Danish CVR format (8 digits, optionally prefixed by DK) | Fatal |
| R043 | 0208 — Belgian enterprise number format and MOD-97 | Fatal |
| R044 | 0201 — Italian Codice IPA, 6 ASCII alphanumeric characters | Warning |
| R045 | 0210 — Italian Codice Fiscale, official checkCF format predicate | Warning |
| R046 | 9907 — Italian Codice Fiscale on EndpointID only | Warning |
| R047 | 0211 — Italian VAT code, official checkPIVAseIT predicate | Warning |
| R048 | 9906 — historical Italian Partita IVA rule; retired, not implemented | Inactive |
| R049 | 0007 — 10-digit Swedish organization number and check digit | Fatal |
| R050 | 0151 — 11-digit Australian Business Number and MOD-89 | Fatal |
| R052 | 0096 — exactly 10 ASCII digits | Fatal |
| R053 | 0198 — DK followed by exactly 8 ASCII digits | Fatal |
| R054 | 0106 — exactly 8 ASCII digits after XML whitespace normalization | Fatal |
| R055 | 0190 — exactly 20 ASCII digits after XML whitespace normalization | Fatal |
| R056-1 | 9944 — NL + 9 digits + B + 2 digits | Fatal |
| R056-2 | VAT PartyTaxScheme CompanyID beginning NL; Dutch VAT format | Fatal |
| R057 | 0217 — exactly 12 ASCII digits after XML whitespace normalization | Fatal |
| R058 | Luxembourg VAT identifier beginning LU; 8-digit body and MOD-89 | Warning |
| R059 | 0240 — Luxembourg Matricule format and MOD-11/legal-form check | Warning |
| R062 | Belgian VAT identifier in a VAT PartyTaxScheme; format and MOD-97 | Warning |

R040–R043, R049–R050, and R052–R057 are blocking. R044–R047 and
R058–R059/R062 are non-blocking in the 2026-Q4 baseline. R048 is retired:
it is not an active assertion and must not be reported as a validation rule.

Most common identifier rules apply to both UBL Invoice and UBL CreditNote,
but their XPath contexts vary. For example, R046 selects EndpointID only;
R056-2 and R058/R062 select VAT PartyTaxScheme CompanyID; R059 uses the
document-wide schemeID=0240 context. R052/R053 deliberately do not normalize
identifier whitespace, while other rules explicitly use XML normalize-space().
The PEPPOL-COMMON audit records each rule's exact selector, normalization,
format predicate, severity, and regression coverage.

### Warnings

Warnings are non-blocking and are returned by `validate_detailed()` and the
CLI/WebAssembly detailed interfaces. They do not make
`ValidationReport::is_valid()` false and do not cause CLI exit code 1.
The legacy `validate()` API returns blocking findings only and omits warnings.

Implemented warning-only rules include:

- **PEPPOL-COMMON:** R044 (Italian Codice IPA, scheme 0201), R045 (Italian
  Codice Fiscale, scheme 0210), R046 (Italian Codice Fiscale, scheme 9907 on
  EndpointID only), R047 (Italian VAT code, scheme 0211), R058 (Luxembourg
  VAT identifier), R059 (Luxembourg Matricule, scheme 0240), and R062
  (Belgian VAT identifier). Their exact identifier paths and PartyTaxScheme
  conditions differ; see the common-rule audit. R048 is retired and emits no
  finding.
- **XRechnung:** BR-DE-26 for corrected Invoice type code 384 without a
  root-level BillingReference; BR-DEX-02 for a mismatch between an Extension
  parent line amount and the sum of its direct SubInvoiceLine children.
  These warnings are Invoice-only and profile-specific.
- **Germany:** DE-R-017 (document type code recommendation), DE-R-019 and
  DE-R-020 (IBAN recommendations for payment means 58 and 59), DE-R-027
  (seller telephone format), DE-R-028 (seller email format), and DE-R-026
  (preceding invoice reference for domestic corrected documents). These
  checks use their published German Peppol UBL contexts; DE-R-026 applies
  to Invoice and CreditNote with both postal countries DE.
- **Greece:** GR-S-008-1 recommends exactly one invoice URL reference for a
  Greek seller whose postal country is GR; GR-S-011 recommends exactly one
  valid seller VAT CompanyID under a VAT TaxScheme.
- **Iceland:** IS-R-001 recommends document type code 380 or 381 for an
  Icelandic seller.
- **Norway:** NO-R-002 recommends the supplier PartyTaxScheme entry
  `TaxScheme/ID=TAX` and `CompanyID=Foretaksregisteret`.
- **Slovakia:** SK-R-001 recommends a preceding invoice reference for a
  domestic corrected Invoice (type code 384); SK-R-002 through SK-R-007
  recommend seller and buyer street, city, and postal-zone elements for
  domestic Invoice and CreditNote.
- **Sweden:** SE-R-007 and SE-R-008 recommend numeric Plusgiro/Bankgiro
  account identifiers; SE-R-009 and SE-R-010 recommend the corresponding
  account identifier lengths.

The published November 2026 UBL Schematron assertions SE-R-011 and SE-R-012
are `false()`; they are intentionally inactive and do not emit warnings.
Warning rules are recommendations, not evidence that every national
requirement has been implemented.

## XML safety and resource limits

All validation entry points share parser restrictions:

- Maximum XML input size: 10 MiB.
- Maximum parsed XML nodes: 100,000.
- DTD declarations are rejected.
- External entity resolution is disabled.

The CLI reads no more than one byte beyond the configured input-size limit
before rejecting an oversized file. Applications using the Rust API should
also apply their own bounded-read policy before constructing a large String.

## Test evidence and its limits

The repository includes focused positive KoSIT fixtures and controlled
negative mutations. The KoSIT differential workflow runs the pinned KoSIT
Validator and XRechnung 3.0.2 configuration against a 16-document matrix.
The expected result is 8 ACCEPTABLE and 8 REJECT.

This focused matrix is regression evidence only. It is not the complete
upstream KoSIT test suite and does not establish certification or full
conformance. In particular, a fixture named as a negative mutation can still
be ACCEPTABLE when the official XRechnung scenario applies a non-blocking
severity override to the relevant rule.

## Additional implemented national and Peppol rules

### Peppol party postal-address checks

For Peppol BIS Billing 3.0 UBL Invoice and UBL CreditNote, the validator
checks that the seller and buyer each have exactly one postal address, that
the address contains exactly one Country, and that Country contains exactly
one non-empty IdentificationCode. The corresponding November 2026 rules are
R225/R227/R228 and R215/R217/R218 for Invoice, and R156/R158/R159 and
R146/R148/R149 for CreditNote.

These checks enforce element presence and cardinality only. They do not yet
validate that the country code belongs to the complete ISO 3166-1 code list,
nor do they claim full party/address conformance.

### Slovakia domestic postal-address recommendations (November 2026)

For Peppol UBL Invoice and UBL CreditNote, when both seller and buyer postal
country codes are SK, the validator reports non-blocking warnings for missing
postal-address elements:
- SK-R-002: seller StreetName (BT-35)
- SK-R-003: seller CityName (BT-37)
- SK-R-004: seller PostalZone (BT-38)
- SK-R-005: buyer StreetName (BT-50)
- SK-R-006: buyer CityName (BT-52)
- SK-R-007: buyer PostalZone (BT-53)

The November 2026 release defines all six as warnings; they are scheduled to
become fatal in the May 2027 release. The checks use the seller and buyer
postal-address country variables and test element presence, matching the
published UBL Schematron. They do not infer domestic status from VAT prefixes.


### German domestic Peppol rules (November 2026)

For detected Peppol BIS Billing 3.0 UBL Invoice and UBL CreditNote, the
validator implements the fatal German domestic rules DE-R-001–DE-R-011
and DE-R-014–DE-R-016, plus the later fatal rules detailed below and the
non-blocking warning DE-R-017. The rules activate only when both the seller and buyer
PostalAddress/Country/IdentificationCode values normalize to `DE`, matching
the official `$supplierCountryIsDE` and `$customerCountryIsDE` Schematron
variables. VAT identifier prefixes do not activate this condition.

- DE-R-001 requires document-level PaymentMeans (BG-16).
- DE-R-002 requires the seller Contact group (BG-6).
- DE-R-003/DE-R-004 require non-empty seller CityName and PostalZone.
- DE-R-005/DE-R-006/DE-R-007 require non-empty seller Contact Name,
  Telephone, and ElectronicMail when the Contact context exists.
- DE-R-008/DE-R-009 require non-empty buyer CityName and PostalZone.

The checks apply to UBL Invoice and UBL CreditNote. They are not applied to
XRechnung or generic EN 16931 profiles. Missing PostalAddress groups are
handled by the separate Peppol party postal-address cardinality rules. This
is a selected national-rule subset, not complete German CIUS conformance.


The optional delivery-address rules are also implemented:

- DE-R-010 requires non-empty Delivery/DeliveryLocation/Address/CityName
  (BT-77) when the Deliver-to Address group (BG-15) exists.
- DE-R-011 requires non-empty Delivery/DeliveryLocation/Address/PostalZone
  (BT-78) under the same context.

Both rules apply to Invoice and CreditNote only when the seller and buyer
postal-address country codes are DE. A missing Delivery, DeliveryLocation, or
Address group does not itself trigger DE-R-010/011; the rules validate fields
inside an existing Address context.

The next German domestic rules are also implemented for Peppol UBL Invoice
and CreditNote when both postal-address country codes are DE:

- DE-R-014 requires non-empty TaxCategory/Percent (BT-119) for every
  document-level TaxSubtotal, including VAT category O. This is separate from
  generic BR-48, which exempts category O.
- DE-R-015 requires non-empty BuyerReference (BT-10); OrderReference alone
  does not satisfy this national rule.
- DE-R-016 requires at least one seller PartyTaxScheme CompanyID (BT-31/BT-32)
  or the TaxRepresentativeParty group (BG-11) when any line or document-level
  allowance/charge VAT category is S, Z, E, AE, K, G, L, or M. This follows the
  published national assertion and does not apply the generic VAT-scheme filter.
- DE-R-017 reports a non-blocking warning when BT-3 is outside the shared
  UNTDID 1001 subset 326, 380, 384, 389, 381, 875, 876, and 877. It does not
  make the detailed validation report invalid.
- DE-R-019 emits a non-blocking warning when a German domestic Peppol UBL Invoice/CreditNote uses PaymentMeansCode 58 and PayeeFinancialAccount/ID (BT-84) is missing or fails the published IBAN validation. Code 30 is explicitly skipped by the assertion.
- DE-R-020 emits a non-blocking warning when a German domestic Peppol UBL Invoice/CreditNote uses PaymentMeansCode 59 and PaymentMandate/PayerFinancialAccount/ID (BT-91) is missing or fails the published IBAN validation.
- DE-R-022 rejects duplicate filenames among embedded supporting documents on German domestic Peppol UBL Invoices/CreditNotes, comparing filenames without case sensitivity. The 2026-Q4 rule prose says case-insensitive, but its published XPath uses case-sensitive string equality without explicit case folding; this implementation follows the prose requirement. External references without EmbeddedDocumentBinaryObject filenames do not participate.
- DE-R-023-1/2, DE-R-024-1/2, and DE-R-025-1/2 enforce German domestic Peppol UBL payment-group combinations per `cac:PaymentMeans`: codes 30/58 require `PayeeFinancialAccount` and prohibit `CardAccount`/`PaymentMandate`; 48/54/55 require `CardAccount` and prohibit `PayeeFinancialAccount`/`PaymentMandate`; 59 requires `PaymentMandate` and prohibits `PayeeFinancialAccount`/`CardAccount`. Invoice and CreditNote are covered; BT-81 outer XML whitespace is normalized.
- DE-R-027 emits a non-blocking warning when the seller contact telephone (BT-42) does not match the published minimum-three-digit expression after XML whitespace normalization.
- DE-R-028 emits a non-blocking warning when the seller contact email (BT-43) does not match the exact published Peppol email expression after XML whitespace normalization.
- DE-R-030 requires a PartyIdentification/ID with `schemeID="SEPA"` on the seller Party or PayeeParty whenever any direct-debit PaymentMandate (BG-19) is present. The published XPath checks element presence.
- DE-R-031 requires PaymentMandate/PayerFinancialAccount/ID whenever any direct-debit PaymentMandate (BG-19) is present. The published XPath checks element presence, not non-empty text.
- DE-R-T02 rejects each external document location (BT-124) in German domestic Peppol UBL Invoice/CreditNote unless its value matches the published `XR-URL-REGEX` after XML `normalize-space()` processing. This is a fatal rule in the November 2026 release; the check validates the scheme-shaped expression and does not make a network request or verify that the destination exists.
- DE-R-018 validates Skonto entries in the first `cbc:Note` of each
  `cac:PaymentTerms` group. Each entry must use the exact uppercase format
  `#SKONTO#TAGE=N#PROZENT=N.NN#` with optional
  `#BASISBETRAG=N.NN#` (negative base amounts are permitted), and each Skonto
  line must end with an XML line break. Days are unsigned integers; percentage
  and optional base amount have exactly two decimal places. The rule does not
  require a Skonto entry when no Skonto line is supplied.


### Danish Peppol national rules — selected UBL subset

The following fatal November 2026 Danish rules are implemented:

- **DK-R-002:** requires a non-empty seller CVR identifier in
  `AccountingSupplierParty/Party/PartyLegalEntity/CompanyID` when the
  seller's postal-address country code is exactly `DK`. This rule applies
  to Invoice and CreditNote even when the buyer is outside Denmark.
- **DK-R-003:** for Danish domestic Invoice and CreditNote lines, a
  `CommodityClassification/ItemClassificationCode` with `listID="TST"`
  requires an accepted `listVersionID`: `19.05.01`, `19.0501`,
  `26.08.01`, or `26.0801`.
- **DK-R-004:** for every document-, line-, and price-level AllowanceCharge
  in a Danish domestic Invoice/CreditNote, `AllowanceChargeReasonCode="ZZZ"`
  requires either a four-character numeric reason from 0000 through 9999
  after XML whitespace normalization, or a reason containing `#` that
  does not begin or end with `#`.
- **DK-R-005:** Danish domestic UBL Invoices permit only PaymentMeansCode
  `1, 10, 31, 42, 48, 49, 50, 58, 59, 93, 97`. This rule is Invoice-only.
- **DK-R-006:** for Danish domestic UBL Invoices using PaymentMeansCode
  `31` or `42`, both the payee account identifier and financial-institution
  registration identifier must be non-empty after XML whitespace
  normalization. This rule is Invoice-only.

The Danish country variables in these rules are derived directly from the
seller and buyer postal-address country identifiers in the published
November 2026 UBL Schematron; VAT identifier prefixes are not used as
fallbacks. These rules are a selected subset, not complete Danish CIUS
conformance.


The following Danish domestic payment rules are also implemented for Peppol
UBL Invoice only, when both postal-address country identifiers are exactly
`DK`:

- **DK-R-007:** PaymentMeansCode `49` requires non-empty
  `PaymentMandate/ID` and `PaymentMandate/PayerFinancialAccount/ID`.
- **DK-R-008:** PaymentMeansCode `50` requires PaymentID beginning with
  `01#`, `04#`, or `15#`, and PayeeFinancialAccount/ID matching exactly
  7–8 ASCII digits.
- **DK-R-009:** for code `50`, PaymentID beginning with `04#` or `15#`
  must be exactly 19 characters.
- **DK-R-010:** PaymentMeansCode `93` requires PaymentID beginning with
  `71#`, `73#`, or `75#`, and PayeeFinancialAccount/ID exactly
  8 characters.
- **DK-R-011:** for code `93`, PaymentID beginning with `71#` or `75#`
  must be 18 or 19 characters.

These rules follow the published XPath string operations: PaymentID prefix
and length checks do not trim or normalize the value. DK-R-008 uses the
published digit regex; DK-R-010 validates account length only, not digit
content. These checks do not apply to CreditNote or cross-border transactions.


The following Danish identifier-scheme rules are implemented:

- **DK-R-013:** in Danish domestic Peppol UBL Invoice and CreditNote, each
  supplier or buyer PartyIdentification group that contains a cbc:ID must
  have a non-empty `schemeID` after XML whitespace normalization. A
  PartyIdentification group without an ID is not subject to this assertion.
- **DK-R-014:** whenever the seller postal-country identifier is exactly
  `DK`, an existing seller `PartyLegalEntity/CompanyID` must have a
  `schemeID` that normalizes to exactly `0184`. Applies to Invoice and
  CreditNote even when the buyer is outside Denmark. If CompanyID is absent,
  DK-R-014 does not fire; the separate DK-R-002 rule still requires the
  seller CVR identifier.


The following Danish rules for CreditNote totals and buyer identifiers are
also implemented:

- **DK-R-016:** a Danish domestic UBL CreditNote (seller and buyer postal
  country codes exactly `DK`) must not have a negative
  `LegalMonetaryTotal/PayableAmount`. This rule does not apply to Invoice or
  cross-border CreditNote. Numeric evaluation follows the published XPath
  `number()` comparison.
- **DK-R-017:** in Danish domestic UBL Invoice and CreditNote, if the buyer
  `PartyLegalEntity/CompanyID` exists, its `schemeID` must normalize to
  exactly `0184`. If CompanyID is absent, DK-R-017 does not fire.


### Greek Peppol invoice identifier rules — selected UBL subset

For a Peppol UBL Invoice or CreditNote, the Greek invoice-ID rules apply when
the general supplier-country variable resolves to `GR` or `EL`. That
variable uses the seller VAT prefix first, then the tax-representative VAT
prefix, then the seller postal country.

The implemented fatal rules are:

- **GR-R-001-1:** the document `cbc:ID` must contain exactly six
  pipe-separated segments.
- **GR-R-001-2:** segment 1 must have nine normalized characters, pass the
  Greek TIN checksum, and exactly match the nine-digit portion of either the
  seller VAT CompanyID or tax representative VAT CompanyID.
- **GR-R-001-3:** segment 2 must match the UBL IssueDate using the published
  date pattern and slash-token comparisons (`DD/MM/YYYY`).
- **GR-R-001-4:** segment 3 must cast to `xs:integer` and be at least zero.
  The published XPath therefore accepts zero, despite the rule's prose saying
  “positive integer”.
- **GR-R-001-6** and **GR-R-001-7:** segments 5 and 6 must have non-zero raw
  string length. These assertions do not trim whitespace, so a whitespace-only
  segment is non-empty under the published XPath.

GR-R-001-5 is absent from the November 2026 rules and is not implemented.
This batch does not claim complete Greek Peppol conformance.


Additional Greek supplier rules:

- **GR-R-002:** for a Greek sender, `AccountingSupplierParty/Party/PartyName/Name`
  must have non-zero raw string length on Invoice and CreditNote. The XPath
  does not call `normalize-space`, so whitespace-only text satisfies this
  assertion.
- **GR-R-003:** for each existing seller `PartyTaxScheme` whose TaxScheme ID
  normalizes to `VAT`, its `CompanyID` must start exactly with `EL` and
  pass the Greek TIN checksum. The published `TinVerification` checks the
  first nine codepoints of the substring after `EL` and imposes no separate
  string-length limit. GR-R-003 does not itself require a VAT CompanyID to
  exist.


The following Greek national rules are implemented for Peppol UBL Invoice
and CreditNote where the published rule context applies:

- **GR-R-004-1:** exactly one root `AdditionalDocumentReference` whose
  `DocumentDescription` is exactly `##M.AR.K##`, for a Greek sender whose
  seller postal-country code is exactly `GR`.
- **GR-R-004-2:** each matching MARK reference that has a `cbc:ID` must
  match the published expression `^[1-9]([0-9]*)`. The expression has no
  end anchor, so the implementation intentionally accepts any value starting
  with an ASCII digit from 1 through 9.
- **GR-R-005:** Greek sender requires buyer `PartyName/Name` with non-zero
  raw string length. Whitespace-only text passes, matching XPath
  `string-length` without `normalize-space`.
- **GR-R-006:** when both seller and buyer country variables resolve to
  Greece, the buyer must have exactly one VAT `PartyTaxScheme/CompanyID`,
  beginning with `EL` and passing the Greek TIN checksum.


Greek invoice URL rules are implemented for Peppol UBL Invoice and CreditNote:

- **GR-R-008-2:** a Greek sender whose seller postal-country identifier is
  exactly `GR` may have zero or one root AdditionalDocumentReference with
  DocumentDescription exactly `##INVOICE|URL##`; more than one is fatal.
- **GR-R-008-3:** for each invoice URL reference on a Greek sender's
  document, `Attachment/ExternalReference/URI` must have non-empty content
  after XML whitespace normalization. This rule does not additionally
  require seller postal country `GR`.
- **GR-S-008-1:** a non-blocking warning recommends exactly one invoice URL
  reference for a Greek sender with seller postal country exactly `GR`.


Greek electronic-address rules are implemented for Peppol UBL Invoice and
CreditNote:

- **GR-R-009:** if a Greek sender has a Seller EndpointID, its `schemeID`
  must be exactly `9933` and its raw string value must pass the published
  Greek TIN verification. The value is not whitespace-normalized.
- **GR-R-010:** when both supplier and customer country variables resolve to
  Greece, an existing Buyer EndpointID must also use scheme `9933` and
  contain a valid Greek TIN.
- **GR-S-011:** a non-blocking warning is emitted unless exactly one seller
  VAT CompanyID exists under a VAT TaxScheme (TaxScheme ID XML-whitespace
  normalized), begins with `EL`, and passes Greek TIN verification.


The following Icelandic Peppol rules are implemented for UBL Invoice and
CreditNote:

- **IS-R-001:** non-blocking warning unless the seller-country variable is
  `IS` and the document type code normalizes to exactly `380` or `381`.
- **IS-R-002:** Icelandic seller requires a `PartyLegalEntity/CompanyID`
  whose `schemeID` is exactly `0196`. The XPath checks element presence
  and attribute value, not identifier content or uniqueness.
- **IS-R-003:** Icelandic seller PostalAddress must contain StreetName and
  PostalZone elements. Presence is tested, so empty elements still satisfy
  the published XPath.
- **IS-R-004:** when seller and buyer country variables are both `IS`,
  buyer requires a PartyLegalEntity/CompanyID with `schemeID="0196"`.
- **IS-R-005:** for IS/IS transactions, buyer PostalAddress must contain
  StreetName and PostalZone elements.


Icelandic payment and EINDAGI rules are implemented for Peppol UBL Invoice
and CreditNote:

- **IS-R-006:** when PaymentMeansCode is `9`, PayeeFinancialAccount/ID
  must exist and have length exactly 12 after XML whitespace normalization.
  The published XPath does not require numeric characters only.
- **IS-R-007:** the same account identifier requirement applies when
  PaymentMeansCode is `42`.
- **IS-R-008:** each AdditionalDocumentReference with
  DocumentDescription exactly `EINDAGI` must have an ID that is a valid
  XML Schema date in the 10-character `YYYY-MM-DD` form.
- **IS-R-009:** an EINDAGI reference requires root DueDate.
- **IS-R-010:** EINDAGI date must be the same as or later than DueDate.

### Italian Peppol national rules (selected UBL subset)

For Peppol UBL Invoice and CreditNote when the published supplier-country
variable resolves to `IT`, the following November 2026 rules are implemented.
That variable uses the seller VAT prefix, then the tax-representative VAT
prefix, then the seller postal country:

- **IT-R-001 (fatal):** each existing seller PartyTaxScheme whose normalized
  TaxScheme/ID is not `VAT` must have a CompanyID matching the published
  normalized 11–16 character uppercase ASCII alphanumeric expression.
  VAT PartyTaxScheme groups are excluded from this assertion.
- **IT-R-002 / IT-R-003 / IT-R-004 (fatal):** the seller PostalAddress must
  contain StreetName, CityName, and PostalZone elements respectively.
  These are element-presence checks; an empty element satisfies the
  corresponding published assertion.

These are selected Italian rules, not complete Italian CIUS or tax-law
validation.

### Swedish Peppol national rules (selected UBL subset)

For Peppol UBL Invoice and CreditNote, the following Swedish rules are
implemented in the November 2026 baseline:

- **SE-R-001 / SE-R-002 (fatal):** for a seller whose postal country is
  `SE`, VAT PartyTaxScheme CompanyID values are checked for the `SE`
  prefix, normalized length, and numeric national portion.
- **SE-R-003 / SE-R-004 / SE-R-013 (fatal):** for an existing seller
  PartyLegalEntity/CompanyID in Swedish seller context, separate assertions
  check numeric content, normalized length of 10, and the official Swedish
  organization-number Luhn check digit.
- **SE-R-005 (fatal):** when a Swedish seller has a legal CompanyID, each
  non-VAT PartyTaxScheme CompanyID must normalize case-insensitively to
  `GODKÄND FÖR F-SKATT`.
- **SE-R-006 (fatal):** applies to domestic Swedish transactions when seller
  and buyer postal countries are `SE` and the seller VAT identifier starts
  with `SE`. UBL VAT category S rates must be 6, 12, or 25.
- **SE-R-007 / SE-R-008 (warning):** recommend numeric account identifiers
  for PaymentMeansCode 30 with Plusgiro / Bankgiro branch identifiers.
- **SE-R-009 / SE-R-010 (warning):** recommend the published account
  identifier lengths for the corresponding Bankgiro / Plusgiro contexts.
- **SE-R-011 / SE-R-012:** intentionally inactive; the official UBL
  Schematron assertions are `false()` and produce no findings.

The country and document contexts above are rule-specific. This selected
subset is not complete Swedish CIUS conformance.

### Dutch Peppol national rules (selected UBL subset)

The following November 2026 Dutch rules are implemented as fatal findings:

- **NL-R-001:** a Dutch-supplier CreditNote must contain
  `BillingReference/InvoiceDocumentReference/ID`. The assertion checks
  element existence, not non-empty text.
- **NL-R-002:** each existing supplier PostalAddress in Dutch supplier
  context must contain StreetName, CityName, and PostalZone elements.
- **NL-R-003:** each existing seller PartyLegalEntity/CompanyID must have a
  schemeID containing token `0106` or `0190` and a non-empty
  XML-whitespace-normalized value. The assertion does not independently
  require CompanyID to exist.
- **NL-R-004:** for Dutch supplier and Dutch customer, each existing buyer
  PostalAddress must contain StreetName, CityName, and PostalZone elements.
- **NL-R-005:** for Dutch supplier and Dutch customer, each existing buyer
  PartyLegalEntity/CompanyID must have a schemeID containing token `0106`
  or `0190` and a non-empty normalized value. It does not independently
  require CompanyID to exist.
- **NL-R-006:** for a Dutch supplier, each existing tax-representative
  PostalAddress is checked when the representative country variable resolves
  to NL; StreetName, CityName, and PostalZone elements are required.
- **NL-R-007:** in Dutch supplier context, PaymentMeans is required for a
  LegalMonetaryTotal only when the payable amount represents a
  customer-to-supplier payment. The official exceptions are Invoice payable
  amounts less than or equal to zero and CreditNote payable amounts greater
  than or equal to zero.
- **NL-R-008:** for Dutch supplier and Dutch customer, every existing
  PaymentMeans must use normalized PaymentMeansCode `30`, `48`, `49`,
  `57`, `58`, or `59`.
- **NL-R-009:** in Dutch supplier context, if any OrderLineReference/LineID
  exists, document-level OrderReference/ID must exist. The assertion checks
  existence, not non-empty text.

The Dutch rules above are a selected national subset, not complete Dutch
CIUS conformance. Their country variables and per-rule XML contexts follow
the published November 2026 UBL Schematron.

### Norwegian Peppol national rules (selected UBL subset)

- **NO-R-001 (fatal):** for a Norwegian supplier, each supplied VAT
  PartyTaxScheme CompanyID beginning with `NO` must match
  `NO[0-9]{9}MVA` and pass the official MOD-11 check. The assertion does
  not require a VAT identifier to be present and does not reject a
  non-NO VAT identifier by itself.
- **NO-R-002 (warning):** a non-blocking recommendation requires a supplied
  supplier PartyTaxScheme whose normalized TaxScheme/ID is `TAX` and whose
  normalized CompanyID is `Foretaksregisteret`.

These are selected Norwegian rules, not complete Norwegian CIUS or tax-law
validation.

## Not currently implemented

- Full EN 16931, XRechnung, or Peppol BIS Billing rule coverage.
- Complete validation of all external code lists and VAT exemption reasons.
- All national CIUS rules and national VAT deviations.
- Factur-X / ZUGFeRD CII syntax.
- KSeF FA(3).
- A certification or conformance guarantee.
