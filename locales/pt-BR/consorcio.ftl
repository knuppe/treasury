# Calculadoras › Consórcio × investir × financiar (docs/calculators.md, só Brasil): os números de
# uma proposta de consórcio contra investir a mesma parcela e contra financiar. Texto neutro:
# números lado a lado, o caminho de menor custo com os números dados e o ponto de virada, sem
# recomendar produto. Os avisos fixos do resultado
# ficam em nucleo-consorcio.ftl. pt-BR é o idioma de origem.

## Entradas

consorcio-tipo = Tipo do bem
consorcio-tipo-imovel = Imóvel
consorcio-tipo-carro = Automóvel
consorcio-tipo-moto = Moto
consorcio-tipo-outro = Outro
consorcio-valor = Valor do bem
consorcio-valor-dica = O preço de hoje, igual ao valor da carta de crédito.
consorcio-prazo = Prazo do grupo (meses)
consorcio-taxa-adm = Taxa de administração total (%)
consorcio-taxa-adm-dica = O total do contrato, não a taxa ao ano.
consorcio-guardado = Quanto tenho guardado hoje
consorcio-guardado-dica = Entra investido no caminho "investir" e como entrada no financiamento.
consorcio-rendimento = Quanto meu dinheiro rende ao ano (%)
consorcio-rendimento-dica = Antes do imposto.
consorcio-rendimento-media = Usar média de 10 anos do CDI
consorcio-rendimento-media-dica = Média do CDI em 10 anos: { $taxa } ao ano (até { $data })
consorcio-usar-media = Usar média do Banco Central
consorcio-media-prazo = Média do Banco Central em { $data }: { $meses } meses
consorcio-media-taxa = Média do Banco Central em { $data }: { $taxa }

consorcio-aluguel = Aluguel que pago hoje
consorcio-aluguel-dica = Deixe zero se não paga aluguel. Conta como custo enquanto o imóvel não chega.

## O que a conta está supondo (o que a pessoa não informou vem das médias oficiais)

consorcio-premissas = O que a conta está supondo
consorcio-premissas-dica = Tem uma proposta em mãos? Troque estes números pelos dela.
consorcio-premissa-prazo = Prazo do grupo
consorcio-premissa-prazo-valor =
    { $meses ->
        [one] { $meses } mês
       *[other] { $meses } meses
    }
consorcio-premissa-taxa = Taxa de administração
consorcio-premissa-taxa-valor = { $taxa } no total
consorcio-premissa-rendimento = Seu dinheiro rende
consorcio-premissa-ao-ano = { $taxa } ao ano
consorcio-premissa-indice = Carta e preço do bem sobem
consorcio-premissa-financiamento = Financiamento
consorcio-premissa-financiamento-valor = { $taxa } ao ano em { $meses } meses
consorcio-premissa-espera = Enquanto espera
consorcio-premissa-espera-valor = { $valor } por mês
consorcio-fonte-media = média do Banco Central em { $data }
consorcio-fonte-cdi = CDI em { $data }
consorcio-fonte-cdi-media = média do CDI em 10 anos, até { $data }
consorcio-fonte-indice = { $nome } de 12 meses até { $data }
consorcio-fonte-voce = informado por você
consorcio-fonte-padrao = valor padrão
consorcio-ajustar = Ajustar os números
consorcio-detalhes = Ver a conta em detalhe

## Mais opções

