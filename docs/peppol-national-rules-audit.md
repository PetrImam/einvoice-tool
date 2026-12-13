# Peppol national-rules audit — November 2026

## Audit baseline

- Repository: `PetrImam/einvoice-tool`
- Branch: `feature/peppol-country-type-rules`
- Audited source revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`
- Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4, published 2026-11-23.
- Syntax covered by this audit: Peppol UBL Invoice and UBL CreditNote. Rules explicitly limited to Invoice remain Invoice-only.
- This is an implementation inventory, not a claim of national CIUS completeness or legal/tax compliance.

Primary references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/bis/
- https://docs.peppol.eu/poacc/billing/3.0/national-rules/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/

## Current implementation found in `src/lib.rs`

Initial source-audit revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`. Last reconciled against source revision `d62eccb48e3ba849fa9de7130363b4661781c3ab`; the status table below is maintained as later implementation stages are completed:

| Rule | Current status | Scope / notes |
|---|---|---|
| DK-R-002–DK-R-006 | Implemented | Fatal; Peppol UBL. DK-R-002 requires seller CompanyID when the seller postal country is exactly DK (Invoice/CreditNote); DK-R-003 checks TST classification version, DK-R-004 validates ZZZ non-VAT reason syntax, and DK-R-005/006 check allowed payment codes and bank/registration identifiers in DK/DK Invoice context. |
| DE-R-001–DE-R-009 | Implemented | Fatal; Peppol UBL Invoice and CreditNote; both seller and buyer postal-address countries DE. Checks PaymentMeans, seller Contact, seller city/postal code/contact fields, and buyer city/postal code. |
| DE-R-026 | Implemented | Warning; UBL Invoice and CreditNote; both postal countries DE; type code 384 without preceding invoice reference. |
| SK-R-001 | Implemented | Warning; UBL Invoice only; type code 384; seller/buyer country variables resolve SK using the official VAT-prefix-first fallback. |
| SK-R-002–SK-R-007 | Implemented | Warnings; UBL Invoice and CreditNote; both postal countries SK; seller/buyer street, city, and postal code. |
| SE-R-001–SE-R-004 | Implemented | Fatal; UBL Invoice and CreditNote. Swedish supplier postal country; VAT number shape and seller legal registration number numeric/length checks. |
| SE-R-005 | Implemented | Fatal; UBL Invoice and CreditNote. Non-VAT Seller tax registration identifier must normalize to `GODKÄND FÖR F-SKATT` when the seller has a legal CompanyID. |
| SE-R-006 | Implemented | Fatal; UBL Invoice and CreditNote; domestic Swedish seller/buyer only, seller VAT prefix SE, category S only, rates 6/12/25. |
| SE-R-007–SE-R-010 | Implemented | Warnings; UBL Invoice and CreditNote; PaymentMeansCode 30 with the matching Plusgiro/Bankgiro branch ID; numeric and length recommendations. |
| SE-R-011–SE-R-012 | Intentionally inactive | Official November 2026 Schematron assertions are `false()`; no findings are emitted. |
| SE-R-013 | Implemented | Fatal; UBL Invoice and CreditNote; Swedish seller PartyLegalEntity CompanyID check digit validated with the exact OpenPeppol `u:checkSEOrgnr` algorithm. |\n| IT-R-001–IT-R-004 | Implemented | Fatal; Peppol UBL Invoice and CreditNote for an Italian supplier country variable. IT-R-001 validates every non-VAT seller PartyTaxScheme CompanyID against the normalized `^[A-Z0-9]{11,16}# Peppol national-rules audit — November 2026

## Audit baseline

- Repository: `PetrImam/einvoice-tool`
- Branch: `feature/peppol-country-type-rules`
- Audited source revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`
- Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4, published 2026-11-23.
- Syntax covered by this audit: Peppol UBL Invoice and UBL CreditNote. Rules explicitly limited to Invoice remain Invoice-only.
- This is an implementation inventory, not a claim of national CIUS completeness or legal/tax compliance.

Primary references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/bis/
- https://docs.peppol.eu/poacc/billing/3.0/national-rules/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/

## Current implementation found in `src/lib.rs`

