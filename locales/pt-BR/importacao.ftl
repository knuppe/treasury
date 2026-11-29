# Importação: janela única de importação, assistente de extrato (OFX, CSV e fatura em PDF), aba
# Importações e aviso da pasta Downloads (docs/i18n-design.md). pt-BR é o idioma de origem.
# Os nomes oficiais dos importadores só do Brasil (Área do Investidor B3, notas SINACOR, CPF)
# ficam como estão em qualquer idioma.

## Janela única de importação

importacao-arquivos-titulo = Importar arquivos
importacao-arquivos-descricao = Extratos OFX ou CSV, faturas de cartão e notas de corretagem em PDF, cupons fiscais (foto, PDF ou XML), relatórios da Área do Investidor B3 e fotos de comprovantes. O Treasury reconhece o arquivo no computador e abre o importador certo; a IA só entra no que ele não lê.
importacao-lendo-arquivos = Lendo os arquivos…
importacao-soltar = Solte os arquivos aqui ou clique para escolher
importacao-formatos = OFX, QFX, CSV, PDF, XML, XLSX, XLS ou ODS · imagens PNG, JPEG ou HEIC (lidas no computador)
importacao-email-dica = Recebe extratos e faturas por e-mail? { $link } e eles chegam sozinhos para revisar.
importacao-email-link = Configure o e-mail de ingestão

importacao-tipo-extratos = Extratos e faturas
importacao-tipo-notas = Notas de corretagem
importacao-tipo-b3 = Área do Investidor B3
importacao-tipo-operacoes = Operações de investimento (CSV)
importacao-tipo-previdencia = Extratos de previdência
importacao-tipo-imagens = Outras imagens (para o agente de IA)
importacao-tipo-anotacoes = Anotações rápidas (um gasto por linha)
importacao-tipo-cupons = Cupons fiscais e notas de compra
importacao-tipo-comprovantes = Comprovantes de pagamento e boletos
importacao-lendo-imagem = lendo no computador (QR e texto)…
importacao-cupom-qr = Cupom fiscal com QR: abre a nota na consulta oficial da SEFAZ
importacao-imagem-nao-lida = Não deu para ler a imagem no computador
importacao-revisar-compra = Revisar compra
importacao-registrar-agente = Registrar com o agente
importacao-agente-comprovantes = { $n ->
    [one] Registre este comprovante ou boleto no Treasury (lançamento ou conta a pagar).
   *[other] Registre estes { $n } comprovantes ou boletos no Treasury (lançamentos ou contas a pagar).
}
importacao-botao-topo = Importar
importacao-botao-topo-dica = Importar arquivos: extratos, faturas, notas, cupons, relatórios da B3 e imagens
importacao-tipo-desconhecidos = Não reconhecidos

importacao-importar = Importar
importacao-importar-notas = { $n ->
        [1] Importar nota
       *[other] Importar { $n } notas
    }
importacao-importar-b3 = Importar da B3
importacao-opcsv-importar = Importar operações
importacao-opcsv-como-operacoes = São operações de investimento
importacao-importar-agente = Importar com o agente
importacao-previdencia-dica = Importe na aba Previdência do ativo, em Ativos.
importacao-anexar-agente = Anexar ao agente
importacao-motor-imagens = Configure um motor de IA em Agente › Configurar para ler imagens.
importacao-analisar-ia = Analisar com IA
importacao-motor-analisar = Configure um motor de IA em Agente › Configurar para analisar estes arquivos.
importacao-fatura-cartao = É fatura de cartão
importacao-tirar = Tirar { $nome }

# Texto que vai pronto para o agente de IA, com os nomes dos arquivos.
importacao-agente-analisar = { $n ->
        [1] Analise o arquivo anexado ({ $nomes }) e me ajude a cadastrar no Treasury o que encontrar.
       *[other] Analise os arquivos anexados ({ $nomes }) e me ajude a cadastrar no Treasury o que encontrar.
    }

importacao-n-lixeira = { $n ->
        [one] { $n } arquivo de Downloads foi para a Lixeira
       *[other] { $n } arquivos de Downloads foram para a Lixeira
    }
importacao-erro-lixeira = Não foi possível apagar de Downloads

## Aviso da pasta Downloads

importacao-downloads-regiao = Arquivos novos em Downloads
importacao-downloads-titulo = { $n ->
        [1] Novo arquivo em Downloads
       *[other] { $n } arquivos novos em Downloads
    }