consorcio-grupo-contrato = Contrato
consorcio-reserva = Fundo de reserva total (%)
consorcio-reserva-dica = Está no contrato, junto da taxa de administração.
consorcio-seguro = Seguro por mês (% da carta)
consorcio-seguro-dica = Seguro de vida ou prestamista cobrado com a parcela, se houver.
consorcio-antecipacao = Taxa antecipada (% da carta)
consorcio-antecipacao-dica = Parte da taxa de administração cobrada na entrada. Sai do total das parcelas.
consorcio-indice = Correção da carta ao ano (%)
consorcio-indice-dica = O índice do contrato. A conta usa o mesmo para o preço do bem.
consorcio-indice-12m = { $nome } 12 meses
consorcio-indice-10a = { $nome } 10 anos
consorcio-indice-usar = Usar { $nome }: { $taxa } ao ano (até { $data })
consorcio-indice-generico = o índice do contrato
consorcio-grupo-dinheiro = Meu dinheiro
consorcio-grupo-lance = Lance
consorcio-grupo-lance-dica = Supõe que o lance vence no mês da contemplação escolhido no gráfico.
consorcio-lance-livre = Lance livre (% da carta)
consorcio-lance-livre-dica = Pago com dinheiro seu. O FGTS pode ser usado em consórcio de imóvel.
consorcio-lance-embutido = Lance embutido (% da carta)
consorcio-lance-embutido-dica = Sai da própria carta: o crédito recebido fica menor.
consorcio-lance-modo = O lance abate
consorcio-lance-prazo = O prazo
consorcio-lance-parcela = A parcela
consorcio-grupo-meu = Meu grupo
consorcio-grupo-meu-dica = Números da ata da assembleia, para a chance de sorteio. Em branco, a conta usa a parcela de contemplações por sorteio divulgada pelo Banco Central.
consorcio-cotas = Cotas ainda não contempladas
consorcio-sorteios = Contemplações por sorteio, por mês
consorcio-lances = Contemplações por lance, por mês
consorcio-grupo-financiamento = Financiamento
consorcio-fin-cet = Custo efetivo total ao ano (%)
consorcio-fin-cet-dica = O CET da proposta do banco, com juros, seguros e tarifas.
consorcio-fin-prazo = Prazo do financiamento (meses)
consorcio-fin-entrada = Entrada
consorcio-fin-entrada-dica = Em branco: usa o que você tem guardado.
consorcio-grupo-espera = Esperar custa
consorcio-grupo-espera-dica = Quanto você gasta por mês enquanto não tem o bem. É o que dá valor a uma contemplação cedo.
consorcio-espera = Aluguel ou outro custo por mês
consorcio-espera-usar = Usar o aluguel da família
consorcio-espera-usar-dica = Média dos últimos meses na categoria Aluguel: { $valor }
consorcio-horizonte = Horizonte (anos)
consorcio-horizonte-dica = Nunca menor que o prazo do grupo e do financiamento.
consorcio-imposto = Imposto sobre o rendimento
consorcio-imposto-regressivo = Tabela regressiva
consorcio-imposto-isento = Isento
consorcio-grupo-saida = Se eu desistir
consorcio-grupo-saida-dica = Preencha o mês para ver quanto volta e quando.
consorcio-saida-mes = Desisto no mês
consorcio-saida-multa = Multa do contrato (%)
consorcio-saida-multa-dica = Sobre o valor a devolver, se o contrato tiver.

## Resultado: os três caminhos

consorcio-caminho-consorcio = Consórcio, contemplado no mês { $mes }
consorcio-caminho-investir = Investir e comprar à vista
consorcio-caminho-financiar = Financiar hoje
consorcio-custo-hoje = custo em dinheiro de hoje
consorcio-menor-custo = Menor custo
consorcio-maior-custo = Maior custo
consorcio-veredito = Com estes números e a contemplação no mês { $mes }, o menor custo é { $melhor }: { $valor } a menos que { $segundo }.
consorcio-nome-consorcio = o consórcio
consorcio-nome-investir = investir e comprar à vista
consorcio-nome-financiar = financiar hoje
consorcio-tenho-o-bem = Tenho o bem
consorcio-bem-hoje = Hoje
consorcio-bem-mes = No mês { $mes }
consorcio-bem-nunca = Não alcança no horizonte
consorcio-preco-na-compra = Preço do bem na compra
consorcio-primeira-parcela = Primeira parcela
consorcio-ultima-parcela = Última parcela
consorcio-parcelas = Parcelas pagas
consorcio-tabela = Os três caminhos, lado a lado
consorcio-coluna-consorcio = Consórcio
consorcio-coluna-investir = Investir
consorcio-coluna-financiar = Financiar
consorcio-total-pago = Total pago
consorcio-custo-espera = Custo de esperar
consorcio-lance-pago = Lance pago
consorcio-credito-recebido = Crédito recebido
consorcio-completa = Você completa
consorcio-como = Custo em dinheiro de hoje: tudo o que sai do bolso em cada caminho, mais o custo de esperar, trazido para hoje a { $taxa } ao ano (o rendimento líquido do seu dinheiro). Os três caminhos terminam com o mesmo bem, então menor é melhor.

## Ponto de virada

