# Carteira › importação da Área do Investidor B3 e das notas de corretagem (PDF SINACOR): etapas,
# situação de cada linha, prévia e resultado (só no Brasil; docs/i18n-design.md). Termos oficiais
# (B3, SINACOR, IRRF, ISS, CPF, JCP) ficam no original. pt-BR é o idioma de origem.

## Peças comuns

b3-etapas = Etapas
b3-todas = Todas
b3-avisos = Avisos
b3-compra = Compra
b3-venda = Venda

## Relatórios, situação das linhas e regras

b3-relatorio-negociacao = Negociação
b3-relatorio-movimentacao = Movimentação
b3-relatorio-posicao = Posição
b3-status-nova = Nova
b3-status-nova-dica = será gravada
b3-status-duplicada = Duplicada
b3-status-duplicada-dica = já gravada antes: ignorada
b3-status-possivel-duplicada = Possível duplicada
b3-status-possivel-duplicada-dica = parecida com um lançamento feito à mão: só é gravada se você pedir
b3-status-sem-conta = Sem conta
b3-status-sem-conta-dica = a instituição não tem conta escolhida: não é gravada
b3-status-revisar = Revisar
b3-status-revisar-dica = precisa de aprovação (ex.: evento sem fator calculável)
b3-status-erro = Com erro
b3-status-erro-dica = não dá para gravar
b3-status-pendencia = Com pendência
b3-status-pendencia-dica = importa mesmo assim; falta a compra
b3-origem-liquidacao = Liquidação (data estimada)
b3-origem-leilao = Leilão de frações
b3-origem-subscricao = Subscrição exercida
b3-origem-atualizacao = Atualização da custódia
b3-origem-abertura = Posição de abertura
b3-regra-retrato = Retrato da custódia
b3-regra-opcao = Opção
b3-regra-termo = Termo
b3-regra-futuro = Futuro
b3-regra-mercado = Mercado não suportado
b3-regra-aluguel = Aluguel de ações
b3-regra-custodia = Transferência de custódia
b3-regra-liquidacao = Liquidação já importada
b3-regra-subscricao = Direito de subscrição
b3-regra-saldo = Atualização de saldo
b3-regra-manual = Evento a lançar à mão
b3-regra-repassado = Provento repassado
b3-regra-estorno = Estorno de provento
b3-regra-sem-valor = Sem valor
b3-regra-fracao = Fração
b3-regra-desconhecida = Movimentação desconhecida
b3-regra-invalida = Linha inválida
b3-posicao-confere = Confere
b3-posicao-diverge = Diverge
b3-posicao-fora = Fora da B3
b3-nota-nova-dica = será cadastrada com os custos rateados
b3-nota-completar = Completar custos
b3-nota-completar-dica = já existe sem custos (ex.: do relatório da B3): ganha os custos, o IRRF e o número da nota
b3-nota-duplicada-dica = já registrada com esta nota ou com custos: ignorada
b3-nota-sem-ativo = Sem ativo
b3-nota-sem-ativo-dica = ativo não identificado: escolha o ativo para gravar

## Importar da B3

b3-titulo = Importar da B3
b3-etapa-arquivos = Arquivos
b3-etapa-contas = Contas
b3-etapa-previa = Prévia
b3-etapa-resultado = Resultado
b3-periodo = { $de } a { $ate }
b3-origem-linha = { $aba } · linha { $linha }
b3-importados-toast = { $n ->
    [one] { $n } lançamento importado da B3
   *[other] { $n } lançamentos importados da B3
}
b3-nao-importar = Não importar
b3-sem-conta = sem conta
b3-importar-operacao = Importar operação { $n }
b3-importar-provento = Importar provento { $n }
b3-importar-evento = Importar evento { $n }
b3-gerar-previa = Gerar prévia
b3-importar-n =
    { $n ->
        [one] Importar { $n } lançamento
       *[other] Importar { $n } lançamentos
    }
