# PEPPOL BIS Billing 2026-Q4 — mandatory cardinality inventory

## Scope and authoritative baseline

This inventory is extracted from the official OpenPeppol UBL Schematron for Peppol BIS Billing 3.1.0 (November 2026 / 2026-Q4):

- Repository: https://github.com/OpenPeppol/peppol-bis-invoice-3
- Immutable source commit: `35f81dfd97a01043af84e4c546686fd6ff824877`
- File: `rules/sch/PEPPOL-EN16931-UBL.sch`
- Official release notes: https://docs.peppol.eu/poacc/billing/3.0/2026-Q4/release-notes/

The release notes state that fatal inferred mandatory-cardinality assertions PEPPOL-EN16931-R140 through R276 were added for UBL. Seventeen IDs are deliberately not shipped because they merely repeat mandatory 1..1 constraints already enforced by the UBL 2.1 XSD:
`R140`, `R147`, `R157`, `R163`, `R171`, `R180`, `R198`, `R201`, `R209`, `R216`, `R226`, `R232`, `R236`, `R243`, `R251`, `R266`, `R269`.

**Extracted result:** 120 active assertions. Each assertion below has a `count(...)=1` test and fatal severity. The context determines whether it applies to Invoice or CreditNote. This is the normative inventory for the next implementation audit; it is not a claim that the project already implements them.

## Active assertion inventory

