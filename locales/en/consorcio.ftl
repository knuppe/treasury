# Calculators › Consórcio × invest × finance (docs/calculators.md, Brazil only): the numbers of a
# consórcio proposal against investing the same installment and against a loan. Neutral text:
# numbers side by side, the path that costs least with the numbers given and the break-even point,
# with no product recommended. The fixed notes of the result
# are in nucleo-consorcio.ftl.

## Inputs

consorcio-tipo = Kind of asset
consorcio-tipo-imovel = Real estate
consorcio-tipo-carro = Car
consorcio-tipo-moto = Motorcycle
consorcio-tipo-outro = Other
consorcio-valor = Price of the asset
consorcio-valor-dica = Today's price, equal to the credit of the consórcio.
consorcio-prazo = Group term (months)
consorcio-taxa-adm = Total administration fee (%)
consorcio-taxa-adm-dica = The total in the contract, not a yearly rate.
consorcio-guardado = How much I have saved today
consorcio-guardado-dica = Invested from day one in the "invest" path and used as the down payment of the loan.
consorcio-rendimento = How much my money yields a year (%)
consorcio-rendimento-dica = Before tax.
consorcio-rendimento-media = Use the ten-year CDI average
consorcio-rendimento-media-dica = Ten-year CDI average: { $taxa } a year (up to { $data })
consorcio-usar-media = Use the Banco Central average
consorcio-media-prazo = Banco Central average in { $data }: { $meses } months
consorcio-media-taxa = Banco Central average in { $data }: { $taxa }

consorcio-aluguel = Rent I pay today
consorcio-aluguel-dica = Leave zero if you pay no rent. It counts as a cost while the home has not arrived.

## What the account assumes (what the person did not give comes from the official averages)

consorcio-premissas = What the account assumes
consorcio-premissas-dica = Have a proposal in hand? Replace these numbers with its own.
consorcio-premissa-prazo = Group term
consorcio-premissa-prazo-valor =
    { $meses ->
        [one] { $meses } month
       *[other] { $meses } months
    }
consorcio-premissa-taxa = Administration fee
consorcio-premissa-taxa-valor = { $taxa } in total
consorcio-premissa-rendimento = Your money earns
consorcio-premissa-ao-ano = { $taxa } a year
consorcio-premissa-indice = Credit and asset price rise
consorcio-premissa-financiamento = Financing
consorcio-premissa-financiamento-valor = { $taxa } a year over { $meses } months
consorcio-premissa-espera = While you wait
consorcio-premissa-espera-valor = { $valor } a month
consorcio-fonte-media = Banco Central average in { $data }
consorcio-fonte-cdi = CDI on { $data }
consorcio-fonte-cdi-media = ten-year CDI average, up to { $data }
consorcio-fonte-indice = 12-month { $nome } up to { $data }
consorcio-fonte-voce = given by you
consorcio-fonte-padrao = default value
consorcio-ajustar = Adjust the numbers
consorcio-detalhes = See the account in detail

## More options