b3-desfeita = Importação da B3 desfeita
b3-desfazer = Desfazer importação
b3-concluir = Concluir
b3-relatorios-area = Relatórios da Área do Investidor
b3-relatorios-dica = Negociação, movimentação e posição, em Excel (.xlsx) ou CSV. Envie os do mesmo período juntos: a posição confere o resultado. Os arquivos ficam só na memória do app até você importar.
b3-lendo = Lendo os relatórios…
b3-relatorios-escolhidos = Relatórios escolhidos
b3-tirar = Tirar { $arquivo }
b3-relatorios = Relatórios
b3-nenhum-reconhecido = nenhum reconhecido
b3-periodo-rotulo = Período
b3-instituicoes = Instituições
b3-abas = Abas
b3-aba-resumo = { $aba } ({ $tipo }, { $n } linhas)
b3-aba-ignorada = ignorada
b3-avisos-de = Avisos de { $arquivo }
b3-instituicao = Instituição
b3-conta-sugerida = conta sugerida pelo nome da instituição
b3-sem-conta-parecida = nenhuma conta parecida: escolha ou deixe de fora
b3-contas-texto = Escolha a conta de cada instituição do arquivo. A sugestão vem de uma importação anterior, da instituição cadastrada na conta ou do nome; se não houver conta, crie uma aqui mesmo. Instituições marcadas como “Não importar” ficam de fora.
b3-motivo-escolhida = escolhida por você
b3-motivo-salva = escolha salva da importação anterior
b3-motivo-mesma-instituicao = mesma instituição da conta
b3-motivo-nome = nome parecido
b3-motivo-criada = conta nova, criada com a importação
b3-conta-desconhecida = conta não encontrada
b3-criar-conta = Criar nova conta…
b3-tambem-como = também aparece como { $nomes }
b3-conta-b3 = conta na B3: { $contas }
b3-nova-conta-para = Conta nova para { $instituicao }
b3-nova-conta-nome = Nome da conta
b3-nova-conta-tipo = Tipo
b3-nova-conta-tipo-dica = corretora para ações, FII e Tesouro; banco ou cooperativa para RDB e CDB da própria instituição
b3-nova-conta-instituicao = Instituição
b3-nova-conta-abertura = Abertura
b3-resumo-conta = { $linhas } linhas: { $operacoes } operações, { $proventos } proventos, { $eventos } eventos
b3-resumo-linhas = { $linhas } linhas no arquivo
b3-resumo-ativos = Posição antes e depois da importação
b3-aba-abertura = Abertura
b3-abertura-texto = O arquivo começa depois do seu histórico: estas posições aparecem nos proventos, no retrato da custódia ou na posição da B3. Marque as que quiser lançar na véspera do arquivo, com o custo médio, e refaça a prévia.
b3-abertura-tabela = Posições de abertura sugeridas
b3-abertura-incluir = Incluir { $ativo }
b3-abertura-custo = Custo médio
b3-abertura-custo-de = Custo médio de { $ativo }
b3-abertura-evidencia = De onde vem
b3-abertura-aplicar = Refazer a prévia com as posições marcadas
b3-custo-operacao = Custo unitário da operação { $n }
b3-custo = Custo
b3-linhas = Linhas
b3-conta = Conta
b3-conta-para = Conta para { $instituicao }
b3-contas = Contas
b3-incluir-possiveis = Importar também os { $n } possíveis duplicados
b3-incluir-possiveis-dica = Mesma data, ativo e quantidade (ou valor) de um lançamento feito à mão.
b3-lancar-caixa = Lançar no caixa da corretora
b3-lancar-caixa-dica = Desligado (padrão): a B3 não informa o caixa nem as taxas da corretora; importe o extrato da conta à parte. Ligado: compras, vendas e proventos movimentam o caixa.
b3-secoes = Seções da prévia
b3-aba-ativos = Ativos
b3-aba-operacoes = Operações
b3-aba-proventos = Proventos
b3-aba-eventos = Eventos
b3-aba-ignoradas = Ignoradas
b3-aba-posicao = Posição
b3-ativos-texto =
    { $n ->
        [one] { $n } ativo a cadastrar. A classe vem da aba da posição, do final do código ou do nome; confira os marcados.
       *[other] { $n } ativos a cadastrar. A classe vem da aba da posição, do final do código ou do nome; confira os marcados.
    }