| Rule | Official Schematron context | Official test | Document | Severity |
|---|---|---|---|---|
| R141 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty | `count(cac:Party) = 1` | CreditNote | Fatal |
| R142 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party | `count(cac:PartyLegalEntity) = 1` | CreditNote | Fatal |
| R143 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party/cac:PartyLegalEntity | `count(cbc:RegistrationName) = 1` | CreditNote | Fatal |
| R144 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party/cac:PartyTaxScheme/cac:TaxScheme | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R145 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party/cac:PartyTaxScheme | `count(cbc:CompanyID) = 1` | CreditNote | Fatal |
| R146 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party | `count(cac:PostalAddress) = 1` | CreditNote | Fatal |
| R148 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party/cac:PostalAddress | `count(cac:Country) = 1` | CreditNote | Fatal |
| R149 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party/cac:PostalAddress/cac:Country | `count(cbc:IdentificationCode) = 1` | CreditNote | Fatal |
| R150 | ubl-creditnote:CreditNote/cac:AccountingCustomerParty/cac:Party | `count(cbc:EndpointID) = 1` | CreditNote | Fatal |
| R151 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty | `count(cac:Party) = 1` | CreditNote | Fatal |
| R152 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party | `count(cac:PartyLegalEntity) = 1` | CreditNote | Fatal |
| R153 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party/cac:PartyLegalEntity | `count(cbc:RegistrationName) = 1` | CreditNote | Fatal |
| R154 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party/cac:PartyTaxScheme/cac:TaxScheme | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R155 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party/cac:PartyTaxScheme | `count(cbc:CompanyID) = 1` | CreditNote | Fatal |
| R156 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party | `count(cac:PostalAddress) = 1` | CreditNote | Fatal |
| R158 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party/cac:PostalAddress | `count(cac:Country) = 1` | CreditNote | Fatal |
| R159 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party/cac:PostalAddress/cac:Country | `count(cbc:IdentificationCode) = 1` | CreditNote | Fatal |
| R160 | ubl-creditnote:CreditNote/cac:AccountingSupplierParty/cac:Party | `count(cbc:EndpointID) = 1` | CreditNote | Fatal |
| R161 | ubl-creditnote:CreditNote/cac:AdditionalDocumentReference/cac:Attachment/cac:ExternalReference | `count(cbc:URI) = 1` | CreditNote | Fatal |
| R162 | ubl-creditnote:CreditNote/cac:AllowanceCharge | `count(cac:TaxCategory) = 1` | CreditNote | Fatal |
| R164 | ubl-creditnote:CreditNote/cac:AllowanceCharge/cac:TaxCategory/cac:TaxScheme | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R165 | ubl-creditnote:CreditNote/cac:AllowanceCharge/cac:TaxCategory | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R166 | ubl-creditnote:CreditNote/cac:BillingReference | `count(cac:InvoiceDocumentReference) = 1` | CreditNote | Fatal |
| R167 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:DocumentReference | `count(cbc:DocumentTypeCode) = 1` | CreditNote | Fatal |
| R168 | ubl-creditnote:CreditNote/cac:CreditNoteLine | `count(cac:Item) = 1` | CreditNote | Fatal |
| R169 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:Item/cac:AdditionalItemProperty | `count(cbc:Value) = 1` | CreditNote | Fatal |
| R170 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:Item | `count(cac:ClassifiedTaxCategory) = 1` | CreditNote | Fatal |
| R172 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:Item/cac:ClassifiedTaxCategory/cac:TaxScheme | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R173 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:Item/cac:ClassifiedTaxCategory | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R174 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:Item/cac:CommodityClassification | `count(cbc:ItemClassificationCode) = 1` | CreditNote | Fatal |
| R175 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:Item/cac:OriginCountry | `count(cbc:IdentificationCode) = 1` | CreditNote | Fatal |
| R176 | ubl-creditnote:CreditNote/cac:CreditNoteLine/cac:Item | `count(cbc:Name) = 1` | CreditNote | Fatal |
| R177 | ubl-creditnote:CreditNote/cac:CreditNoteLine | `count(cac:Price) = 1` | CreditNote | Fatal |
| R178 | ubl-creditnote:CreditNote/cac:CreditNoteLine | `count(cbc:CreditedQuantity) = 1` | CreditNote | Fatal |
| R179 | ubl-creditnote:CreditNote/cac:CreditNoteLine | `count(cbc:LineExtensionAmount) = 1` | CreditNote | Fatal |
| R181 | ubl-creditnote:CreditNote/cac:Delivery/cac:DeliveryLocation/cac:Address | `count(cac:Country) = 1` | CreditNote | Fatal |
| R182 | ubl-creditnote:CreditNote/cac:Delivery/cac:DeliveryLocation/cac:Address/cac:Country | `count(cbc:IdentificationCode) = 1` | CreditNote | Fatal |
| R183 | ubl-creditnote:CreditNote/cac:Delivery/cac:DeliveryParty | `count(cac:PartyName) = 1` | CreditNote | Fatal |
| R184 | ubl-creditnote:CreditNote/cac:LegalMonetaryTotal | `count(cbc:LineExtensionAmount) = 1` | CreditNote | Fatal |
| R185 | ubl-creditnote:CreditNote/cac:LegalMonetaryTotal | `count(cbc:TaxExclusiveAmount) = 1` | CreditNote | Fatal |
| R186 | ubl-creditnote:CreditNote/cac:LegalMonetaryTotal | `count(cbc:TaxInclusiveAmount) = 1` | CreditNote | Fatal |
| R187 | ubl-creditnote:CreditNote/cac:PayeeParty/cac:PartyLegalEntity | `count(cbc:CompanyID) = 1` | CreditNote | Fatal |
| R188 | ubl-creditnote:CreditNote/cac:PayeeParty | `count(cac:PartyName) = 1` | CreditNote | Fatal |
| R189 | ubl-creditnote:CreditNote/cac:PaymentMeans/cac:PayeeFinancialAccount/cac:FinancialInstitutionBranch | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R190 | ubl-creditnote:CreditNote/cac:PaymentMeans/cac:PayeeFinancialAccount | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R191 | ubl-creditnote:CreditNote/cac:PaymentMeans/cac:PaymentMandate/cac:PayerFinancialAccount | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R192 | ubl-creditnote:CreditNote/cac:PaymentTerms | `count(cbc:Note) = 1` | CreditNote | Fatal |
| R193 | ubl-creditnote:CreditNote/cac:TaxRepresentativeParty | `count(cac:PartyName) = 1` | CreditNote | Fatal |
| R194 | ubl-creditnote:CreditNote/cac:TaxRepresentativeParty | `count(cac:PartyTaxScheme) = 1` | CreditNote | Fatal |
| R195 | ubl-creditnote:CreditNote/cac:TaxRepresentativeParty/cac:PartyTaxScheme/cac:TaxScheme | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R196 | ubl-creditnote:CreditNote/cac:TaxRepresentativeParty/cac:PartyTaxScheme | `count(cbc:CompanyID) = 1` | CreditNote | Fatal |
| R197 | ubl-creditnote:CreditNote/cac:TaxRepresentativeParty | `count(cac:PostalAddress) = 1` | CreditNote | Fatal |
| R199 | ubl-creditnote:CreditNote/cac:TaxRepresentativeParty/cac:PostalAddress | `count(cac:Country) = 1` | CreditNote | Fatal |
| R200 | ubl-creditnote:CreditNote/cac:TaxRepresentativeParty/cac:PostalAddress/cac:Country | `count(cbc:IdentificationCode) = 1` | CreditNote | Fatal |
| R202 | ubl-creditnote:CreditNote/cac:TaxTotal/cac:TaxSubtotal/cac:TaxCategory/cac:TaxScheme | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R203 | ubl-creditnote:CreditNote/cac:TaxTotal/cac:TaxSubtotal/cac:TaxCategory | `count(cbc:ID) = 1` | CreditNote | Fatal |
| R204 | ubl-creditnote:CreditNote/cac:TaxTotal/cac:TaxSubtotal | `count(cbc:TaxableAmount) = 1` | CreditNote | Fatal |
| R205 | ubl-creditnote:CreditNote | `count(cbc:CreditNoteTypeCode) = 1` | CreditNote | Fatal |
| R206 | ubl-creditnote:CreditNote | `count(cbc:CustomizationID) = 1` | CreditNote | Fatal |
| R207 | ubl-creditnote:CreditNote | `count(cbc:DocumentCurrencyCode) = 1` | CreditNote | Fatal |
| R208 | ubl-creditnote:CreditNote | `count(cbc:ProfileID) = 1` | CreditNote | Fatal |
| R210 | ubl-invoice:Invoice/cac:AccountingCustomerParty | `count(cac:Party) = 1` | Invoice | Fatal |
| R211 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party | `count(cac:PartyLegalEntity) = 1` | Invoice | Fatal |
| R212 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party/cac:PartyLegalEntity | `count(cbc:RegistrationName) = 1` | Invoice | Fatal |
| R213 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party/cac:PartyTaxScheme/cac:TaxScheme | `count(cbc:ID) = 1` | Invoice | Fatal |
| R214 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party/cac:PartyTaxScheme | `count(cbc:CompanyID) = 1` | Invoice | Fatal |
| R215 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party | `count(cac:PostalAddress) = 1` | Invoice | Fatal |
| R217 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party/cac:PostalAddress | `count(cac:Country) = 1` | Invoice | Fatal |
| R218 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party/cac:PostalAddress/cac:Country | `count(cbc:IdentificationCode) = 1` | Invoice | Fatal |
| R219 | ubl-invoice:Invoice/cac:AccountingCustomerParty/cac:Party | `count(cbc:EndpointID) = 1` | Invoice | Fatal |
| R220 | ubl-invoice:Invoice/cac:AccountingSupplierParty | `count(cac:Party) = 1` | Invoice | Fatal |
| R221 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party | `count(cac:PartyLegalEntity) = 1` | Invoice | Fatal |
| R222 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party/cac:PartyLegalEntity | `count(cbc:RegistrationName) = 1` | Invoice | Fatal |
| R223 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party/cac:PartyTaxScheme/cac:TaxScheme | `count(cbc:ID) = 1` | Invoice | Fatal |
| R224 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party/cac:PartyTaxScheme | `count(cbc:CompanyID) = 1` | Invoice | Fatal |
| R225 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party | `count(cac:PostalAddress) = 1` | Invoice | Fatal |
| R227 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party/cac:PostalAddress | `count(cac:Country) = 1` | Invoice | Fatal |
| R228 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party/cac:PostalAddress/cac:Country | `count(cbc:IdentificationCode) = 1` | Invoice | Fatal |
| R229 | ubl-invoice:Invoice/cac:AccountingSupplierParty/cac:Party | `count(cbc:EndpointID) = 1` | Invoice | Fatal |
| R230 | ubl-invoice:Invoice/cac:AdditionalDocumentReference/cac:Attachment/cac:ExternalReference | `count(cbc:URI) = 1` | Invoice | Fatal |
| R231 | ubl-invoice:Invoice/cac:AllowanceCharge | `count(cac:TaxCategory) = 1` | Invoice | Fatal |
| R233 | ubl-invoice:Invoice/cac:AllowanceCharge/cac:TaxCategory/cac:TaxScheme | `count(cbc:ID) = 1` | Invoice | Fatal |
| R234 | ubl-invoice:Invoice/cac:AllowanceCharge/cac:TaxCategory | `count(cbc:ID) = 1` | Invoice | Fatal |
| R235 | ubl-invoice:Invoice/cac:BillingReference | `count(cac:InvoiceDocumentReference) = 1` | Invoice | Fatal |
| R237 | ubl-invoice:Invoice/cac:Delivery/cac:DeliveryLocation/cac:Address | `count(cac:Country) = 1` | Invoice | Fatal |
| R238 | ubl-invoice:Invoice/cac:Delivery/cac:DeliveryLocation/cac:Address/cac:Country | `count(cbc:IdentificationCode) = 1` | Invoice | Fatal |
| R239 | ubl-invoice:Invoice/cac:Delivery/cac:DeliveryParty | `count(cac:PartyName) = 1` | Invoice | Fatal |
| R240 | ubl-invoice:Invoice/cac:InvoiceLine/cac:DocumentReference | `count(cbc:DocumentTypeCode) = 1` | Invoice | Fatal |
| R241 | ubl-invoice:Invoice/cac:InvoiceLine/cac:Item/cac:AdditionalItemProperty | `count(cbc:Value) = 1` | Invoice | Fatal |
| R242 | ubl-invoice:Invoice/cac:InvoiceLine/cac:Item | `count(cac:ClassifiedTaxCategory) = 1` | Invoice | Fatal |
| R244 | ubl-invoice:Invoice/cac:InvoiceLine/cac:Item/cac:ClassifiedTaxCategory/cac:TaxScheme | `count(cbc:ID) = 1` | Invoice | Fatal |
| R245 | ubl-invoice:Invoice/cac:InvoiceLine/cac:Item/cac:ClassifiedTaxCategory | `count(cbc:ID) = 1` | Invoice | Fatal |
| R246 | ubl-invoice:Invoice/cac:InvoiceLine/cac:Item/cac:CommodityClassification | `count(cbc:ItemClassificationCode) = 1` | Invoice | Fatal |
| R247 | ubl-invoice:Invoice/cac:InvoiceLine/cac:Item/cac:OriginCountry | `count(cbc:IdentificationCode) = 1` | Invoice | Fatal |
| R248 | ubl-invoice:Invoice/cac:InvoiceLine/cac:Item | `count(cbc:Name) = 1` | Invoice | Fatal |
| R249 | ubl-invoice:Invoice/cac:InvoiceLine | `count(cac:Price) = 1` | Invoice | Fatal |
| R250 | ubl-invoice:Invoice/cac:InvoiceLine | `count(cbc:InvoicedQuantity) = 1` | Invoice | Fatal |
| R252 | ubl-invoice:Invoice/cac:LegalMonetaryTotal | `count(cbc:LineExtensionAmount) = 1` | Invoice | Fatal |
| R253 | ubl-invoice:Invoice/cac:LegalMonetaryTotal | `count(cbc:TaxExclusiveAmount) = 1` | Invoice | Fatal |
| R254 | ubl-invoice:Invoice/cac:LegalMonetaryTotal | `count(cbc:TaxInclusiveAmount) = 1` | Invoice | Fatal |
| R255 | ubl-invoice:Invoice/cac:PayeeParty/cac:PartyLegalEntity | `count(cbc:CompanyID) = 1` | Invoice | Fatal |
| R256 | ubl-invoice:Invoice/cac:PayeeParty | `count(cac:PartyName) = 1` | Invoice | Fatal |
| R257 | ubl-invoice:Invoice/cac:PaymentMeans/cac:PayeeFinancialAccount/cac:FinancialInstitutionBranch | `count(cbc:ID) = 1` | Invoice | Fatal |
| R258 | ubl-invoice:Invoice/cac:PaymentMeans/cac:PayeeFinancialAccount | `count(cbc:ID) = 1` | Invoice | Fatal |
| R259 | ubl-invoice:Invoice/cac:PaymentMeans/cac:PaymentMandate/cac:PayerFinancialAccount | `count(cbc:ID) = 1` | Invoice | Fatal |
| R260 | ubl-invoice:Invoice/cac:PaymentTerms | `count(cbc:Note) = 1` | Invoice | Fatal |
| R261 | ubl-invoice:Invoice/cac:TaxRepresentativeParty | `count(cac:PartyName) = 1` | Invoice | Fatal |
| R262 | ubl-invoice:Invoice/cac:TaxRepresentativeParty | `count(cac:PartyTaxScheme) = 1` | Invoice | Fatal |
| R263 | ubl-invoice:Invoice/cac:TaxRepresentativeParty/cac:PartyTaxScheme/cac:TaxScheme | `count(cbc:ID) = 1` | Invoice | Fatal |
| R264 | ubl-invoice:Invoice/cac:TaxRepresentativeParty/cac:PartyTaxScheme | `count(cbc:CompanyID) = 1` | Invoice | Fatal |
| R265 | ubl-invoice:Invoice/cac:TaxRepresentativeParty | `count(cac:PostalAddress) = 1` | Invoice | Fatal |
| R267 | ubl-invoice:Invoice/cac:TaxRepresentativeParty/cac:PostalAddress | `count(cac:Country) = 1` | Invoice | Fatal |
| R268 | ubl-invoice:Invoice/cac:TaxRepresentativeParty/cac:PostalAddress/cac:Country | `count(cbc:IdentificationCode) = 1` | Invoice | Fatal |
| R270 | ubl-invoice:Invoice/cac:TaxTotal/cac:TaxSubtotal/cac:TaxCategory/cac:TaxScheme | `count(cbc:ID) = 1` | Invoice | Fatal |
| R271 | ubl-invoice:Invoice/cac:TaxTotal/cac:TaxSubtotal/cac:TaxCategory | `count(cbc:ID) = 1` | Invoice | Fatal |
| R272 | ubl-invoice:Invoice/cac:TaxTotal/cac:TaxSubtotal | `count(cbc:TaxableAmount) = 1` | Invoice | Fatal |
| R273 | ubl-invoice:Invoice | `count(cbc:CustomizationID) = 1` | Invoice | Fatal |
| R274 | ubl-invoice:Invoice | `count(cbc:DocumentCurrencyCode) = 1` | Invoice | Fatal |
| R275 | ubl-invoice:Invoice | `count(cbc:InvoiceTypeCode) = 1` | Invoice | Fatal |
| R276 | ubl-invoice:Invoice | `count(cbc:ProfileID) = 1` | Invoice | Fatal |

## Extraction notes

- The Schematron contains separate Invoice and CreditNote contexts. Do not infer cross-document applicability from a similarly named element.
- Tests are copied from the official assertion attributes; XML-escaped operators are retained as represented by the source.
- The rule number sequence is intentionally non-contiguous because the 17 XSD-duplicate rules above are excluded.
- This document records the official rule set only. Project coverage and regression-test status will be established separately in stages 2–3.

## Source verification

The source file was fetched from the immutable OpenPeppol commit above. The corresponding official release notes identify the November 2026 release as BIS Billing 3.1.0 and state that these newly inferred mandatory-cardinality rules are UBL-only.
