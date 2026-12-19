# Peppol common rules audit

## Scope and baseline

This inventory is based on the OpenPeppol BIS Billing 3.1.0 November 2026 release (2026-Q4), specifically the UBL common-rule assertions in `rules/sch/PEPPOL-EN16931-UBL.sch` and the official Billing release notes.

The project currently validates UBL Invoice and UBL CreditNote. This audit does not claim CII support or complete Peppol conformance. The 2026-Q4 UBL Schematron contains 20 active PEPPOL-COMMON assertions in scope for this audit. Historical rule R048 is retired and is not counted as an active assertion.

A rule is marked implemented only when the project has been checked for the published assertion's exact context, test, severity, Invoice/CreditNote scope, and regression coverage. Similar national-rule logic or a matching scheme identifier is not, by itself, proof that a common rule is implemented.

## Complete 2026-Q4 UBL common-rule inventory

| Rule | Official context and check | 2026-Q4 severity | Project audit status |
|---|---|---:|---|
| R040 | schemeID 0088 on EndpointID, PartyIdentification/ID, or CompanyID; exactly 13 digits and valid GS1 GLN | Fatal | Implemented. Tests cover GS1 check digit, exact three contexts, Invoice/CreditNote, fatal severity, and exclusion of other schemes. |
| R041 | schemeID 0192 on the same three identifier paths; 9 digits and Norwegian MOD-11 | Fatal | Implemented. Reuses the existing Norwegian organization-number MOD-11 validator; tests cover checksum, length/digits, all three contexts, Invoice/CreditNote, fatal severity, whitespace normalization, and exclusion of other schemes. |
| R042 | schemeID 0184 on the same three paths; Danish CVR format (DK + 8 digits or 8 digits) | Fatal | Implemented. Tests cover both exact accepted formats, invalid length/characters/case/whitespace, all three contexts, Invoice/CreditNote, fatal severity, and exclusion of other schemes/contexts. |
| R043 | schemeID 0208 on the same three paths; 10 ASCII digits, starts 0 or 1, Belgian MOD-97 | Fatal | Implemented. Reuses the Belgian MOD-97 checksum with R062; tests cover both allowed first digits, checksum/format failures, all three contexts, Invoice/CreditNote, fatal severity, XML whitespace normalization, and exclusions. |
| R044 | schemeID 0201 on `cbc:EndpointID`, `cac:PartyIdentification/cbc:ID`, or `cbc:CompanyID`; exactly 6 ASCII letters or digits after XML `normalize-space()` | Warning | Implemented. Tests cover all three official contexts on Invoice and CreditNote, accepted/rejected formats, whitespace normalization, warning-only severity, and exclusion of other schemes and non-matching IDs. |
| R045 | schemeID 0210 on EndpointID, PartyIdentification/ID, or CompanyID; official checkCF accepts 11 characters castable as xs:integer or 16 characters matching its positional predicates, with no checksum | Warning | Implemented. Tests cover integer castability, position failures, differing final letters, XML whitespace/NBSP, all three contexts on Invoice and CreditNote, warning-only severity, and exclusions. |
| R046 | schemeID 9907 on EndpointID only; Italian Codice Fiscale check | Warning | Implemented. Reuses the R045 checkCF predicate; regression tests cover Invoice/CreditNote, EndpointID-only context, warning-only severity, XML whitespace normalization, and exclusion of other schemes and identifier paths. |
| R047 | schemeID 0211 on EndpointID, PartyIdentification/ID, or CompanyID; `u:checkPIVAseIT(normalize-space())` | Warning | Implemented. Mirrors the official helper, including non-IT/non-it prefix pass-through and the 11-digit modulo-10 check for IT/it values. Tests cover Invoice/CreditNote, all three contexts, warning-only severity, XML whitespace normalization, invalid Italian VAT values, non-Italian prefix behavior, and exclusions. |
| R048 | Historical schemeID 9906 EndpointID-only Italian Partita IVA check | Retired | Not active in the 2026-Q4 Billing Schematron. The rule is commented out in the current common-rule Schematron, and scheme 9906 was removed from the EAS list in the November 2022 release. Do not implement; retaining it would add a false-positive warning for a retired identifier scheme. |
| R049 | schemeID 0007 on the same three paths; 10-digit Swedish organization number and check digit | Fatal | Implemented. Reuses the existing OpenPeppol Luhn predicate with separate exact ten-digit ASCII-numeric checks. Regression tests cover all three contexts on Invoice/CreditNote, valid/invalid check digits, length and character failures, XML whitespace normalization, severity, and exclusions. |
| R050 | schemeID 0151 on EndpointID, PartyIdentification/ID, or CompanyID; exactly 11 ASCII digits and official `u:abn()` MOD-89 checksum | Fatal | Implemented. Mirrors the official OpenPeppol ABN weighted modulo-89 helper after enforcing exactly 11 ASCII digits. Tests cover known valid ABNs, invalid checksum, zero-leading/length/non-numeric values, all three contexts on Invoice/CreditNote, fatal severity, XML whitespace normalization, and exclusions. |
| R052 | schemeID 0096 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly 10 ASCII digits | Fatal | Implemented. Matches the exact published paths and raw-string test: no whitespace normalization and no checksum. Tests cover all three paths on Invoice/CreditNote, fatal severity, zero-leading values, wrong length/non-ASCII digits, whitespace rejection, and excluded CompanyID/ID contexts. |
| R053 | schemeID 0198 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly `DK` followed by 8 ASCII digits | Fatal | Implemented. Tests cover all three paths on Invoice/CreditNote, fatal severity, valid values including zeroes, wrong prefix/case/length/characters, whitespace rejection, and excluded CompanyID/ID contexts. No checksum or whitespace normalization is applied, matching the published XPath. |
| R054 | schemeID 0106 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party | Fatal | Implemented. Requires exactly 8 ASCII digits after XML `normalize-space()`. Tests cover all three paths on Invoice/CreditNote, fatal severity, leading zeroes, wrong length/non-ASCII characters, outer/internal whitespace behavior, and excluded contexts/schemes. |
| R055 | schemeID 0190 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly 20 digits | Fatal | Implemented. Tests cover Invoice/CreditNote, all three paths, fatal severity, exact length, ASCII digits, leading zeroes, XML whitespace normalization, and excluded contexts/schemes. No checksum is specified. |
| R056-1 | schemeID 9944 on the same three paths; NL followed by 9 digits, B, and 2 digits | Fatal | Implemented. Tests cover exact format, all three paths on Invoice/CreditNote, fatal severity, ASCII digits, XML whitespace normalization, and excluded contexts/schemes. |
| R056-2 | VAT PartyTaxScheme/CompanyID under supplier/customer Party, with TaxScheme/ID normalized to VAT and CompanyID normalized to a value starting with NL; `NL` + 9 ASCII digits + `B` + 2 ASCII digits | Fatal | Implemented. Tests cover Invoice/CreditNote, seller/customer scope, exact format, XML whitespace normalization, fatal severity, and exclusions for non-NL values, non-VAT schemes, and other CompanyID contexts. |
| R057 | schemeID 0217 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly 12 ASCII digits after XML normalize-space() | Fatal | Implemented. Tests cover all three paths, both parties and document types, invalid lengths/non-ASCII digits, whitespace normalization, and excluded schemes/contexts. |
| R058 | VAT PartyTaxScheme/CompanyID starting with LU; LU + 8 digits and first-six-digits MOD-89 | Warning | Implemented. Tests cover seller, buyer, tax representative, Invoice/CreditNote, normalization, check digits, and VAT scheme scoping. |
| R059 | schemeID 0240 on EndpointID, PartyIdentification/ID, or CompanyID; Luxembourg Matricule (11 digits, legal-form code, MOD-11 with legal-form-24 alternative) | Warning | Implemented. Tests cover checksum, legal-form boundaries, all identifier contexts, buyer, Invoice/CreditNote, and warning-only severity. |
| R062 | VAT PartyTaxScheme/CompanyID starting with BE after upper-case/XML-space normalization; `BE[01][0-9]{9}` and `u:mod97-0208(substring(upper-case(normalize-space(.)), 3))` | Warning | Implemented. Tests cover format, MOD-97, lowercase/outer whitespace normalization, seller/buyer/tax representative, Invoice/CreditNote, warning-only severity, and exclusion of non-VAT TaxScheme. |


