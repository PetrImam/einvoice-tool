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
- Reviewed after completion of groups 1–12: **108**
- Pending detailed cardinality audit: **0**

“Reviewed” means the type was covered by the documented Stage 2 cardinality work. It does not imply full Peppol, EN 16931, XRechnung, semantic, code-list, or complete UBL validation. Context-specific constraints remain scoped to their applicable profiles.

## Completed group 3 — goods and identification

The group contains 12 reachable CAC types. Four Item-related types were already reviewed in the preceding commit; this group completion adds the remaining eight:

- `CommodityClassificationType` — `AdditionalCommodityClassification`, `CommodityClassification`, `MainCommodityClassification`, `SupportedCommodityClassification`, `UnsupportedCommodityClassification`.
- `ItemIdentificationType` — `AdditionalItemIdentification`, `BuyersItemIdentification`, `CatalogueItemIdentification`, `ItemIdentification`, `ManufacturersItemIdentification`, `SellersItemIdentification`, `StandardItemIdentification`.
- `ItemInstanceType` — `ItemInstance`.
- `ItemType` — `Item` (the `SupplyItem` element is not reachable from Invoice/CreditNote).
- `CustomsDeclarationType` — `CustomsDeclaration`; required `cbc:ID`.
- `DeliveryUnitType` — `DeliveryUnit`, `MaximumDeliveryUnit`, `MinimumDeliveryUnit`; required `cbc:BatchQuantity`.
- `GoodsItemContainerType` — `GoodsItemContainer`; required `cbc:ID`.
- `GoodsItemType` — `ContainedGoodsItem`, `GoodsItem`, `ReferencedGoodsItem`.
- `HazardousGoodsTransitType` — `HazardousGoodsTransit`.
- `HazardousItemType` — `HazardousItem`.
- `LotIdentificationType` — `LotIdentification`.
- `PackageType` — `ActualPackage`, `ContainedPackage`, `ContainingPackage`, `Package`, `ReferencedPackage`.

The validator counts only direct CBC/CAC children in their exact UBL namespaces. Required fields are enforced only where the XSD declares `minOccurs=1`; optional singleton fields reject duplicates, while `0..n` children remain repeatable. Tests cover Invoice and CreditNote, every element alias above, missing required fields, duplicate singleton children, repeatable children, foreign namespaces, and nested same-name elements. This is a structural-cardinality audit, not full XSD sequence validation or semantic/business-rule validation.

## Completed group 4 — product characteristics

The group contains six reachable CAC types, all audited and covered by Invoice and CreditNote regression tests:

- `DimensionType` — `Dimension`, `FloorSpaceMeasurementDimension`, `MeasurementDimension`, `PalletSpaceMeasurementDimension`, `RangeDimension`, `TotalCapacityDimension`; required `cbc:AttributeID`.
- `ItemLocationQuantityType` — `ItemLocationQuantity`, `OfferedItemLocationQuantity`, `OriginalItemLocationQuantity`, `RequiredItemLocationQuantity`.
- `ItemPropertyGroupType` — `ItemPropertyGroup`; required `cbc:ID`.
- `ItemPropertyRangeType` — `ItemPropertyRange`.
- `ItemPropertyType` — `AdditionalItemProperty`, `ItemProperty`, `KeywordItemProperty`; required `cbc:Name`.
- `PhysicalAttributeType` — `PhysicalAttribute`; required `cbc:AttributeID`.

The validator checks direct children in the exact CBC/CAC namespaces, rejects duplicate singleton children, enforces XSD-required fields, and leaves repeatable children repeatable. Regression coverage includes all listed aliases, Invoice and CreditNote, foreign namespaces, and nested same-name elements.


## Completed group 5 — prices, periods, and document references

The group contains 13 reachable CAC complex types, audited with direct-child cardinality and required-field checks:

- `DependentPriceReferenceType` — `DependentPriceReference`; optional singleton `cbc:Percent`, `cac:LocationAddress`, and `cac:DependentLineReference`.
- `PriceExtensionType` — `ItemPriceExtension`; required `cbc:Amount`.
- `PriceListType` — `PriceList`, `PreviousPriceList`; optional singleton `cbc:ID`, `cbc:StatusCode`, and `cac:PreviousPriceList`.
- `PriceType` — `Price`, `AlternativeConditionPrice`; required `cbc:PriceAmount`; optional singleton price fields and references.
- `PricingReferenceType` — `PricingReference`; optional singleton `cac:OriginalItemLocationQuantity`.
- `DocumentReferenceType` — all reachable document-reference element aliases, including `AdditionalDocumentReference`, `InvoiceDocumentReference`, `ContractDocumentReference`, `CreditNoteDocumentReference`, `OrderReference/cac:DocumentReference`, and other UBL document-reference aliases; required `cbc:ID`, with optional singleton metadata and aggregate children.
- `BillingReferenceLineType` — `BillingReferenceLine`; required `cbc:ID` and optional singleton `cbc:Amount`.
- `LineReferenceType` — `DependentLineReference`, `DespatchLineReference`, `ReceiptLineReference`; required `cbc:LineID`.
- `OrderLineReferenceType` — `OrderLineReference`; required `cbc:LineID`, optional singleton identifiers/status and `cac:OrderReference`.
- `OrderReferenceType` — `OrderReference`; required `cbc:ID`, optional singleton order metadata and `cac:DocumentReference`.
- `ProjectReferenceType` — `ProjectReference`; required `cbc:ID`.
- `WorkPhaseReferenceType` — `WorkPhaseReference`; optional singleton work-phase fields.
- `PeriodType` — reachable period aliases including `Period`, `InvoicePeriod`, delivery/despatch/transit, settlement, validity, and other period elements; date/time/duration children are optional singletons.

The validator counts only direct CBC/CAC children in their exact UBL namespaces. Required fields are enforced where the UBL 2.1 XSD declares `minOccurs=1`; optional singleton fields reject duplicates, while repeatable children remain repeatable. Regression coverage exercises Invoice and CreditNote, the reachable aliases, missing required fields, duplicate singleton children, repeatable children, foreign namespaces, and nested same-name elements. This remains a structural-cardinality audit, not complete XSD sequence or semantic validation.

## Completed group 6 — party identity, people, and locations

The group contains seven reachable CAC complex types. Their structural cardinality checks are applied to Invoice and CreditNote and inspect direct children in the exact CBC/CAC namespaces:

- `PartyIdentificationType` — `PartyIdentification`; required singleton `cbc:ID`.
- `PartyNameType` — `PartyName`; required singleton `cbc:Name`.
- `PersonType` — `Person`, `TechnicalCommitteePerson`; optional singleton person CBC fields and optional singleton `cac:Contact` and `cac:FinancialAccount`.
- `LocationType` — reachable location aliases including `AtLocation`, `DeliveryLocation`, `AlternativeDeliveryLocation`, `PhysicalLocation`, `FirstArrivalPortLocation`, `FromLocation`, `LastExitPortLocation`, `LoadingLocation`, `LoadingPortLocation`, `Location`, `OccurenceLocation`, `RealizedLocation`, `StatusLocation`, and `ToLocation`; optional singleton CBC fields, `cac:Address`, and `cac:SubsidiaryLocation`; repeatable `cac:ValidityPeriod` and `cac:LocationCoordinate` remain repeatable.
- `LanguageType` — `Language`, `DefaultLanguage`, `RequestedLanguage`; optional singleton `cbc:ID`, `cbc:Name`, and `cbc:LocaleCode`.
- `CorporateRegistrationSchemeType` — `CorporateRegistrationScheme`; optional singleton `cbc:ID`, `cbc:Name`, and `cbc:CorporateRegistrationTypeCode`; repeatable `cac:JurisdictionRegionAddress` remains repeatable.
- `BranchType` — `Branch`, `FinancialInstitutionBranch`; optional singleton `cbc:ID`, `cbc:Name`, `cac:FinancialInstitution`, and `cac:Address`.

Regression coverage includes missing required PartyIdentification/PartyName fields, duplicate optional singleton children, repeatable Location and CorporateRegistrationScheme children, foreign namespaces, nested same-name elements, and CreditNote cases. This is a structural-cardinality audit, not complete XSD sequence or semantic validation.

## Completed group 7 — transport modes