Initial source-audit revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`. Last reconciled against source revision `d62eccb48e3ba849fa9de7130363b4661781c3ab`; the status table below is maintained as later implementation stages are completed:

| Rule | Current status | Scope / notes |
|---|---|---|
| DK-R-002–DK-R-006 | Implemented | Fatal; Peppol UBL. DK-R-002 requires seller CompanyID when the seller postal country is exactly DK (Invoice/CreditNote); DK-R-003 checks TST classification version, DK-R-004 validates ZZZ non-VAT reason syntax, and DK-R-005/006 check allowed payment codes and bank/registration identifiers in DK/DK Invoice context. |
| DE-R-001–DE-R-009 | Implemented | Fatal; Peppol UBL Invoice and CreditNote; both seller and buyer postal-address countries DE. Checks PaymentMeans, seller Contact, seller city/postal code/contact fields, and buyer city/postal code. |
| DE-R-026 | Implemented | Warning; UBL Invoice and CreditNote; both postal countries DE; type code 384 without preceding invoice reference. |
| SK-R-001 | Implemented | Warning; UBL Invoice only; type code 384; seller/buyer country variables resolve SK using the official VAT-prefix-first fallback. |
| SK-R-002–SK-R-007 | Implemented | Warnings; UBL Invoice and CreditNote; both postal countries SK; seller/buyer street, city, and postal code. |
| SE-R-001–SE-R-004 | Implemented | Fatal; UBL Invoice and CreditNote. Swedish supplier postal country; VAT number shape and seller legal registration number numeric/length checks. |
| SE-R-005 | Implemented | Fatal; UBL Invoice and CreditNote. Non-VAT Seller tax registration identifier must normalize to `GODKÄND FÖR F-SKATT` when the seller has a legal CompanyID. |
| SE-R-006 | Implemented | Fatal; UBL Invoice and CreditNote; domestic Swedish seller/buyer only, seller VAT prefix SE, category S only, rates 6/12/25. |
| SE-R-007–SE-R-010 | Implemented | Warnings; UBL Invoice and CreditNote; PaymentMeansCode 30 with the matching Plusgiro/Bankgiro branch ID; numeric and length recommendations. |
| SE-R-011–SE-R-012 | Intentionally inactive | Official November 2026 Schematron assertions are `false()`; no findings are emitted. |
 expression; IT-R-002–IT-R-004 require StreetName, CityName, and PostalZone elements (element presence, so empty elements satisfy the published assertions). |

The table records the country-specific rule families now present in the implementation source, including the Swedish SE-R series and Italian IT-R series. The sections below distinguish exact coverage from possible overlap with general Peppol rules; overlap is not treated as equivalent coverage until the XPath/context and regression cases are verified.

## Sweden (SE)

Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4. The rules below are UBL-specific and apply to both Invoice and CreditNote unless their published context narrows the scope.

- **SE-R-001 / SE-R-002 (fatal):** seller postal country is exactly SE; the PartyTaxScheme TaxScheme ID is VAT; the CompanyID starts with SE. SE-R-001 checks 14 normalized characters; SE-R-002 checks that the following 12 characters are numeric.
- **SE-R-003 / SE-R-004 / SE-R-013 (fatal):** seller postal country is exactly SE and PartyLegalEntity/CompanyID exists. The official tests independently check numeric conversion, 10 normalized characters, and the Swedish organisation-number check digit.
- **SE-R-005 (fatal):** seller postal country is SE and PartyLegalEntity/CompanyID exists; each non-VAT PartyTaxScheme/CompanyID must normalize case-insensitively to `GODKÄND FÖR F-SKATT`.
- **SE-R-006 (fatal):** applies only when seller postal country is SE, seller VAT CompanyID starts with SE, and buyer postal country is SE. In UBL, only TaxCategory and ClassifiedTaxCategory with category ID S are checked; Percent must be 6, 12, or 25. The November 2026 release explicitly changed the rule to domestic transactions and UBL category S only.
- **SE-R-007 / SE-R-008 (warning):** PaymentMeansCode 30 with branch ID SE:PLUSGIRO / SE:BANKGIRO; corresponding account ID should be numeric.
- **SE-R-009 / SE-R-010 (warning):** same Bankgiro / Plusgiro contexts; account ID should have 7–8 / 2–8 normalized characters respectively.
- **SE-R-011 / SE-R-012:** the published UBL assertions are `false()`; they intentionally produce no findings and are not approximated with local heuristics.
- **SE-R-013:** implementation follows the published OpenPeppol `u:checkSEOrgnr` function, including its numeric guard and first-nine-digit/check-digit Luhn calculation. The independent 10-character condition remains SE-R-004.

Primary rule references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/SE-R-001/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/SE-R-006/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/SE-R-013/
- https://github.com/OpenPEPPOL/peppol-bis-invoice-3/blob/master/rules/sch/PEPPOL-EN16931-UBL.sch

## Germany (DE)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| DE-R-001–DE-R-009 | Fatal | Implemented: DE-R-001 requires PaymentMeans; DE-R-002 requires seller Contact; DE-R-003/004 require non-empty seller CityName/PostalZone; DE-R-005/006/007 require non-empty seller Contact Name/Telephone/ElectronicMail when Contact exists; DE-R-008/009 require non-empty buyer CityName/PostalZone. Invoice and CreditNote. Trigger uses both postal-address country codes, exactly as supplierCountryIsDE/customerCountryIsDE in the November 2026 UBL Schematron. |
| DE-R-010–DE-R-011 | Fatal | Implemented: when the optional UBL Delivery/DeliveryLocation/Address (BG-15) context exists in German domestic Invoice or CreditNote, DE-R-010 requires non-empty CityName (BT-77) and DE-R-011 requires non-empty PostalZone (BT-78). Missing Address context does not trigger either rule. |
| DE-R-014 | Fatal | Implemented: every root-level TaxTotal/TaxSubtotal in DE/DE Invoice or CreditNote requires non-empty TaxCategory/Percent, including category O. |
| DE-R-015 | Fatal | Implemented: non-empty root-level BuyerReference is required; OrderReference alone does not satisfy the rule. Invoice and CreditNote. |
| DE-R-016 | Fatal | Implemented: when line or document-level allowance/charge VAT category is S, Z, E, AE, K, G, L, or M, require seller PartyTaxScheme CompanyID (BT-31/BT-32) or presence of TaxRepresentativeParty (BG-11). Invoice and CreditNote. |
| DE-R-017 | Warning | Implemented as non-blocking detailed-API warning when InvoiceTypeCode/CreditNoteTypeCode is not one of 326, 380, 384, 389, 381, 875, 876, 877. Invoice and CreditNote. |
| DE-R-018 | Fatal | Implemented for Peppol UBL Invoice/CreditNote in DE/DE postal context: validates Skonto lines in the first cbc:Note of each PaymentTerms group, exact uppercase segment order, integer days, two-decimal percentage, optional signed two-decimal BASISBETRAG, and required XML line termination. No Skonto entry is required when none is supplied. |
| DE-R-019 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 58 warns when PayeeFinancialAccount/ID (BT-84) is absent or fails the published IBAN shape and MOD-97 check. Code 30 is in the Schematron context but the assertion explicitly skips it. |
| DE-R-020 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 59 warns when PaymentMandate/PayerFinancialAccount/ID (BT-91) is absent or fails the published IBAN shape and MOD-97 check. |
| DE-R-022 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote: duplicate filenames on embedded supporting documents are rejected case-insensitively. Specification discrepancy: the prose says case-insensitive, but the published 2026-Q4 Schematron XPath uses plain string equality without case folding (and therefore appears case-sensitive under XPath 2.0 codepoint collation); implementation follows the explicit rule text. External references without an embedded filename are ignored. |
| DE-R-023-1–DE-R-025-2 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote. Per each PaymentMeans: codes 30/58 require PayeeFinancialAccount and forbid CardAccount/PaymentMandate; codes 48/54/55 require CardAccount and forbid PayeeFinancialAccount/PaymentMandate; code 59 requires PaymentMandate and forbids PayeeFinancialAccount/CardAccount. BT-81 is normalized for XML whitespace. |
| DE-R-026 | Warning | Implemented; see baseline table. |
| DE-R-027 | Warning | Implemented as a non-blocking detailed-API warning when the seller contact telephone does not match the published expression `.*([0-9].*){3,}.*` after XML `normalize-space`. Invoice and CreditNote. |
| DE-R-028 | Warning | Implemented as a non-blocking detailed-API warning using the exact published email expression `^[^@\\s]+@([^@.\\s]+\\.)+[^@.\\s]+# Peppol national-rules audit — November 2026

## Audit baseline