## R057 implementation notes

Official context: supplier/customer EndpointID, PartyIdentification/ID, and PartyTaxScheme/CompanyID with schemeID 0217 on Invoice and CreditNote. Official test: `matches(normalize-space(), '^[0-9]{12}$')`; exactly twelve ASCII digits after XML whitespace normalization, leading zeroes allowed, no checksum. Fatal severity; violations emit Error code `PEPPOL-COMMON-R057`. Regression tests cover all three paths, both parties and document types, invalid lengths/non-ASCII digits, whitespace normalization, and excluded schemes/contexts.

## R056-2 implementation notes

R056-2 follows the November 2026 Schematron context exactly: only `cac:PartyTaxScheme/cbc:CompanyID` values under supplier/customer Party are selected when the sibling `cac:TaxScheme/cbc:ID` normalizes to `VAT` and the normalized CompanyID starts with uppercase `NL`. The selected value must match `^NL[0-9]{9}B[0-9]{2}$`. The rule is fatal. It does not use schemeID 9944, does not validate non-NL values, and does not apply to PartyLegalEntity/CompanyID or non-VAT PartyTaxScheme groups. Both CompanyID and TaxScheme/ID use XML `normalize-space()` semantics.

## R055 implementation notes

R055 validates schemeID `0190` on the exact supplier/customer UBL paths: `cbc:EndpointID`, `cac:PartyIdentification/cbc:ID`, and `cac:PartyTaxScheme/cbc:CompanyID`, for Invoice and CreditNote. The published XPath applies `normalize-space()` and requires exactly 20 ASCII digits. Leading/trailing XML whitespace is removed; internal whitespace collapses and fails the digit-only check. No checksum is specified. The 2026-Q4 rule severity is Fatal; violations produce `PEPPOL-COMMON-R055` with Error severity.