b3-ativos-tabela = Ativos da importação
b3-ativo = Ativo
b3-situacao = Situação
b3-cadastrar = Cadastrar
b3-ja-cadastrado = Já cadastrado
b3-conferir = Conferir
b3-classe = Classe
b3-classe-de = Classe de { $ativo }
b3-usar-cadastrado = Usar ativo já cadastrado
b3-ativo-cadastrado-para = Ativo cadastrado para { $ativo }
b3-cadastrar-novo = Não: cadastrar novo
b3-por-que = Por quê
b3-filtrar-operacoes = Filtrar operações por situação
b3-operacoes-tabela = Operações da importação
b3-importar = Importar
b3-data = Data
b3-tipo = Tipo
b3-qtd = Qtd.
b3-preco = Preço
b3-valor = Valor
b3-filtrar-proventos = Filtrar proventos por situação
b3-proventos-tabela = Proventos da importação
b3-pagamento = Pagamento
b3-bruto = Bruto
b3-liquido = Líquido
b3-filtrar-eventos = Filtrar eventos por situação
b3-eventos-tabela = Eventos corporativos da importação
b3-aprovar = Aprovar
b3-evento = Evento
b3-no-arquivo = No arquivo
b3-posicao-antes = Posição antes
b3-fator = Fator
b3-fator-do-evento = Fator do evento { $n }
b3-fator-exemplo = ex.: 0,1
b3-custo-acao = Custo por ação
b3-custo-acao-evento = Custo por ação do evento { $n }
b3-eventos-revisao = Eventos em revisão só são gravados se aprovados, com o fator (nova quantidade = antiga × fator; na bonificação, ações novas por ação, ex.: 0,1 = 10%).
b3-ignoradas-texto = Linhas que não viram lançamento, com a regra que as deixou de fora.
b3-ignoradas-tabela = Linhas ignoradas
b3-origem = Origem
b3-regra = Regra
b3-linha = Linha
b3-motivo = Motivo
b3-posicao-texto = Posição da B3 em { $data } × quantidade calculada pela carteira com esta importação: { $conferem } confere(m), { $divergem } diverge(m).
b3-posicao-tabela = Conferência com a posição da B3
b3-carteira = Carteira
b3-diferenca = Diferença
b3-resultado = Importados da B3: { $operacoes } operação(ões), { $proventos } provento(s) e { $eventos } evento(s); { $ativos } ativo(s) cadastrado(s). { $ignoradas } linha(s) ficaram de fora.
b3-linhas-erro = Linhas com erro
b3-pendencias-titulo = { $n ->
    [one] 1 venda ficou sem compra registrada
   *[other] { $n } vendas ficaram sem compra registrada
}
b3-pendencias-texto = A importação gravou as vendas como a B3 informou. Elas ficam fora do resultado até você informar a compra ou aceitar sem custo.
b3-pendencias-link = Ver em Carteira › Vendas
b3-corrigir-titulo = Posição que ainda não confere com a B3
b3-corrigir-linha = carteira { $carteira } · B3 { $b3 }
b3-corrigir-ver-operacoes = Ver operações deste ativo
b3-corrigir-registrar = Registrar o que falta
    .simples = Anotar o que falta
b3-linha-erro = Linha { $n } da prévia: { $mensagem }
b3-backup-antes = Backup antes
b3-backup-feito = feito
b3-backup-nao-precisou = não precisou
b3-desfazer-rotulo = Desfazer
b3-desfazer-como = pelo botão abaixo ou em Ajustes › Histórico

## Notas de corretagem