- Repository: `PetrImam/einvoice-tool`
- Branch: `feature/peppol-country-type-rules`
- Audited source revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`
- Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4, published 2026-11-23.
- Syntax covered by this audit: Peppol UBL Invoice and UBL CreditNote. Rules explicitly limited to Invoice remain Invoice-only.
- This is an implementation inventory, not a claim of national CIUS completeness or legal/tax compliance.

Primary references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/bis/
- https://docs.peppol.eu/poacc/billing/3.0/national-rules/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/

## Current implementation found in `src/lib.rs`

Exact country-rule identifiers found at the audited revision:

| Rule | Current status | Scope / notes |
|---|---|---|
| DE-R-001–DE-R-009 | Implemented | Fatal; Peppol UBL Invoice and CreditNote; both seller and buyer postal-address countries DE. Checks PaymentMeans, seller Contact, seller city/postal code/contact fields, and buyer city/postal code. |
| DE-R-026 | Implemented | Warning; UBL Invoice and CreditNote; both postal countries DE; type code 384 without preceding invoice reference. |
| SK-R-001 | Implemented | Warning; UBL Invoice only; type code 384; seller/buyer country variables resolve SK using the official VAT-prefix-first fallback. |
| SK-R-002–SK-R-007 | Implemented | Warnings; UBL Invoice and CreditNote; both postal countries SK; seller/buyer street, city, and postal code. |

No other country-specific rule identifiers from the November 2026 UBL national-rule catalogue were found in the implementation source. The sections below distinguish exact coverage from possible overlap with general Peppol rules; overlap is not treated as equivalent coverage until the XPath/context and regression cases are verified.

## Germany (DE)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| DE-R-001–DE-R-009 | Fatal | Implemented: DE-R-001 requires PaymentMeans; DE-R-002 requires seller Contact; DE-R-003/004 require non-empty seller CityName/PostalZone; DE-R-005/006/007 require non-empty seller Contact Name/Telephone/ElectronicMail when Contact exists; DE-R-008/009 require non-empty buyer CityName/PostalZone. Invoice and CreditNote. Trigger uses both postal-address country codes, exactly as supplierCountryIsDE/customerCountryIsDE in the November 2026 UBL Schematron. |
| DE-R-010–DE-R-011 | Fatal | Implemented: when the optional UBL Delivery/DeliveryLocation/Address (BG-15) context exists in German domestic Invoice or CreditNote, DE-R-010 requires non-empty CityName (BT-77) and DE-R-011 requires non-empty PostalZone (BT-78). Missing Address context does not trigger either rule. |
| DE-R-014 | Fatal | Implemented: every root-level TaxTotal/TaxSubtotal in DE/DE Invoice or CreditNote requires non-empty TaxCategory/Percent, including category O. |
| DE-R-015 | Fatal | Implemented: non-empty root-level BuyerReference is required; OrderReference alone does not satisfy the rule. Invoice and CreditNote. |
| DE-R-016 | Fatal | Implemented: when line or document-level allowance/charge VAT category is S, Z, E, AE, K, G, L, or M, require seller PartyTaxScheme CompanyID (BT-31/BT-32) or presence of TaxRepresentativeParty (BG-11). Invoice and CreditNote. |
| DE-R-017 | Warning | Implemented as non-blocking detailed-API warning when InvoiceTypeCode/CreditNoteTypeCode is not one of 326, 380, 384, 389, 381, 875, 876, 877. Invoice and CreditNote. |
| DE-R-018 | Fatal | Implemented for Peppol UBL Invoice/CreditNote in DE/DE postal context: validates Skonto lines in the first cbc:Note of each PaymentTerms group, exact uppercase segment order, integer days, two-decimal percentage, optional signed two-decimal BASISBETRAG, and required XML line termination. No Skonto entry is required when none is supplied. |
| DE-R-019 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 58 warns when PayeeFinancialAccount/ID (BT-84) is absent or fails the published IBAN shape and MOD-97 check. Code 30 is in the Schematron context but the assertion explicitly skips it. |
| DE-R-020 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 59 warns when PaymentMandate/PayerFinancialAccount/ID (BT-91) is absent or fails the published IBAN shape and MOD-97 check. |
| DE-R-022 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote: duplicate filenames on embedded supporting documents are rejected case-insensitively. Specification discrepancy: the prose says case-insensitive, but the published 2026-Q4 Schematron XPath uses plain string equality without case folding (and therefore appears case-sensitive under XPath 2.0 codepoint collation); implementation follows the explicit rule text. External references without an embedded filename are ignored. |
| DE-R-023-1–DE-R-025-2 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote. Per each PaymentMeans: codes 30/58 require PayeeFinancialAccount and forbid CardAccount/PaymentMandate; codes 48/54/55 require CardAccount and forbid PayeeFinancialAccount/PaymentMandate; code 59 requires PaymentMandate and forbids PayeeFinancialAccount/CardAccount. BT-81 is normalized for XML whitespace. |
| DE-R-026 | Warning | Implemented; see baseline table. |
 after XML `normalize-space`. Invoice and CreditNote. |
| DE-R-030 | Fatal | Implemented: when any direct-debit PaymentMandate is present, require a PartyIdentification/ID with `schemeID="SEPA"` on the seller Party or PayeeParty. This follows the published node-presence assertion. Invoice and CreditNote. |
| DE-R-031 | Fatal | Implemented: when any direct-debit PaymentMandate is present, require PaymentMandate/PayerFinancialAccount/ID. This follows the published node-presence assertion (element presence, not non-empty text). Invoice and CreditNote. |
| DE-R-T02 | Fatal | Implemented: every external document location URI in German domestic Peppol UBL Invoice/CreditNote must match the published absolute-URL scheme expression after XML whitespace normalization. |

## Denmark (DK)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| DK-R-002 | Fatal | Implemented: requires non-empty seller PartyLegalEntity/CompanyID (CVR) when the seller postal-country code is exactly DK. Applies to Invoice and CreditNote, regardless of buyer country. |
| DK-R-003 | Fatal | Implemented: for DK/DK Invoice and CreditNote lines, when an ItemClassificationCode has listID=TST, at least one ItemClassificationCode on that line must have listVersionID 19.05.01, 19.0501, 26.08.01, or 26.0801, matching the published XPath node-set comparison. |
| DK-R-004 | Fatal | Implemented: for every document-, line-, or price-level AllowanceCharge in DK/DK Invoice/CreditNote, ReasonCode=ZZZ requires either a four-character numeric reason in the 0–9999 range after XML normalize-space, or a reason containing # that neither starts nor ends with #. |
| DK-R-005 | Fatal | Implemented: every Invoice PaymentMeans in DK/DK context must use one of 1, 10, 31, 42, 48, 49, 50, 58, 59, 93, or 97. The official rule context is Invoice-only. |
| DK-R-006 | Fatal | Implemented: for DK/DK Invoice PaymentMeans code 31 or 42, both PayeeFinancialAccount/ID and PayeeFinancialAccount/FinancialInstitutionBranch/ID must be non-empty after XML normalize-space. |
| DK-R-007 | Fatal | Implemented: for DK/DK Invoice PaymentMeansCode 49, requires non-empty PaymentMandate/ID and PaymentMandate/PayerFinancialAccount/ID. This is narrower than generic R-061 and includes the additional payer-account requirement. |
| DK-R-008 | Fatal | Implemented: for DK/DK Invoice code 50, PaymentID must start with 01#, 04#, or 15#, and PayeeFinancialAccount/ID must be 7–8 ASCII digits. |
| DK-R-009 | Fatal | Implemented: for DK/DK Invoice code 50, PaymentID with 04# or 15# prefix must be exactly 19 characters. |
| DK-R-010 | Fatal | Implemented: for DK/DK Invoice code 93, PaymentID must start with 71#, 73#, or 75#, and PayeeFinancialAccount/ID must be exactly 8 characters. |
| DK-R-011 | Fatal | Implemented: for DK/DK Invoice code 93, PaymentID with 71# or 75# prefix must be 18 or 19 characters. |
| DK-R-013 | Fatal | Implemented: for DK/DK Invoice and CreditNote, every supplier or buyer PartyIdentification group containing cbc:ID requires a non-empty schemeID after XML normalize-space. Groups without ID are not subject to this assertion. |
| DK-R-014 | Fatal | Implemented: whenever seller postal country is exactly DK, if seller PartyLegalEntity/CompanyID exists its schemeID must normalize to exactly 0184. Applies to Invoice/CreditNote regardless of buyer country; absence of CompanyID is handled separately by DK-R-002. |
| DK-R-016 | Fatal | Implemented: rejects a negative PayableAmount only for a CreditNote when both seller and buyer postal-country codes are exactly DK. Invoice and cross-border CreditNote are excluded. |
| DK-R-017 | Fatal | Implemented: if buyer PartyLegalEntity/CompanyID exists in DK/DK Invoice or CreditNote, its schemeID must normalize to exactly 0184. Absence of CompanyID is not this rule's trigger. |

## Greece (GR)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| GR-R-001-1–GR-R-001-4, GR-R-001-6–GR-R-001-7 | Fatal | Implemented: Greek sender Invoice/CreditNote ID must have six pipe-separated segments; segment 1 is a valid TIN matching supplier or tax representative VAT ID, segment 2 matches IssueDate, segment 3 is an XPath-compatible non-negative integer, and segments 5/6 are non-empty. GR-R-001-5 was removed in the November 2026 release and is not a target. |
| GR-R-002 | Fatal | Implemented: Greek sender PartyName/Name must have non-zero raw string length on Invoice/CreditNote. Whitespace-only text passes because the published XPath does not normalize-space this field. |
| GR-R-003 | Fatal | Implemented: each existing supplier PartyTaxScheme/CompanyID under a VAT TaxScheme must start exactly with EL and pass the published Greek TIN checksum. The rule does not itself require a VAT CompanyID to exist; TaxScheme ID is normalized before filtering. |
| GR-R-004-1 | Fatal | Implemented: exactly one root AdditionalDocumentReference with DocumentDescription exactly `##M.AR.K##`; applies to Peppol UBL Invoice/CreditNote when the seller is a Greek sender and seller postal country is exactly GR. |
| GR-R-004-2 | Fatal | Implemented: for each matching MARK reference that has an ID, the ID must match the published non-end-anchored regex `^[1-9]([0-9]*)`; thus the implementation intentionally mirrors the XPath prefix-match behavior. |
| GR-R-005 | Fatal | Implemented: Greek sender requires buyer PartyName/Name with non-zero raw string length; whitespace-only values pass, matching the published XPath. |
| GR-R-006 | Fatal | Implemented: when both country variables resolve to Greece, buyer must have exactly one VAT PartyTaxScheme CompanyID, prefixed EL and passing the published Greek TIN checksum. |
| GR-R-008-2 | Fatal | Implemented: no more than one root invoice URL AdditionalDocumentReference; applies to Greek sender plus seller postal country exactly GR. |
| GR-R-008-3 | Fatal | Implemented: each invoice URL AdditionalDocumentReference for a Greek sender requires non-empty normalized Attachment/ExternalReference/URI; this rule does not additionally require seller postal GR. |
| GR-R-009 | Fatal | Implemented: when supplier country variable is GR/EL and supplier EndpointID exists, schemeID must equal 9933 and the raw EndpointID string must pass the published Greek TIN verification. |
| GR-R-010 | Fatal | Implemented: when both supplier and customer country variables resolve GR/EL, an existing buyer EndpointID must have schemeID 9933 and pass the same TIN verification. |
| GR-S-008-1 | Warning | Implemented: recommends exactly one invoice URL reference for a Greek sender with seller postal country exactly GR. |
| GR-S-011 | Warning | Implemented: warns unless exactly one seller VAT CompanyID exists under a normalized VAT TaxScheme and it has EL prefix plus a valid Greek TIN. |