importacao-downloads-dispensar = Dispensar { $nome }
importacao-downloads-apagar = Apagar de Downloads depois de importar
importacao-downloads-importar = { $n ->
        [1] Importar
       *[other] Importar { $n }
    }
importacao-downloads-agora-nao = Agora não
importacao-erro-apagar-arquivo = Não foi possível apagar o arquivo.
importacao-erro-ler-arquivo = Não foi possível ler o arquivo.
importacao-erro-nao-encontrado = { $nome }: arquivo não encontrado

## Aba Importações

importacao-importacoes = Importações
importacao-col-quando = Quando
importacao-col-arquivo = Arquivo
importacao-col-conta = Conta
importacao-col-inseridos = Inseridos
importacao-col-duplicados = Duplicados
importacao-col-erros = Erros
importacao-col-acoes = Ações
importacao-erro-linha = linha { $linha }: { $mensagem }
importacao-ver-lancamentos = Ver lançamentos
importacao-desfeita = Importação desfeita
importacao-erro-desfazer = Não foi possível desfazer
importacao-desfazer = Desfazer
importacao-importar-extrato = Importar extrato
importacao-vazio-kicker = Nenhuma importação
importacao-vazio-titulo = Traga o extrato do banco
importacao-vazio-descricao = OFX ou CSV de conta e de cartão, com detecção de duplicados e as suas regras de categorização.

## Assistente de extrato: etapas e arquivo

importacao-etapas = Etapas
importacao-etapa-arquivo = Arquivo
importacao-etapa-leitura = Leitura
importacao-etapa-previa = Prévia
importacao-conta-destino = Conta de destino
importacao-escolha-conta = Escolha a conta…
importacao-escolha-conta-destino = Escolha a conta de destino
importacao-arquivo-banco = Arquivo do banco
importacao-arquivo-banco-dica = OFX (extrato ou fatura) ou CSV. O arquivo fica só na memória do app até você confirmar.
importacao-lendo-arquivo = Lendo o arquivo…
importacao-gerar-previa = Gerar prévia

## Leitura: conta reconhecida pelo OFX

importacao-ofx-lembrada = Conta lembrada da última importação deste arquivo.
importacao-ofx-lembrada-trocada = Conta lembrada da última importação deste arquivo (trocada da escolhida antes).
importacao-ofx-reconhecida = Reconhecida pelo banco, agência e número do arquivo.
importacao-ofx-reconhecida-trocada = Reconhecida pelo banco, agência e número do arquivo (trocada da escolhida antes).
# $motivo vem do núcleo.
importacao-ofx-nao-reconheci = Não reconheci a conta ({ $motivo }). Escolha em qual conta importar.
importacao-ofx-nao-reconheci-lembra = Não reconheci a conta ({ $motivo }). Escolha em qual conta importar; a escolha fica lembrada para os próximos arquivos desta conta.
importacao-csv-sem-conta = O CSV não diz de qual conta é: confira a conta antes da prévia.
importacao-pdf-conta-cartao = A fatura em PDF entra na conta do cartão.
importacao-pdf-conta-extrato = O extrato em PDF entra na conta corrente do banco.
importacao-pdf-extrato-titulo = Extrato de conta em PDF
importacao-pdf-extrato-lidos =
    { $n ->
        [one] { $n } lançamento lido ({ $leiaute }).
       *[other] { $n } lançamentos lidos ({ $leiaute }).
    }
importacao-pdf-extrato-lidos-ocr =
    { $n ->
        [one] { $n } lançamento lido no computador pelo OCR ({ $leiaute }), sem IA. Confira os valores na prévia.
       *[other] { $n } lançamentos lidos no computador pelo OCR ({ $leiaute }), sem IA. Confira os valores na prévia.
    }
importacao-pdf-extrato-nao-cartao = A conta escolhida é um cartão: escolha a conta corrente deste extrato.
importacao-ref-gravada = Agência e conta gravadas
importacao-ref-gravada-descricao = Os próximos OFX deste banco vão direto para { $conta }.

## Leitura: dados do arquivo

