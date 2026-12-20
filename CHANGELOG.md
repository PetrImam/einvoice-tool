All notable project changes are documented here. Until the first stable release,
changes are grouped under `Unreleased`. The project is currently version
`0.1.0`; this file does not imply that a stable `1.0.0` release has been made.

## [Unreleased]
- Completed the UBL 2.1 Invoice/CreditNote structural-cardinality audit for all 108 reachable CAC complex types (12 groups), including emissions, document responses, verification results, secondary hazards, and service frequency; added direct-child namespace-aware checks and regression coverage for required, singleton, repeatable, alias, and foreign-namespace cases.
- Added Peppol UBL cardinality checks for PayeeParty and payment groups: R187–R192 for CreditNote and R255–R260 for Invoice, with missing, duplicate, and valid-child regression coverage.
- Enforced Peppol PartyIdentification cardinality: Seller remains repeatable, Buyer and Payee allow at most one group, and each supplied group must contain exactly one cbc:ID; BR-DE-30 now searches all Seller identification groups for the SEPA creditor ID.
- Corrected Peppol BIS PartyTaxScheme group cardinality: Seller allows at most two groups and Buyer at most one; added Invoice/CreditNote regression coverage while preserving the valid two-group Seller case.
- Corrected repeated UBL `cac:PartyLegalEntity` handling: Danish DK-R-002/DK-R-014/DK-R-017, Icelandic IS-R-002/IS-R-004, and buyer legal-registration-ID presence checks now inspect CompanyID values across all legal-entity groups; added a regression case with the identifier only in the second group.
- PEPPOL-COMMON-R057: fatal Dutch Chamber of Commerce establishment number validation for schemeID 0217 on supplier/customer EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID in UBL Invoice and CreditNote. Requires exactly 12 ASCII digits after XML normalize-space(); leading zeroes are allowed and no checksum is applied.
- PEPPOL-COMMON-R056-2: fatal Dutch VAT format validation for CompanyID values in supplier/customer VAT PartyTaxScheme groups whose TaxScheme/ID normalizes to VAT and whose CompanyID starts with NL after XML normalize-space(). Requires `NL` + 9 ASCII digits + `B` + 2 ASCII digits; does not use schemeID 9944.
- PEPPOL-COMMON-R056-1: fatal Dutch VAT format validation for schemeID 9944 on the exact supplier/customer EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID contexts for UBL Invoice and CreditNote. Requires `NL` + 9 ASCII digits + `B` + 2 ASCII digits after XML normalize-space(); no checksum.
- PEPPOL-COMMON-R055: fatal Dutch OIN validation for schemeID 0190 on the exact supplier/customer EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID contexts for UBL Invoice and CreditNote. Requires exactly twenty ASCII digits after XML normalize-space(); no checksum.
- PEPPOL-COMMON-R054: fatal Dutch KVK number validation for schemeID 0106 on the exact supplier/customer EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID contexts for UBL Invoice and CreditNote. Requires exactly eight ASCII digits after XML normalize-space(); no checksum.
- PEPPOL-COMMON-R053: fatal Danish ERSTORG number validation for schemeID 0198 on the exact supplier/customer EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID contexts for UBL Invoice and CreditNote. Requires exactly `DK` plus eight ASCII digits; no checksum or whitespace normalization, matching the published XPath.
- PEPPOL-COMMON-R052: fatal Danish chamber of commerce number (P) format validation for schemeID 0096 on the exact supplier/customer EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID contexts for UBL Invoice and CreditNote. Requires exactly 10 ASCII digits; intentionally performs no checksum and no whitespace normalization, matching the published XPath.
- PEPPOL-COMMON-R050: fatal Australian Business Number validation for schemeID 0151 on EndpointID, PartyIdentification/ID, and CompanyID for UBL Invoice and CreditNote. Enforces exactly 11 ASCII digits and the official OpenPeppol weighted MOD-89 checksum; all GitHub CI jobs, KoSIT differential validation, and RustSec dependency audit passed.
- Corrected the PEPPOL-COMMON inventory: historical R048 (schemeID 9906) is retired and absent from the active 2026-Q4 Billing Schematron; it is explicitly excluded from implementation to avoid false-positive warnings.
- PEPPOL-COMMON-R049: fatal Swedish organization-number validation for schemeID 0007 on EndpointID, PartyIdentification/ID, and CompanyID for UBL Invoice and CreditNote. Exact ten-digit ASCII format and OpenPeppol Luhn check; local tests and all GitHub CI workflows passed.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R047: warning-only Italian Partita IVA validation for scheme 0211 on EndpointID, PartyIdentification/ID, and CompanyID, matching the official checkPIVAseIT helper for UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R046: warning-only Italian Codice Fiscale validation for scheme 9907 on EndpointID only, reusing the official checkCF format predicate for UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R045: warning-only Italian Codice Fiscale validation for scheme 0210 EndpointID, PartyIdentification/ID, and CompanyID on UBL Invoice and CreditNote, matching the official checkCF positional and xs:integer castability rules without a checksum.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R044: non-blocking format validation for scheme 0201 EndpointID, PartyIdentification/ID, and CompanyID values on UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R043: fatal Belgian enterprise-number validation (10 ASCII digits, first digit 0 or 1, MOD-97 check digit) for scheme 0208 EndpointID, PartyIdentification/ID, and CompanyID on UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R042: fatal Danish CVR format validation (exactly 8 ASCII digits or `DK` plus 8 ASCII digits) for scheme 0184 EndpointID, PartyIdentification/ID, and CompanyID on UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R041: fatal Norwegian organization-number validation (9-digit format and MOD-11 check digit) for scheme 0192 EndpointID, PartyIdentification/ID, and CompanyID on UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R040: fatal GS1 GLN validation (13-digit format and check digit) for scheme 0088 EndpointID, PartyIdentification/ID, and CompanyID on UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R062: non-blocking Belgian VAT format and MOD-97 validation for VAT CompanyID values of seller, buyer, and tax representative on UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R058: non-blocking Luxembourg VAT format/check-digit validation for seller, buyer, and tax representative on UBL Invoice and CreditNote.
- Peppol BIS Billing 2026-Q4 PEPPOL-COMMON-R059: non-blocking Luxembourg legal-entity Matricule validation for schemeID 0240, including the 11-digit format, legal-form check, MOD-11 digit, and the published alternative check digit for legal form 24.
- Completed implementation and regression coverage for all 120 active PEPPOL-EN16931-R141–R276 inferred-cardinality assertions in the 2026-Q4 UBL Schematron for Invoice and CreditNote.
- Corrected DE-R-028 to match the official XR-EMAIL-REGEX exactly and aligned DE-R-019/020 whitespace handling with XPath XML whitespace semantics.
- Corrected XML string-value handling across comments for monetary, identifier, and payment fields, including Danish and Dutch national rules; XPath 2.0 numeric comparisons now accept the published xs:double lexical forms.
- Hardened CI permissions, pinned the Pages wasm-pack install to 0.15.1, and added optimized release-CLI positive/negative smoke tests.
- Peppol November 2026 German domestic rules DE-R-001–DE-R-016, DE-R-018–DE-R-020, DE-R-022, DE-R-023-1–DE-R-028, DE-R-030–DE-R-031, and DE-R-T02 for UBL Invoice and CreditNote, plus DE-R-017 non-blocking type-code warning. Fatal checks activate only when both postal-address countries are DE.
- Peppol November 2026 Slovakia domestic UBL postal-address recommendations SK-R-002–SK-R-007 for seller and buyer street, city, and postal code; non-blocking warnings for Invoice and CreditNote when both postal countries are SK.
- Peppol November 2026 Danish UBL national rules DK-R-002–DK-R-014 and DK-R-016–DK-R-017: seller CVR, TST classification version, non-VAT AllowanceCharge reason syntax, allowed domestic invoice payment means, bank/registration identifiers, SEPA direct-debit identifiers, and Giro/FIK PaymentID/account formats.