## R054 implementation notes

R054 validates schemeID `0106` on the exact supplier/customer UBL paths: `cbc:EndpointID`, `cac:PartyIdentification/cbc:ID`, and `cac:PartyTaxScheme/cbc:CompanyID`, for Invoice and CreditNote. The published XPath applies `normalize-space()` before matching exactly eight ASCII digits. Thus leading/trailing XML whitespace is removed, internal XML whitespace collapses to a space and fails the digit-only check, and non-ASCII digits are rejected. No checksum is specified. The 2026-Q4 rule severity is Fatal; violations produce `PEPPOL-COMMON-R054` with Error severity.

## R053 implementation notes

R053 validates schemeID `0198` on the same exact supplier/customer UBL paths as R052: `cbc:EndpointID`, `cac:PartyIdentification/cbc:ID`, and `cac:PartyTaxScheme/cbc:CompanyID`, for Invoice and CreditNote. The official XPath requires `string-length(string()) = 10`, the first two characters to equal uppercase `DK`, and the remaining eight characters to be ASCII digits. It does not call `normalize-space()` and has no checksum. Violations produce `PEPPOL-COMMON-R053` with Error severity (fatal).

## R052 implementation notes

R052 validates schemeID `0096` on the exact UBL context union published by OpenPeppol: supplier/customer `cbc:EndpointID`, `cac:PartyIdentification/cbc:ID`, and `cac:PartyTaxScheme/cbc:CompanyID`, for both Invoice and CreditNote. The XPath test is `string-length(string()) = 10` plus a `translate()` check that permits only ASCII digits. It does not call `normalize-space()` and does not apply a checksum; therefore leading/trailing whitespace is invalid, and any ten-digit value (including leading zeroes) passes the common-rule format assertion. Violations produce `PEPPOL-COMMON-R052` with Error severity (fatal).

## R049 implementation notes

R049 validates schemeID `0007` on `cbc:EndpointID`, `cac:PartyIdentification/cbc:ID`, and `cbc:CompanyID` for UBL Invoice and CreditNote. The official assertion requires exactly ten numeric characters and a valid Swedish organization-number check digit. The implementation enforces exactly ten ASCII digits before reusing the existing OpenPeppol Luhn predicate. Violations produce `PEPPOL-COMMON-R049` with Error severity (fatal).

## R040 implementation notes