## Iceland (IS)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| IS-R-001 | Warning | Implemented: for an Icelandic seller, warns unless the document type code normalizes to exactly 380 or 381; Invoice/CreditNote. |
| IS-R-002 | Fatal | Implemented: Icelandic seller requires PartyLegalEntity/CompanyID with schemeID exactly 0196; any matching ID satisfies the XPath existence/attribute test. |
| IS-R-003 | Fatal | Implemented: Icelandic seller PostalAddress must contain StreetName and PostalZone elements; element presence only, empty content still counts. |
| IS-R-004 | Fatal | Implemented: for IS/IS transactions, buyer PartyLegalEntity/CompanyID with schemeID exactly 0196 is required. |
| IS-R-005 | Fatal | Implemented: for IS/IS transactions, buyer PostalAddress must contain StreetName and PostalZone elements. |
| IS-R-006 | Fatal | Implemented: for PaymentMeansCode 9, PayeeFinancialAccount/ID must exist and have XML-normalized string length 12; no numeric-only constraint. |
| IS-R-007 | Fatal | Implemented: same 12-character PayeeFinancialAccount/ID rule for PaymentMeansCode 42. |
| IS-R-008 | Fatal | Implemented: each EINDAGI AdditionalDocumentReference ID must be a valid XML Schema date with 10-character YYYY-MM-DD lexical form. |
| IS-R-009 | Fatal | Implemented: if an EINDAGI reference exists, root DueDate must exist. |
| IS-R-010 | Fatal | Implemented: each EINDAGI date must be equal to or later than DueDate; comparison uses valid YYYY-MM-DD calendar dates. |

## Italy (IT)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| IT-R-001 | Fatal | Implemented: for a Peppol UBL Invoice or CreditNote whose seller country variable resolves to IT, each seller PartyTaxScheme whose normalized TaxScheme/ID is not `VAT` must have a CompanyID whose XML-normalized value matches `^[A-Z0-9]{11,16}# Peppol national-rules audit — November 2026

## Audit baseline

- Repository: `PetrImam/einvoice-tool`
- Branch: `feature/peppol-country-type-rules`
- Audited source revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`
- Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4, published 2026-11-23.
- Syntax covered by this audit: Peppol UBL Invoice and UBL CreditNote. Rules explicitly limited to Invoice remain Invoice-only.
- This is an implementation inventory, not a claim of national CIUS completeness or legal/tax compliance.

Primary references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/bis/
- https://docs.peppol.eu/poacc/billing/3.0/national-rules/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/

## Current implementation found in `src/lib.rs`

Initial source-audit revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`. Last reconciled against source revision `d62eccb48e3ba849fa9de7130363b4661781c3ab`; the status table below is maintained as later implementation stages are completed:

