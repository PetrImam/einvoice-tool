# KoSIT XRechnung test fixtures

The four positive UBL Invoice business cases listed below are copied verbatim
from the official KoSIT `itplr-kosit/xrechnung-testsuite` repository. The
CreditNote examples and files under `negative/` are project-derived
modifications, not verbatim upstream files:

https://github.com/itplr-kosit/xrechnung-testsuite

Upstream revision: `1ce1dafffd035e5ce59a7ab0d3bf44ac14af16c9`
Upstream license: Apache License 2.0. A copy of the license is included in
the repository root as `LICENSE-APACHE`. The upstream license and copyright notices apply to the copied fixture
content and to the upstream portions retained in derived fixtures. Each
derived XML file carries a comment identifying its upstream source and the
project modification. Preserve `LICENSE-APACHE` when redistributing any of
these fixture files. The validator source code remains MIT-licensed.

Included positive UBL business cases:
- `01.01a-INVOICE_ubl.xml`: XRechnung Standard, two lines, one VAT category,
  payment means 58.
- `04.01a-INVOICE_ubl.xml`: XRechnung Extension, nested SubInvoiceLine groups.
- `04.02a-INVOICE_ubl.xml`: XRechnung Extension, SubInvoiceLine and direct debit.
- `05.01a-INVOICE_ubl.xml`: XRechnung Extension, two Third Party Payments.

The upstream test overview describes these as positive business test cases.
They are regression fixtures, not a complete copy of the KoSIT suite.

## Differential run with the official KoSIT Validator

The GitHub Actions workflow `.github/workflows/kosit-differential.yml` runs
the four upstream positive invoices, three project-derived positive
CreditNotes, and nine controlled negative mutations with KoSIT Validator
1.6.3 and the official XRechnung 3.0.2 configuration released on 2026-08-31.

The current differential run expects and verifies:
- ACCEPTABLE: 8 documents.
- REJECT: 8 documents.
- The eight rejected cases are the seven targeted negative mutations
  (negative-01 through negative-07) and negative-09.
- negative-08 changes the CreditNote line price. KoSIT reports the Peppol
  line-net rule but keeps the document ACCEPTABLE under the XRechnung
  scenario's non-blocking severity override.

The workflow checks every filename and each per-document result in input
order. Interpret the detailed report together with the scenario's severity
overrides; an ACCEPTABLE result under XRechnung does not imply that every
Peppol-only rule is enforced as a blocking XRechnung rule.
The raw Schematron SVRL messages and their effective KoSIT scenario levels differ:
- `01.01a`: `BR-DE-TMP-32` is informational.
- `04.01a` and `04.02a`: raw `UBL-CR-646` warning is downgraded to information
  by the XRechnung scenario configuration.
- `05.01a`: raw `BR-CO-16` error and `UBL-CR-470` warning are both
  downgraded to information by the XRechnung scenario configuration;
  `BR-DE-TMP-32` is informational.

### Stage 5.4.6 — BR-CO-16 / BR-DEX-09 investigation

The 05.01 fixture contains:
- BT-112 / TaxInclusiveAmount: EUR 336.90
- BT-113 / PrepaidAmount: absent, therefore EUR 0.00
- BT-114 / PayableRoundingAmount: absent, therefore EUR 0.00
- Two BT-DEX-002 / PrepaidPayment/PaidAmount values: EUR 19.96 and EUR 10.00
- BT-115 / PayableAmount: EUR 366.86

The XRechnung Extension rule BR-DEX-09 replaces BR-CO-16 and requires:

`BT-115 = BT-112 - BT-113 + BT-114 + sum(BT-DEX-002)`

For this fixture: `336.90 - 0.00 + 0.00 + 19.96 + 10.00 = 366.86`.
The supplied payable amount matches exactly. The validator's checked-integer
calculation uses the same formula and accepts this fixture. The BR-CO-16
message is a base EN 16931 Schematron finding whose effective severity is
overridden to information by the official XRechnung Extension scenario; it
is not evidence of a payable-total defect or an outstanding BR-DEX-09 failure.

No production-code correction was justified by this investigation. The
existing official-fixture regression test remains the check that protects
this multi-payment scenario.

The KoSIT reports are retained as a CI artifact for 14 days. The focused
fixture corpus and this differential run do not establish full XRechnung
conformance.


## Derived negative regression fixtures (Stage 5.5)

The pinned upstream KoSIT test-suite revision contains positive business and
technical reference instances; its test overview does not publish a separate
set of negative UBL invoices. The files in `negative/` are therefore **derived
negative fixtures**, not upstream KoSIT test cases.