The group contains six reachable CAC complex types. Structural cardinality checks cover the Invoice and CreditNote contexts and inspect direct children in their exact CBC/CAC namespaces:

- `AirTransportType` — `AirTransport`; required `cbc:AircraftID`.
- `RoadTransportType` — `RoadTransport`; required `cbc:LicensePlateID`.
- `RailTransportType` — `RailTransport`; required `cbc:TrainID`, optional singleton `cbc:RailCarID`.
- `MaritimeTransportType` — `MaritimeTransport`; optional singleton vessel identifiers/names, radio call sign, tonnage measures, registry certificate reference, and registry port location.
- `StowageType` — `Stowage`; optional singleton `cbc:LocationID`; repeatable `cac:Location` and `cac:MeasurementDimension` remain repeatable.
- `TransportMeansType` — `TransportMeans` and reachable alias `ApplicableTransportMeans`; optional singleton journey, nationality, direction, type, trade service, stowage, transport-mode aggregates, and owner party fields. Repeatable nationality and measurement-dimension children remain repeatable.

Regression coverage checks required-field omissions, duplicate singleton children, repeatable children, foreign namespaces, and Invoice/CreditNote contexts. This is a structural-cardinality audit, not complete XSD sequence or semantic validation.

## Completed group 8 — transport and shipment logistics

The group contains seven reachable CAC complex types. Structural cardinality checks cover Invoice and CreditNote, count only direct children in the exact CBC/CAC namespaces, enforce the UBL 2.1 required fields, and reject duplicates of optional singleton fields:

- `ConsignmentType` — `Consignment`, `ChildConsignment`, and `ReferencedConsignment`; required `cbc:ID`. Optional singleton CBC identifiers, amounts, measures, indicators, quantities, and handling codes; optional singleton CAC party, country, contract, transportation-service, delivery/payment-terms, and port-location associations. Descriptions, instructions, remarks, statuses, child consignments, transit countries, customs declarations, transport events, allowances/charges, shipment stages, and transport handling units remain repeatable.
- `ShipmentType` — `Shipment`, `ConsolidatedShipment`, `ReferencedShipment`, and `ReportedShipment`; required `cbc:ID`. Optional singleton shipment codes, measures, quantities, amounts, delivery/address/location/country associations. Handling instructions, information, special/delivery instructions, consignments, goods items, shipment stages, transport handling units, and freight allowance charges remain repeatable.
- `ShipmentStageType` — `ShipmentStage`, `MainCarriageShipmentStage`, `PreCarriageShipmentStage`, and `OnCarriageShipmentStage`; no required children. CBC stage identifiers/codes/dates/times/indicators/quantities and the applicable CAC period, means, port, event, party, and person fields are optional singletons. Instructions, demurrage instructions, carrier parties, freight charges, detention events, requested/planned waypoint events, general transport events, and passenger/driver/crew-member people remain repeatable.
- `TransportEquipmentType` — `TransportEquipment`, `AttachedTransportEquipment`, `ContainedInTransportEquipment`, `ContainingTransportEquipment`, `ReferencedTransportEquipment`, `SupportedTransportEquipment`, and `UnsupportedTransportEquipment`; no required children. Optional singleton equipment identifiers/codes/indicators/measures, characteristics, temperatures, parties, locations, and applicable transport means are checked. Referenced consignment IDs, information, damage remarks, descriptions, special requirements, dimensions, seals, transport events, trading terms, hazardous-goods transit, handling units, charges, nested equipment, shipment references, packages, and goods items remain repeatable.
- `TransportEquipmentSealType` — `TransportEquipmentSeal`; required `cbc:ID`; optional singleton `cbc:SealIssuerTypeCode`, `cbc:Condition`, `cbc:SealStatusCode`, and `cbc:SealingPartyType`.
- `TransportHandlingUnitType` — `TransportHandlingUnit` and `PackagedTransportHandlingUnit`; no required children. Optional singleton identifiers/codes/indicators/quantities/trace ID, temperatures, floor-space dimension, and pallet-space dimension are checked. Handling instructions, damage remarks, shipping marks, despatch/receipt lines, transport equipment/means, hazardous-goods transit, dimensions, goods items, document references, statuses, customs declarations, referenced shipments, and packages remain repeatable.
- `TransportEventType` — all reachable event aliases, including `TransportEvent`, acceptance, actual, availability, delivery, detention, discharge, dropoff, estimated, examination, exportation, handling, loading, optional-takeover, pickup, planned, positioning, quarantine, receipt, requested, storage, takeover, updated-delivery/pickup, and warehousing events. Optional singleton identification/date/time/type/completion fields and reported shipment/location/signature associations are checked. Descriptions, current statuses, contacts, and periods remain repeatable.