importacao-info-arquivo = Arquivo
importacao-info-formato = Formato
importacao-info-codificacao = Codificação
importacao-info-linhas = Linhas
importacao-ofx-fatura = Fatura de cartão (OFX)
importacao-ofx-extrato = Extrato de conta (OFX)
importacao-ofx-banco = Banco
importacao-ofx-conta-arquivo = Conta no arquivo
importacao-ofx-periodo = Período
importacao-ofx-periodo-valor = { $inicio } a { $fim }
importacao-ofx-saldo = Saldo informado
importacao-banco-arquivo = Banco do arquivo: { $banco }
importacao-gravar-ref = Gravar agência e conta em { $conta }
importacao-gravar-ref-dica = Assim os próximos OFX deste banco caem nesta conta sozinhos.
importacao-ofx-cartao-conta = O arquivo é de cartão de crédito e a conta escolhida não é cartão.
importacao-ofx-conta-cartao = A conta escolhida é cartão, mas o arquivo é extrato de conta.

## Leitura: fatura em PDF

importacao-pdf-titulo = Fatura de cartão (PDF)
importacao-pdf-lidos =
    { $n ->
        [one] { $n } lançamento lido. Ele vai para a fatura do vencimento impresso no PDF, e o total da fatura é conferido na prévia.
       *[other] { $n } lançamentos lidos. Eles vão para a fatura do vencimento impresso no PDF, e o total da fatura é conferido na prévia.
    }
importacao-pdf-protegido = O PDF parece protegido por senha (ou não traz texto). Informe a senha da fatura, em geral os primeiros dígitos do CPF.
importacao-pdf-senha = Senha do PDF (se tiver)
importacao-pdf-senha-dica = Usada só para ler o arquivo agora; não fica guardada.
importacao-pdf-nao-cartao = A conta escolhida não é um cartão de crédito: escolha o cartão da fatura.

## Leitura: colunas do CSV

importacao-csv-modelo = Modelo do banco
importacao-csv-modelo-reconhecido = Reconhecido pelo cabeçalho.
importacao-csv-personalizado = Personalizado
importacao-csv-separador = Separador
importacao-csv-pular = Linhas a pular
importacao-csv-data = Data
importacao-csv-formato-data = Formato da data
importacao-csv-descricao = Descrição
importacao-csv-valor = Valor
importacao-csv-valor-unico = Uma coluna de valor
importacao-csv-valor-separado = Débito e crédito separados
importacao-csv-valor-sinal = Valor (com sinal)
importacao-csv-debito = Débito (saídas)
importacao-csv-credito = Crédito (entradas)
importacao-csv-identificador = Identificador (opcional)
importacao-csv-identificador-dica = Evita duplicados ao reimportar.
importacao-csv-cabecalho = A primeira linha é cabeçalho
importacao-csv-virgula = Vírgula decimal (1.234,56)
importacao-csv-inverter = Inverter sinais (fatura com compras positivas)
importacao-csv-coluna = Coluna { $n }
importacao-amostra = Amostra do arquivo

importacao-sep-ponto-virgula = Ponto e vírgula (;)
importacao-sep-virgula = Vírgula (,)
importacao-sep-tabulacao = Tabulação
importacao-sep-barra = Barra vertical (|)

importacao-data-dmy = dd/mm/aaaa
importacao-data-ymd = aaaa-mm-dd
importacao-data-dmy-curto = dd/mm/aa
importacao-data-dmy-hifen = dd-mm-aaaa
importacao-data-dmy-ponto = dd.mm.aaaa
importacao-data-dmy-ou-ymd = dd/mm/aaaa ou aaaa-mm-dd
importacao-data-mdy = mm/dd/aaaa (EUA)
importacao-data-mdy-curto = mm/dd/aa (EUA)
importacao-data-mdy-hifen = mm-dd-aaaa (EUA)

## Prévia

importacao-troca-conta-dica = Trocar a conta refaz a prévia (os duplicados são conferidos na conta escolhida).
importacao-filtrar-linhas = Filtrar linhas da prévia
importacao-todas = Todas
importacao-previa = Prévia da importação
importacao-col-importar = Importar
importacao-col-situacao = Situação
importacao-col-data = Data
importacao-col-descricao = Descrição
importacao-col-categoria = Categoria
importacao-col-valor = Valor
importacao-fatura = Fatura
importacao-cartao = Cartão
importacao-fatura-vence = { $emissor }, vence { $data }
importacao-total-impresso = Total impresso
importacao-lido-linhas = Lido nas linhas
importacao-confere = ✓ confere
importacao-layout = Layout
importacao-avisos = Avisos
importacao-incluir-possiveis = Importar também os { $n } possíveis duplicados
importacao-incluir-possiveis-dica = Mesma data e valor de um lançamento existente, com descrição parecida.
importacao-importar-linha = Importar linha { $n }
importacao-descricao-linha = Descrição da linha { $n }
importacao-categoria-linha = Categoria da linha { $n }
importacao-sugestao-regra = sugestão de regra
importacao-aprendido-faixa = Categorias aplicadas a linhas parecidas
importacao-aprendido-aplicado = { $n ->
        [one] Aplicado a mais { $n } linha de “{ $trecho }”
       *[other] Aplicado a mais { $n } linhas de “{ $trecho }”
    }
