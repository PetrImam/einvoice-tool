# UBL 2.1 Invoice/CreditNote reachable aggregate-type cardinality inventory

## Purpose and scope

This register defines the remaining Stage 2 structural-cardinality audit universe. It is intentionally limited to unique UBL Common Aggregate Components (CAC) complex types reachable by recursively following CAC element references from the UBL 2.1 `InvoiceType` and `CreditNoteType` root schemas.

It does **not** count CBC leaf/simple types, UBL extension types, unrelated UBL document roots, CII, EN 16931 business rules, Peppol Schematron assertions, or XRechnung CIUS constraints as CAC type entries. Those are separate validation scopes.

## Source and method

- Normative schema family: OASIS UBL 2.1.
- OASIS states that the UBL 2.1 XSD schemas are the normative representations for document types and library components: https://docs.oasis-open.org/ubl/UBL-2.1.html
- Schema modules used for graph extraction: `UBL-Invoice-2.1.xsd`, `UBL-CreditNote-2.1.xsd`, and `UBL-CommonAggregateComponents-2.1.xsd` from the UBL 2.1 release. The mirror used to read the schema text is the UblSharp copy of the OASIS 2.1 release; its schema headers identify OASIS UBL 2.1 OS, release date 04 November 2013.
- Method: start at InvoiceType and CreditNoteType, follow every direct `cac:...` element reference, resolve the global CAC element to its declared complex type, and recursively follow CAC references in each reachable complex type. Deduplicate by complex-type name.

## Baseline counts

- Unique reachable CAC complex types: **108**
- Marked reviewed after the completed payment-related type group, MonetaryTotalType audit, ExchangeRateType audit, and Item-related type sub-group at commit `11dd531ced3c731213d2c581a0f2f75f34996651`: **33**
- Reviewed detailed cardinality audit: **75**

“Reviewed” means the type was covered by the documented Stage 2 cardinality work. It does not imply full Peppol, EN 16931, XRechnung, semantic, code-list, or complete UBL validation. Context-specific constraints remain scoped to their applicable profiles.

## Type register

| UBL 2.1 CAC complex type | Stage 2 status |
|---|---|
| `AddressLineType` | Reviewed |
| `AddressType` | Reviewed |
| `AllowanceChargeType` | Reviewed |
| `BillingReferenceType` | Reviewed |
| `ContactType` | Reviewed |
| `CountryType` | Reviewed |
| `CreditNoteLineType` | Reviewed |
| `DeliveryType` | Reviewed |
| `ExternalReferenceType` | Reviewed |
| `InvoiceLineType` | Reviewed |
| `LocationCoordinateType` | Reviewed |
| `PartyLegalEntityType` | Reviewed |
| `PartyTaxSchemeType` | Reviewed |
| `PartyType` | Reviewed |
| `PaymentMeansType` | Reviewed |
| `PaymentTermsType` | Reviewed |
| `TaxCategoryType` | Reviewed |
| `TaxSchemeType` | Reviewed |
| `TaxSubtotalType` | Reviewed |
| `TaxTotalType` | Reviewed |
| `AirTransportType` | Reviewed |
| `AttachmentType` | Reviewed |
| `BillingReferenceLineType` | Reviewed |
| `BranchType` | Pending |
| `CardAccountType` | Reviewed |
| `CertificateType` | Pending |
| `ClauseType` | Pending |
| `CommodityClassificationType` | Pending |
| `CommunicationType` | Pending |
| `ConditionType` | Pending |
| `ConsignmentType` | Pending |
| `ContractType` | Pending |
| `CorporateRegistrationSchemeType` | Pending |
| `CreditAccountType` | Reviewed |
| `CustomerPartyType` | Pending |
| `CustomsDeclarationType` | Pending |
| `DeliveryTermsType` | Pending |
| `DeliveryUnitType` | Pending |
| `DependentPriceReferenceType` | Pending |
| `DespatchLineType` | Pending |
| `DespatchType` | Pending |
| `DimensionType` | Pending |
| `DocumentReferenceType` | Pending |
| `EmissionCalculationMethodType` | Pending |
| `EnvironmentalEmissionType` | Pending |
| `ExchangeRateType` | Reviewed |
| `FinancialAccountType` | Reviewed |
| `FinancialInstitutionType` | Reviewed |
| `GoodsItemContainerType` | Pending |
| `GoodsItemType` | Pending |
| `HazardousGoodsTransitType` | Pending |
| `HazardousItemType` | Pending |
| `ItemIdentificationType` | Pending |
| `ItemInstanceType` | Pending |
| `ItemLocationQuantityType` | Pending |
| `ItemPropertyGroupType` | Pending |
| `ItemPropertyRangeType` | Pending |
| `ItemPropertyType` | Pending |
| `ItemType` | Pending |
| `LanguageType` | Pending |
| `LineReferenceType` | Pending |
| `LocationType` | Pending |
| `LotIdentificationType` | Pending |
| `MaritimeTransportType` | Pending |
| `MonetaryTotalType` | Reviewed |
| `OrderLineReferenceType` | Pending |
| `OrderReferenceType` | Pending |
| `PackageType` | Pending |
| `PartyIdentificationType` | Pending |
| `PartyNameType` | Pending |
| `PaymentMandateType` | Reviewed |
| `PaymentType` | Reviewed |
| `PeriodType` | Pending |
| `PersonType` | Pending |
| `PhysicalAttributeType` | Pending |
| `PickupType` | Pending |
| `PowerOfAttorneyType` | Pending |
| `PriceExtensionType` | Pending |
| `PriceListType` | Pending |
| `PriceType` | Pending |
| `PricingReferenceType` | Pending |
| `ProjectReferenceType` | Pending |
| `RailTransportType` | Pending |
| `ReceiptLineType` | Pending |
| `ResponseType` | Pending |
| `ResultOfVerificationType` | Pending |
| `RoadTransportType` | Pending |
| `SecondaryHazardType` | Pending |
| `ServiceFrequencyType` | Pending |
| `ServiceProviderPartyType` | Pending |
| `ShareholderPartyType` | Pending |
| `ShipmentStageType` | Pending |
| `ShipmentType` | Pending |
| `SignatureType` | Pending |
| `StatusType` | Pending |
| `StowageType` | Pending |
| `SupplierPartyType` | Pending |
| `TemperatureType` | Pending |
| `TradeFinancingType` | Reviewed |
| `TradingTermsType` | Pending |
| `TransactionConditionsType` | Pending |
| `TransportEquipmentSealType` | Pending |
| `TransportEquipmentType` | Pending |
| `TransportEventType` | Pending |
| `TransportHandlingUnitType` | Pending |
| `TransportMeansType` | Pending |
| `TransportationServiceType` | Pending |
| `WorkPhaseReferenceType` | Pending |

## Completion rule

A pending type is closed only after:
1. Every direct child is mapped to the UBL 2.1 XSD `minOccurs`/`maxOccurs` cardinality.
2. The validator is checked for correct direct-parent and namespace scoping.
3. Repeatable children are confirmed not to be incorrectly rejected.
4. Missing/duplicate cases are tested where the XSD or applicable profile requires them.
5. The change passes the required GitHub Actions checks on the exact new commit: formatting, tests, Clippy, rustdoc, package/downstream checks, WASM, MSRV, KoSIT, and RustSec.

The register is a finite audit universe for CAC complex types reachable from Invoice/CreditNote; it is not a claim that every optional UBL branch must be implemented as a business rule.
