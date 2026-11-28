# Reforma tributária do consumo no Brasil (interface): o cartão do calendário e o do imposto
# destacado nas notas na tela Impostos, o selo do tratamento nos cupons e na tela Consumo, e o
# cashback. Só aparece em cofre do Brasil. Sem previsão de preço e sem juízo de valor.
# pt-BR é o idioma de origem. CBS, IBS, Imposto Seletivo, ICMS, ISS, CadÚnico e NCM ficam
# como estão em qualquer idioma.

reforma-titulo = Reforma tributária: o que muda e quando
reforma-texto = A troca dos impostos sobre o consumo vai de 2026 a 2033. Cada passo traz a lei de onde saiu.
reforma-carregando = Carregando o calendário…
reforma-hoje = Hoje vale
reforma-em-ano = Em { $ano } vale
reforma-cbs = CBS
reforma-ibs = IBS
reforma-soma = CBS + IBS na alíquota cheia
reforma-icms-iss = ICMS e ISS
reforma-icms-iss-valor = { $fator }% das alíquotas de cada lei
reforma-icms-iss-extintos = extintos
reforma-sem-aliquota = ainda não definida
reforma-status-law = em lei
reforma-status-provisional = provisório
reforma-status-undefined = não definido
reforma-marco-vale = já vale
reforma-calendario = Calendário
reforma-aberto-titulo = O que ainda não foi definido
reforma-fontes = Fontes
reforma-tabelas = Tabelas de classificação da Receita Federal (calculadora de tributos { $versao }, de { $data }), sob licença MIT.
reforma-base-legal = Base legal: { $texto }
reforma-dados-de = Dados de { $data }

## Imposto destacado nas notas
reforma-destacado-titulo = Destacado nas notas
reforma-destacado-texto = CBS, IBS e Imposto Seletivo escritos nas notas lidas do período. Já fazem parte do imposto dos cupons acima; não se somam à estimativa.
reforma-destacado-notas = Notas com imposto destacado
reforma-destacado-total = Total destacado
reforma-destacado-do-pago = { $pct } do que essas compras custaram
reforma-seletivo = Imposto Seletivo
reforma-devolvido = Devolvido na própria nota
reforma-destacado-vazio = Nenhuma nota lida no período traz CBS ou IBS destacados. O arquivo XML da nota (o que a loja manda por e-mail) é o que traz esses valores.

## Tratamento de um grupo ou de um item
reforma-coluna = Na reforma
reforma-coluna-dica = Como a CBS e o IBS tratam o que cai neste grupo
reforma-seletivo-all = Tem Imposto Seletivo.
reforma-seletivo-some = Parte dos itens tem Imposto Seletivo.
reforma-cashback-utilities = Cashback de 100% da CBS para famílias do CadÚnico.
reforma-cashback-other = Cashback de 20% da CBS para famílias do CadÚnico.
reforma-cashback-none = Sem cashback.
reforma-origem-document = Pela classificação escrita na nota.
reforma-origem-ncm = Pelo código NCM do produto.
reforma-origem-category = Provável, pela categoria do produto.
reforma-origem-group = Faixa possível para o grupo.
reforma-anexo = Anexo { $anexo } da LC 214/2025

## Na revisão da compra (nota que destaca os impostos novos)
reforma-nota-destacado = Destacado na nota: CBS { $cbs }, IBS { $ibs }.
reforma-nota-seletivo = Imposto Seletivo { $valor }.
reforma-nota-devolvido = Devolvido na própria nota (cashback): { $valor }.
reforma-item-destacado = CBS { $cbs } · IBS { $ibs }
reforma-item-seletivo = Imposto Seletivo { $valor }
reforma-nota-misto = (o destacado na nota mais a estimativa do que segue embutido no preço)

## Cashback
reforma-cashback-titulo = Cashback de impostos
reforma-cashback-texto = Famílias do CadÚnico com renda de até meio salário mínimo por pessoa recebem de volta parte da CBS das compras com nota e CPF, a partir de janeiro de 2027, e do IBS a partir de 2029.
reforma-cashback-pergunta = A família está no CadÚnico?
reforma-cashback-sim = Sim
reforma-cashback-nao = Não
reforma-cashback-nao-sei = Não sei
reforma-cashback-renda = Renda por pessoa lançada aqui
reforma-cashback-renda-dica = média de { $de } a { $ate }, { $pessoas } na família
reforma-cashback-limite = Limite: meio salário mínimo de { $ano }
reforma-cashback-dentro = dentro do limite
reforma-cashback-acima = acima do limite
reforma-cashback-sem-renda = Sem renda lançada nos últimos três meses: o app não consegue comparar com o limite.
reforma-cashback-pode = A família pode ter direito, se estiver no CadÚnico. Quem decide é o cadastro oficial.
reforma-cashback-de-lado = Com a resposta "Não", o app deixa o cashback de lado. Dá para mudar a resposta quando quiser.
reforma-cashback-acima-texto = A renda lançada aqui passa do limite. Se a família está no CadÚnico mesmo assim, responda "Sim" para ver os valores.
reforma-cashback-recebido = Recebido em { $ano }
reforma-cashback-indicado = Indicado pelas notas lidas
reforma-cashback-notas-cpf = Notas com CPF que contam
reforma-cashback-na-nota = Devolvido na própria nota
reforma-cashback-sem-cpf = Notas sem CPF, que não contam
reforma-cashback-sem-cpf-valor = { $notas } (deixaram de indicar { $valor })
reforma-cashback-sem-categoria = Para registrar o que entrar, adicione a categoria "Cashback de tributos (CBS e IBS)" em Ajustes › Categorias.
reforma-cashback-erro = Não deu para salvar a resposta
reforma-nota-sem-cpf = Nota sem consumidor identificado: esta compra não conta para o cashback.

## Tela Consumo
reforma-consumo-titulo = As compras do mês na reforma tributária
reforma-consumo-texto = Como a CBS e o IBS tratam os itens das compras do mês.
reforma-consumo-zero = Alíquota zero
reforma-consumo-reduzida = Alíquota reduzida
reforma-consumo-cheia = Alíquota cheia
reforma-consumo-incerto = Depende do produto
reforma-consumo-da-nota = { $pct } do valor classificado tem o tratamento tirado da própria nota. O resto é o provável pela categoria do produto.
reforma-consumo-destacado = Destacado nas notas do mês: CBS { $cbs }, IBS { $ibs }, Imposto Seletivo { $seletivo }.
reforma-consumo-seletivo = { $valor } em itens com Imposto Seletivo, que não geram cashback.
reforma-produto = Na reforma tributária
reforma-preco-sem-imposto = Sem imposto destacado

## Quem trabalha por conta própria ou recebe aluguel
reforma-negocio-titulo = Trabalho por conta própria e aluguéis
reforma-negocio-mei = MEI: continua com o valor fixo mensal; teto de { $valor } em { $ano }.
reforma-negocio-nano = Quem fatura até { $valor } em { $ano } sem ser MEI fica fora da CBS e do IBS (motoristas e entregadores de aplicativo, até { $motoristas }).
reforma-negocio-aluguel = Aluguéis: a pessoa física só vira contribuinte de CBS e IBS se recebeu mais de { $valor } no ano anterior e tinha mais de { $imoveis } imóveis alugados.
