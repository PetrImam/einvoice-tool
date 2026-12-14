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
| R046 | schemeID 9907 on EndpointID only; Italian Codice Fiscale check | Warning | Implemented and verified. Reuses the R045 checkCF predicate; regression tests cover Invoice/CreditNote, EndpointID-only context, warning-only severity, XML whitespace normalization, and exclusion of other schemes and identifier paths. Local formatting, all 397 tests, and diff check passed; Rust CI, KoSIT differential validation, and dependency security audit passed on the implementation commit `0ef3d34188ae8e17d0b252596098ff493b18cb1f`. The subsequent commit changes only this audit documentation. |
| R047 | schemeID 0211 on EndpointID, PartyIdentification/ID, or CompanyID; `u:checkPIVAseIT(normalize-space())` | Warning | Implemented and verified. Mirrors the official helper, including its non-IT/non-it prefix pass-through and 11-digit modulo-10 check for IT/it values. Tests cover Invoice/CreditNote, all three contexts, warning-only severity, XML whitespace normalization, invalid Italian VAT values, non-Italian prefix behavior, and exclusions. Local formatting, all 401 tests, and diff check passed; Rust CI, KoSIT differential validation, and dependency security audit passed on implementation commit `d5eaa178a41ba4f3c9bad50e636ea8928abd5223`. |
| R048 | Historical schemeID 9906 EndpointID-only Italian Partita IVA check | Retired | Not active in the 2026-Q4 Billing Schematron. The rule is commented out in the current common-rule Schematron, and scheme 9906 was removed from the EAS list in the November 2022 release. Do not implement; retaining it would add a false-positive warning for a retired identifier scheme. |
| R049 | schemeID 0007 on the same three paths; 10-digit Swedish organization number and check digit | Fatal | Implemented and verified. Reuses the existing OpenPeppol Luhn predicate, with separate exact ten-digit ASCII-numeric checks. Regression tests cover all three contexts on Invoice/CreditNote, valid/invalid check digits, length and character failures, XML whitespace normalization, severity, and exclusions. Local formatting, all 406 tests, and diff check passed; Rust CI, KoSIT differential validation, and dependency security audit passed on commit `48ddd042423a9675bd37c8409affa2c030691405`. |
| R050 | schemeID 0151 on EndpointID, PartyIdentification/ID, or CompanyID; exactly 11 ASCII digits and official `u:abn()` MOD-89 checksum | Fatal | Implemented and verified. Mirrors the official OpenPeppol ABN weighted modulo-89 helper after enforcing exactly 11 ASCII digits. Tests cover known valid ABNs, invalid checksum, zero-leading/length/non-numeric values, all three contexts on Invoice/CreditNote, fatal severity, XML whitespace normalization, and exclusions. GitHub CI (including full Rust test suite and Rust 1.85), official KoSIT differential validation, and RustSec dependency audit all passed on commit `1add82f1ac96e4402884d475d6a48ea427c86f37`. Local PowerShell verification has not yet been run for this commit. |
| R052 | schemeID 0096 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly 10 ASCII digits | Fatal | Implemented and verified. Matches the exact published paths and raw-string test: no whitespace normalization and no checksum. Tests cover all three paths on Invoice/CreditNote, fatal severity, zero-leading values, wrong length/non-ASCII digits, whitespace rejection, and excluded CompanyID/ID contexts. GitHub Rust CI passed (401 unit, 8 CLI, 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks); official KoSIT differential validation passed (8 ACCEPTABLE, 8 REJECT); RustSec passed (14 dependencies, zero known vulnerabilities). Local PowerShell verification remains pending. |
| R053 | schemeID 0198 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly `DK` followed by 8 ASCII digits | Fatal | Implemented and verified. Tests cover all three paths on Invoice/CreditNote, fatal severity, valid values including zeroes, wrong prefix/case/length/characters, whitespace rejection, and excluded CompanyID/ID contexts. No checksum or whitespace normalization is applied, matching the published XPath. Rust CI, Rust 1.85, official KoSIT differential validation, and RustSec all passed on commit `ad048fcd6dec7e39e56aa05864d190ff7473864e`. Local PowerShell verification remains pending. |
| R054 | schemeID 0106 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party | Fatal | Implemented and verified on branch head `d835705ec66fa59e15caa6f3b12cab0ffee32156`. Rust CI passed (409 unit, 8 CLI, and 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks); official KoSIT differential validation and RustSec dependency audit passed. Local PowerShell verification remains pending. Requires exactly 8 ASCII digits after XML `normalize-space()`. Tests cover all three paths on Invoice/CreditNote, fatal severity, leading zeroes, wrong length/non-ASCII characters, outer/internal whitespace behavior, and excluded contexts/schemes. |
| R055 | schemeID 0190 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly 20 digits | Fatal | Implemented and verified on commit `ae24c734682dd033259aa694b922db82b3fee5f2`. Rust CI, official KoSIT differential validation, and RustSec dependency audit passed; 427 tests passed in Rust CI. Local PowerShell verification remains pending. Dedicated selector matches the three exact paths. Tests cover Invoice/CreditNote, all three paths, fatal severity, exact length, ASCII digits, leading zeroes, XML whitespace normalization, and excluded contexts/schemes. No checksum is specified. |
| R056-1 | schemeID 9944 on the same three paths; NL followed by 9 digits, B, and 2 digits | Fatal | Implemented and verified on commit `e379e28e2b38b095eea0ef2b3b589487707bf443`. Rust CI passed (417 unit, 8 CLI, and 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks); official KoSIT differential validation and RustSec dependency audit passed. Local PowerShell verification remains pending. Tests cover exact format, all three paths on Invoice/CreditNote, fatal severity, ASCII digits, XML whitespace normalization, and excluded contexts/schemes. |
| R056-2 | VAT PartyTaxScheme/CompanyID under supplier/customer Party, with TaxScheme/ID normalized to VAT and CompanyID normalized to a value starting with NL; `NL` + 9 ASCII digits + `B` + 2 ASCII digits | Fatal | Implemented and verified on commit `99f07b9098fb6cb1fc32377b2217085df79f9928`. Rust CI passed: 420 unit, 8 CLI, and 6 public API tests (434 total); formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks passed. Official KoSIT XRechnung 3.0.2 differential validation passed. RustSec passed: 14 dependencies scanned, zero known vulnerabilities and zero audit warnings. Local PowerShell verification remains pending. Tests cover Invoice/CreditNote, seller/customer scope, exact format, XML whitespace normalization, fatal severity, and exclusions for non-NL values, non-VAT schemes, and other CompanyID contexts. |
| R057 | schemeID 0217 on EndpointID, PartyIdentification/ID, or PartyTaxScheme/CompanyID under supplier/customer Party; exactly 12 ASCII digits after XML normalize-space() | Fatal | Implemented on the current feature branch; Rust CI, official KoSIT differential validation, and RustSec verification pending. Tests cover all three paths on Invoice/CreditNote for seller and customer, leading zeroes, exact length, ASCII-only digits, whitespace normalization, fatal severity, and exclusion of other schemes and contexts. |
| R058 | VAT PartyTaxScheme/CompanyID starting with LU; LU + 8 digits and first-six-digits MOD-89 | Warning | Implemented. Tests cover seller, buyer, tax representative, Invoice/CreditNote, normalization, check digits, and VAT scheme scoping. |
| R059 | schemeID 0240 on EndpointID, PartyIdentification/ID, or CompanyID; Luxembourg Matricule (11 digits, legal-form code, MOD-11 with legal-form-24 alternative) | Warning | Implemented. Tests cover checksum, legal-form boundaries, all identifier contexts, buyer, Invoice/CreditNote, and warning-only severity. |
| R062 | VAT PartyTaxScheme/CompanyID starting with BE after upper-case/XML-space normalization; `BE[01][0-9]{9}` and `u:mod97-0208(substring(upper-case(normalize-space(.)), 3))` | Warning | Implemented. Tests cover format, MOD-97, lowercase/outer whitespace normalization, seller/buyer/tax representative, Invoice/CreditNote, warning-only severity, and exclusion of non-VAT TaxScheme. |

). Leading/trailing XML whitespace is removed; internal whitespace collapses and fails the pattern. No checksum is specified. The 2026-Q4 rule severity is Fatal; violations produce `PEPPOL-COMMON-R056-1` with Error severity.

