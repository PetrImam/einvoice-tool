# KoSIT XRechnung test fixtures

The XML files in this directory are copied from the official KoSIT
`itplr-kosit/xrechnung-testsuite` repository:

https://github.com/itplr-kosit/xrechnung-testsuite

Upstream revision: `1ce1dafffd035e5ce59a7ab0d3bf44ac14af16c9`
Upstream license: Apache License 2.0 (see
https://github.com/itplr-kosit/xrechnung-testsuite/blob/1ce1dafffd035e5ce59a7ab0d3bf44ac14af16c9/LICENSE).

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
these same four files with the pinned KoSIT Validator 1.6.3 and the official
XRechnung 3.0.2 configuration released on 2026-08-31.

Run 1 of the workflow completed with the CLI summary:
- Schema-valid: 4
- KoSIT acceptance recommendation: ACCEPTABLE 4, REJECTED 0

The XML reports distinguish acceptance from a clean Schematron result:
- `01.01a`: report `valid=true`; informational finding `BR-DE-TMP-32`.
- `04.01a`: report `valid=false`; warning `UBL-CR-646`.
- `04.02a`: report `valid=false`; warning `UBL-CR-646`.
- `05.01a`: report `valid=false`; error `BR-CO-16`, warning `UBL-CR-470`,
  and informational finding `BR-DE-TMP-32`.

Therefore, “ACCEPTABLE” in the CLI summary must not be interpreted as
“all Schematron rules passed”. In particular, the BR-CO-16 finding on the
official 05.01 third-party-payment example is recorded as an unresolved
differential finding; it needs separate analysis before making any
conformance claim. The generated XML/HTML reports are retained as a CI
artifact for 14 days.