Each file is based on the upstream positive
`standard/01.01a-INVOICE_ubl.xml` at revision
`1ce1dafffd035e5ce59a7ab0d3bf44ac14af16c9` and contains one controlled
mutation:

- `negative-01-missing-buyer-reference.xml`: removes BT-10 (BR-DE-15).
- `negative-02-missing-payment-means.xml`: removes BG-16 / BT-81 (BR-DE-1).
- `negative-03-missing-seller-contact.xml`: removes seller BG-6 (BR-DE-2),
  including its contact point, telephone, and email.

The upstream source and Apache-2.0 license attribution above apply to the
source document; the mutations are maintained by this project for regression
testing. These tests assert that the current validator reports the targeted
implemented rule. They do not imply that every KoSIT rule or every invalid
invoice is detected.


## Derived UBL CreditNote fixture (Stage 5.6)

The file `derived-credit-note-01.xml` is a controlled transformation of the
upstream positive `01.01a-INVOICE_ubl.xml` fixture from the pinned KoSIT
test-suite revision above. It is **not** an upstream KoSIT CreditNote sample.
The transformation changes the UBL document root and namespace to
`CreditNote` / `CreditNote-2`, changes BT-3 to
`CreditNoteTypeCode` with code `381`, and converts each
`InvoiceLine` / `InvoicedQuantity` to
`CreditNoteLine` / `CreditedQuantity`. Monetary values and VAT data are
retained so that the shared line, VAT, and total calculations can be
regression-tested without changing their semantics.

The KoSIT differential workflow runs this derived document through the
official XRechnung 3.0.2 UBL CreditNote scenario. The fixture's provenance
must not be mistaken for an official upstream CreditNote example.

A derived negative counterpart,
`negative/negative-04-credit-note-missing-type-code.xml`, removes the
mandatory `CreditNoteTypeCode` (BT-3) from the derived CreditNote. It is
expected to be rejected by the official KoSIT CreditNote scenario. This is
also a project-derived mutation, not an upstream KoSIT negative sample.


### CreditNote BT-3 code-list regression tests (Stage 5.6.3)

EN 16931 BR-CL-01 maintains a separate UNTDID 1001 subset for
`cbc:CreditNoteTypeCode`; it is not the InvoiceTypeCode list. The accepted
UBL CreditNote values are `81, 83, 261, 262, 296, 308, 381, 396, 420, 458,
502, 503, 532`. In particular, `380` (commercial invoice) and `384`
(corrected invoice) are not valid CreditNoteTypeCode values. A corrected
invoice uses the Invoice syntax and `InvoiceTypeCode=384`; it must not be
modelled by placing 384 in CreditNoteTypeCode.

- `derived-credit-note-02-factored.xml`: changes BT-3 to the allowed
  factored-credit-note code `396`.
- `negative-05-credit-note-invoice-code.xml`: invalidly uses invoice code
  `380` in CreditNoteTypeCode.
- `negative-06-credit-note-correction-code.xml`: invalidly uses invoice
  correction code `384` in CreditNoteTypeCode.

The Rust validator enforces the BR-CL-01 CreditNote-specific list. The KoSIT
differential workflow independently checks both the valid `396` example and
the two invalid values. BR-DE-26 is a warning rule for code 384; it does not
make 384 a valid CreditNoteTypeCode and does not override BR-CL-01.

- `negative/negative-07-credit-note-duplicate-type-code.xml`: duplicates
  BT-3. UBL CreditNote and Peppol R205 require exactly one
  `CreditNoteTypeCode`; the Rust validator reports R205 and KoSIT must reject
  the document.

### Stage 5.6.4 — CreditNote monetary semantics

The Peppol BIS Billing 3.0 guidance (section 5.6.1) specifies that a credit
note's document type conveys the credit/debit operation; the representation
and signs of amounts are not automatically inverted. Credit-note lines may
contain positive or negative quantities and line amounts. Unit prices remain
positive in the documented examples.

The validator reuses checked integer arithmetic for document totals, VAT,
document-level allowances and charges, prepaid amounts, and payable rounding.
It strictly validates the line-net calculation (PEPPOL-EN16931-R120) for the
Peppol BIS Billing profile:

`LineExtensionAmount = quantity × PriceAmount / BaseQuantity + charges - allowances`

The calculation uses rational integer arithmetic with the rule's EUR 0.02
tolerance; it does not use floating-point values. The UBL quantity field is
selected by document type (`CreditedQuantity` for CreditNote,
`InvoicedQuantity` for Invoice), and a supplied `BaseQuantity` must be
greater than zero. KoSIT reports R120 as non-blocking in its XRechnung scenario,
so this informational finding is not returned as a fatal XRechnung error.

