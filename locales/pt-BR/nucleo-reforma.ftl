# Reforma tributária do consumo no Brasil (núcleo, `tax_burden::reform`): o calendário de 2026
# a 2033, os tratamentos da CBS e do IBS, o Imposto Seletivo, o cashback e o que ainda não foi
# definido. Só aparece em cofre do Brasil. Os textos dizem o que a lei diz, sem prever preço e
# sem juízo de valor. pt-BR é o idioma de origem.
#
# Ficam como estão em qualquer idioma: CBS, IBS, Imposto Seletivo, ICMS, ISS, PIS, Cofins, IPI,
# CadÚnico, MEI, NCM, NFC-e, SEFAZ, TCU, e as bases legais.

nucleo-reforma-erro-brasil = a reforma tributária do consumo só vale para famílias que moram no Brasil
nucleo-reforma-erro-ncm = informe um NCM com pelo menos quatro dígitos
nucleo-reforma-erro-categoria = categoria não encontrada
nucleo-reforma-erro-sem-alvo = informe a classificação da nota, o NCM, o produto, a categoria ou o grupo de consumo
nucleo-reforma-aviso = Resumo da reforma tributária do consumo feito a partir das leis e das tabelas oficiais da Receita Federal. É informação, não orientação fiscal. Alíquotas que ainda dependem do Senado, do Congresso ou de regulamento aparecem como provisórias ou não definidas.

## Tratamentos da CBS e do IBS
nucleo-reforma-tratamento-not-taxed = fora da CBS e do IBS
nucleo-reforma-tratamento-exempt = isento
nucleo-reforma-tratamento-zero = alíquota zero
nucleo-reforma-tratamento-reduced-80 = alíquota reduzida em 80%
nucleo-reforma-tratamento-reduced-70 = alíquota reduzida em 70%
nucleo-reforma-tratamento-reduced-60 = alíquota reduzida em 60%
nucleo-reforma-tratamento-reduced-50 = alíquota reduzida em 50%
nucleo-reforma-tratamento-reduced-40 = alíquota reduzida em 40%
nucleo-reforma-tratamento-reduced-30 = alíquota reduzida em 30%
nucleo-reforma-tratamento-fuel = valor fixo por litro ou quilo
nucleo-reforma-tratamento-financial = regime dos serviços financeiros
nucleo-reforma-tratamento-standard = alíquota cheia
nucleo-reforma-tratamento-faixa = de { $de } a { $ate }

## Calendário
nucleo-reforma-marco-teste = Ano de teste
nucleo-reforma-marco-teste-detalhe = CBS de 0,9% e IBS de 0,1% só para testar os sistemas. O valor é compensado com PIS e Cofins e não muda o que a família paga.
nucleo-reforma-marco-cbs = A CBS passa a valer
nucleo-reforma-marco-cbs-detalhe = A CBS substitui o PIS e a Cofins, que deixam de existir. O IPI vai a zero, menos para o que tem produção incentivada na Zona Franca de Manaus. O IBS é cobrado a 0,1%. O ICMS e o ISS continuam inteiros.
nucleo-reforma-marco-cashback-cbs = Começa o cashback da CBS
nucleo-reforma-marco-cashback-cbs-detalhe = Famílias do CadÚnico com renda de até meio salário mínimo por pessoa recebem de volta parte da CBS das compras feitas a partir deste mês, com nota e CPF.
nucleo-reforma-marco-seletivo = Começa o Imposto Seletivo
nucleo-reforma-marco-seletivo-detalhe = Imposto sobre cigarros, bebidas alcoólicas, bebidas açucaradas, veículos, embarcações, aeronaves e apostas. Em 2027 as alíquotas repetem o IPI de hoje, por medida provisória.
nucleo-reforma-marco-transicao = ICMS e ISS caem para { $fator }%
nucleo-reforma-marco-transicao-detalhe = As alíquotas do ICMS e do ISS passam a { $fator }% do que cada lei prevê, e o IBS sobe na mesma medida.
nucleo-reforma-marco-cashback-ibs = Começa o cashback do IBS
nucleo-reforma-marco-cashback-ibs-detalhe = A devolução passa a incluir o IBS das compras feitas a partir deste mês.
nucleo-reforma-marco-completo = Modelo novo completo
nucleo-reforma-marco-completo-detalhe = O ICMS e o ISS deixam de existir. Sobre o consumo ficam a CBS, o IBS e o Imposto Seletivo.