| Rule | Current status | Scope / notes |
|---|---|---|
| DK-R-002–DK-R-006 | Implemented | Fatal; Peppol UBL. DK-R-002 requires seller CompanyID when the seller postal country is exactly DK (Invoice/CreditNote); DK-R-003 checks TST classification version, DK-R-004 validates ZZZ non-VAT reason syntax, and DK-R-005/006 check allowed payment codes and bank/registration identifiers in DK/DK Invoice context. |
| DE-R-001–DE-R-009 | Implemented | Fatal; Peppol UBL Invoice and CreditNote; both seller and buyer postal-address countries DE. Checks PaymentMeans, seller Contact, seller city/postal code/contact fields, and buyer city/postal code. |
| DE-R-026 | Implemented | Warning; UBL Invoice and CreditNote; both postal countries DE; type code 384 without preceding invoice reference. |
| SK-R-001 | Implemented | Warning; UBL Invoice only; type code 384; seller/buyer country variables resolve SK using the official VAT-prefix-first fallback. |
| SK-R-002–SK-R-007 | Implemented | Warnings; UBL Invoice and CreditNote; both postal countries SK; seller/buyer street, city, and postal code. |
| SE-R-001–SE-R-004 | Implemented | Fatal; UBL Invoice and CreditNote. Swedish supplier postal country; VAT number shape and seller legal registration number numeric/length checks. |
| SE-R-005 | Implemented | Fatal; UBL Invoice and CreditNote. Non-VAT Seller tax registration identifier must normalize to `GODKÄND FÖR F-SKATT` when the seller has a legal CompanyID. |
| SE-R-006 | Implemented | Fatal; UBL Invoice and CreditNote; domestic Swedish seller/buyer only, seller VAT prefix SE, category S only, rates 6/12/25. |
| SE-R-007–SE-R-010 | Implemented | Warnings; UBL Invoice and CreditNote; PaymentMeansCode 30 with the matching Plusgiro/Bankgiro branch ID; numeric and length recommendations. |
| SE-R-011–SE-R-012 | Intentionally inactive | Official November 2026 Schematron assertions are `false()`; no findings are emitted. |
| SE-R-013 | Implemented | Fatal; UBL Invoice and CreditNote; Swedish seller PartyLegalEntity CompanyID check digit validated with the exact OpenPeppol `u:checkSEOrgnr` algorithm. |\n| IT-R-001–IT-R-004 | Implemented | Fatal; Peppol UBL Invoice and CreditNote for an Italian supplier country variable. IT-R-001 validates every non-VAT seller PartyTaxScheme CompanyID against the normalized `^[A-Z0-9]{11,16}# Peppol national-rules audit — November 2026

## Audit baseline

- Repository: `PetrImam/einvoice-tool`
- Branch: `feature/peppol-country-type-rules`
- Audited source revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`
- Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4, published 2026-11-23.
- Syntax covered by this audit: Peppol UBL Invoice and UBL CreditNote. Rules explicitly limited to Invoice remain Invoice-only.
- This is an implementation inventory, not a claim of national CIUS completeness or legal/tax compliance.

Primary references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/bis/
- https://docs.peppol.eu/poacc/billing/3.0/national-rules/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/

## Current implementation found in `src/lib.rs`

Initial source-audit revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`. Last reconciled against source revision `d62eccb48e3ba849fa9de7130363b4661781c3ab`; the status table below is maintained as later implementation stages are completed:

| Rule | Current status | Scope / notes |
|---|---|---|
| DK-R-002–DK-R-006 | Implemented | Fatal; Peppol UBL. DK-R-002 requires seller CompanyID when the seller postal country is exactly DK (Invoice/CreditNote); DK-R-003 checks TST classification version, DK-R-004 validates ZZZ non-VAT reason syntax, and DK-R-005/006 check allowed payment codes and bank/registration identifiers in DK/DK Invoice context. |
| DE-R-001–DE-R-009 | Implemented | Fatal; Peppol UBL Invoice and CreditNote; both seller and buyer postal-address countries DE. Checks PaymentMeans, seller Contact, seller city/postal code/contact fields, and buyer city/postal code. |
| DE-R-026 | Implemented | Warning; UBL Invoice and CreditNote; both postal countries DE; type code 384 without preceding invoice reference. |
| SK-R-001 | Implemented | Warning; UBL Invoice only; type code 384; seller/buyer country variables resolve SK using the official VAT-prefix-first fallback. |
| SK-R-002–SK-R-007 | Implemented | Warnings; UBL Invoice and CreditNote; both postal countries SK; seller/buyer street, city, and postal code. |
| SE-R-001–SE-R-004 | Implemented | Fatal; UBL Invoice and CreditNote. Swedish supplier postal country; VAT number shape and seller legal registration number numeric/length checks. |
| SE-R-005 | Implemented | Fatal; UBL Invoice and CreditNote. Non-VAT Seller tax registration identifier must normalize to `GODKÄND FÖR F-SKATT` when the seller has a legal CompanyID. |
| SE-R-006 | Implemented | Fatal; UBL Invoice and CreditNote; domestic Swedish seller/buyer only, seller VAT prefix SE, category S only, rates 6/12/25. |
| SE-R-007–SE-R-010 | Implemented | Warnings; UBL Invoice and CreditNote; PaymentMeansCode 30 with the matching Plusgiro/Bankgiro branch ID; numeric and length recommendations. |
| SE-R-011–SE-R-012 | Intentionally inactive | Official November 2026 Schematron assertions are `false()`; no findings are emitted. |
 expression; IT-R-002–IT-R-004 require StreetName, CityName, and PostalZone elements (element presence, so empty elements satisfy the published assertions). |

The table records the country-specific rule families now present in the implementation source, including the Swedish SE-R series and Italian IT-R series. The sections below distinguish exact coverage from possible overlap with general Peppol rules; overlap is not treated as equivalent coverage until the XPath/context and regression cases are verified.

## Sweden (SE)

Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4. The rules below are UBL-specific and apply to both Invoice and CreditNote unless their published context narrows the scope.

- **SE-R-001 / SE-R-002 (fatal):** seller postal country is exactly SE; the PartyTaxScheme TaxScheme ID is VAT; the CompanyID starts with SE. SE-R-001 checks 14 normalized characters; SE-R-002 checks that the following 12 characters are numeric.
- **SE-R-003 / SE-R-004 / SE-R-013 (fatal):** seller postal country is exactly SE and PartyLegalEntity/CompanyID exists. The official tests independently check numeric conversion, 10 normalized characters, and the Swedish organisation-number check digit.
- **SE-R-005 (fatal):** seller postal country is SE and PartyLegalEntity/CompanyID exists; each non-VAT PartyTaxScheme/CompanyID must normalize case-insensitively to `GODKÄND FÖR F-SKATT`.
- **SE-R-006 (fatal):** applies only when seller postal country is SE, seller VAT CompanyID starts with SE, and buyer postal country is SE. In UBL, only TaxCategory and ClassifiedTaxCategory with category ID S are checked; Percent must be 6, 12, or 25. The November 2026 release explicitly changed the rule to domestic transactions and UBL category S only.
- **SE-R-007 / SE-R-008 (warning):** PaymentMeansCode 30 with branch ID SE:PLUSGIRO / SE:BANKGIRO; corresponding account ID should be numeric.
- **SE-R-009 / SE-R-010 (warning):** same Bankgiro / Plusgiro contexts; account ID should have 7–8 / 2–8 normalized characters respectively.
- **SE-R-011 / SE-R-012:** the published UBL assertions are `false()`; they intentionally produce no findings and are not approximated with local heuristics.
- **SE-R-013:** implementation follows the published OpenPeppol `u:checkSEOrgnr` function, including its numeric guard and first-nine-digit/check-digit Luhn calculation. The independent 10-character condition remains SE-R-004.

Primary rule references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/SE-R-001/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/SE-R-006/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/SE-R-013/
- https://github.com/OpenPEPPOL/peppol-bis-invoice-3/blob/master/rules/sch/PEPPOL-EN16931-UBL.sch

## Germany (DE)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| DE-R-001–DE-R-009 | Fatal | Implemented: DE-R-001 requires PaymentMeans; DE-R-002 requires seller Contact; DE-R-003/004 require non-empty seller CityName/PostalZone; DE-R-005/006/007 require non-empty seller Contact Name/Telephone/ElectronicMail when Contact exists; DE-R-008/009 require non-empty buyer CityName/PostalZone. Invoice and CreditNote. Trigger uses both postal-address country codes, exactly as supplierCountryIsDE/customerCountryIsDE in the November 2026 UBL Schematron. |
| DE-R-010–DE-R-011 | Fatal | Implemented: when the optional UBL Delivery/DeliveryLocation/Address (BG-15) context exists in German domestic Invoice or CreditNote, DE-R-010 requires non-empty CityName (BT-77) and DE-R-011 requires non-empty PostalZone (BT-78). Missing Address context does not trigger either rule. |
| DE-R-014 | Fatal | Implemented: every root-level TaxTotal/TaxSubtotal in DE/DE Invoice or CreditNote requires non-empty TaxCategory/Percent, including category O. |
| DE-R-015 | Fatal | Implemented: non-empty root-level BuyerReference is required; OrderReference alone does not satisfy the rule. Invoice and CreditNote. |
| DE-R-016 | Fatal | Implemented: when line or document-level allowance/charge VAT category is S, Z, E, AE, K, G, L, or M, require seller PartyTaxScheme CompanyID (BT-31/BT-32) or presence of TaxRepresentativeParty (BG-11). Invoice and CreditNote. |
| DE-R-017 | Warning | Implemented as non-blocking detailed-API warning when InvoiceTypeCode/CreditNoteTypeCode is not one of 326, 380, 384, 389, 381, 875, 876, 877. Invoice and CreditNote. |
| DE-R-018 | Fatal | Implemented for Peppol UBL Invoice/CreditNote in DE/DE postal context: validates Skonto lines in the first cbc:Note of each PaymentTerms group, exact uppercase segment order, integer days, two-decimal percentage, optional signed two-decimal BASISBETRAG, and required XML line termination. No Skonto entry is required when none is supplied. |
| DE-R-019 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 58 warns when PayeeFinancialAccount/ID (BT-84) is absent or fails the published IBAN shape and MOD-97 check. Code 30 is in the Schematron context but the assertion explicitly skips it. |
| DE-R-020 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 59 warns when PaymentMandate/PayerFinancialAccount/ID (BT-91) is absent or fails the published IBAN shape and MOD-97 check. |
| DE-R-022 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote: duplicate filenames on embedded supporting documents are rejected case-insensitively. Specification discrepancy: the prose says case-insensitive, but the published 2026-Q4 Schematron XPath uses plain string equality without case folding (and therefore appears case-sensitive under XPath 2.0 codepoint collation); implementation follows the explicit rule text. External references without an embedded filename are ignored. |
| DE-R-023-1–DE-R-025-2 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote. Per each PaymentMeans: codes 30/58 require PayeeFinancialAccount and forbid CardAccount/PaymentMandate; codes 48/54/55 require CardAccount and forbid PayeeFinancialAccount/PaymentMandate; code 59 requires PaymentMandate and forbids PayeeFinancialAccount/CardAccount. BT-81 is normalized for XML whitespace. |
| DE-R-026 | Warning | Implemented; see baseline table. |
| DE-R-027 | Warning | Implemented as a non-blocking detailed-API warning when the seller contact telephone does not match the published expression `.*([0-9].*){3,}.*` after XML `normalize-space`. Invoice and CreditNote. |
| DE-R-028 | Warning | Implemented as a non-blocking detailed-API warning using the exact published email expression `^[^@\\s]+@([^@.\\s]+\\.)+[^@.\\s]+# Peppol national-rules audit — November 2026