consorcio-grupo-contrato = Contract
consorcio-reserva = Total reserve fund (%)
consorcio-reserva-dica = It is in the contract, next to the administration fee.
consorcio-seguro = Insurance per month (% of the credit)
consorcio-seguro-dica = Life or credit insurance charged with the installment, if any.
consorcio-antecipacao = Up-front fee (% of the credit)
consorcio-antecipacao-dica = Part of the administration fee charged at the start. It comes out of the installments.
consorcio-indice = Yearly correction of the credit (%)
consorcio-indice-dica = The contract's index. The simulation uses the same for the price of the asset.
consorcio-indice-12m = { $nome } 12 months
consorcio-indice-10a = { $nome } 10 years
consorcio-indice-usar = Use { $nome }: { $taxa } a year (up to { $data })
consorcio-indice-generico = the contract's index
consorcio-grupo-dinheiro = My money
consorcio-grupo-lance = Bid
consorcio-grupo-lance-dica = Assumes the bid wins in the contemplation month picked on the chart.
consorcio-lance-livre = Free bid (% of the credit)
consorcio-lance-livre-dica = Paid with your own money. The FGTS can be used in a real-estate consórcio.
consorcio-lance-embutido = Embedded bid (% of the credit)
consorcio-lance-embutido-dica = Taken out of the credit itself: the credit received is smaller.
consorcio-lance-modo = The bid reduces
consorcio-lance-prazo = The term
consorcio-lance-parcela = The installment
consorcio-grupo-meu = My group
consorcio-grupo-meu-dica = Numbers from the assembly minutes, for the odds of a draw. Left blank, the simulation uses the share of contemplations by draw published by the Banco Central.
consorcio-cotas = Quotas not yet contemplated
consorcio-sorteios = Contemplations by draw, per month
consorcio-lances = Contemplations by bid, per month
consorcio-grupo-financiamento = Loan
consorcio-fin-cet = Total effective cost a year (%)
consorcio-fin-cet-dica = The CET in the bank's proposal, with interest, insurance and fees.
consorcio-fin-prazo = Loan term (months)
consorcio-fin-entrada = Down payment
consorcio-fin-entrada-dica = Left blank: uses what you have saved.
consorcio-grupo-espera = Waiting has a cost
consorcio-grupo-espera-dica = How much you spend each month while you do not have the asset. This is what gives value to an early contemplation.
consorcio-espera = Rent or other cost per month
consorcio-espera-usar = Use the family's rent
consorcio-espera-usar-dica = Average of the last months in the Rent category: { $valor }
consorcio-horizonte = Horizon (years)
consorcio-horizonte-dica = Never shorter than the terms of the group and of the loan.
consorcio-imposto = Tax on the return
consorcio-imposto-regressivo = Regressive table
consorcio-imposto-isento = Exempt
consorcio-grupo-saida = If I leave
consorcio-grupo-saida-dica = Fill in the month to see how much comes back and when.
consorcio-saida-mes = I leave in month
consorcio-saida-multa = Contract penalty (%)
consorcio-saida-multa-dica = On the amount to be returned, if the contract has one.

## Result: the three paths

consorcio-caminho-consorcio = Consórcio, contemplated in month { $mes }
consorcio-caminho-investir = Invest and buy in cash
consorcio-caminho-financiar = Finance today
consorcio-custo-hoje = cost in today's money
consorcio-menor-custo = Lowest cost
consorcio-maior-custo = Highest cost
consorcio-veredito = With these numbers and the contemplation in month { $mes }, the lowest cost is { $melhor }: { $valor } less than { $segundo }.
consorcio-nome-consorcio = the consórcio
consorcio-nome-investir = investing and buying in cash
consorcio-nome-financiar = financing today
consorcio-tenho-o-bem = I have the asset
consorcio-bem-hoje = Today
consorcio-bem-mes = In month { $mes }
consorcio-bem-nunca = Not within the horizon
consorcio-preco-na-compra = Price of the asset at purchase
consorcio-primeira-parcela = First installment
consorcio-ultima-parcela = Last installment
consorcio-parcelas = Installments paid
consorcio-tabela = The three paths, side by side
consorcio-coluna-consorcio = Consórcio
consorcio-coluna-investir = Invest
consorcio-coluna-financiar = Finance
consorcio-total-pago = Total paid
consorcio-custo-espera = Cost of waiting
consorcio-lance-pago = Bid paid
consorcio-credito-recebido = Credit received
consorcio-completa = You add
consorcio-como = Cost in today's money: everything that leaves your pocket in each path, plus the cost of waiting, brought to today at { $taxa } a year (the net return of your money). The three paths end with the same asset, so lower is better.

## Break-even

