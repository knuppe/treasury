# Brazil's consumption tax reform (core, `tax_burden::reform`): the calendar from 2026 to 2033,
# how CBS and IBS treat each purchase, the Imposto Seletivo, the cashback and what is still
# undefined. Shown only in a Brazilian vault. The texts say what the law says, with no price
# forecast and no value judgment. AI draft from the pt-BR; not reviewed by a native speaker.
#
# Stay as is: CBS, IBS, Imposto Seletivo, ICMS, ISS, PIS, Cofins, IPI, CadÚnico, MEI, NCM,
# NFC-e, SEFAZ, TCU, and the legal bases.

nucleo-reforma-erro-brasil = the consumption tax reform only applies to families living in Brazil
nucleo-reforma-erro-ncm = enter an NCM with at least four digits
nucleo-reforma-erro-categoria = category not found
nucleo-reforma-erro-sem-alvo = give the invoice classification, the NCM, the product, the category or the consumption group
nucleo-reforma-aviso = Summary of the consumption tax reform, made from the laws and from the official tables of the Receita Federal. It is information, not tax advice. Rates that still depend on the Senate, on Congress or on regulation show as provisional or undefined.

## How CBS and IBS apply
nucleo-reforma-tratamento-not-taxed = outside CBS and IBS
nucleo-reforma-tratamento-exempt = exempt
nucleo-reforma-tratamento-zero = zero rate
nucleo-reforma-tratamento-reduced-80 = rate reduced by 80%
nucleo-reforma-tratamento-reduced-70 = rate reduced by 70%
nucleo-reforma-tratamento-reduced-60 = rate reduced by 60%
nucleo-reforma-tratamento-reduced-50 = rate reduced by 50%
nucleo-reforma-tratamento-reduced-40 = rate reduced by 40%
nucleo-reforma-tratamento-reduced-30 = rate reduced by 30%
nucleo-reforma-tratamento-fuel = fixed amount per liter or kilo
nucleo-reforma-tratamento-financial = financial services regime
nucleo-reforma-tratamento-standard = standard rate
nucleo-reforma-tratamento-faixa = from { $de } to { $ate }

## Calendar
nucleo-reforma-marco-teste = Test year
nucleo-reforma-marco-teste-detalhe = CBS of 0.9% and IBS of 0.1%, only to test the systems. The amount is offset against PIS and Cofins and does not change what the family pays.
nucleo-reforma-marco-cbs = CBS takes effect
nucleo-reforma-marco-cbs-detalhe = CBS replaces PIS and Cofins, which cease to exist. IPI goes to zero, except for goods with incentivized production in the Manaus Free Trade Zone. IBS is charged at 0.1%. ICMS and ISS stay in full.
nucleo-reforma-marco-cashback-cbs = CBS cashback starts
nucleo-reforma-marco-cashback-cbs-detalhe = Families in the CadÚnico with income of up to half a minimum wage per person get back part of the CBS on purchases made from this month on, with an invoice carrying their CPF.
nucleo-reforma-marco-seletivo = Imposto Seletivo starts
nucleo-reforma-marco-seletivo-detalhe = A tax on cigarettes, alcoholic drinks, sugary drinks, vehicles, boats, aircraft and betting. In 2027 the rates repeat today's IPI, by provisional measure.
nucleo-reforma-marco-transicao = ICMS and ISS fall to { $fator }%
nucleo-reforma-marco-transicao-detalhe = The ICMS and ISS rates become { $fator }% of what each law sets, and IBS rises by the same measure.
nucleo-reforma-marco-cashback-ibs = IBS cashback starts
nucleo-reforma-marco-cashback-ibs-detalhe = The refund starts to include the IBS on purchases made from this month on.
nucleo-reforma-marco-completo = New model complete
nucleo-reforma-marco-completo-detalhe = ICMS and ISS cease to exist. On consumption there remain CBS, IBS and the Imposto Seletivo.

nucleo-reforma-periodo-teste = Test of CBS and IBS
nucleo-reforma-periodo-cbs = CBS in force, IBS at 0.1%
nucleo-reforma-periodo-transicao = ICMS and ISS give way to IBS
nucleo-reforma-periodo-completo = CBS, IBS and Imposto Seletivo

## What is still undefined
nucleo-reforma-aberto-senado-cbs = The CBS reference rate for 2027 was calculated by the TCU at 11.3% and awaits the Senate's resolution. Without a resolution, the TCU's calculation applies.
nucleo-reforma-aberto-mp-seletivo = The Imposto Seletivo rates for 2027 came by provisional measure, which Congress still has to vote on and may change.
nucleo-reforma-aberto-seletivo-2028 = The Imposto Seletivo rates from 2028 on depend on a law that does not exist yet.
nucleo-reforma-aberto-ato-cashback = The cashback limit per family, the payment calendar and the rule for purchases from Simples companies depend on an act of the Receita Federal.
nucleo-reforma-aberto-ibs-referencia = The IBS rates from 2029 on have not been set yet. Official estimates for CBS plus IBS are around 28%.
nucleo-reforma-aberto-consulta-nfce = It is not yet known how each SEFAZ's NFC-e lookup page will show CBS, IBS and the Imposto Seletivo. The invoice's XML file already carries these amounts.

## Imposto Seletivo (provisional rules for 2027)
nucleo-reforma-seletivo-bebidas-acucaradas = Sugary drinks
nucleo-reforma-seletivo-cerveja = Beer
nucleo-reforma-seletivo-vinho = Wine and fermented drinks
nucleo-reforma-seletivo-vermute = Vermouth
nucleo-reforma-seletivo-cachaca = Cachaça
nucleo-reforma-seletivo-destilados = Other spirits
nucleo-reforma-seletivo-cigarros = Cigarettes
nucleo-reforma-seletivo-fumo = Other tobacco products
nucleo-reforma-seletivo-veiculos = Vehicles
nucleo-reforma-seletivo-embarcacoes = Boats
nucleo-reforma-seletivo-aeronaves = Aircraft
nucleo-reforma-seletivo-apostas = Lotteries and betting

## Cashback
nucleo-reforma-cashback-nota-cadunico = The app does not query the CadÚnico. The income per person is the one recorded here over the last three full months; the official register decides the entitlement.
nucleo-reforma-cashback-nota-inicio = The CBS cashback applies to purchases from January 2027 on, and the IBS cashback from January 2029 on.
nucleo-reforma-cashback-nota-limite = The amount indicated by the invoices is only a reference: the limit per family and the payment calendar depend on an act of the Receita Federal.
nucleo-reforma-cashback-nota-contas = On electricity, water, sewage, piped gas and phone bills, the refund comes as a discount on the bill itself and does not show here.
nucleo-reforma-cashback-nota-sem-cpf = Some invoices do not identify the buyer: they do not count for the cashback. Ask for the invoice with your CPF.