## Audit baseline

- Repository: `PetrImam/einvoice-tool`
- Branch: `feature/peppol-country-type-rules`
- Audited source revision: `ba9893a7b28fb54bd1c6d32b82f280a0e2423ae2`
- Reference release: Peppol BIS Billing 3.1.0 / 2026-Q4, published 2026-11-23.
- Syntax covered by this audit: Peppol UBL Invoice and UBL CreditNote. Rules explicitly limited to Invoice remain Invoice-only.
- This is an implementation inventory, not a claim of national CIUS completeness or legal/tax compliance.

Primary references:
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/bis/
- https://docs.peppol.eu/poacc/billing/3.0/national-rules/
- https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/

## Current implementation found in `src/lib.rs`

Exact country-rule identifiers found at the audited revision:

| Rule | Current status | Scope / notes |
|---|---|---|
| DE-R-001–DE-R-009 | Implemented | Fatal; Peppol UBL Invoice and CreditNote; both seller and buyer postal-address countries DE. Checks PaymentMeans, seller Contact, seller city/postal code/contact fields, and buyer city/postal code. |
| DE-R-026 | Implemented | Warning; UBL Invoice and CreditNote; both postal countries DE; type code 384 without preceding invoice reference. |
| SK-R-001 | Implemented | Warning; UBL Invoice only; type code 384; seller/buyer country variables resolve SK using the official VAT-prefix-first fallback. |
| SK-R-002–SK-R-007 | Implemented | Warnings; UBL Invoice and CreditNote; both postal countries SK; seller/buyer street, city, and postal code. |

No other country-specific rule identifiers from the November 2026 UBL national-rule catalogue were found in the implementation source. The sections below distinguish exact coverage from possible overlap with general Peppol rules; overlap is not treated as equivalent coverage until the XPath/context and regression cases are verified.