importacao-aprendido-so-esta = Categoria escolhida para “{ $trecho }”
importacao-aprendido-desfazer = Desfazer
importacao-aprendido-desfazer-de = Desfazer as linhas de “{ $trecho }”
importacao-aprendido-lembrar = Lembrar sempre
importacao-anotado-nao-e-o-mesmo = Não é o mesmo
    .simples = Não é esse
importacao-anotado-e-o-mesmo = É o mesmo
    .simples = É esse
importacao-categoria-anotada = como você anotou
importacao-resultado-anotados = { $n ->
        [one] 1 já estava anotado e virou o lançamento do extrato.
       *[other] { $n } já estavam anotados e viraram os lançamentos do extrato.
    }
    .simples = { $n ->
        [one] Você já tinha anotado 1: não ficou repetido.
       *[other] Você já tinha anotado { $n }: não ficaram repetidos.
    }
importacao-resumo-novas = { $n ->
        [one] 1 nova
       *[other] { $n } novas
    }
importacao-resumo-anotadas = { $n ->
        [one] 1 já anotada
       *[other] { $n } já anotadas
    }
importacao-resumo-duplicadas = { $n ->
        [one] 1 duplicada
       *[other] { $n } duplicadas
    }
importacao-col-membro = Membro
importacao-membro-linha = Membro da linha { $n }
importacao-membro-auto = Automático ({ $nome })
importacao-membro-auto-geral = Automático
importacao-membro-familia = Família
importacao-membro-marcadas = Membro das linhas marcadas
importacao-membro-marcadas-escolher = Escolher…
importacao-pelo-historico = pelo histórico
    .simples = como das outras vezes
importacao-historico-sugestao = sugestão pelo histórico: { $categoria }
    .simples = da outra vez: { $categoria }
importacao-aceitar-historico = { $n ->
        [one] Aceitar 1 sugestão pelo histórico
       *[other] Aceitar { $n } sugestões pelo histórico
    }
    .simples = { $n ->
        [one] Usar a categoria da outra vez em 1 linha
       *[other] Usar a categoria da outra vez em { $n } linhas
    }
importacao-resultado-regra-item = “{ $trecho }” → { $categoria }
importacao-resultado-regras = { $n ->
        [one] Regra criada: { $lista }.
       *[other] { $n } regras criadas: { $lista }.
    }
importacao-resultado-regras-existentes = { $n ->
        [one] Já havia uma regra para { $lista }; nenhuma nova foi criada.
       *[other] Já havia regras para { $lista }; nenhuma nova foi criada.
    }
importacao-importar-n =
    { $n ->
        [one] Importar { $n } lançamento
       *[other] Importar { $n } lançamentos
    }

## Resultado

importacao-n-importados = { $n ->
        [one] { $n } lançamento importado
       *[other] { $n } lançamentos importados
    }
importacao-resultado = { $inseridos ->
        [one] { $inseridos } lançamento importado
       *[other] { $inseridos } lançamentos importados
    } em { $conta }; { $pulados ->
        [0] nenhuma linha ficou de fora.
        [one] { $pulados } linha ficou de fora.
       *[other] { $pulados } linhas ficaram de fora.
    }
importacao-resultado-parcelas =
    { $n ->
        [one] { $n } parcela de contrato marcada como paga pela categoria.
       *[other] { $n } parcelas de contrato marcadas como pagas pela categoria.
    }
importacao-resultado-transferencias =
    { $n ->
        [one] { $n } transferência entre suas contas já ligada.
       *[other] { $n } transferências entre suas contas já ligadas.
    }
importacao-resultado-previstos = { $n ->
        [one] { $n } lançamento previsto foi efetivado pelo extrato.
       *[other] { $n } lançamentos previstos foram efetivados pelo extrato.
    }
importacao-ver-importados = Ver lançamentos importados