Regression coverage checks required-field omissions, duplicate optional singletons, every reachable element alias, repeatable children, foreign namespaces, and both Invoice/CreditNote contexts. This is a structural-cardinality audit, not complete XSD sequence or semantic validation.
## Completed group 9 — contracts and commercial terms

The group contains six reachable CAC complex types. Structural cardinality checks cover Invoice and CreditNote and inspect direct children in the exact CBC/CAC namespaces:

- `ConditionType` — `Condition`; required `cbc:AttributeID`; optional singleton `cbc:Measure`, `cbc:MinimumMeasure`, and `cbc:MaximumMeasure`; repeatable `cbc:Description`.
- `ContractType` — `Contract`, `ForeignExchangeContract`, `ReferencedContract`, and `TransportContract`; optional singleton identifiers, issue/nomination date and time, contract type fields, version, validity/nomination periods, and contractual delivery. Notes, descriptions, and contract document references remain repeatable.
- `DeliveryTermsType` — `DeliveryTerms`; optional singleton identifier, loss-risk responsibility code, amount, delivery location, and allowance/charge. Special terms and loss-risk descriptions remain repeatable.
- `TradingTermsType` — `HaulageTradingTerms` and `TradingTerms`; optional singleton reference and applicable address. Information remains repeatable.
- `TransactionConditionsType` — `TransactionConditions`; optional singleton identifier and action code. Descriptions and document references remain repeatable.
- `TransportationServiceType` — `AdditionalTransportationService`, `MainTransportationService`, and `TransportationService`; required `cbc:TransportServiceCode`; optional singleton tariff class, priority, freight-rate class, details URI, nomination date/time, name, sequence number, total capacity dimension, responsible provider party, and estimated duration. Service descriptions, equipment, commodity classifications, shipment stages, transport events, environmental emissions, and scheduled service frequencies remain repeatable.

Regression coverage checks required-field omissions, duplicate optional singleton children, every reachable alias, repeatable children, foreign namespaces, nested same-name elements, and both Invoice/CreditNote contexts. This is a structural-cardinality audit, not complete XSD sequence or semantic validation.

## Completed group 10 — party wrappers, authority, and signature

The group contains six reachable CAC complex types. Structural cardinality checks cover Invoice and CreditNote, count only direct children in the exact CBC/CAC namespaces, enforce required UBL 2.1 children, and reject duplicates of optional singleton children:

- `CustomerPartyType` — `AccountingCustomerParty`, `BuyerCustomerParty`, `ContractorCustomerParty`, `CustomerParty`, `DeliveryCustomerParty`, `OriginatorCustomerParty`, and `RetailerCustomerParty`; optional singleton assigned-account IDs, Party, and role-specific contacts. `AdditionalAccountID` remains repeatable.
- `SupplierPartyType` — `AccountingSupplierParty`, `DespatchSupplierParty`, `SellerSupplierParty`, and `SupplierParty`; optional singleton assigned-account IDs, data-sending capability, Party, and role-specific contacts. `AdditionalAccountID` remains repeatable.
- `ServiceProviderPartyType` — required `cac:Party`; optional singleton ID, service type code, and seller contact. `ServiceType` remains repeatable.
- `ShareholderPartyType` — optional singleton participation percentage and Party. Repeated `ShareholderParty` groups remain permitted by the parent.
- `PowerOfAttorneyType` — required `cac:AgentParty`; optional singleton ID, issue date/time, and notary party. Descriptions, witness parties, and mandate document references remain repeatable.
- `SignatureType` — required `cbc:ID`; optional singleton validation date/time, validator ID, canonicalization/signature methods, signatory party, digital-signature attachment, and original-document reference. `cbc:Note` remains repeatable.