consorcio-virada-titulo = Break-even point
consorcio-virada-investir-ate = With these numbers, the consórcio costs less than investing if the contemplation comes by month { $mes }.
consorcio-virada-investir-entre = With these numbers, the consórcio costs less than investing if the contemplation comes between months { $de } and { $ate }.
consorcio-virada-investir-todos = With these numbers, the consórcio costs less than investing in every contemplation month.
consorcio-virada-investir-nenhum = With these numbers, the consórcio costs more than investing in every contemplation month.
consorcio-virada-financiar-ate = The consórcio costs less than financing if the contemplation comes by month { $mes }.
consorcio-virada-financiar-entre = The consórcio costs less than financing if the contemplation comes between months { $de } and { $ate }.
consorcio-virada-financiar-todos = The consórcio costs less than financing in every contemplation month.
consorcio-virada-financiar-nenhum = The consórcio costs more than financing in every contemplation month.
consorcio-chance = Someone who never bids has about a { $chance } chance of being drawn by month { $mes }.

## Chart

consorcio-grafico-titulo = Difference by contemplation month
consorcio-grafico-leitura = Above zero, the consórcio costs less than the alternative. Below, it costs more. Amounts in today's money.
consorcio-grafico-investir = Against investing
consorcio-grafico-financiar = Against financing
consorcio-grafico-sorteio = Odds of a draw so far
consorcio-grafico-mes = Contemplated in month { $mes }
consorcio-grafico-nota = Positive: the consórcio costs less.
consorcio-grafico-reto = Without a bid and without a cost of waiting, the contemplation month does not change this comparison: the difference is the same in any month, so there is no curve to draw.
consorcio-grafico-reto-dica = To see the difference month by month, enter what waiting for the asset costs you (rent, for example) or a bid.
consorcio-grafico-degraus = The steps every 12 months are the yearly correction of the credit: the bid is a share of the credit, so it grows after each correction.
consorcio-mes-escolhido = Contemplation month: { $mes } of { $total }
consorcio-mes-menos = costs { $valor } less than
consorcio-mes-mais = costs { $valor } more than
consorcio-mes-igual = costs the same as
consorcio-mes-resumo = Contemplated in month { $mes }, the consórcio { $investir } investing the same installment. Odds of a draw by that month, without bidding: about { $chance }.
consorcio-mes-resumo-financiar = And it { $financiar } financing.

## The race

consorcio-corrida-titulo = Investing the same installment
consorcio-corrida-mes = You buy the asset in cash in month { $mes } of { $prazo }. The odds of being drawn before that, without bidding, are about { $chance }.
consorcio-corrida-hoje = What you have saved already buys the asset in cash today.
consorcio-corrida-nao = The balance does not reach the price within the horizon. In month { $prazo }, the end of the group, you would have { $saldo } for a credit of { $carta }.

## Equivalent cost

consorcio-equivalente-titulo = What it costs, at the two ends
consorcio-equivalente-primeiro = Contemplated in the first month, this consórcio is equivalent to a loan that costs { $indice } + { $taxa } a year.
consorcio-equivalente-primeiro-abaixo = Contemplated in the first month, this consórcio is equivalent to a loan that costs { $indice } − { $taxa } a year.
consorcio-equivalente-ultimo = Contemplated in the last month, it is equivalent to an investment that yields { $indice } − { $taxa } a year.
consorcio-equivalente-ultimo-acima = Contemplated in the last month, it is equivalent to an investment that yields { $indice } + { $taxa } a year.
consorcio-equivalente-nota = For the months in between, use the difference in the chart: the cash flow changes sign more than once and has no single rate.

## Leaving

consorcio-saida-titulo = If I leave
consorcio-saida-titulo-mes = If I leave in month { $mes }
consorcio-saida-pago = Paid until then
consorcio-saida-pct = { $valor } ({ $pct } of the credit)
consorcio-saida-taxas = Fees that do not come back
consorcio-saida-da-carta = { $pct } of the credit
consorcio-saida-volta = Comes back
consorcio-saida-quando = The amount comes back when the quota is drawn among the excluded members or, at the latest, at the end of the group (month { $mes }), corrected with the credit: about { $fim } if only at the end.

consorcio-avisos-titulo = Before deciding