# Boleto, Pix e comprovante lidos no computador (docs/ocr-other-documents.md).
importacao-pagamento-titulo = Documento de pagamento
importacao-pagamento-titulo-boleto = Conta a pagar
importacao-pagamento-titulo-pix = Cobrança Pix
importacao-pagamento-titulo-comprovante = Comprovante
importacao-pagamento-lendo = Lendo no computador (código de barras, QR e texto)…
importacao-pagamento-revisar = Revisar
importacao-pagamento-pix-qr = Cobrança Pix (QR): vira uma conta a pagar prevista
importacao-pagamento-nada = Não achei boleto, código Pix nem comprovante nesta imagem.
importacao-pagamento-pedir-agente = Pedir ao agente
importacao-pagamento-linha = Linha digitável ou código para pagar
importacao-pagamento-copiar = Copiar
importacao-pagamento-copiado = Copiado
importacao-pagamento-banco = Banco
importacao-pagamento-beneficiario = Beneficiário
importacao-pagamento-recebedor = Recebedor
importacao-pagamento-chave = Chave Pix
importacao-pagamento-descricao = Descrição
importacao-pagamento-valor = Valor
importacao-pagamento-vencimento = Vencimento
importacao-pagamento-conta = Conta
importacao-pagamento-escolha-conta = Escolha a conta…
importacao-pagamento-categoria = Categoria
importacao-pagamento-previsto-dica = Entra nas contas a vencer e no lembrete do vencimento. O app não paga nada: copie a linha digitável no app do banco.
importacao-pagamento-criar-previsto = Criar conta prevista
importacao-pagamento-previsto-criado = Conta a pagar prevista
importacao-pagamento-ja-lancado = Já está lançado como previsto: { $descricao }, { $data }.
importacao-pagamento-tipo = Tipo
importacao-pagamento-tipo-pix = Pix
importacao-pagamento-tipo-transferencia = Transferência
importacao-pagamento-tipo-boleto = Boleto pago
importacao-pagamento-tipo-outro = Pagamento
importacao-pagamento-data = Data
importacao-pagamento-quem-recebeu = Quem recebeu
importacao-pagamento-quem-pagou = Quem pagou
importacao-pagamento-instituicao = Instituição
importacao-pagamento-e2e = ID da transação
importacao-pagamento-ligar-a = Ligar a
importacao-pagamento-nenhum = Nenhum lançamento do extrato combina (mesmo valor, até 2 dias da data).
importacao-pagamento-criar-lancamento = Criar o lançamento
importacao-pagamento-usar-previsto = Usar a conta prevista como o pagamento
importacao-pagamento-quitar = Quitar a conta prevista { $descricao } ({ $data })
importacao-pagamento-favorecido = Favorecido
importacao-pagamento-sem-imagem-dica = A imagem não é guardada: só os dados lidos vão para a nota do lançamento.
importacao-pagamento-salvar-comprovante = Guardar os dados do comprovante
importacao-pagamento-comprovante-salvo = Comprovante ligado ao lançamento
importacao-pagamento-ja-ligado = Este comprovante já está ligado a { $descricao } ({ $data }).
importacao-desfazer-historico = Para desfazer, use Ajustes › Histórico.

## Caixa de entrada de arquivos

caixa-titulo = Caixa de entrada de arquivos
caixa-explica = Arquivos colocados em { $pasta } (por você ou por um agente de IA) entram aqui: o Treasury lê, guarda no cofre e tira da pasta. Importe cada um quando quiser.
caixa-desligada = O acompanhamento da caixa de entrada está desligado (Ajustes › Preferências).
caixa-mostrar-todos = Mostrar também os importados e descartados
caixa-vazia = Nada na caixa de entrada
caixa-vazia-texto = Coloque um extrato, nota de corretagem ou extrato de previdência em { $pasta } e ele aparece aqui em segundos.
caixa-lista = Arquivos na caixa de entrada
caixa-importar = Importar
caixa-descartar = Descartar
caixa-descartar-nome = Descartar { $nome }
caixa-erro-abrir = Não deu para abrir o arquivo
caixa-status-pendente = para importar
caixa-status-importado = importado
caixa-status-descartado = descartado
caixa-status-desconhecido = tipo não reconhecido
caixa-aviso-novo = Novo arquivo na caixa de entrada: { $tipo }
caixa-aviso-desconhecido = { $nome } chegou na caixa de entrada, mas o tipo não foi reconhecido
caixa-aviso-revisar = Revisar
caixa-nota-abrir = Conferir e lançar
caixa-nota-abrir-nome = Conferir e lançar { $nome }
caixa-nota-titulo = Anotação { $nome }
caixa-nota-explica = Cada linha virou um lançamento. A conta e a categoria vêm do que você já lançou: confira e lance uma por uma ou todas de uma vez. Linhas sem data ficam em { $data }.
    .simples = Cada linha da anotação vira um gasto. Confira a conta e lance. Linhas sem data ficam em { $data }.