The implementation follows the published UBL assertion context exactly: `cbc:EndpointID[@schemeID='0088']`, `cac:PartyIdentification/cbc:ID[@schemeID='0088']`, and `cbc:CompanyID[@schemeID='0088']`. Values are XML-whitespace normalized, must contain exactly 13 ASCII digits, and must pass the OpenPeppol `u:gln` calculation: the twelve data digits are weighted from right to left by alternating 3 and 1, and the final digit must equal the modulo-10 check digit. Violations produce `PEPPOL-COMMON-R040` with Error severity (fatal) for both UBL Invoice and CreditNote.

## R043 implementation notes

The implementation follows the published UBL assertion context exactly: `cbc:EndpointID[@schemeID='0208']`, `cac:PartyIdentification/cbc:ID[@schemeID='0208']`, and `cbc:CompanyID[@schemeID='0208']`. The value is XML-whitespace normalized and must contain exactly 10 ASCII digits, start with `0` or `1`, and pass OpenPeppol `u:mod97-0208`: the final two digits equal 97 minus the first eight digits modulo 97. The checksum helper is shared with R062's Belgian VAT national part, while the contexts and severity remain distinct. Violations produce `PEPPOL-COMMON-R043` with Error severity (fatal) for both UBL Invoice and CreditNote.

## R044 implementation notes

The November 2026 UBL Schematron context is `cbc:EndpointID[@schemeID='0201'] | cac:PartyIdentification/cbc:ID[@schemeID='0201'] | cbc:CompanyID[@schemeID='0201']`. It applies to both Invoice and CreditNote. In particular, the `CompanyID` branch is not restricted to `PartyTaxScheme`, and the `ID` branch is restricted to `PartyIdentification`. The test is `u:checkCodiceIPA(normalize-space())`; the published helper accepts exactly six ASCII alphanumeric characters, without a checksum. The rule has Warning severity, so invalid values are reported without blocking validation. The separate `PEPPOL-EN16931-R044` price-level allowance assertion is unrelated.

## R046 implementation notes

R046 validates Italian Codice Fiscale values only on `cbc:EndpointID[@schemeID='9907']` for UBL Invoice and CreditNote. Its official test is `u:checkCF(normalize-space())`, so the implementation reuses the same Codice Fiscale predicate as R045 but has a separate selector and rule code. PartyIdentification/ID and CompanyID are deliberately excluded, even when they carry schemeID 9907. Findings use Warning severity and do not block validation.

## R047 implementation notes

R047 validates values selected by schemeID 0211 on `cbc:EndpointID`, `cac:PartyIdentification/cbc:ID`, and `cbc:CompanyID` for both UBL Invoice and CreditNote. The official test is `u:checkPIVAseIT(normalize-space())`. The helper deliberately returns true when the normalized value does not begin with exactly `IT` or `it`; for those two prefixes it requires exactly 11 ASCII digits and the official alternating-digit modulo-10 checksum. The checksum doubles every second digit and sums the decimal digits of the doubled value. Findings use Warning severity and do not block validation.

## R045 implementation notes

R045 validates Italian Codice Fiscale values using schemeID 0210. Its context includes EndpointID, PartyIdentification/ID, and CompanyID on both UBL Invoice and CreditNote. The official checkCF accepts values of length 11 when they are castable as xs:integer, or length 16 when they satisfy checkCF16: positions 1–6 are ASCII letters, 7–8 are castable as xs:integer, position 9 is an ASCII letter, 10–11 are castable as xs:integer, positions 12–14 use the upstream castable-as-xs:string predicate (which imposes no character restriction), position 15 is castable as xs:integer, and position 16 is an ASCII letter. Integer castability follows XML Schema lexical rules, including optional signs and whitespace collapse. The rule does not validate a checksum; different final Latin letters pass when the other predicates pass.

R045 is the Codice Fiscale rule for schemeID 0210. It is separate from R044 (Codice IPA, schemeID 0201) and R046 (Codice Fiscale for EndpointID only, schemeID 9907). R045 findings are Warning severity and do not block validation.

## R042 implementation notes

