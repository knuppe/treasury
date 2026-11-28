# Consumption tax reform (CBS, IBS, Imposto Seletivo, cashback)

Brazil is replacing five taxes on consumption (PIS, Cofins, IPI, ICMS and ISS) with two of the same kind (CBS, federal, and IBS, of states and cities) plus the Imposto Seletivo on goods that harm health or the environment. The switch runs from 2026 to 2033. From January 2027 the new taxes are written on the invoice, item by item, so the app reads them instead of only estimating.

Only in Brazil vaults (`CountryFeatures.tax_reform`): outside Brazil none of the cards, columns, reminders, MCP tools or the income category exist. It appears in **Taxes** (the calendar, what the invoices itemize, the cashback and a column in the consumption table), in **Consumption** (the purchase review, the month split by treatment, the price history and the basket chart) and in **To resolve** (two reminders).

Code: `crates/treasury-core/src/tax_burden/reform.rs` (rules and lookups) and `cashback.rs`, data in `tax_burden/data/br_reform.json`, the invoice reader in `receipts/nfce.rs` (migration V6). UI: `features/taxburden/Reform.tsx` and `features/food/ReformSpend.tsx`; texts in `locales/*/reforma.ftl` and `nucleo-reforma.ftl`.

## Principles

- **Read before estimating.** An amount written on the invoice wins over any table.
- **Only what the law fixed.** A rate that still depends on the Senate, on Congress or on regulation has no value in the data: it shows as provisional or undefined, never as a guess. `reform::validate` refuses a period marked as law without a rate.
- **No price forecast.** The official position is that the total burden on consumption stays the same and that some prices rise and others fall. The app shows the dates and what the family paid.
- **Neutral tone**, as in the rest of the Taxes screen, and the notice that this is information, not tax advice.

## The data

`br_reform.json` is versioned and embedded, like the other tax data. Every entry carries its legal basis and its sources.

- **Calendar** (`milestones`): 2026 test year; January 2027, CBS in force, PIS and Cofins extinct, IPI at zero except for the Manaus Free Trade Zone, IBS at 0.1%, CBS cashback; February 2027, Imposto Seletivo; 2029 to 2032, ICMS and ISS at 90%, 80%, 70% and 60% of their rates, with the IBS cashback starting in 2029; 2033, ICMS and ISS extinct.
- **Rates per period** (`periods`), each with a status: `law`, `provisional` (in force today and still open to change) or `undefined`. For 2027 the CBS reference rate is the one the TCU calculated (11.3%, standard rate 11.2%), provisional until the Senate's resolution. From 2028 on the CBS rate is empty, and from 2029 on the IBS rate too.
- **Treatments**: outside the taxes, exempt, zero rate, reduced by 80, 70, 60, 50, 40 or 30%, fuels (a fixed amount per unit), financial services and standard rate.
- **Official classifications** (`classes`): the `cClassTrib` table, with the official description and the CBS and IBS reductions.
- **Product by NCM** (`ncm`): the annexes of Lei Complementar 214/2025 a household buys from: the national basic food basket (I), produce and eggs (XV), foods with a 60% reduction (VII), hygiene and cleaning (VIII), medical and accessibility devices (IV, V, XII, XIII) and enteral nutrition (VI), with the codes each annex excepts. Plus the NCM codes under the Imposto Seletivo.
- **Consumption group → range** (`groups`): for each group of the tax estimate, the lightest and the heaviest treatment that can apply, whether it carries the Imposto Seletivo, which cashback percentage applies and the share of the price that is still ICMS and import tax.
- **Product category → likely range** (`product_categories`), for items with no invoice data.
- **Cashback rules**, the **Imposto Seletivo rates of 2027** (provisional measure, valid until the end of 2027) and the **thresholds for self-employment and rent**.
- **Open points**: what nobody has defined yet, each with its source.

### Where the data comes from

`scripts/tax-data/br_reform.py` writes the file from two inputs:

1. `docs/tax-data/research/br_reform.json`, kept by hand from the laws (Emenda Constitucional 132/2023, Lei Complementar 214/2025 with the changes of Lei Complementar 227/2026, Decreto 12.955/2026, Medida Provisória 1.399/2026) and from official notes (TCU, Senado, Secom, Comitê Gestor do IBS).
2. A checkout of the Receita Federal's tax calculator (`ReceitaFederal/calculadora-rtc-regime-regular`, MIT license), from which only tables are read: the classifications in force and the NCM codes of the annexes. The script loads the calculator's SQL migrations into an in-memory SQLite; none of its code runs or ships.

