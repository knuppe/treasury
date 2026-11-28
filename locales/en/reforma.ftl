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
reforma-nota-misto = (what the invoice itemizes plus the estimate of what stays embedded in the price)

## Cashback
reforma-cashback-titulo = Tax cashback
reforma-cashback-texto = Families in the CadÚnico with income of up to half a minimum wage per person get back part of the CBS on purchases with an invoice carrying their CPF, from January 2027 on, and of the IBS from 2029 on.
reforma-cashback-pergunta = Is the family in the CadÚnico?
reforma-cashback-sim = Yes
reforma-cashback-nao = No
reforma-cashback-nao-sei = I don't know
reforma-cashback-renda = Income per person recorded here
reforma-cashback-renda-dica = average from { $de } to { $ate }, { $pessoas } in the family
reforma-cashback-limite = Limit: half the { $ano } minimum wage
reforma-cashback-dentro = within the limit
reforma-cashback-acima = above the limit
reforma-cashback-sem-renda = No income recorded in the last three months: the app cannot compare with the limit.
reforma-cashback-pode = The family may be entitled, if it is in the CadÚnico. The official register decides.
reforma-cashback-de-lado = With the answer "No", the app sets the cashback aside. You can change the answer whenever you want.
reforma-cashback-acima-texto = The income recorded here is above the limit. If the family is in the CadÚnico anyway, answer "Yes" to see the amounts.
reforma-cashback-recebido = Received in { $ano }
reforma-cashback-indicado = Indicated by the invoices read
reforma-cashback-notas-cpf = Invoices with CPF that count
reforma-cashback-na-nota = Refunded on the invoice itself
reforma-cashback-sem-cpf = Invoices without CPF, which do not count
reforma-cashback-sem-cpf-valor = { $notas } (they would have indicated { $valor })
reforma-cashback-sem-categoria = To record what comes in, add the category "Tax cashback (CBS and IBS)" in Settings › Categories.
reforma-cashback-erro = Could not save the answer
reforma-nota-sem-cpf = Invoice with no buyer identified: this purchase does not count for the cashback.

## Consumption screen
reforma-consumo-titulo = The month's purchases under the tax reform
reforma-consumo-texto = How CBS and IBS treat the items of the month's purchases.
reforma-consumo-zero = Zero rate
reforma-consumo-reduzida = Reduced rate
reforma-consumo-cheia = Standard rate
reforma-consumo-incerto = Depends on the product
reforma-consumo-da-nota = { $pct } of the classified amount has the treatment taken from the invoice itself. The rest is the likely one for the product category.
reforma-consumo-destacado = Itemized on the month's invoices: CBS { $cbs }, IBS { $ibs }, Imposto Seletivo { $seletivo }.
reforma-consumo-seletivo = { $valor } on items under the Imposto Seletivo, which earn no cashback.
reforma-produto = Under the tax reform
reforma-preco-sem-imposto = Without itemized tax

## Self-employment and rent
reforma-negocio-titulo = Self-employment and rent
reforma-negocio-mei = MEI: keeps the fixed monthly amount; ceiling of { $valor } in { $ano }.
reforma-negocio-nano = Whoever bills up to { $valor } in { $ano } without being a MEI stays outside CBS and IBS (ride-hailing drivers and couriers, up to { $motoristas }).
reforma-negocio-aluguel = Rent: an individual only becomes a CBS and IBS taxpayer after receiving more than { $valor } in the previous year with more than { $imoveis } rented properties.