The implementation follows the published UBL assertion context exactly: `cbc:EndpointID[@schemeID='0184']`, `cac:PartyIdentification/cbc:ID[@schemeID='0184']`, and `cbc:CompanyID[@schemeID='0184']`. The value must be either exactly eight ASCII digits or `DK` followed by exactly eight ASCII digits. The published XPath uses `string()` without whitespace normalization, so leading/trailing whitespace and lowercase `dk` are rejected. No CVR checksum is part of R042. Violations produce `PEPPOL-COMMON-R042` with Error severity (fatal) for both UBL Invoice and CreditNote.

## R041 implementation notes

The implementation follows the published UBL assertion context exactly: `cbc:EndpointID[@schemeID='0192']`, `cac:PartyIdentification/cbc:ID[@schemeID='0192']`, and `cbc:CompanyID[@schemeID='0192']`. Values are XML-whitespace normalized and must contain exactly nine ASCII digits with a valid Norwegian MOD-11 check digit. The checksum reuses the same organization-number validator already used by the Norwegian VAT rule NO-R-001; it does not apply NO-R-001's VAT prefix or seller-country conditions. Violations produce `PEPPOL-COMMON-R041` with Error severity (fatal) for both UBL Invoice and CreditNote.

## R062 implementation notes

The implementation follows the published UBL assertion exactly: only `cbc:CompanyID` children of `cac:PartyTaxScheme` whose `cac:TaxScheme/cbc:ID` normalizes to `VAT` and whose value starts with `BE` after upper-casing and XML whitespace normalization are considered. It covers the supplier, customer, and tax representative groups in Invoice and CreditNote. The ten-digit national part must start with `0` or `1`; the first eight digits are used to calculate `97 - (first eight digits mod 97)`, which must equal the final two digits. Findings use `PEPPOL-COMMON-R062` with Warning severity in the November 2026 baseline.

## Severity transitions in the 2026-Q4 baseline

- R040–R043, R049–R050, and R052–R057 are fatal.
- R044–R047 are warnings; R048 is retired and produces no finding.
- R058, R059, and R062 are warnings. R058/R059 are announced to become fatal in a future release; R062 is announced to become fatal in the May 2027 release.
- R054, R055, R056-1, R056-2, and R057 changed from transitional warnings to fatal in 2026-Q4. R052/R053 are also fatal in this baseline.

## Audit findings and next work

The active PEPPOL-COMMON rules in the 2026-Q4 UBL scope are implemented; historical R048 is retired and excluded. At the documentation baseline commit `9b71e908bd8d74104da4f8f673cf2aee35aa88a2`, the Rust CI, official KoSIT XRechnung 3.0.2 differential validation, and RustSec dependency-audit workflows all completed successfully on GitHub Actions. This records CI evidence only; it does not claim a local PowerShell run. Preserve each rule's exact XPath context; EndpointID-only, VAT PartyTaxScheme, and three-path identifier assertions are not interchangeable.

The agreed next project activity is the consolidated local audit and validation pass, followed by the broader supportability and release-readiness review.

## Architecture audit — repeated PartyLegalEntity groups

UBL 2.1 permits multiple `cac:PartyLegalEntity` groups within `cac:Party`. Validation paths that used `find_path` for a single group could therefore miss a `cbc:CompanyID` in a later group. The implementation now gathers all direct `CompanyID` children across the party's legal-entity groups for the Danish DK-R-002, DK-R-014, and DK-R-017 checks, the Icelandic IS-R-002/IS-R-004 identifier checks, and buyer legal-registration-ID presence used by conditional VAT checks. The Danish regression coverage places the identifier only in the second `PartyLegalEntity` group and verifies required-presence and scheme validation. This is a targeted structural correction; it does not add a blanket cardinality restriction to a repeatable UBL group.

## Architecture audit — PartyTaxScheme cardinality

The November 2026 Peppol BIS Billing syntax narrows the UBL 2.1 repeatable
`cac:PartyTaxScheme` group by party context: Seller permits 0..2 groups,
Buyer permits 0..1, and TaxRepresentativeParty requires exactly one. The
validator already checked the required `CompanyID` and `TaxScheme/ID`
children of each supplied Seller/Buyer group and already enforced exactly one
tax-scheme group for a tax representative, but it did not enforce the
Seller/Buyer group-level upper bounds.

The validator now rejects more than two Seller groups or more than one Buyer
group with `UBL-STRUCTURE-CARDINALITY`. It continues to validate each
supplied group's required children, and does not reject the valid Seller
two-group case (VAT identifier plus tax registration identifier). Regression
coverage checks the Seller 0..2 boundary, Seller overflow, Buyer overflow,
and the Seller limit for both Invoice and CreditNote.