Rust regression tests cover mixed positive/negative CreditNote lines with
positive unit prices, inconsistent line amounts, line-level discounts,
document-level allowances and charges, VAT reconciliation, prepaid amounts,
and payable rounding. The base `test.xml` Invoice fixture now includes the
quantity and unit price required for this calculation.

- `negative/negative-08-credit-note-line-price-mismatch.xml`: changes the
  first XRechnung CreditNote line's `PriceAmount` from EUR 288.79 to EUR 280.00
  without changing BT-131. KoSIT reports PEPPOL-EN16931-R120 but keeps the
  document ACCEPTABLE under the XRechnung scenario's non-blocking severity.
  The Rust validator deliberately does not convert this finding into a fatal
  XRechnung error; strict R120 enforcement is reserved for Peppol BIS Billing.


### Stage 5.6.5 — preceding invoice references (BG-3)

BG-3 is optional (0..n): a commercial CreditNote with BT-3 code 381 does not
have to reference a preceding invoice under XRechnung 3.0.2. A corrected
invoice uses the Invoice syntax with InvoiceTypeCode 384; the XRechnung
implementation guidance recommends referencing the original invoice or credit
note. The corresponding BR-DE-26 is warning-level, not fatal. The detailed API
reports it as a non-blocking warning; the legacy `validate()` API omits
warnings and returns blocking findings only. Code 384 is not a valid
CreditNoteTypeCode.

When a BillingReference group is supplied, it must contain exactly one
InvoiceDocumentReference and that reference must contain exactly one
non-empty BT-25 identifier. A preceding issue date (BT-26) is optional and
must not be repeated. The validator does not infer a requirement for BG-3
from negative amounts or from CreditNote code 381.

- `derived-credit-note-03-with-preceding-reference.xml`: derived positive CreditNote with one preceding invoice reference.
- `negative/negative-09-credit-note-reference-missing-id.xml`: derived negative mutation with an empty BT-25 identifier.

The positive/negative documents are controlled project-derived fixtures, not
upstream KoSIT test-suite samples. KoSIT accepts the positive reference fixture.
The negative fixture is rejected by the UBL schema because its BT-25 identifier
is empty; the Rust unit test separately checks that an empty BT-25 produces the
validator's BG-3 error.


### Stage 5.6.6 — final CreditNote/profile audit

The final audit added two profile-sensitive checks:

- Peppol BIS Billing 3.0 CreditNote type codes are restricted by
  PEPPOL-EN16931-P0101 to `381`, `396`, `81`, `83`, and `532`.
  The broader EN 16931 CreditNote code list remains accepted for the
  XRechnung Standard profile.
- Buyer reference requirements are profile-specific: XRechnung requires
  BT-10 under BR-DE-15; Peppol R003 accepts either BT-10 (BuyerReference) or
  BT-13 (OrderReference/ID). Generic EN 16931 does not inherit either
  profile-specific requirement.

Regression tests cover the Peppol type-code subset, all five accepted Peppol
codes, and purchase-order-reference-only CreditNotes. The KoSIT differential
workflow continues to cover XRechnung Standard CreditNotes and all earlier
Invoice fixtures.

Official references:
- Peppol P0101: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/PEPPOL-EN16931-P0101/
- Peppol R003: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/PEPPOL-EN16931-R003/
- XRechnung BR-DE-15: https://xeinkauf.de/app/uploads/2024/07/XRechnung-v3.0.2.pdf

### Stage 5.7 — cross-document and decimal audit

The Invoice path now checks that exactly one InvoiceTypeCode (BT-3) is
present. For Peppol BIS Billing 3.0 profiles 01 and 02, it also enforces the
profile-specific code subset in PEPPOL-EN16931-P0100. The accepted list is
taken from the November 2026 Peppol release. The XRechnung and generic
EN 16931 paths are not incorrectly restricted by this Peppol-only subset.

The shared Peppol line-net calculation now accepts valid XML decimal lexical
forms without a leading zero, such as .5, for quantity and BaseQuantity.
A CreditNote regression test verifies the exact arithmetic with fractional
quantity and fractional BaseQuantity.

Official references:
- Peppol BIS Billing 3.0 November 2026 P0100:
  https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/rules/ubl-peppol/PEPPOL-EN16931-P0100/
- Peppol UBL InvoiceTypeCode syntax and cardinality:
  https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/syntax/ubl-invoice/cbc-InvoiceTypeCode/

This audit does not claim complete Peppol or EN 16931 conformance. The
complete ISO 4217 currency list, country-dependent P0112 checks, full
identifier/code-list validation, and warning-level rule reporting remain
outside the current implementation scope.