Regression coverage checks required-field omissions, duplicate optional singleton children, repeatable children, foreign namespaces, and both Invoice/CreditNote contexts. This is a structural-cardinality audit, not complete XSD sequence or semantic validation.

## Completed group 11 — despatch, receipt, status, and temperature

The group contains six reachable CAC complex types. Structural cardinality checks cover Invoice and CreditNote, count only direct children in the exact CBC/CAC namespaces, enforce required UBL 2.1 children, and reject duplicates of optional singleton children:

- `DespatchLineType` — `DespatchLine` and `HandlingUnitDespatchLine`; required ID, Item, and at least one OrderLineReference; UUID, line status, and quantity fields are optional singletons. Notes, reasons, document references, and shipment associations remain repeatable.
- `DespatchType` — optional singleton identifiers, requested/estimated/actual/guaranteed dates and times, release ID, address/location, parties, contact, and periods. Instructions and NotifyParty remain repeatable.
- `PickupType` — optional singleton ID, pickup dates/times, location, and party.
- `ReceiptLineType` — `ReceiptLine` and `ReceivedHandlingUnitReceiptLine`; required ID; optional singleton UUID, received/rejected/shortage/oversupply quantities, reason/action codes, discrepancy/timing fields, and order-line reference. Notes, reasons, despatch-line references, items, and shipments remain repeatable.
- `StatusType` — `CurrentStatus` and `Status`; optional singleton condition/status codes, reference date/time, sequence ID, indicators, and percentages. Descriptions, reasons, text, and conditions remain repeatable.
- `TemperatureType` — `AdditionalTemperature`, `EmergencyTemperature`, `FlashpointTemperature`, `MaximumTemperature`, `MinimumTemperature`, and `Temperature`; required AttributeID and Measure. Descriptions remain repeatable.

Regression coverage checks required-field omissions, duplicate optional singleton children, aliases, repeatable children, foreign namespaces, and both Invoice/CreditNote contexts. This is a structural-cardinality audit, not complete XSD sequence or semantic validation.

## Completed group 12 — emissions, responses, hazards, and service frequency

The final group contains the six remaining reachable CAC complex types. Structural cardinality checks cover Invoice and CreditNote, count only direct children in the exact CBC/CAC namespaces, enforce the UBL 2.1 required children, and reject duplicates of optional singleton children:

- `EmissionCalculationMethodType` — `EmissionCalculationMethod`; optional singleton `cbc:CalculationMethodCode`, `cbc:FullnessIndicationCode`, `cac:MeasurementFromLocation`, and `cac:MeasurementToLocation`.
- `EnvironmentalEmissionType` — `EnvironmentalEmission`; required exactly-one `cbc:EnvironmentalEmissionTypeCode` and `cbc:ValueMeasure`. `cbc:Description` and `cac:EmissionCalculationMethod` remain repeatable.
- `ResponseType` — `Response` and `DiscrepancyResponse`; optional singleton reference ID, response code, effective date, and effective time. Description and Status remain repeatable.
- `ResultOfVerificationType` — `ResultOfVerification`; optional singleton validator/result/date/time/process/tool/version fields and `cac:SignatoryParty`.
- `SecondaryHazardType` — `SecondaryHazard`; optional singleton ID, placard notation/endorsement, and emergency-procedures code. `cbc:Extension` remains repeatable.
- `ServiceFrequencyType` — `ServiceFrequency`; required exactly-one `cbc:WeekDayCode`.