Official November 2026 syntax references:
- Seller: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/syntax/ubl-invoice/cac-AccountingSupplierParty/cac-Party/cac-PartyTaxScheme/
- Buyer: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/syntax/ubl-invoice/cac-AccountingCustomerParty/cac-Party/cac-PartyTaxScheme/
- Tax representative: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/syntax/ubl-invoice/cac-TaxRepresentativeParty/cac-PartyTaxScheme/

## Architecture audit — PartyIdentification cardinality

The November 2026 Peppol BIS Billing syntax narrows UBL PartyIdentification
cardinality by context. Seller permits 0..n groups, while Buyer and Payee
permit 0..1. Every supplied PartyIdentification group contains exactly one
cbc:ID. The previous validator already iterated all Seller groups in DK-R-013
and in the identifier scheme collectors, but it did not enforce the Buyer and
Payee upper bounds or the required single ID child.

The validator now applies these Peppol-specific limits only after detecting
the Peppol BIS Billing 3 profile. It preserves unlimited Seller
PartyIdentification groups, rejects a second Buyer or Payee group, and
rejects groups with zero or multiple cbc:ID children. This does not impose
Peppol cardinality on other UBL profiles.

The German BR-DE-30 creditor-identifier check now uses the shared SEPA
PartyIdentification selector, which searches all direct Seller identification
groups instead of inspecting only the first one.

Regression coverage checks multiple Seller groups remain permitted, duplicate
Buyer and Payee groups are rejected, and missing/duplicate ID children are
rejected.

Official November 2026 syntax references:
- Seller: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/syntax/ubl-invoice/cac-AccountingSupplierParty/cac-Party/
- Buyer: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/syntax/ubl-invoice/cac-AccountingCustomerParty/cac-Party/
- Buyer CreditNote: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/syntax/ubl-creditnote/cac-AccountingCustomerParty/cac-Party/
- Payee cardinality: https://docs.peppol.eu/poacc/billing/3.0/syntax/ubl-invoice/cac-PayeeParty/

## Architecture audit — Payee and payment-group cardinality

The November 2026 UBL Schematron defines six mandatory child-cardinality
assertions for each document syntax. The validator now checks the exact
contexts and direct-child counts for both UBL Invoice and UBL CreditNote:

| Invoice rule | CreditNote rule | Context | Required direct child |
|---|---|---|---|
| R255 | R187 | PayeeParty/PartyLegalEntity | exactly one cbc:CompanyID |
| R256 | R188 | PayeeParty | exactly one cac:PartyName |
| R257 | R189 | PaymentMeans/PayeeFinancialAccount/FinancialInstitutionBranch | exactly one cbc:ID |
| R258 | R190 | PaymentMeans/PayeeFinancialAccount | exactly one cbc:ID |
| R259 | R191 | PaymentMeans/PaymentMandate/PayerFinancialAccount | exactly one cbc:ID |
| R260 | R192 | PaymentTerms | exactly one cbc:Note |

These assertions are conditional on their Schematron context being present:
they do not independently require PayeeParty, PayeeFinancialAccount,
FinancialInstitutionBranch, PaymentMandate/PayerFinancialAccount, or
PaymentTerms to exist. Every matching context node is checked independently,
and only direct children in the UBL Common Basic or Aggregate Components
namespace are counted.

Regression tests cover missing, duplicate, and exactly-one children for both
document types. This closes the Payee/payment-group cardinality gap identified
during the final audit; it does not claim that every active R140–R276
cardinality assertion is implemented.

Official reference: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/

## Evidence

- OpenPeppol BIS Billing 3.1.0, November 2026 release notes: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/
- Official November 2026 PEPPOL-COMMON-R044 rule: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/PEPPOL-COMMON-R044/
- Official UBL common assertions: https://github.com/OpenPEPPOL/peppol-bis-invoice-3/blob/master/rules/sch/PEPPOL-EN16931-UBL.sch
- Official rule catalogue/release notes distinguish common rules from national rules; this inventory is deliberately limited to the PEPPOL-COMMON assertions in the UBL Schematron.