b3-notas-titulo = Importar notas de corretagem
b3-etapa-notas = Notas
b3-nota-aria = Nota { $nota }
b3-nota-titulo = Nota { $nota }
b3-sem-numero = sem número
b3-pregao = · pregão { $data }
b3-nota-arquivo = { $arquivo } · { $n } operação(ões)
b3-custo-liquidacao = Liquidação
b3-custo-registro = Registro
b3-custo-emolumentos = Emolumentos
b3-custo-corretagem = Corretagem
b3-custo-outras = Outras
b3-custo-total = Total de taxas
b3-liquido-nota = Líquido da nota
b3-liquido-calculado = Líquido calculado
b3-liquido-diferente = Líquido da nota ≠ líquido calculado: alguma linha da nota pode não ter sido lida. Confira as operações com a nota antes de gravar.
b3-avisos-nota = Avisos da nota { $nota }
b3-ativo-para = Ativo para { $titulo }
b3-ativo-cadastrado = Ativo cadastrado
b3-ou-codigo = ou o código
b3-codigo-para = Código para { $titulo }
b3-usar-codigo = Usar código
b3-voltar-automatico = Voltar ao automático
b3-notas-gravadas = { $n } operação(ões) gravada(s)
b3-ler-notas = Ler notas
b3-gravar-n = Gravar { $n } operação(ões)
b3-notas-desfeita = Importação das notas desfeita
b3-conta-corretora = Conta da corretora
b3-conta-corretora-dica = Notas SINACOR são de contas em reais. As operações vão para esta conta.
b3-notas-pdf = Notas de corretagem (PDF)
b3-notas-pdf-dica = Uma ou mais notas no padrão SINACOR. Os arquivos ficam só na memória do app até você gravar.
b3-arquivos-escolhidos = Arquivos escolhidos
b3-lendo-notas = Lendo as notas…
b3-arquivos = Arquivos
b3-notas-lidas = Notas lidas
b3-arquivos-nao-lidos = Arquivos não lidos
b3-senha-pdf = Senha do PDF
b3-senha-pdf-dica = Muitas corretoras usam os 3 primeiros dígitos do CPF do titular. A senha só abre os arquivos agora: não é guardada.
b3-abrir-senha = Abrir com a senha
b3-nada-gravado = Nada é gravado enquanto algum arquivo não puder ser lido; tire o arquivo da lista (Voltar) ou resolva o problema.
b3-nao-identificados = Ativos não identificados
b3-nao-identificados-texto = A nota traz o nome do pregão, não o código. Escolha o ativo de cada título ou informe o código (ele é cadastrado ao gravar); sem isso, as operações dele ficam de fora.
b3-inconsistencias = Inconsistências que não impedem gravar
b3-inconsistencia = { $data } · { $ativo }: { $aviso }. Grava assim mesmo; confira depois na carteira.
b3-agrupar = Agrupar execuções da mesma ordem
b3-agrupar-dica = A corretora parte uma ordem em várias execuções. Ligado (padrão): as do mesmo título, lado e mercado na nota viram uma operação com o preço médio e os custos somados.
b3-notas-operacoes-tabela = Operações das notas
b3-gravar = Gravar
b3-gravar-operacao = Gravar operação { $n }
b3-nota = Nota
b3-execucoes = { $n } execuções
b3-titulo-coluna = Título
b3-cadastra = cadastra { $ativo } · { $nome }
b3-corrigido = corrigido por você
b3-corrigir-ativo = Corrigir ativo
b3-taxas = Taxas
b3-notas-lancar-caixa-dica = Desligado (padrão): o extrato da conta costuma ser importado à parte, e lançar aqui duplicaria o caixa. Ligado: cada operação nova cria a saída ou entrada na conta.
b3-notas-resultado = { $novas } operação(ões) nova(s) e { $completadas } completada(s) com os custos em { $conta }; { $ignoradas } ficaram de fora.
b3-ativos-cadastrados = Ativos cadastrados