### Added
- Reconciled the Swedish national-rule audit inventory: explicitly records SE-R-013 Luhn validation and the intentionally inactive SE-R-011/SE-R-012 UBL assertions.
- Peppol November 2026 Norwegian national rules NO-R-001 (NO VAT identifier format and MOD-11 checksum) and NO-R-002 (non-blocking Foretaksregisteret recommendation) for UBL Invoice and CreditNote.
- Completed focused regression coverage for Greek Peppol warning rules GR-S-008-1 (exactly one invoice URL recommendation) and GR-S-011 (seller VAT identifier recommendation); both remain non-blocking for Invoice and CreditNote.
- Peppol November 2026 Dutch national UBL rules NL-R-001–NL-R-009: Dutch supplier/buyer and tax-representative address and legal-identifier checks, CreditNote invoice reference, conditional payment instructions, NL/NL payment-means code restrictions, and order-line/document-order reference consistency.
- Peppol Greek GR-R-002 and GR-R-003 fatal validation for Greek supplier PartyName/Name and VAT CompanyID prefix/TIN checksum, including the published raw string-length and TaxScheme normalization semantics.
- Peppol Greek GR-R-001-1–GR-R-001-4 and GR-R-001-6–GR-R-001-7 fatal validation for Greek supplier Invoice/CreditNote IDs: six segments, seller/tax-representative TIN matching and checksum, issue-date match, non-negative integer segment, and non-empty fifth/sixth segments.
- Peppol DK-R-016 and DK-R-017 fatal validation for negative Danish domestic CreditNote PayableAmount and buyer CompanyID scheme 0184, respecting the published CreditNote/domestic contexts.
- Peppol DK-R-013 and DK-R-014 fatal validation for Danish domestic PartyIdentification scheme IDs and the Danish supplier CompanyID scheme 0184, respecting each rule's separate country context.
- Peppol DK-R-007–DK-R-011 fatal validation for Danish domestic Invoice payment means 49 (SEPA mandate/account), 50 (Giro), and 93 (FIK), matching the published PaymentID prefix, account format, and instruction-ID length assertions.
- Peppol DK-R-002–DK-R-006 fatal validation for Danish suppliers and Danish domestic UBL transactions, preserving the published rule-specific Invoice/CreditNote scopes and postal-country variables.
- Peppol DE-R-027/DE-R-028 non-blocking German domestic seller telephone and email format warnings, plus fatal DE-R-030/DE-R-031 direct-debit creditor and debited-account identifier requirements.
- Peppol DE-R-T02 fatal validation of absolute URL scheme syntax for external document locations in German domestic UBL Invoice and CreditNote, using the November 2026 rule expression and XML whitespace normalization.
- Peppol DE-R-023-1/2, DE-R-024-1/2, and DE-R-025-1/2 fatal checks for German domestic payment means: credit transfer (30/58), payment card (48/54/55), and direct debit (59) require their matching group and forbid the incompatible groups, per PaymentMeans.
- Peppol DE-R-022 fatal validation for duplicate embedded supporting-document filenames in German domestic UBL Invoice/CreditNote, compared case-insensitively. The official rule text and published XPath disagree on case handling; implementation follows the explicit prose requirement.
- Peppol DE-R-018 fatal validation for German domestic Skonto entries in BT-20, including exact segment syntax, optional BASISBETRAG, and mandatory XML line termination.
- Peppol DE-R-019/DE-R-020 non-blocking German domestic IBAN warnings for SEPA credit transfer (58) and direct debit (59), using the published IBAN shape and MOD-97 validation.
- Peppol DE-R-014 requires VAT breakdown rate even for category O; DE-R-015 requires BuyerReference specifically; DE-R-016 requires seller tax identifier or tax representative for categories S/Z/E/AE/K/G/L/M; DE-R-017 warns for German domestic type codes outside the official eight-code subset.
- Peppol November 2026 DE-R-026 and SK-R-001 non-blocking warnings for corrected documents (type code 384): DE-R-026 uses both parties' German postal countries on Invoice/CreditNote; SK-R-001 uses the official VAT-prefix-first country fallback on Invoice only.
- UBL Invoice and UBL CreditNote validation with profile-aware checks.
- Exact profile detection for generic EN 16931 UBL, XRechnung 3.0 Standard,
  XRechnung 3.0 Extension, and Peppol BIS Billing 3.0.