## Germany (DE)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| DE-R-001–DE-R-009 | Fatal | Implemented: DE-R-001 requires PaymentMeans; DE-R-002 requires seller Contact; DE-R-003/004 require non-empty seller CityName/PostalZone; DE-R-005/006/007 require non-empty seller Contact Name/Telephone/ElectronicMail when Contact exists; DE-R-008/009 require non-empty buyer CityName/PostalZone. Invoice and CreditNote. Trigger uses both postal-address country codes, exactly as supplierCountryIsDE/customerCountryIsDE in the November 2026 UBL Schematron. |
| DE-R-010–DE-R-011 | Fatal | Implemented: when the optional UBL Delivery/DeliveryLocation/Address (BG-15) context exists in German domestic Invoice or CreditNote, DE-R-010 requires non-empty CityName (BT-77) and DE-R-011 requires non-empty PostalZone (BT-78). Missing Address context does not trigger either rule. |
| DE-R-014 | Fatal | Implemented: every root-level TaxTotal/TaxSubtotal in DE/DE Invoice or CreditNote requires non-empty TaxCategory/Percent, including category O. |
| DE-R-015 | Fatal | Implemented: non-empty root-level BuyerReference is required; OrderReference alone does not satisfy the rule. Invoice and CreditNote. |
| DE-R-016 | Fatal | Implemented: when line or document-level allowance/charge VAT category is S, Z, E, AE, K, G, L, or M, require seller PartyTaxScheme CompanyID (BT-31/BT-32) or presence of TaxRepresentativeParty (BG-11). Invoice and CreditNote. |
| DE-R-017 | Warning | Implemented as non-blocking detailed-API warning when InvoiceTypeCode/CreditNoteTypeCode is not one of 326, 380, 384, 389, 381, 875, 876, 877. Invoice and CreditNote. |
| DE-R-018 | Fatal | Implemented for Peppol UBL Invoice/CreditNote in DE/DE postal context: validates Skonto lines in the first cbc:Note of each PaymentTerms group, exact uppercase segment order, integer days, two-decimal percentage, optional signed two-decimal BASISBETRAG, and required XML line termination. No Skonto entry is required when none is supplied. |
| DE-R-019 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 58 warns when PayeeFinancialAccount/ID (BT-84) is absent or fails the published IBAN shape and MOD-97 check. Code 30 is in the Schematron context but the assertion explicitly skips it. |
| DE-R-020 | Warning | Implemented: for German domestic Peppol UBL Invoice/CreditNote, PaymentMeansCode 59 warns when PaymentMandate/PayerFinancialAccount/ID (BT-91) is absent or fails the published IBAN shape and MOD-97 check. |
| DE-R-022 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote: duplicate filenames on embedded supporting documents are rejected case-insensitively. Specification discrepancy: the prose says case-insensitive, but the published 2026-Q4 Schematron XPath uses plain string equality without case folding (and therefore appears case-sensitive under XPath 2.0 codepoint collation); implementation follows the explicit rule text. External references without an embedded filename are ignored. |
| DE-R-023-1–DE-R-025-2 | Fatal | Implemented for German domestic Peppol UBL Invoice/CreditNote. Per each PaymentMeans: codes 30/58 require PayeeFinancialAccount and forbid CardAccount/PaymentMandate; codes 48/54/55 require CardAccount and forbid PayeeFinancialAccount/PaymentMandate; code 59 requires PaymentMandate and forbids PayeeFinancialAccount/CardAccount. BT-81 is normalized for XML whitespace. |
| DE-R-026 | Warning | Implemented; see baseline table. |
 after XML `normalize-space`. Invoice and CreditNote. |
| DE-R-030 | Fatal | Implemented: when any direct-debit PaymentMandate is present, require a PartyIdentification/ID with `schemeID="SEPA"` on the seller Party or PayeeParty. This follows the published node-presence assertion. Invoice and CreditNote. |
| DE-R-031 | Fatal | Implemented: when any direct-debit PaymentMandate is present, require PaymentMandate/PayerFinancialAccount/ID. This follows the published node-presence assertion (element presence, not non-empty text). Invoice and CreditNote. |
| DE-R-T02 | Fatal | Implemented: every external document location URI in German domestic Peppol UBL Invoice/CreditNote must match the published absolute-URL scheme expression after XML whitespace normalization. |

## Denmark (DK)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| DK-R-002 | Fatal | Implemented: requires non-empty seller PartyLegalEntity/CompanyID (CVR) when the seller postal-country code is exactly DK. Applies to Invoice and CreditNote, regardless of buyer country. |
| DK-R-003 | Fatal | Implemented: for DK/DK Invoice and CreditNote lines, when an ItemClassificationCode has listID=TST, at least one ItemClassificationCode on that line must have listVersionID 19.05.01, 19.0501, 26.08.01, or 26.0801, matching the published XPath node-set comparison. |
| DK-R-004 | Fatal | Implemented: for every document-, line-, or price-level AllowanceCharge in DK/DK Invoice/CreditNote, ReasonCode=ZZZ requires either a four-character numeric reason in the 0–9999 range after XML normalize-space, or a reason containing # that neither starts nor ends with #. |
| DK-R-005 | Fatal | Implemented: every Invoice PaymentMeans in DK/DK context must use one of 1, 10, 31, 42, 48, 49, 50, 58, 59, 93, or 97. The official rule context is Invoice-only. |
| DK-R-006 | Fatal | Implemented: for DK/DK Invoice PaymentMeans code 31 or 42, both PayeeFinancialAccount/ID and PayeeFinancialAccount/FinancialInstitutionBranch/ID must be non-empty after XML normalize-space. |
| DK-R-007 | Fatal | Implemented: for DK/DK Invoice PaymentMeansCode 49, requires non-empty PaymentMandate/ID and PaymentMandate/PayerFinancialAccount/ID. This is narrower than generic R-061 and includes the additional payer-account requirement. |
| DK-R-008 | Fatal | Implemented: for DK/DK Invoice code 50, PaymentID must start with 01#, 04#, or 15#, and PayeeFinancialAccount/ID must be 7–8 ASCII digits. |
| DK-R-009 | Fatal | Implemented: for DK/DK Invoice code 50, PaymentID with 04# or 15# prefix must be exactly 19 characters. |
| DK-R-010 | Fatal | Implemented: for DK/DK Invoice code 93, PaymentID must start with 71#, 73#, or 75#, and PayeeFinancialAccount/ID must be exactly 8 characters. |
| DK-R-011 | Fatal | Implemented: for DK/DK Invoice code 93, PaymentID with 71# or 75# prefix must be 18 or 19 characters. |
| DK-R-013 | Fatal | Implemented: for DK/DK Invoice and CreditNote, every supplier or buyer PartyIdentification group containing cbc:ID requires a non-empty schemeID after XML normalize-space. Groups without ID are not subject to this assertion. |
| DK-R-014 | Fatal | Implemented: whenever seller postal country is exactly DK, if seller PartyLegalEntity/CompanyID exists its schemeID must normalize to exactly 0184. Applies to Invoice/CreditNote regardless of buyer country; absence of CompanyID is handled separately by DK-R-002. |
| DK-R-016 | Fatal | Implemented: rejects a negative PayableAmount only for a CreditNote when both seller and buyer postal-country codes are exactly DK. Invoice and cross-border CreditNote are excluded. |
| DK-R-017 | Fatal | Implemented: if buyer PartyLegalEntity/CompanyID exists in DK/DK Invoice or CreditNote, its schemeID must normalize to exactly 0184. Absence of CompanyID is not this rule's trigger. |