consorcio-virada-titulo = Ponto de virada
consorcio-virada-investir-ate = Com estes números, o consórcio custa menos que investir se a contemplação sair até o mês { $mes }.
consorcio-virada-investir-entre = Com estes números, o consórcio custa menos que investir se a contemplação sair entre os meses { $de } e { $ate }.
consorcio-virada-investir-todos = Com estes números, o consórcio custa menos que investir em qualquer mês de contemplação.
consorcio-virada-investir-nenhum = Com estes números, o consórcio custa mais que investir em qualquer mês de contemplação.
consorcio-virada-financiar-ate = O consórcio custa menos que financiar se a contemplação sair até o mês { $mes }.
consorcio-virada-financiar-entre = O consórcio custa menos que financiar se a contemplação sair entre os meses { $de } e { $ate }.
consorcio-virada-financiar-todos = O consórcio custa menos que financiar em qualquer mês de contemplação.
consorcio-virada-financiar-nenhum = O consórcio custa mais que financiar em qualquer mês de contemplação.
consorcio-chance = Quem não dá lance tem cerca de { $chance } de chance de ser sorteado até o mês { $mes }.

## Gráfico

consorcio-grafico-titulo = Diferença conforme o mês da contemplação
consorcio-grafico-leitura = Acima de zero, o consórcio custa menos que a alternativa. Abaixo, custa mais. Valores em dinheiro de hoje.
consorcio-grafico-investir = Contra investir
consorcio-grafico-financiar = Contra financiar
consorcio-grafico-sorteio = Chance de sorteio até aqui
consorcio-grafico-mes = Contemplado no mês { $mes }
consorcio-grafico-nota = Positivo: o consórcio custa menos.
consorcio-grafico-reto = Sem lance e sem custo de esperar, o mês da contemplação não muda esta conta: a diferença é a mesma em qualquer mês, então não há curva para desenhar.
consorcio-grafico-reto-dica = Para ver a diferença mês a mês, informe quanto custa esperar pelo bem (um aluguel, por exemplo) ou um lance.
consorcio-grafico-degraus = Os degraus a cada 12 meses são a correção anual da carta: o lance é uma parte da carta, então fica maior depois de cada reajuste.
consorcio-mes-escolhido = Mês da contemplação: { $mes } de { $total }
consorcio-mes-menos = custa { $valor } a menos que
consorcio-mes-mais = custa { $valor } a mais que
consorcio-mes-igual = custa o mesmo que
consorcio-mes-resumo = Contemplado no mês { $mes }, o consórcio { $investir } investir a mesma parcela. Chance de sorteio até esse mês, sem lance: cerca de { $chance }.
consorcio-mes-resumo-financiar = E { $financiar } financiar.

## A corrida

consorcio-corrida-titulo = Investindo a mesma parcela
consorcio-corrida-mes = Você compra o bem à vista no mês { $mes } de { $prazo }. A chance de ser sorteado antes disso, sem lance, é de cerca de { $chance }.
consorcio-corrida-hoje = O que você tem guardado já compra o bem à vista hoje.
consorcio-corrida-nao = O saldo não alcança o preço dentro do horizonte. No mês { $prazo }, o fim do grupo, você teria { $saldo } para uma carta de { $carta }.

## Custo equivalente

consorcio-equivalente-titulo = Quanto custa, nos dois extremos
consorcio-equivalente-primeiro = Contemplado no primeiro mês, este consórcio equivale a um empréstimo que custa { $indice } + { $taxa } ao ano.
consorcio-equivalente-primeiro-abaixo = Contemplado no primeiro mês, este consórcio equivale a um empréstimo que custa { $indice } − { $taxa } ao ano.
consorcio-equivalente-ultimo = Contemplado no último mês, equivale a uma aplicação que rende { $indice } − { $taxa } ao ano.
consorcio-equivalente-ultimo-acima = Contemplado no último mês, equivale a uma aplicação que rende { $indice } + { $taxa } ao ano.
consorcio-equivalente-nota = Para os meses do meio vale a diferença em reais do gráfico: o fluxo muda de sinal mais de uma vez e não tem uma taxa única.

## Desistência

consorcio-saida-titulo = Se eu desistir
consorcio-saida-titulo-mes = Se eu desistir no mês { $mes }
consorcio-saida-pago = Pago até lá
consorcio-saida-pct = { $valor } ({ $pct } da carta)
consorcio-saida-taxas = Taxas que não voltam
consorcio-saida-da-carta = { $pct } da carta
consorcio-saida-volta = Volta
consorcio-saida-quando = O valor volta quando a cota é sorteada entre os excluídos ou, no mais tardar, no fim do grupo (mês { $mes }), corrigido pela carta: cerca de { $fim } se for só no fim.

consorcio-avisos-titulo = Antes de decidir