```bash
python3 -I scripts/tax-data/br_reform.py <path to calculadora-rtc-regime-regular>
```

Two things are deliberately not copied from the calculator: its Imposto Seletivo rates (it flags them as simulated data) and its reference rates (it only has those of 2026). The license and what was taken are recorded in `DATA_LICENSES.md` and `NOTICE`.

To update: change the research file for a new law, resolution or act (rate, status, open point), pull the calculator to a newer commit, run the script and review the diff. The classification table changes often; the file keeps the commit, the release and the table version in `upstream`.

## The invoice

The XML of the NF-e or NFC-e (the file the store sends by email) carries the new groups of the official layout:

- per item: the NCM, the classification (`cClassTrib`), and the amounts of CBS (`vCBS`), IBS (`vIBS`) and Imposto Seletivo (`vIS`); fuels use the single-phase amounts;
- in the totals: CBS, IBS and Imposto Seletivo, the tax refunded on the invoice itself (`vDevTrib`, the cashback given as a discount) and `vNFTot`, the total with the taxes charged on top.

What the reader does with it (`receipts::nfce::reform_totals`):

- The amounts are stored per receipt and per item (migration V6). A receipt without them keeps the columns empty.
- **The taxes come on top.** `vProd` does not include CBS and IBS, and the buyer pays `vNFTot`. From 2027 on, when the total with taxes exceeds `vNF` and the items' own taxes explain the difference, each item's total becomes its value plus its taxes, so that prices stay comparable with the years in which the tax was inside the price. In the 2026 test year the amounts were informative and nothing is added.
- **Whether the buyer is identified** is kept as yes or no (it decides whether the invoice counts for the cashback). The CPF itself is never read nor stored.
- On the SEFAZ lookup page and on pasted text, a totals line that opens with the label ("CBS", "Valor total da CBS", "IBS", "Imposto Seletivo") is read. See the limitations.

### The item's tax

- With the approximate taxes printed (Lei 12.741/2012), nothing changes: that total is the receipt's tax, spread over the items, and the itemized amounts are a part of it.
- Without it, an item that itemizes the reform taxes has tax = CBS + IBS + Imposto Seletivo + the estimate of what stays embedded: the share of the price that is ICMS and import tax for the item's consumption group (IBGE, 2021), scaled by how much of ICMS and ISS is still charged on the date. The origin shows as `itemized`.
- The itemized amounts are never added on top of the tax estimate: they are inside the receipts' tax.

### The item's treatment

From the most to the least certain: the classification written on the invoice, then the annex that lists the NCM, then the likely range of the product category. An NCM in no annex and not under the Imposto Seletivo has no answer by NCM alone, because some reductions do not depend on it (medicines, for one).

## Taxes screen

- **Tax reform: what changes and when.** The calendar with what is already in force, the rates of the year on screen (a rate not fixed shows as "not defined yet"), the thresholds for self-employment and rent, the open points with their sources, and where the tables came from.
- **Itemized on invoices.** CBS, IBS and Imposto Seletivo of the invoices read in the period, the refund given on them and how much of those purchases they are. With the note that they are already part of the receipts' tax.
- **Consumption table.** A column with the range of each group under the reform.
- **Tax cashback.** See below.
- **The estimate for a category with no invoice** keeps the IBGE percentage of 2021 in 2027 and 2028, with a note. The CBS rate is calculated to collect what PIS, Cofins and IPI collected, so the average stays reasonable in total; what shifts between products shows on the invoices read.

## Cashback

Lei Complementar 214/2025, arts. 112 to 124, and Decreto 12.955/2026, arts. 492 to 514: families in the CadÚnico with income of up to half a minimum wage per person get back 100% of the CBS (and 20% of the IBS) on electricity, water, sewage, piped gas, telecommunications and the 13 kg gas cylinder, and 20% of both on the rest; nothing on goods under the Imposto Seletivo. Purchases count from January 2027 for the CBS and from January 2029 for the IBS, and only with an invoice that identifies the buyer.

What the app says, and no more (`tax_burden::cashback`):

- **May the family be entitled?** The income recorded in the app over the last three full months, per active member, against half the minimum wage of the app's table. Redemptions, sales, loans, refunds and one-off receipts are left out. The app does not query the CadÚnico: the result is "may be", never "is".
- **The family's answer** to "is the family in the CadÚnico?": yes, no or don't know. It is a preference (a setting, outside the change history, set only through the interface). "No" sets the subject aside; "yes" shows the numbers even with income above the limit.
- **What came in:** transactions in the starter income category "Cashback de tributos (CBS e IBS)", under government benefits. It exists only in Brazil.
- **What the invoices indicate:** for invoices that itemize the taxes and identify the buyer, the percentages above applied to each item. Invoices that do not identify the buyer are counted apart, with what they would have indicated; one whose reading does not say is left out of both.
- The discount on electricity, water and phone bills is not a transaction: the bill already arrives smaller.

