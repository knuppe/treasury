# Brazil's consumption tax reform (interface): the calendar card and the card of the tax
# itemized on invoices on the Taxes screen, the treatment badge on receipts and on the
# Consumption screen, and the cashback. Shown only in a Brazilian vault. No price forecast and
# no value judgment. AI draft from the pt-BR; not reviewed by a native speaker. CBS, IBS,
# Imposto Seletivo, ICMS, ISS, CadÚnico and NCM stay as is.

reforma-titulo = Tax reform: what changes and when
reforma-texto = The switch of the taxes on consumption runs from 2026 to 2033. Each step carries the law it comes from.
reforma-carregando = Loading the calendar…
reforma-hoje = In force today
reforma-em-ano = In force in { $ano }
reforma-cbs = CBS
reforma-ibs = IBS
reforma-soma = CBS + IBS at the standard rate
reforma-icms-iss = ICMS and ISS
reforma-icms-iss-valor = { $fator }% of the rates of each law
reforma-icms-iss-extintos = abolished
reforma-sem-aliquota = not defined yet
reforma-status-law = in law
reforma-status-provisional = provisional
reforma-status-undefined = undefined
reforma-marco-vale = in force
reforma-calendario = Calendar
reforma-aberto-titulo = What is still undefined
reforma-fontes = Sources
reforma-tabelas = Classification tables from the Receita Federal (tax calculator { $versao }, of { $data }), under the MIT license.
reforma-base-legal = Legal basis: { $texto }
reforma-dados-de = Data of { $data }

## Tax itemized on invoices
reforma-destacado-titulo = Itemized on invoices
reforma-destacado-texto = CBS, IBS and Imposto Seletivo written on the invoices read in the period. They are already part of the receipts' tax above; they are not added to the estimate.
reforma-destacado-notas = Invoices with itemized tax
reforma-destacado-total = Total itemized
reforma-destacado-do-pago = { $pct } of what those purchases cost
reforma-seletivo = Imposto Seletivo
reforma-devolvido = Refunded on the invoice itself
reforma-destacado-vazio = No invoice read in the period itemizes CBS or IBS. The invoice's XML file (the one the store sends by email) is what carries these amounts.

## Treatment of a group or of an item
reforma-coluna = Under the reform
reforma-coluna-dica = How CBS and IBS treat what falls in this group
reforma-seletivo-all = Carries the Imposto Seletivo.
reforma-seletivo-some = Some of the items carry the Imposto Seletivo.
reforma-cashback-utilities = Cashback of 100% of the CBS for families in the CadÚnico.
reforma-cashback-other = Cashback of 20% of the CBS for families in the CadÚnico.
reforma-cashback-none = No cashback.
reforma-origem-document = By the classification written on the invoice.
reforma-origem-ncm = By the product's NCM code.
reforma-origem-category = Likely, by the product category.
reforma-origem-group = Possible range for the group.
reforma-anexo = Anexo { $anexo } of LC 214/2025

## On the purchase review (an invoice that itemizes the new taxes)
reforma-nota-destacado = Itemized on the invoice: CBS { $cbs }, IBS { $ibs }.
reforma-nota-seletivo = Imposto Seletivo { $valor }.
reforma-nota-devolvido = Refunded on the invoice itself (cashback): { $valor }.
reforma-item-destacado = CBS { $cbs } · IBS { $ibs }
reforma-item-seletivo = Imposto Seletivo { $valor }