Regression coverage checks required-field omissions, duplicate optional singletons, both response aliases, repeatable children, foreign namespaces, nested same-name elements, and both Invoice/CreditNote contexts. This is a structural-cardinality audit, not complete XSD sequence or semantic validation.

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
| `BranchType` | Reviewed |
| `CardAccountType` | Reviewed |
| `CertificateType` | Reviewed |
| `ClauseType` | Reviewed |
| `CommodityClassificationType` | Reviewed |
| `CommunicationType` | Reviewed |
| `ConditionType` | Reviewed |
| `ConsignmentType` | Reviewed |
| `ContractType` | Reviewed |
| `CorporateRegistrationSchemeType` | Reviewed |
| `CreditAccountType` | Reviewed |
| `CustomerPartyType` | Reviewed |
| `CustomsDeclarationType` | Reviewed |
| `DeliveryTermsType` | Reviewed |
| `DeliveryUnitType` | Reviewed |
| `DependentPriceReferenceType` | Reviewed |
| `DespatchLineType` | Reviewed |
| `DespatchType` | Reviewed |
| `DimensionType` | Reviewed |
| `DocumentReferenceType` | Reviewed |
| `EmissionCalculationMethodType` | Reviewed |
| `EnvironmentalEmissionType` | Reviewed |
| `ExchangeRateType` | Reviewed |
| `FinancialAccountType` | Reviewed |
| `FinancialInstitutionType` | Reviewed |
| `GoodsItemContainerType` | Reviewed |
| `GoodsItemType` | Reviewed |
| `HazardousGoodsTransitType` | Reviewed |
| `HazardousItemType` | Reviewed |
| `ItemIdentificationType` | Reviewed |
| `ItemInstanceType` | Reviewed |
| `ItemLocationQuantityType` | Reviewed |
| `ItemPropertyGroupType` | Reviewed |
| `ItemPropertyRangeType` | Reviewed |
| `ItemPropertyType` | Reviewed |
| `ItemType` | Reviewed |
| `LanguageType` | Reviewed |
| `LineReferenceType` | Reviewed |
| `LocationType` | Reviewed |
| `LotIdentificationType` | Reviewed |
| `MaritimeTransportType` | Reviewed |
| `MonetaryTotalType` | Reviewed |
| `OrderLineReferenceType` | Reviewed |
| `OrderReferenceType` | Reviewed |
| `PackageType` | Reviewed |
| `PartyIdentificationType` | Reviewed |
| `PartyNameType` | Reviewed |
| `PaymentMandateType` | Reviewed |
| `PaymentType` | Reviewed |
| `PeriodType` | Reviewed |
| `PersonType` | Reviewed |
| `PhysicalAttributeType` | Reviewed |
| `PickupType` | Reviewed |
| `PowerOfAttorneyType` | Reviewed |
| `PriceExtensionType` | Reviewed |
| `PriceListType` | Reviewed |
| `PriceType` | Reviewed |
| `PricingReferenceType` | Reviewed |
| `ProjectReferenceType` | Reviewed |
| `RailTransportType` | Reviewed |
| `ReceiptLineType` | Reviewed |
| `ResponseType` | Reviewed |
| `ResultOfVerificationType` | Reviewed |
| `RoadTransportType` | Reviewed |
| `SecondaryHazardType` | Reviewed |
| `ServiceFrequencyType` | Reviewed |
| `ServiceProviderPartyType` | Reviewed |
| `ShareholderPartyType` | Reviewed |
| `ShipmentStageType` | Reviewed |
| `ShipmentType` | Reviewed |
| `SignatureType` | Reviewed |
| `StatusType` | Reviewed |
| `StowageType` | Reviewed |
| `SupplierPartyType` | Reviewed |
| `TemperatureType` | Reviewed |
| `TradeFinancingType` | Reviewed |
| `TradingTermsType` | Reviewed |
| `TransactionConditionsType` | Reviewed |
| `TransportEquipmentSealType` | Reviewed |
| `TransportEquipmentType` | Reviewed |
| `TransportEventType` | Reviewed |
| `TransportHandlingUnitType` | Reviewed |
| `TransportMeansType` | Reviewed |
| `TransportationServiceType` | Reviewed |
| `WorkPhaseReferenceType` | Reviewed |

## Completion rule

A pending type is closed only after:
1. Every direct child is mapped to the UBL 2.1 XSD `minOccurs`/`maxOccurs` cardinality.
2. The validator is checked for correct direct-parent and namespace scoping.
3. Repeatable children are confirmed not to be incorrectly rejected.
4. Missing/duplicate cases are tested where the XSD or applicable profile requires them.
5. The change passes the required GitHub Actions checks on the exact new commit: formatting, tests, Clippy, rustdoc, package/downstream checks, WASM, MSRV, KoSIT, and RustSec.

The register is a finite audit universe for CAC complex types reachable from Invoice/CreditNote; it is not a claim that every optional UBL branch must be implemented as a business rule.