The indicated amount is a reference: the per-family limit and the payment calendar depend on an act of the Receita Federal.

## Consumption screen

- **Purchase review:** what the invoice itemizes, and on each item the treatment and its CBS, IBS and Imposto Seletivo. A family that says it is in the CadÚnico is told when the invoice does not identify the buyer.
- **The month's purchases under the reform:** spent on items with zero rate, reduced rate, standard rate and "depends on the product" (a range, or no rule), how much of that comes from the invoice itself, and what the month's invoices itemize.
- **Price history of a product:** the unit price without the itemized taxes, next to the price paid.
- **Basket chart:** the reform's steps that fall in the chart's months, as dated marks. Only the mark and its name.

## Reminders

In **To resolve**, as information, staying away for a season once dismissed:

- The income per person is within the cashback limit and nobody answered about the CadÚnico (from 60 days before the cashback starts).
- From 2027 on: last year's rent passed the amount above which an individual with more than three rented properties becomes a CBS and IBS taxpayer (Lei Complementar 214/2025, art. 251). The app counts all real estate and land held in the year, since it does not know which were rented, and suggests an accountant.

## In the code

- Core: `tax_burden/reform.rs` (`overview`, `lookup`, `by_class`, `by_ncm`, `by_product_category`, `by_group`, `legacy_share`, `cashback_share`, `rental_position`), `tax_burden/cashback.rs` (`refund`, `income_test`, `item_refund`), `receipts/nfce.rs` (`reform_totals`), `receipts/mod.rs` (`itemized_tax`, `item_treatment`, `itemized_in`), `food/mod.rs` (`reform_spend`, `reform_treatment`), `attention/mod.rs` (`reform_items`).
- Commands: `tax_burden.reform`, `tax_burden.reform_treatment`, `tax_burden.refund` (reads) and `tax_burden.set_refund_enrollment` (interface only).
- MCP tools, read-only and hidden outside Brazil: `get_consumption_tax_rules`, `lookup_consumption_tax_treatment` and `estimate_tax_refund`. `estimate_taxes_paid`, `get_consumption_summary`, `get_product_price_history`, `preview_receipt` and `import_receipt` carry the new fields. The agent guide `tax_reform` says how to explain the reform.
- Migration V6: `receipt.cbs_total`, `ibs_total`, `selective_total`, `tax_refund`, `buyer_identified`; `receipt_item.ncm`, `tax_class`, `cbs`, `ibs`, `selective`.
- Tests: `tax_burden::reform::tests`, `tax_burden::tests` (overview, cashback, rent), `receipts::tests_reform` (XML fixture built from the official layout) and `features/taxburden/reform.test.tsx`.

## Limitations

- **The SEFAZ lookup page.** How each state's page will show CBS, IBS and Imposto Seletivo is not known yet; the reader only takes a totals line that opens with the label. The XML is the reliable source. The page reading has to be checked against real invoices of January 2027.
- **The XML fixture** follows the official schema, not a real invoice: the rule that adds the taxes to each item's total is a reading of the layout (`vNFTot` = `vNF` plus the taxes on top) to be confirmed with real invoices.
- **No rate from 2028 on** (CBS) and from 2029 on (IBS), and no Imposto Seletivo rate after 2027, until the Senate and Congress fix them.
- **The estimate by category** still uses the 2021 structure. From 2029 on it drifts, as ICMS and ISS shrink by a tenth a year; the model has to be redesigned in 2028 (the IBGE research file keeps the ICMS apart per product, and `legacy_share` already scales it).
- **Cashback:** no per-family limit, no payment calendar and no rule for purchases from Simples companies (they depend on an act of the Receita Federal); no rule to recognize the deposit on the bank statement (the name of the credit is not known yet); the discount on utility bills is not computed; the official monthly statement is not imported.
- **Imposto Seletivo on vehicles, boats and aircraft** is not calculated (it depends on technical data of the vehicle).
- **IPVA, inheritance tax and IPTU**, also touched by the amendment, depend on state and city laws and are unchanged in the app.
- **Receipt photos** (OCR) do not read the new lines.
- **Self-employment** (MEI, the Simples, credits) is out of scope: the app is the family's; it only shows the thresholds.