## Greece (GR)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| GR-R-001-1–GR-R-001-4, GR-R-001-6–GR-R-001-7 | Fatal | Implemented: Greek sender Invoice/CreditNote ID must have six pipe-separated segments; segment 1 is a valid TIN matching supplier or tax representative VAT ID, segment 2 matches IssueDate, segment 3 is an XPath-compatible non-negative integer, and segments 5/6 are non-empty. GR-R-001-5 was removed in the November 2026 release and is not a target. |
| GR-R-002 | Fatal | Implemented: Greek sender PartyName/Name must have non-zero raw string length on Invoice/CreditNote. Whitespace-only text passes because the published XPath does not normalize-space this field. |
| GR-R-003 | Fatal | Implemented: each existing supplier PartyTaxScheme/CompanyID under a VAT TaxScheme must start exactly with EL and pass the published Greek TIN checksum. The rule does not itself require a VAT CompanyID to exist; TaxScheme ID is normalized before filtering. |
| GR-R-004-1 | Fatal | Implemented: exactly one root AdditionalDocumentReference with DocumentDescription exactly `##M.AR.K##`; applies to Peppol UBL Invoice/CreditNote when the seller is a Greek sender and seller postal country is exactly GR. |
| GR-R-004-2 | Fatal | Implemented: for each matching MARK reference that has an ID, the ID must match the published non-end-anchored regex `^[1-9]([0-9]*)`; thus the implementation intentionally mirrors the XPath prefix-match behavior. |
| GR-R-005 | Fatal | Implemented: Greek sender requires buyer PartyName/Name with non-zero raw string length; whitespace-only values pass, matching the published XPath. |
| GR-R-006 | Fatal | Implemented: when both country variables resolve to Greece, buyer must have exactly one VAT PartyTaxScheme CompanyID, prefixed EL and passing the published Greek TIN checksum. |
| GR-R-008-2 | Fatal | Implemented: no more than one root invoice URL AdditionalDocumentReference; applies to Greek sender plus seller postal country exactly GR. |
| GR-R-008-3 | Fatal | Implemented: each invoice URL AdditionalDocumentReference for a Greek sender requires non-empty normalized Attachment/ExternalReference/URI; this rule does not additionally require seller postal GR. |
| GR-R-009 | Fatal | Implemented: when supplier country variable is GR/EL and supplier EndpointID exists, schemeID must equal 9933 and the raw EndpointID string must pass the published Greek TIN verification. |
| GR-R-010 | Fatal | Implemented: when both supplier and customer country variables resolve GR/EL, an existing buyer EndpointID must have schemeID 9933 and pass the same TIN verification. |
| GR-S-008-1 | Warning | Implemented: recommends exactly one invoice URL reference for a Greek sender with seller postal country exactly GR. |
| GR-S-011 | Warning | Implemented: warns unless exactly one seller VAT CompanyID exists under a normalized VAT TaxScheme and it has EL prefix plus a valid Greek TIN. |

## Iceland (IS)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| IS-R-001 | Warning | Implemented: for an Icelandic seller, warns unless the document type code normalizes to exactly 380 or 381; Invoice/CreditNote. |
| IS-R-002 | Fatal | Implemented: Icelandic seller requires PartyLegalEntity/CompanyID with schemeID exactly 0196; any matching ID satisfies the XPath existence/attribute test. |
| IS-R-003 | Fatal | Implemented: Icelandic seller PostalAddress must contain StreetName and PostalZone elements; element presence only, empty content still counts. |
| IS-R-004 | Fatal | Implemented: for IS/IS transactions, buyer PartyLegalEntity/CompanyID with schemeID exactly 0196 is required. |
| IS-R-005 | Fatal | Implemented: for IS/IS transactions, buyer PostalAddress must contain StreetName and PostalZone elements. |
| IS-R-006 | Fatal | Implemented: for PaymentMeansCode 9, PayeeFinancialAccount/ID must exist and have XML-normalized string length 12; no numeric-only constraint. |
| IS-R-007 | Fatal | Implemented: same 12-character PayeeFinancialAccount/ID rule for PaymentMeansCode 42. |
| IS-R-008 | Fatal | Implemented: each EINDAGI AdditionalDocumentReference ID must be a valid XML Schema date with 10-character YYYY-MM-DD lexical form. |
| IS-R-009 | Fatal | Implemented: if an EINDAGI reference exists, root DueDate must exist. |
| IS-R-010 | Fatal | Implemented: each EINDAGI date must be equal to or later than DueDate; comparison uses valid YYYY-MM-DD calendar dates. |

## Italy (IT)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
. The rule is scoped to existing non-VAT PartyTaxScheme groups; a VAT PartyTaxScheme is excluded. |\n| IT-R-002 | Fatal | Implemented: for an Italian seller, the seller PostalAddress must contain a StreetName element. This is an element-presence assertion; an empty StreetName element satisfies the published XPath. Invoice and CreditNote. |\n| IT-R-003 | Fatal | Implemented: for an Italian seller, the seller PostalAddress must contain a CityName element. This is an element-presence assertion; an empty CityName element satisfies the published XPath. Invoice and CreditNote. |\n| IT-R-004 | Fatal | Implemented: for an Italian seller, the seller PostalAddress must contain a PostalZone element. This is an element-presence assertion; an empty PostalZone element satisfies the published XPath. Invoice and CreditNote. |

## Netherlands (NL)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| NL-R-001–NL-R-009 | Fatal | Not implemented: credit-note invoice reference, supplier/buyer/representative addresses and identifiers, payment means constraints, and order-line/document-order reference relationship. |

## Norway (NO)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| NO-R-001 | Fatal | Not implemented as a national rule: Norwegian VAT number format including NO prefix, nine-digit organization number, and MVA suffix. |
| NO-R-002 | Warning | Not implemented: conditional Foretaksregisteret wording recommendation. |

## Slovakia (SK)

| Rule(s) | Official severity | Audit finding |
|---|---|---|
| SK-R-001 | Warning | Implemented; UBL Invoice only, domestic type 384 preceding-reference recommendation. |
| SK-R-002–SK-R-007 | Warning | Implemented; domestic UBL Invoice/CreditNote seller/buyer postal-address fields. |

## Audit conclusions and implementation order

1. Preserve the exact country-variable semantics per rule. For DE-R-001–DE-R-009, supplierCountryIsDE and customerCountryIsDE are derived from the respective postal-address Country/IdentificationCode (uppercase and normalize-space), not VAT identifier prefixes. The official national-rules methodology prioritizes seller VAT prefix, seller tax-representative VAT prefix, then seller postal country for supplier-country rules. Some individual rules use additional buyer-country or postal-country conditions; do not substitute one fallback for another.
2. Keep severity exactly as published: warnings must remain non-blocking; fatal rules must be validation errors.
3. Do not mark generic-rule overlap as national-rule coverage without matching the official XPath context and assertion.
4. Implement and test in small country-specific batches. Each batch needs positive, negative, other-country/non-domestic, and Invoice/CreditNote scope tests as applicable.
5. German domestic DE-R-001–DE-R-020, DE-R-022, DE-R-023-1–DE-R-025-2, DE-R-026–DE-R-028, DE-R-030–DE-R-031, and DE-R-T02 are implemented in selected batches. Danish DK-R-002–DK-R-014 and DK-R-016–DK-R-017 are implemented, as are Greek GR-R-001-1–GR-R-001-4, GR-R-001-6–GR-R-001-7, and GR-R-002–GR-R-003. Italian IT-R-001–IT-R-004 and the listed Icelandic and Swedish rules are implemented. Remaining Greek rules, Netherlands, and Norway require separate country-focused work.
6. This audit does not cover every PEPPOL-COMMON identifier-format rule, the full EN 16931 rule set, CII national rules, SBDH envelope validation, or national tax law outside the published Peppol rules.

## Limitations

This inventory is based on the November 2026 public UBL Peppol rule catalogue and the source identifiers present in the audited revision. Before implementing each rule, re-open its individual official rule page and verify its current context, assertion, severity, syntax scope, and examples. A rule absent from source is classified as not implemented even if another general check may reject some of the same documents.