- Peppol PEPPOL-EN16931-P0112 country restrictions for UBL Invoice type codes
  326, 384, and 389. Codes 326 and 389 require German seller and buyer postal
  countries; code 384 also permits Slovak seller and buyer countries using the
  official VAT/tax-representative/postal-country fallback sequence.
- Peppol PEPPOL-EN16931-R061 direct-debit mandate reference and R080 project-reference cardinality checks on UBL Invoice and UBL CreditNote.
- Peppol PEPPOL-EN16931-R100/R101 line document-reference cardinality and type-code checks, plus R110/R111 line-period boundary checks against the document period, on UBL Invoice and UBL CreditNote.
- Peppol PEPPOL-EN16931-R010/R020 checks for buyer and seller EndpointID
  presence on both UBL Invoice and UBL CreditNote.
- Peppol PEPPOL-EN16931-R008 rejection of empty and XML-whitespace-only
  leaf elements on both UBL Invoice and UBL CreditNote.
- Peppol PEPPOL-EN16931-R007 validation of approved ProfileID business
  process identifiers on UBL Invoice and UBL CreditNote, including the two
  temporary French regulated and non-regulated process identifiers introduced
  in the November 2026 Peppol release.
- Peppol PEPPOL-EN16931-R002 document-level note cardinality on UBL Invoice
  and UBL CreditNote, including the German seller-and-buyer exception.