caixa-nota-lista = Lançamentos da anotação
caixa-nota-conta-de = Conta de { $descricao }
caixa-nota-conta-escolher = Escolha a conta
caixa-nota-categoria-de = Categoria de { $descricao }
caixa-nota-lancar = Lançar
caixa-nota-lancar-nome = Lançar { $descricao }
caixa-nota-lancar-todas = Lançar todas
    .simples = Lançar tudo
caixa-nota-lancado = lançado
caixa-nota-lancados = { $n ->
    [one] 1 lançamento gravado
   *[other] { $n } lançamentos gravados
}
caixa-nota-nao-lidas = Linhas não lidas
caixa-nota-nao-lidas-explica = Estas linhas não viraram lançamento. A anotação fica na caixa de entrada até você corrigir o arquivo ou confirmar abaixo.
    .simples = O Treasury não entendeu estas linhas. A anotação fica aqui até você confirmar abaixo.
caixa-nota-linha = linha { $linha }
caixa-nota-confirmar-nao-lidas = Tirar da caixa de entrada mesmo com linhas não lidas

## Documento como texto (Markdown)

documento-ver-texto = Ver como texto
documento-ver-texto-nome = Ver { $nome } como texto
documento-texto-titulo = { $nome } como texto
documento-texto-lendo = Lendo o documento…
documento-texto-resumo =
    { $paginas ->
        [one] É assim que os assistentes de IA leem este documento: { $paginas } página, { $total } caracteres.
       *[other] É assim que os assistentes de IA leem este documento: { $paginas } páginas, { $total } caracteres.
    }
documento-texto-ocr = O PDF é só imagem: o texto veio do OCR do computador e pode ter erros.
documento-texto-paginas-corridas = Páginas como texto corrido (a conferência não bateu): { $paginas }.
documento-texto-conteudo = Conteúdo do documento
documento-texto-copiar = Copiar
documento-texto-copiado = Texto copiado

## Operações de investimento em CSV (docs/import-trades-csv.md)

