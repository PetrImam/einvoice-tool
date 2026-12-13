# Peppol common rules audit

## Scope and baseline

This inventory tracks the common Peppol rules in the OpenPeppol BIS Billing 3.1.0 November 2026 release (2026-Q4). The project currently validates UBL Invoice and UBL CreditNote; this audit does not claim CII support or complete Peppol conformance.

A rule is marked implemented only after its published context, test, severity, document scope, and regression coverage have been checked. Similar country-specific logic is not automatically treated as proof that a common rule is covered.

## Audited rules

| Rule | Official 2026-Q4 behavior | Project status |
|---|---|---|
| PEPPOL-COMMON-R058 | Luxembourg VAT identifier: LU plus eight digits; final two digits equal the first six digits modulo 89. Applies to VAT PartyTaxScheme/CompanyID for seller, buyer, and tax representative on Invoice and CreditNote. | Implemented as a non-blocking warning. Regression tests cover valid/invalid check digits, seller/buyer/tax representative contexts, Invoice/CreditNote, XML outer-whitespace normalization, and VAT scheme scoping. |
| PEPPOL-COMMON-R059 | Luxembourg Register of Legal Persons (Matricule, schemeID 0240): exactly 11 ASCII digits; digits 5–6 are a legal-form code from 20 through 99; weighted MOD-11 check digit over the first 10 digits using weights 5,4,3,2,7,6,5,4,3,2. Legal-form code 24 also accepts the published alternative check digit. The Schematron context selects EndpointID, PartyIdentification/ID, and CompanyID carrying schemeID 0240, for seller and buyer on Invoice and CreditNote. | Implemented as a non-blocking warning. Regression tests cover MOD-11, invalid length/non-digits/legal-form code, both accepted check digits for legal-form code 24, EndpointID, PartyIdentification/ID, CompanyID under legal-entity and tax-scheme groups, buyer context, and CreditNote. |

## Remaining inventory

The following rule families still require rule-by-rule comparison against the official Schematron context and test, including severity and Invoice/CreditNote coverage:

- PEPPOL-COMMON-R040–R050 (GLN, Norwegian, Danish, Belgian, Italian, Swedish, and Australian identifiers).
- PEPPOL-COMMON-R052–R057 (Danish and Dutch identifiers; note the 2026-Q4 severity changes to fatal).
- PEPPOL-COMMON-R062 (Belgian VAT identifier warning).
- Any other common rules present in the 2026-Q4 UBL rule catalogue.

## Release-severity notes

- R052 and R053 are fatal in 2026-Q4.
- R054, R055, R056-1, R056-2, and R057 are fatal in 2026-Q4 (they were transitional warnings in the preceding release).
- R058 and R059 are warnings in 2026-Q4 and are announced to become fatal in a future release. The implementation therefore must not block documents for these rules in this baseline.

## Evidence

- OpenPeppol BIS Billing 3.1.0, November 2026 release notes and UBL rule catalogue.
- Rule-level pages for PEPPOL-COMMON-R058 and PEPPOL-COMMON-R059.