- Peppol PEPPOL-EN16931-R040/R041/R042/R043 allowance/charge calculation,
  paired base/percentage, and boolean ChargeIndicator checks on document and
  line level; R044/R046 validate price-level discounts for Invoice and
  CreditNote, including the official R040 0.02 tolerance.
- Peppol conditional VAT identifier rules for standard, zero-rated, exempt, reverse-charge, intra-community, export, and not-subject-to-VAT categories across line and document-level allowance/charge groups (BR-S/Z/E/AE/IC/G/O-02/-03/-04).
- Peppol seller/buyer PartyTaxScheme CompanyID and TaxScheme/ID cardinality,
  tax representative VAT identifier and address requirements (BR-56 and
  PEPPOL-EN16931 R193-R200/R261-R268), and VAT country-prefix validation
  including the Greek EL exception (BR-CO-09).
- Peppol seller and buyer postal address cardinality and country identification
  checks for UBL Invoice and UBL CreditNote (R146/R148/R149, R156/R158/R159,
  R215/R217/R218, R225/R227/R228).
- Peppol BR-O-11 prevents a VAT breakdown in category O from being combined with other VAT categories on Invoice and CreditNote.
- Peppol BR-48 requires a VAT rate in each VAT TaxSubtotal, except for category O, on Invoice and CreditNote.
- Peppol BR-S-10/BR-Z-10 prohibit VAT exemption reasons for standard/zero-rated VAT breakdowns; BR-E-10, BR-AE-10, BR-IC-10, BR-G-10, and BR-O-10 require exemption reasons for the corresponding categories.
- Peppol P0104-P0111 validate the specified VATEX-EU reason-code to VAT-category mappings on Invoice and CreditNote VAT breakdowns.
- Peppol BR-CL-22 validates VAT exemption reason codes against the exact November 2026 CEF VATEX list, including EU, French, and Spanish codes, on Invoice and CreditNote VAT breakdowns.
- Peppol PEPPOL-EN16931-R051/R053/R054/R055 checks for currencyID usage,
  tax-total cardinality, and consistent VAT amount signs on UBL Invoice and
  UBL CreditNote.
- Peppol PEPPOL-EN16931-R120/R121/R130 line net amount, positive price base
  quantity, and price base quantity unit-code consistency checks for UBL Invoice
  and UBL CreditNote.
- VAT category/rate checks, VAT breakdown calculations, taxable-base
  reconciliation, and checked monetary arithmetic.
- Selected XRechnung Standard and Extension business rules, including
  mandatory seller/buyer and payment information, conditional delivery and
  payment checks, and Extension third-party payment checks.
- Structured validation reports with separate blocking errors and warnings,
  while retaining the legacy `validate(&str)` API.
- CLI and WebAssembly text interfaces.
- XML input protections: 10 MiB input limit, 100,000-node parser limit,
  DTD rejection, and disabled external entity resolution.
- Regression tests, KoSIT differential validation, Rust 1.85 MSRV checks,
  package verification, and scheduled RustSec dependency auditing.

### Changed
- CreditNote documents use their UBL CreditNote namespace, type code, and
  line elements; XRechnung Extension remains limited to UBL Invoice.
- The published Cargo package is restricted to the MIT-licensed library and
  CLI source. Apache-2.0 KoSIT test fixtures remain in the source repository
  and are excluded from the package.

### Known limitations
- The validator implements a selected subset of EN 16931, XRechnung, and
  Peppol BIS Billing rules. It is not a complete or certified conformance
  validator.
- The currently implemented non-blocking XRechnung warnings are BR-DE-26
  and BR-DEX-02 only.
- National VAT deviations, complete external code-list validation, all
  profile-specific rules, and non-UBL invoice syntaxes are not implemented.