nucleo-reforma-periodo-teste = Teste da CBS e do IBS
nucleo-reforma-periodo-cbs = CBS em vigor, IBS a 0,1%
nucleo-reforma-periodo-transicao = Troca do ICMS e do ISS pelo IBS
nucleo-reforma-periodo-completo = CBS, IBS e Imposto Seletivo

## O que ainda não foi definido
nucleo-reforma-aberto-senado-cbs = A alíquota de referência da CBS de 2027 foi calculada pelo TCU em 11,3% e espera a resolução do Senado. Sem resolução, vale o cálculo do TCU.
nucleo-reforma-aberto-mp-seletivo = As alíquotas do Imposto Seletivo de 2027 vieram por medida provisória, que o Congresso ainda vai votar e pode mudar.
nucleo-reforma-aberto-seletivo-2028 = As alíquotas do Imposto Seletivo de 2028 em diante dependem de uma lei que ainda não existe.
nucleo-reforma-aberto-ato-cashback = O limite do cashback por família, o calendário de pagamento e a regra para compras em empresas do Simples dependem de ato da Receita Federal.
nucleo-reforma-aberto-ibs-referencia = As alíquotas do IBS de 2029 em diante ainda não foram fixadas. As estimativas oficiais para a soma de CBS e IBS ficam em torno de 28%.
nucleo-reforma-aberto-consulta-nfce = Ainda não se sabe como a página de consulta da NFC-e de cada SEFAZ vai mostrar a CBS, o IBS e o Imposto Seletivo. O arquivo XML da nota já traz esses valores.

## Imposto Seletivo (regras provisórias de 2027)
nucleo-reforma-seletivo-bebidas-acucaradas = Bebidas açucaradas
nucleo-reforma-seletivo-cerveja = Cerveja
nucleo-reforma-seletivo-vinho = Vinhos e fermentados
nucleo-reforma-seletivo-vermute = Vermutes
nucleo-reforma-seletivo-cachaca = Cachaça
nucleo-reforma-seletivo-destilados = Demais destilados
nucleo-reforma-seletivo-cigarros = Cigarros
nucleo-reforma-seletivo-fumo = Outros produtos de fumo
nucleo-reforma-seletivo-veiculos = Veículos
nucleo-reforma-seletivo-embarcacoes = Embarcações
nucleo-reforma-seletivo-aeronaves = Aeronaves
nucleo-reforma-seletivo-apostas = Loterias e apostas

## Cashback
nucleo-reforma-cashback-nota-cadunico = O app não consulta o CadÚnico. A renda por pessoa é a lançada aqui nos últimos três meses completos; quem decide o direito é o cadastro oficial.
nucleo-reforma-cashback-nota-inicio = O cashback da CBS vale para compras a partir de janeiro de 2027, e o do IBS a partir de janeiro de 2029.
nucleo-reforma-cashback-nota-limite = O valor indicado pelas notas é só uma referência: o limite por família e o calendário de pagamento dependem de ato da Receita Federal.
nucleo-reforma-cashback-nota-contas = Nas contas de luz, água, esgoto, gás encanado e telefone, a devolução vem como desconto na própria conta e não aparece aqui.
nucleo-reforma-cashback-nota-sem-cpf = Há notas sem consumidor identificado: elas não contam para o cashback. Peça a nota com CPF.