importacao-opcsv-titulo = Importar operações de um CSV
importacao-opcsv-etapa-arquivo = Arquivo
importacao-opcsv-etapa-colunas = Colunas
importacao-opcsv-etapa-previa = Prévia
importacao-opcsv-etapa-resultado = Resultado
importacao-opcsv-conta = Conta da corretora ou exchange
importacao-opcsv-conta-dica = As operações do arquivo vão para esta conta.
importacao-opcsv-arquivo = Arquivo CSV
importacao-opcsv-arquivo-dica = O histórico de operações exportado pela corretora ou exchange, com uma operação por linha.
importacao-opcsv-generico = O leitor é genérico: reconhece as colunas pelo nome e mostra tudo antes de gravar. Confira a prévia.
importacao-opcsv-ler = Ler arquivo
importacao-opcsv-lendo = Lendo o arquivo…
importacao-opcsv-confianca-alta = { $n } linhas. As colunas foram reconhecidas pelo nome; confira e siga.
importacao-opcsv-confianca-media = { $n } linhas. As colunas foram reconhecidas, mas parte das linhas não pôde ser lida: confira a data e a quantidade.
importacao-opcsv-confianca-baixa = { $n } linhas. Não deu para reconhecer todas as colunas: escolha as que faltam.
importacao-opcsv-lembrado = Colunas da última importação nesta conta. Confira e siga.
importacao-opcsv-col-data = Data
importacao-opcsv-col-lado = Compra ou venda
importacao-opcsv-col-ativo = Ativo
importacao-opcsv-col-par = Par (ativo e moeda juntos)
importacao-opcsv-col-quantidade = Quantidade
importacao-opcsv-col-preco = Preço unitário
importacao-opcsv-col-total = Valor total
importacao-opcsv-col-taxa = Taxa
importacao-opcsv-col-moeda-taxa = Moeda da taxa
importacao-opcsv-col-cotacao = Moeda do preço
importacao-opcsv-col-tipo = Tipo da linha (depósito, saque, rendimento)
importacao-opcsv-col-id = Identificador da operação
importacao-opcsv-col-hora = Hora
importacao-opcsv-col-situacao = Situação
importacao-opcsv-col-operacao = Operação
importacao-opcsv-col-valor = Valor
importacao-opcsv-formato-auto = Automático
importacao-opcsv-cripto = O arquivo é de uma corretora de cripto
importacao-opcsv-cripto-dica = Um ativo que ainda não está cadastrado entra como criptoativo.
importacao-opcsv-ver-previa = Ver prévia
importacao-opcsv-linhas = Linhas
importacao-opcsv-resumo = { $novas } para gravar, { $repetidas } já registradas, { $fora } de fora
importacao-opcsv-ativos-rotulo = Ativos novos
importacao-opcsv-ativos-novos = { $n ->
    [one] 1 ativo será cadastrado
   *[other] { $n } ativos serão cadastrados
}
importacao-opcsv-situacao-nova = Nova
importacao-opcsv-situacao-repetida = Já registrada
importacao-opcsv-situacao-fora = De fora
importacao-opcsv-acao-compra = Compra
importacao-opcsv-acao-venda = Venda
importacao-opcsv-acao-troca = Troca
importacao-opcsv-acao-recebimento = Recebimento
importacao-opcsv-recebe = recebe { $quantidade } { $ativo }
importacao-opcsv-cadastra = cadastra o ativo
importacao-opcsv-linha-n = linha { $n }
importacao-opcsv-tabela = Operações do arquivo
importacao-opcsv-filtrar = Filtrar as linhas
importacao-opcsv-gravar = Gravar
importacao-opcsv-gravar-linha = Gravar a linha { $n }
importacao-opcsv-gravar-n = { $n ->
    [one] Gravar 1 operação
   *[other] Gravar { $n } operações
}
importacao-opcsv-caixa = Movimentar o caixa da conta
importacao-opcsv-caixa-dica = Lança a entrada ou a saída de dinheiro de cada compra e venda. Deixe desligado se o extrato da conta é importado à parte.
importacao-opcsv-resultado = { $n ->
    [one] 1 operação gravada em { $conta }.
   *[other] { $n } operações gravadas em { $conta }.
}
importacao-opcsv-gravadas = { $n ->
    [one] 1 operação importada
   *[other] { $n } operações importadas
}
importacao-opcsv-desfeita = Importação desfeita

## Trazer de outro app (docs/migration-from-another-app.md)

importacao-migrar-entrada = Trazer de outro app
importacao-migrar-entrada-dica = Uma planilha ou CSV de outro app, com várias contas e categorias.
importacao-migrar-titulo = Trazer o histórico de outro app
    .simples = Trazer o que você anotava em outro lugar
importacao-migrar-descricao = Contas, categorias e lançamentos de uma vez, num passo só de desfazer.
    .simples = As contas, as categorias e os gastos vêm juntos. Se não gostar, dá para desfazer tudo.
importacao-migrar-explicacao = Exporte o histórico do app que você usava (ou use a sua planilha) em CSV ou Excel. O Treasury reconhece as colunas pelo nome: data, valor ou entrada e saída, descrição, categoria, subcategoria, conta, tags, notas, tipo e membro. Você confere tudo antes de gravar.
    .simples = Salve o histórico do outro app (ou a sua planilha) em CSV ou Excel e escolha o arquivo aqui. Você confere tudo antes de gravar.