## R056-2 implementation notes

R056-2 follows the November 2026 Schematron context exactly: only `cac:PartyTaxScheme/cbc:CompanyID` values under supplier/customer Party are selected when the sibling `cac:TaxScheme/cbc:ID` normalizes to `VAT` and the normalized CompanyID starts with uppercase `NL`. The selected value must match `^NL[0-9]{9}B[0-9]{2}$`. The rule is fatal. It does not use schemeID 9944, does not validate non-NL values, and does not apply to PartyLegalEntity/CompanyID or non-VAT PartyTaxScheme groups. Both CompanyID and TaxScheme/ID use XML `normalize-space()` semantics.

Verification on implementation commit `99f07b9098fb6cb1fc32377b2217085df79f9928`: Rust CI passed (420 unit, 8 CLI, and 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks), official KoSIT XRechnung 3.0.2 differential validation passed, and RustSec passed (14 dependencies, zero known vulnerabilities, zero audit warnings). Cargo emitted yanked-version notices for four locked crates; these are registry notices, not security findings. Local PowerShell verification remains pending.

## R057 implementation notes

R057 follows the November 2026 UBL Schematron context: only `cbc:EndpointID[@schemeID='0217']`, `cac:PartyIdentification/cbc:ID[@schemeID='0217']`, and `cac:PartyTaxScheme/cbc:CompanyID[@schemeID='0217']` under supplier/customer Party are selected, for both Invoice and CreditNote. The published test is `matches(normalize-space(), '^[0-9]{12}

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
- R044–R048 are warnings.
- R058, R059, and R062 are warnings. R058/R059 are announced to become fatal in a future release; R062 is announced to become fatal in the May 2027 release.
- R054, R055, R056-1, R056-2, and R057 changed from transitional warnings to fatal in 2026-Q4. R052/R053 are also fatal in this baseline.

## Audit findings and next work

The current implementation contains common-rule validators and rule codes for R040, R041, R042, R043, R044, R045, R046, R047, R049, R050, R052, R053, R054, R056-1, R058, R059, and R062. R048 is retired and excluded. R055 and R056-1 are implemented and verified; both passed Rust CI, official KoSIT differential validation, and RustSec dependency audit. R056-1 passed with 417 unit, 8 CLI, and 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks also passed. Local PowerShell verification remains pending for both. The remaining unimplemented active assertions are R056-2 and R057 (2 rules). R049 passed local formatting, all 406 tests, diff validation, Rust CI, KoSIT differential validation, and dependency security audit on commit `48ddd042423a9675bd37c8409affa2c030691405`. R050 passed all GitHub CI jobs, including the full Rust test suite and Rust 1.85, official KoSIT differential validation, and RustSec dependency audit on commit `1add82f1ac96e4402884d475d6a48ea427c86f37`; local PowerShell verification remains pending. R052 passed GitHub Rust CI (415 tests across unit/CLI/public API suites, plus formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks), KoSIT differential validation (8 ACCEPTABLE, 8 REJECT), and RustSec (14 dependencies, zero known vulnerabilities) on commit `067ff8ab6a1aa2a5a2cb0511cac966d623c6a09f`; local PowerShell verification remains pending. R053 passed Rust CI (formatting, full test suite, Clippy, Rustdoc, package, WASM), Rust 1.85, official KoSIT differential validation, and RustSec on commit `ad048fcd6dec7e39e56aa05864d190ff7473864e`; local PowerShell verification remains pending. R054 passed Rust CI (409 unit, 8 CLI, 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks), official KoSIT differential validation, and RustSec dependency audit on branch head `d835705ec66fa59e15caa6f3b12cab0ffee32156`; local PowerShell verification remains pending. The other 4 active assertions must not be counted as covered merely because the project contains related country-specific rules. In particular, the audit must preserve each assertion's precise XPath context: EndpointID-only rules, VAT PartyTaxScheme rules, and the three-path identifier rules are not interchangeable.

The next implementation batches should compare each remaining assertion with its official Schematron test and helper function, then add tests for:
- positive and negative identifier values, including checksum edge cases where applicable;
- EndpointID, PartyIdentification/ID, and CompanyID separately, only where the official context selects them;
- Invoice and CreditNote applicability;
- exact schemeID matching and XML whitespace normalization as specified by the XPath;
- fatal versus warning severity in the 2026-Q4 baseline;
- exclusion cases proving that similar-looking values outside the assertion context are not checked.

No common-rule implementation is considered complete until its rule-level tests and full CI pass on the same commit.

## Evidence

- OpenPeppol BIS Billing 3.1.0, November 2026 release notes: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/
- Official November 2026 PEPPOL-COMMON-R044 rule: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/PEPPOL-COMMON-R044/
- Official UBL common assertions: https://github.com/OpenPEPPOL/peppol-bis-invoice-3/blob/master/rules/sch/PEPPOL-EN16931-UBL.sch
- Official rule catalogue/release notes distinguish common rules from national rules; this inventory is deliberately limited to the PEPPOL-COMMON assertions in the UBL Schematron.
)`: exactly twelve ASCII digits after XML `normalize-space()`, including leading zeroes; no checksum. Severity is Fatal. The implementation uses a dedicated structural selector and emits Error `ValidationIssue` code `PEPPOL-COMMON-R057`. Regression tests cover all three paths for seller/customer on both document types, invalid lengths and non-ASCII digits, whitespace normalization, fatal severity, and exclusion of other schemes and unmatched paths. GitHub CI, KoSIT, and RustSec verification pending.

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
- R044–R048 are warnings.
- R058, R059, and R062 are warnings. R058/R059 are announced to become fatal in a future release; R062 is announced to become fatal in the May 2027 release.
- R054, R055, R056-1, R056-2, and R057 changed from transitional warnings to fatal in 2026-Q4. R052/R053 are also fatal in this baseline.

