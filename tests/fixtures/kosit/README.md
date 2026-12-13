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