importacao-migrar-etapa-arquivo = Arquivo
importacao-migrar-etapa-colunas = Colunas
importacao-migrar-etapa-contas = Contas
importacao-migrar-etapa-categorias = Categorias
importacao-migrar-etapa-previa = Prévia
importacao-migrar-etapa-saldos = Saldos
importacao-migrar-arquivo = Arquivo do outro app
importacao-migrar-arquivo-dica = CSV, .xlsx, .xls ou .ods. Na planilha, vale a aba com mais linhas.
importacao-migrar-colunas-reconhecidas = { $n } linhas. As colunas foram reconhecidas pelo nome; confira e ajuste o que precisar.
importacao-migrar-colunas-nao-reconhecidas = Não reconheci as colunas pelo nome. Escolha qual coluna é a data, a descrição e o valor.
importacao-migrar-col-conta = Conta
importacao-migrar-col-categoria = Categoria
importacao-migrar-col-subcategoria = Subcategoria
importacao-migrar-col-tags = Tags
importacao-migrar-col-notas = Notas
importacao-migrar-col-tipo = Tipo (receita, despesa, transferência)
importacao-migrar-col-membro = Membro da família
importacao-migrar-col-entrada = Entrada
importacao-migrar-col-saida = Saída
importacao-migrar-entrada-saida = Entrada e saída em colunas separadas
importacao-migrar-amostra = Primeiras linhas do arquivo
importacao-migrar-continuar = Continuar
importacao-migrar-contas-dica = { $n } lançamentos de { $inicio } a { $fim }. Diga para qual conta vai cada conta do arquivo.
importacao-migrar-sem-conta = Sem conta no arquivo
importacao-migrar-n-lancamentos = { $n ->
    [one] { $n } lançamento
   *[other] { $n } lançamentos
}
importacao-migrar-usar-conta = Vai para
importacao-migrar-criar-conta = Criar uma conta nova
importacao-migrar-deixar-fora = Deixar de fora
importacao-migrar-conta-nova-nome = Conta trazida
importacao-migrar-nome-conta = Nome da conta
importacao-migrar-moeda = Moeda
importacao-migrar-fechamento = Dia do fechamento
importacao-migrar-vencimento = Dia do vencimento
importacao-migrar-membros-desconhecidos = Pessoas do arquivo que não estão na família: { $nomes }. Esses lançamentos ficam com o titular da conta.
importacao-migrar-erros = { $n ->
    [one] { $n } linha não pôde ser lida e fica de fora.
   *[other] { $n } linhas não puderam ser lidas e ficam de fora.
}
importacao-migrar-categorias-dica = As categorias com o mesmo nome das suas já vêm escolhidas. As outras são criadas, ou você escolhe uma sua ou deixa sem categoria. “A > B” vira a categoria A com a subcategoria B.
importacao-migrar-encontrada = já existe
importacao-migrar-categoria-de = Categoria para { $nome }
importacao-migrar-criar-categoria = Criar esta categoria
importacao-migrar-sem-categoria = Deixar sem categoria
importacao-migrar-resumo = { $novos } novos · { $anotados } já anotados à mão · { $existentes } já estão no cofre · { $erros } com erro
    .simples = { $novos } novos · { $anotados } você já tinha anotado · { $existentes } já estavam aqui · { $erros } com problema
importacao-migrar-a-criar = Serão criadas { $contas } contas e { $categorias } categorias.
importacao-migrar-por-conta = Lançamentos por conta
importacao-migrar-conta = Conta
importacao-migrar-novos = Novos
importacao-migrar-ja-existem = Já existem
importacao-migrar-com-erro = Com erro
importacao-migrar-nova = nova
importacao-migrar-erro-linha = { $conta }, linha { $linha }: { $erro }
importacao-migrar-incluir-possiveis = Gravar também os { $n } possíveis repetidos
importacao-migrar-transferencias = Transferências entre as contas
importacao-migrar-transferencias-dica = Saída numa conta e entrada do mesmo valor em outra, no mesmo dia: ficam ligadas como uma transferência só. Desmarque as que não são.
importacao-migrar-par = { $data }: { $valor } de { $de } para { $para }
importacao-migrar-backup = É uma importação grande: um backup do cofre é feito antes de gravar.
importacao-migrar-trazer = { $n ->
    [one] Trazer { $n } lançamento
   *[other] Trazer { $n } lançamentos
}
importacao-migrar-concluida = { $n ->
    [one] { $n } lançamento trazido
   *[other] { $n } lançamentos trazidos
}
importacao-migrar-concluida-dica = Para desfazer tudo de uma vez, use o histórico de alterações.
importacao-migrar-trazidos = { $n } lançamentos trazidos, { $transferencias } transferências ligadas.
importacao-migrar-confira-saldos = Confira o saldo de cada conta
importacao-migrar-confira-saldos-dica = Digite o saldo que a conta tem hoje no banco. A diferença entra como ajuste no primeiro dia do histórico, e o saldo fica certo desde o começo.
    .simples = Digite quanto a conta tem hoje. Se for diferente, o Treasury acerta o saldo do começo.
importacao-migrar-saldo-calculado = Pelo histórico:
importacao-migrar-saldo-hoje = Saldo hoje
importacao-migrar-conferir = Conferir
importacao-migrar-saldo-bate = O saldo bate.
importacao-migrar-saldo-ajustado = Saldo ajustado desde o primeiro dia.
importacao-migrar-concluir = Concluir