## Audit findings and next work

The current implementation contains common-rule validators and rule codes for R040, R041, R042, R043, R044, R045, R046, R047, R049, R050, R052, R053, R054, R056-1, R058, R059, and R062. R048 is retired and excluded. R055 and R056-1 are implemented and verified; both passed Rust CI, official KoSIT differential validation, and RustSec dependency audit. R056-1 passed with 417 unit, 8 CLI, and 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks also passed. Local PowerShell verification remains pending for both. The remaining unimplemented active assertions are R056-2 and R057 (2 rules). R049 passed local formatting, all 406 tests, diff validation, Rust CI, KoSIT differential validation, and dependency security audit on commit `48ddd042423a9675bd37c8409affa2c030691405`. R050 passed all GitHub CI jobs, including the full Rust test suite and Rust 1.85, official KoSIT differential validation, and RustSec dependency audit on commit `1add82f1ac96e4402884d475d6a48ea427c86f37`; local PowerShell verification remains pending. R052 passed GitHub Rust CI (415 tests across unit/CLI/public API suites, plus formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks), KoSIT differential validation (8 ACCEPTABLE, 8 REJECT), and RustSec (14 dependencies, zero known vulnerabilities) on commit `067ff8ab6a1aa2a5a2cb0511cac966d623c6a09f`; local PowerShell verification remains pending. R053 passed Rust CI (formatting, full test suite, Clippy, Rustdoc, package, WASM), Rust 1.85, official KoSIT differential validation, and RustSec on commit `ad048fcd6dec7e39e56aa05864d190ff7473864e`; local PowerShell verification remains pending. R054 passed Rust CI (409 unit, 8 CLI, 6 public API tests; formatting, Clippy, Rustdoc, package, WASM, and Rust 1.85 checks), official KoSIT differential validation, and RustSec dependency audit on branch head `d835705ec66fa59e15caa6f3b12cab0ffee32156`; local PowerShell verification remains pending. The other 4 active assertions must not be counted as covered merely because the project contains related country-specific rules. In particular, the audit must preserve each assertion's precise XPath context: EndpointID-only rules, VAT PartyTaxScheme rules, and the three-path identifier rules are not interchangeable.

The next implementation batches should compare each remaining assertion with its official Schematron test and helper function, then add tests for:
- positive and negative identifier values, including checksum edge cases where applicable;
- EndpointID, PartyIdentification/ID, and CompanyID separately, only where the official context selects them;
- Invoice and CreditNote applicability;
- exact schemeID matching and XML whitespace normalization as specified by the XPath;
- fatal versus warning severity in the 2026-Q4 baseline;
- exclusion cases proving that similar-looking values outside the assertion context are not checked.

No common-rule implementation is considered complete until its rule-level tests and full CI pass on the same commit.

## Evidence

- OpenPeppol BIS Billing 3.1.0, November 2026 release notes: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/
- Official November 2026 PEPPOL-COMMON-R044 rule: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/PEPPOL-COMMON-R044/
- Official UBL common assertions: https://github.com/OpenPEPPOL/peppol-bis-invoice-3/blob/master/rules/sch/PEPPOL-EN16931-UBL.sch
- Official rule catalogue/release notes distinguish common rules from national rules; this inventory is deliberately limited to the PEPPOL-COMMON assertions in the UBL Schematron.
