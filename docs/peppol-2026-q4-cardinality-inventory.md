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


## Stage 2 implementation crosswalk

Snapshot audited: `src/lib.rs` at commit `080beb1930463a622208e27bda8138537d973026`.

The normative table above remains the source of truth for each assertion's XPath, `count(...)=1` condition, document type, and severity. This crosswalk maps those assertions to the validator and the regression-test families that exercise them.

| Assertions | Validator implementation | Regression tests |
|---|---|---|
| R141–R160 and R210–R229 (AccountingCustomerParty, AccountingSupplierParty, PartyLegalEntity, RegistrationName, PartyTaxScheme, PostalAddress, Country, EndpointID) | `validate_document`; `validate_party_legal_entity_cardinality`; `validate_peppol_vat_identifiers`; `validate_party_postal_address_cardinality`; `validate_peppol_endpoint_addresses` | `accounting_party_wrappers_require_exactly_one_direct_party`; `peppol_nested_party_cardinality_checks_every_party_context`; `peppol_party_legal_entity_cardinality_rejects_missing_group_for_all_party_contexts`; `peppol_party_tax_scheme_group_cardinality_respects_seller_and_buyer_limits`; `peppol_invoice_requires_company_id_and_tax_scheme_id_in_supplied_party_tax_schemes`; `peppol_credit_note_party_tax_scheme_company_id_is_required_when_group_is_present`; `peppol_party_tax_scheme_cardinality_does_not_apply_to_non_peppol_documents`; `peppol_accounting_party_postal_cardinality_covers_all_invoice_and_credit_note_rules`; `peppol_accounting_party_postal_cardinality_does_not_apply_to_non_peppol_documents`; `peppol_accounting_party_cardinality_does_not_apply_to_non_peppol_documents`; `peppol_endpoint_id_cardinality_is_exactly_one_for_invoice_and_credit_note`; `peppol_endpoint_id_cardinality_rejects_missing_ids_for_invoice_and_credit_note` |
| R161, R230 (ExternalReference/URI) | `validate_peppol_reference_and_period_rules` | `peppol_external_reference_uri_cardinality_is_exactly_one`; `peppol_external_reference_uri_cardinality_does_not_apply_to_non_peppol_documents` |
| R162, R164, R165, R231, R233, R234 (AllowanceCharge/TaxCategory/TaxScheme) | `validate_peppol_allowance_tax_cardinality` | `peppol_allowance_charge_tax_cardinality_is_exact_for_invoice_and_credit_note`; `peppol_allowance_tax_category_and_scheme_cardinality_covers_both_documents`; `peppol_allowance_tax_cardinality_does_not_apply_to_non_peppol_documents` |
| R166, R235 (BillingReference/InvoiceDocumentReference) | `validate_billing_references` | `rejects_billing_reference_without_invoice_document_reference`; `rejects_multiple_invoice_document_references_in_one_billing_reference`; `peppol_billing_reference_cardinality_uses_document_specific_rules`; `peppol_billing_reference_cardinality_does_not_apply_to_non_peppol_documents` |
| R167, R240 (line DocumentReference/DocumentTypeCode) | `validate_peppol_reference_and_period_rules` | `peppol_line_document_reference_requires_exactly_one_document_type_code`; `peppol_line_document_reference_cardinality_does_not_apply_to_non_peppol_documents` |
| R168–R179 and R241–R250 (CreditNoteLine/InvoiceLine nested item, category, price, quantity and amount groups) | `validate_peppol_line_cardinality` | `peppol_invoice_line_item_cardinality_covers_nested_groups`; `peppol_credit_note_line_item_cardinality_covers_required_groups`; `peppol_line_document_reference_requires_exactly_one_document_type_code`; `peppol_line_item_cardinality_does_not_apply_to_non_peppol_documents` |
| R181–R183 and R237–R239 (Delivery address and DeliveryParty) | `validate_tax_and_delivery_structure`; `validate_peppol_delivery_address_cardinality` | `delivery_cardinality_differs_between_ubl_and_peppol_profiles`; `peppol_delivery_address_enforces_country_and_child_cardinality`; `peppol_delivery_party_requires_exactly_one_party_name`; `peppol_delivery_positive_invoice_and_namespace_contexts_are_verified`; `peppol_delivery_rule_ids_do_not_leak_into_non_peppol_profiles` |
| R184–R186 and R252–R254 (LegalMonetaryTotal amounts) | `validate_peppol_legal_monetary_total_cardinality`; Peppol profile gate in `validate_document`; `validate_duplicate_monetary_elements` | `peppol_legal_monetary_total_cardinality_uses_document_specific_rules`; `peppol_legal_monetary_total_cardinality_does_not_apply_to_non_peppol_documents`; `duplicate_monetary_total_amount_is_reported`; `complete_monetary_totals_reconcile_with_allowance_charge_prepaid_and_rounding` |
| R187–R192 and R255–R260 (PayeeParty and payment account groups) | `validate_peppol_payee_payment_cardinality` | `peppol_invoice_enforces_payee_and_payment_group_cardinality`; `peppol_credit_note_enforces_payee_and_payment_group_cardinality`; `peppol_payee_and_payment_group_cardinality_accepts_exactly_one_child`; `peppol_payee_and_payment_group_cardinality_rejects_duplicate_children`; `peppol_payee_payment_cardinality_does_not_apply_to_non_peppol_documents` |
| R193–R200 and R261–R268 (TaxRepresentativeParty and PostalAddress) | `validate_peppol_vat_identifiers`; `validate_party_postal_address_cardinality` | `peppol_tax_representative_requires_vat_identifier_and_complete_address`; `peppol_invoice_tax_representative_checks_all_invoice_rule_contexts`; `peppol_credit_note_tax_representative_checks_all_credit_note_rule_contexts`; `peppol_tax_representative_rules_do_not_leak_into_non_peppol_profiles` |
| R202–R204 and R270–R272 (TaxSubtotal/TaxCategory/TaxScheme/TaxableAmount) | `validate_peppol_tax_subtotal_cardinality`; `validate_tax_and_delivery_structure`; `validate_tax_category` | `tax_subtotal_rejects_missing_and_duplicate_tax_category_structure`; `tax_category_rejects_duplicate_scheme_and_singleton_identifiers`; `peppol_tax_subtotal_cardinality_covers_invoice_and_credit_note_contexts`; `peppol_tax_subtotal_cardinality_does_not_apply_to_non_peppol_documents`; `peppol_tax_subtotal_cardinality_checks_each_root_subtotal_independently` |
| R205–R208 and R273–R276 (CreditNote/Invoice header fields) | `validate_credit_note_type_code`; `validate_invoice_type_code`; `profile_identifier_counts`; `validate_document` | `requires_credit_note_type_code`; `rejects_duplicate_credit_note_type_code`; `duplicate_invoice_type_code_is_rejected`; `duplicate_customization_id_is_reported_and_not_profile_detected`; `duplicate_profile_id_is_reported`; `duplicate_document_currency_code_is_reported`; `peppol_header_cardinality_rules_do_not_leak_into_non_peppol_profiles` |

### Audit status and remaining verification

- All 120 active assertions have an identified implementation path in the code, grouped into the 12 crosswalk families above.
- The AccountingParty family now has explicit direct-Party cardinality coverage, all four Invoice/CreditNote Seller/Buyer PostalAddress/Country/IdentificationCode mappings, and non-Peppol isolation tests for Party, PartyLegalEntity, RegistrationName, PartyTaxScheme, PostalAddress, and EndpointID.
- AllowanceCharge/TaxCategory/TaxScheme (R162/R164/R165 and R231/R233/R234) now has positive/negative coverage for both document roots and a non-Peppol profile-isolation regression test.
- BillingReference/InvoiceDocumentReference (R166/R235) has positive/negative coverage for Invoice and CreditNote and a non-Peppol profile-isolation regression test.
- Line DocumentReference/DocumentTypeCode (R167/R240) has positive/negative coverage for Invoice and CreditNote and a non-Peppol profile-isolation regression test.
- InvoiceLine/CreditNoteLine nested cardinality rules (R168–R179 and R241–R250) now have a non-Peppol profile-isolation regression test covering the non-XSD-duplicate rules for both document roots.
- ExternalReference/URI (R161/R230) has positive/negative cardinality coverage for Peppol documents and a separate non-Peppol profile-isolation regression test for Invoice and CreditNote.

- Delivery (R181–R183/R237–R239) now has a positive Invoice case, explicit wrong-CAC/CBC-namespace cases, and separate non-Peppol isolation coverage for Invoice and CreditNote. Existing negative and positive CreditNote coverage remains in place.
- Payee/PaymentMeans (R187–R192/R255–R260) now has a dedicated non-Peppol isolation regression test for both Invoice and CreditNote; positive, missing, and duplicate Peppol cases remain covered by the existing test family.
- TaxRepresentativeParty (R193–R200/R261–R268) now has a non-Peppol isolation regression test for Invoice and CreditNote; existing Peppol tests cover valid and malformed CreditNote contexts and Invoice VAT/address requirements.
- Header fields (R205–R208/R273–R276) now have a full non-Peppol isolation matrix for missing and duplicate values on both Invoice and CreditNote; Peppol tests already exercise both cases for all eight assertions.
- The crosswalk maps assertions to regression-test families; it does **not** claim that every assertion already has its own isolated test.
- Final source-to-spec comparison: all 120 active cardinality assertion IDs from the immutable official Schematron source are present in this inventory, in production code, and in regression-test functions. The inventory's 120 rows have zero XPath, context, document-type, or severity mismatches against the official source.
- The 12 implementation families have been manually reviewed for direct-child XPath scope, CAC/CBC namespace handling, Invoice/CreditNote rule mapping, required versus optional parent contexts, and profile isolation.
- Additional regression coverage added during final review: the TaxSubtotal non-Peppol isolation test now exercises missing and duplicate TaxableAmount, TaxCategory/ID, and TaxScheme/ID for both document types; the Invoice TaxRepresentativeParty test now checks all seven active Invoice assertions (R261–R268, excluding XSD-duplicate R266).
- The latest source snapshot is commit `080beb1930463a622208e27bda8138537d973026`. Final closure remains conditional on all GitHub Actions checks for this exact source commit completing successfully.
- The crosswalk maps assertions to regression-test families; it does not claim that every assertion has its own isolated test.
- UBL XSD constraints, EN 16931 business rules, Peppol BIS assertions, and XRechnung CIUS constraints must remain separate. In particular, UBL permits repeated root-level `cac:Delivery` groups, while the November 2026 Peppol UBL syntax restricts them to at most one.
