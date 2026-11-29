# Import: the single import window, the statement wizard (OFX, CSV and PDF card bill), the
# Imports tab and the Downloads folder notice (docs/i18n-design.md).
# Revision: AI draft, not yet reviewed by a native speaker.
# The official names of Brazil-only importers (Área do Investidor B3, SINACOR notes, CPF) stay
# as they are in every language.

## Single import window

importacao-arquivos-titulo = Import files
importacao-arquivos-descricao = OFX or CSV statements, PDF card bills and brokerage notes, receipts (photo, PDF or XML), B3 Área do Investidor reports and photos of payment proofs. Treasury recognizes the file on this computer and opens the right importer; AI only steps in for what it cannot read.
importacao-lendo-arquivos = Reading the files…
importacao-soltar = Drop the files here or click to choose
importacao-formatos = OFX, QFX, CSV, PDF, XML, XLSX, XLS or ODS · PNG, JPEG or HEIC images (read on this computer)
importacao-email-dica = Do you get statements and card bills by email? { $link } and they arrive on their own for you to review.
importacao-email-link = Set up email import

importacao-tipo-extratos = Statements and card bills
importacao-tipo-notas = Brokerage notes
importacao-tipo-b3 = B3 Área do Investidor
importacao-tipo-operacoes = Investment trades (CSV)
importacao-tipo-previdencia = Pension plan statements
importacao-tipo-imagens = Other images (for the AI agent)
importacao-tipo-anotacoes = Quick notes (one expense per line)
importacao-tipo-cupons = Receipts and purchase invoices
importacao-tipo-comprovantes = Payment receipts and bank slips
importacao-lendo-imagem = reading on this computer (QR and text)…
importacao-cupom-qr = Receipt with a QR code: opens the invoice in the official SEFAZ lookup
importacao-imagem-nao-lida = Could not read the image on this computer
importacao-revisar-compra = Review purchase
importacao-registrar-agente = Record with the agent
importacao-agente-comprovantes = { $n ->
    [one] Record this payment receipt or bank slip in Treasury (transaction or bill to pay).
   *[other] Record these { $n } payment receipts or bank slips in Treasury (transactions or bills to pay).
}
importacao-botao-topo = Import
importacao-botao-topo-dica = Import files: statements, card bills, brokerage notes, receipts, B3 reports and images
importacao-tipo-desconhecidos = Not recognized

importacao-importar = Import
importacao-importar-notas = { $n ->
        [one] Import note
       *[other] Import { $n } notes
    }
importacao-importar-b3 = Import from B3
importacao-opcsv-importar = Import trades
importacao-opcsv-como-operacoes = These are investment trades
importacao-importar-agente = Import with the agent
importacao-previdencia-dica = Import it in the asset's Pension tab, under Assets.
importacao-anexar-agente = Attach to the agent
importacao-motor-imagens = Set up an AI engine in Agent › Configure to read images.
importacao-analisar-ia = Analyze with AI
importacao-motor-analisar = Set up an AI engine in Agent › Configure to analyze these files.
importacao-fatura-cartao = It's a card bill
importacao-tirar = Remove { $nome }

# Text sent ready-made to the AI agent, with the file names.
importacao-agente-analisar = { $n ->
        [one] Analyze the attached file ({ $nomes }) and help me record in Treasury what you find.
       *[other] Analyze the attached files ({ $nomes }) and help me record in Treasury what you find.
    }

importacao-n-lixeira = { $n ->
        [one] { $n } file from Downloads went to the Trash
       *[other] { $n } files from Downloads went to the Trash
    }
importacao-erro-lixeira = Couldn't delete from Downloads

## Downloads folder notice

importacao-downloads-regiao = New files in Downloads
importacao-downloads-titulo = { $n ->
        [one] New file in Downloads
       *[other] { $n } new files in Downloads
    }
importacao-downloads-dispensar = Dismiss { $nome }
importacao-downloads-apagar = Delete from Downloads after importing
importacao-downloads-importar = { $n ->
        [one] Import
       *[other] Import { $n }
    }
importacao-downloads-agora-nao = Not now
importacao-erro-apagar-arquivo = Couldn't delete the file.
importacao-erro-ler-arquivo = Couldn't read the file.
importacao-erro-nao-encontrado = { $nome }: file not found

## Imports tab

importacao-importacoes = Imports
importacao-col-quando = When
importacao-col-arquivo = File
importacao-col-conta = Account
importacao-col-inseridos = Added
importacao-col-duplicados = Duplicates
importacao-col-erros = Errors
importacao-col-acoes = Actions
importacao-erro-linha = line { $linha }: { $mensagem }
importacao-ver-lancamentos = View transactions
importacao-desfeita = Import undone
importacao-erro-desfazer = Couldn't undo
importacao-desfazer = Undo
importacao-importar-extrato = Import statement
importacao-vazio-kicker = No imports
importacao-vazio-titulo = Bring in your bank statement
importacao-vazio-descricao = OFX or CSV from accounts and cards, with duplicate detection and your categorization rules.

## Statement wizard: steps and file

importacao-etapas = Steps
importacao-etapa-arquivo = File
importacao-etapa-leitura = Reading
importacao-etapa-previa = Preview
importacao-conta-destino = Destination account
importacao-escolha-conta = Choose the account…
importacao-escolha-conta-destino = Choose the destination account
importacao-arquivo-banco = Bank file
importacao-arquivo-banco-dica = OFX (statement or card bill) or CSV. The file stays only in the app's memory until you confirm.
importacao-lendo-arquivo = Reading the file…
importacao-gerar-previa = Build preview

## Reading: account recognized from the OFX

importacao-ofx-lembrada = Account remembered from the last import of this file.
importacao-ofx-lembrada-trocada = Account remembered from the last import of this file (changed from the one chosen before).
importacao-ofx-reconhecida = Recognized by the bank, branch and number in the file.
importacao-ofx-reconhecida-trocada = Recognized by the bank, branch and number in the file (changed from the one chosen before).
# $motivo comes from the core.
importacao-ofx-nao-reconheci = I didn't recognize the account ({ $motivo }). Choose which account to import into.
importacao-ofx-nao-reconheci-lembra = I didn't recognize the account ({ $motivo }). Choose which account to import into; your choice is remembered for the next files from this account.
importacao-csv-sem-conta = The CSV doesn't say which account it's from: check the account before the preview.
importacao-pdf-conta-cartao = The PDF card bill goes into the card's account.
importacao-pdf-conta-extrato = The PDF statement goes into the bank's checking account.
importacao-pdf-extrato-titulo = Account statement in PDF
importacao-pdf-extrato-lidos =
    { $n ->
        [one] { $n } transaction read ({ $leiaute }).
       *[other] { $n } transactions read ({ $leiaute }).
    }
importacao-pdf-extrato-lidos-ocr =
    { $n ->
        [one] { $n } transaction read on this computer by OCR ({ $leiaute }), without AI. Check the amounts in the preview.
       *[other] { $n } transactions read on this computer by OCR ({ $leiaute }), without AI. Check the amounts in the preview.
    }
importacao-pdf-extrato-nao-cartao = The chosen account is a card: choose this statement's checking account.
importacao-ref-gravada = Branch and account saved
importacao-ref-gravada-descricao = The next OFX files from this bank go straight to { $conta }.

## Reading: file details

importacao-info-arquivo = File
importacao-info-formato = Format
importacao-info-codificacao = Encoding
importacao-info-linhas = Rows
importacao-ofx-fatura = Card bill (OFX)
importacao-ofx-extrato = Account statement (OFX)
importacao-ofx-banco = Bank
importacao-ofx-conta-arquivo = Account in the file
importacao-ofx-periodo = Period
importacao-ofx-periodo-valor = { $inicio } to { $fim }
importacao-ofx-saldo = Reported balance
importacao-banco-arquivo = Bank in the file: { $banco }
importacao-gravar-ref = Save branch and account to { $conta }
importacao-gravar-ref-dica = That way the next OFX files from this bank land in this account on their own.
importacao-ofx-cartao-conta = The file is from a credit card and the chosen account isn't a card.
importacao-ofx-conta-cartao = The chosen account is a card, but the file is an account statement.

## Reading: PDF card bill

importacao-pdf-titulo = Card bill (PDF)
importacao-pdf-lidos = { $n ->
        [one] { $n } transaction read. It goes into the bill for the due date printed on the PDF, and the bill total is checked in the preview.
       *[other] { $n } transactions read. They go into the bill for the due date printed on the PDF, and the bill total is checked in the preview.
    }
importacao-pdf-protegido = The PDF seems to be password-protected (or has no text). Enter the bill's password, usually the first digits of the CPF.
importacao-pdf-senha = PDF password (if any)
importacao-pdf-senha-dica = Used only to read the file now; it isn't stored.
importacao-pdf-nao-cartao = The chosen account isn't a credit card: choose the card for this bill.

## Reading: CSV columns

importacao-csv-modelo = Bank template
importacao-csv-modelo-reconhecido = Recognized from the header.
importacao-csv-personalizado = Custom
importacao-csv-separador = Separator
importacao-csv-pular = Rows to skip
importacao-csv-data = Date
importacao-csv-formato-data = Date format
importacao-csv-descricao = Description
importacao-csv-valor = Amount
importacao-csv-valor-unico = One amount column
importacao-csv-valor-separado = Separate debit and credit
importacao-csv-valor-sinal = Amount (with sign)
importacao-csv-debito = Debit (money out)
importacao-csv-credito = Credit (money in)
importacao-csv-identificador = Identifier (optional)
importacao-csv-identificador-dica = Avoids duplicates when importing again.
importacao-csv-cabecalho = The first row is a header
importacao-csv-virgula = Decimal comma (1.234,56)
importacao-csv-inverter = Flip signs (card bill with purchases as positive)
importacao-csv-coluna = Column { $n }
importacao-amostra = File sample

importacao-sep-ponto-virgula = Semicolon (;)
importacao-sep-virgula = Comma (,)
importacao-sep-tabulacao = Tab
importacao-sep-barra = Vertical bar (|)

importacao-data-dmy = dd/mm/yyyy
importacao-data-ymd = yyyy-mm-dd
importacao-data-dmy-curto = dd/mm/yy
importacao-data-dmy-hifen = dd-mm-yyyy
importacao-data-dmy-ponto = dd.mm.yyyy
importacao-data-dmy-ou-ymd = dd/mm/yyyy or yyyy-mm-dd
importacao-data-mdy = mm/dd/yyyy (US)
importacao-data-mdy-curto = mm/dd/yy (US)
importacao-data-mdy-hifen = mm-dd-yyyy (US)

## Preview

importacao-troca-conta-dica = Changing the account rebuilds the preview (duplicates are checked in the chosen account).
importacao-filtrar-linhas = Filter preview rows
importacao-todas = All
importacao-previa = Import preview
importacao-col-importar = Import
importacao-col-situacao = Status
importacao-col-data = Date
importacao-col-descricao = Description
importacao-col-categoria = Category
importacao-col-valor = Amount
importacao-fatura = Card bill
importacao-cartao = Card
importacao-fatura-vence = { $emissor }, due { $data }
importacao-total-impresso = Printed total
importacao-lido-linhas = Read from the rows
importacao-confere = ✓ matches
importacao-layout = Layout
importacao-avisos = Warnings
importacao-incluir-possiveis = { $n ->
        [one] Also import the { $n } possible duplicate
       *[other] Also import the { $n } possible duplicates
    }
importacao-incluir-possiveis-dica = Same date and amount as an existing transaction, with a similar description.
importacao-importar-linha = Import row { $n }
importacao-descricao-linha = Description for row { $n }
importacao-categoria-linha = Category for row { $n }
importacao-sugestao-regra = rule suggestion
importacao-aprendido-faixa = Categories applied to similar rows
importacao-aprendido-aplicado = { $n ->
        [one] Applied to { $n } more row of “{ $trecho }”
       *[other] Applied to { $n } more rows of “{ $trecho }”
    }
importacao-aprendido-so-esta = Category chosen for “{ $trecho }”
importacao-aprendido-desfazer = Undo
importacao-aprendido-desfazer-de = Undo the rows of “{ $trecho }”
importacao-aprendido-lembrar = Always remember
importacao-anotado-nao-e-o-mesmo = Not the same
    .simples = Not this one
importacao-anotado-e-o-mesmo = It is the same
    .simples = It is this one
importacao-categoria-anotada = as you noted it
importacao-resultado-anotados = { $n ->
        [one] 1 was already noted and became the statement's transaction.
       *[other] { $n } were already noted and became the statement's transactions.
    }
    .simples = { $n ->
        [one] You had already noted 1: it was not doubled.
       *[other] You had already noted { $n }: they were not doubled.
    }
importacao-resumo-novas = { $n ->
        [one] 1 new
       *[other] { $n } new
    }
importacao-resumo-anotadas = { $n ->
        [one] 1 already noted
       *[other] { $n } already noted
    }
importacao-resumo-duplicadas = { $n ->
        [one] 1 duplicate
       *[other] { $n } duplicates
    }
importacao-col-membro = Member
importacao-membro-linha = Member of row { $n }
importacao-membro-auto = Automatic ({ $nome })
importacao-membro-auto-geral = Automatic
importacao-membro-familia = Family
importacao-membro-marcadas = Member of the checked rows
importacao-membro-marcadas-escolher = Choose…
importacao-pelo-historico = from history
    .simples = like the other times
importacao-historico-sugestao = suggested from history: { $categoria }
    .simples = last time: { $categoria }
importacao-aceitar-historico = { $n ->
        [one] Accept 1 suggestion from history
       *[other] Accept { $n } suggestions from history
    }
    .simples = { $n ->
        [one] Use last time's category on 1 row
       *[other] Use last time's category on { $n } rows
    }
importacao-resultado-regra-item = “{ $trecho }” → { $categoria }
importacao-resultado-regras = { $n ->
        [one] Rule created: { $lista }.
       *[other] { $n } rules created: { $lista }.
    }
importacao-resultado-regras-existentes = { $n ->
        [one] A rule already existed for { $lista }; no new one was created.
       *[other] Rules already existed for { $lista }; no new ones were created.
    }
importacao-importar-n = { $n ->
        [one] Import { $n } transaction
       *[other] Import { $n } transactions
    }

## Result

importacao-n-importados = { $n ->
        [one] { $n } transaction imported
       *[other] { $n } transactions imported
    }
importacao-resultado = { $inseridos ->
        [one] { $inseridos } transaction imported
       *[other] { $inseridos } transactions imported
    } into { $conta }; { $pulados ->
        [one] { $pulados } row was left out.
       *[other] { $pulados } rows were left out.
    }
importacao-resultado-parcelas = { $n ->
        [one] { $n } contract installment marked as paid by its category.
       *[other] { $n } contract installments marked as paid by their category.
    }
importacao-resultado-transferencias = { $n ->
        [one] { $n } transfer between your accounts already linked.
       *[other] { $n } transfers between your accounts already linked.
    }
importacao-resultado-previstos = { $n ->
        [one] { $n } planned transaction was settled by the statement.
       *[other] { $n } planned transactions were settled by the statement.
    }
importacao-ver-importados = View imported transactions

# Boleto, Pix e comprovante lidos no computador (docs/ocr-other-documents.md).
importacao-pagamento-titulo = Payment document
importacao-pagamento-titulo-boleto = Bill to pay
importacao-pagamento-titulo-pix = Pix charge
importacao-pagamento-titulo-comprovante = Payment receipt
importacao-pagamento-lendo = Reading on this computer (barcode, QR and text)…
importacao-pagamento-revisar = Review
importacao-pagamento-pix-qr = Pix charge (QR): becomes a planned bill
importacao-pagamento-nada = I didn't find a boleto, Pix code or payment receipt in this image.
importacao-pagamento-pedir-agente = Ask the agent
importacao-pagamento-linha = Payment line or code
importacao-pagamento-copiar = Copy
importacao-pagamento-copiado = Copied
importacao-pagamento-banco = Bank
importacao-pagamento-beneficiario = Payee
importacao-pagamento-recebedor = Recipient
importacao-pagamento-chave = Pix key
importacao-pagamento-descricao = Description
importacao-pagamento-valor = Amount
importacao-pagamento-vencimento = Due date
importacao-pagamento-conta = Account
importacao-pagamento-escolha-conta = Choose the account…
importacao-pagamento-categoria = Category
importacao-pagamento-previsto-dica = It goes into the upcoming bills and the due-date reminder. The app doesn't pay anything: copy the payment line into your bank's app.
importacao-pagamento-criar-previsto = Create planned bill
importacao-pagamento-previsto-criado = Planned bill created
importacao-pagamento-ja-lancado = Already recorded as planned: { $descricao }, { $data }.
importacao-pagamento-tipo = Type
importacao-pagamento-tipo-pix = Pix
importacao-pagamento-tipo-transferencia = Transfer
importacao-pagamento-tipo-boleto = Paid boleto
importacao-pagamento-tipo-outro = Payment
importacao-pagamento-data = Date
importacao-pagamento-quem-recebeu = Paid to
importacao-pagamento-quem-pagou = Paid by
importacao-pagamento-instituicao = Institution
importacao-pagamento-e2e = Transaction ID
importacao-pagamento-ligar-a = Link to
importacao-pagamento-nenhum = No statement transaction matches (same amount, within 2 days of the date).
importacao-pagamento-criar-lancamento = Create the transaction
importacao-pagamento-usar-previsto = Use the planned bill as the payment
importacao-pagamento-quitar = Settle the planned bill { $descricao } ({ $data })
importacao-pagamento-favorecido = Payee
importacao-pagamento-sem-imagem-dica = The image isn't kept: only the data read goes into the transaction's note.
importacao-pagamento-salvar-comprovante = Save the receipt data
importacao-pagamento-comprovante-salvo = Receipt linked to the transaction
importacao-pagamento-ja-ligado = This receipt is already linked to { $descricao } ({ $data }).
importacao-desfazer-historico = To undo it, use Settings › Change history.

## Caixa de entrada de arquivos

caixa-titulo = File inbox
caixa-explica = Files put in { $pasta } (by you or by an AI agent) land here: Treasury reads them, keeps them in the vault and removes them from the folder. Import each one when you want.
caixa-desligada = The inbox watch is off (Settings › Preferences).
caixa-mostrar-todos = Also show imported and dismissed
caixa-vazia = Nothing in the inbox
caixa-vazia-texto = Put a statement, brokerage note or pension statement in { $pasta } and it shows up here in seconds.
caixa-lista = Files in the inbox
caixa-importar = Import
caixa-descartar = Dismiss
caixa-descartar-nome = Dismiss { $nome }
caixa-erro-abrir = Could not open the file
caixa-status-pendente = to import
caixa-status-importado = imported
caixa-status-descartado = dismissed
caixa-status-desconhecido = unrecognized type
caixa-aviso-novo = New file in the inbox: { $tipo }
caixa-aviso-desconhecido = { $nome } arrived in the inbox, but its type was not recognized
caixa-aviso-revisar = Review
caixa-nota-abrir = Review and record
caixa-nota-abrir-nome = Review and record { $nome }
caixa-nota-titulo = Note { $nome }
caixa-nota-explica = Each line became a transaction. The account and category come from what you already recorded: check them and record one by one or all at once. Lines without a date go on { $data }.
    .simples = Each line of the note becomes an expense. Check the account and record. Lines without a date go on { $data }.
caixa-nota-lista = Transactions in the note
caixa-nota-conta-de = Account for { $descricao }
caixa-nota-conta-escolher = Choose the account
caixa-nota-categoria-de = Category for { $descricao }
caixa-nota-lancar = Record
caixa-nota-lancar-nome = Record { $descricao }
caixa-nota-lancar-todas = Record all
    .simples = Record everything
caixa-nota-lancado = recorded
caixa-nota-lancados = { $n ->
    [one] 1 transaction recorded
   *[other] { $n } transactions recorded
}
caixa-nota-nao-lidas = Unread lines
caixa-nota-nao-lidas-explica = These lines did not become transactions. The note stays in the inbox until you fix the file or confirm below.
    .simples = Treasury did not understand these lines. The note stays here until you confirm below.
caixa-nota-linha = line { $linha }
caixa-nota-confirmar-nao-lidas = Remove from the inbox even with unread lines

## Documento como texto (Markdown)

documento-ver-texto = View as text
documento-ver-texto-nome = View { $nome } as text
documento-texto-titulo = { $nome } as text
documento-texto-lendo = Reading the document…
documento-texto-resumo =
    { $paginas ->
        [one] This is how AI assistants read this document: { $paginas } page, { $total } characters.
       *[other] This is how AI assistants read this document: { $paginas } pages, { $total } characters.
    }
documento-texto-ocr = The PDF is only an image: the text came from the computer's OCR and may have errors.
documento-texto-paginas-corridas = Pages as plain text (the check did not match): { $paginas }.
documento-texto-conteudo = Document content
documento-texto-copiar = Copy
documento-texto-copiado = Text copied

## Investment trades in CSV (docs/import-trades-csv.md)

importacao-opcsv-titulo = Import trades from a CSV
importacao-opcsv-etapa-arquivo = File
importacao-opcsv-etapa-colunas = Columns
importacao-opcsv-etapa-previa = Preview
importacao-opcsv-etapa-resultado = Result
importacao-opcsv-conta = Broker or exchange account
importacao-opcsv-conta-dica = The trades of the file go to this account.
importacao-opcsv-arquivo = CSV file
importacao-opcsv-arquivo-dica = The trade history exported by the broker or exchange, with one operation per row.
importacao-opcsv-generico = The reader is generic: it recognizes the columns by their name and shows everything before writing. Check the preview.
importacao-opcsv-ler = Read file
importacao-opcsv-lendo = Reading the file…
importacao-opcsv-confianca-alta = { $n } rows. The columns were recognized by their name; check and go on.
importacao-opcsv-confianca-media = { $n } rows. The columns were recognized, but part of the rows could not be read: check the date and the quantity.
importacao-opcsv-confianca-baixa = { $n } rows. Not every column could be recognized: choose the missing ones.
importacao-opcsv-lembrado = Columns of the last import into this account. Check and go on.
importacao-opcsv-col-data = Date
importacao-opcsv-col-lado = Buy or sell
importacao-opcsv-col-ativo = Asset
importacao-opcsv-col-par = Pair (asset and currency together)
importacao-opcsv-col-quantidade = Quantity
importacao-opcsv-col-preco = Unit price
importacao-opcsv-col-total = Total
importacao-opcsv-col-taxa = Fee
importacao-opcsv-col-moeda-taxa = Fee currency
importacao-opcsv-col-cotacao = Price currency
importacao-opcsv-col-tipo = Kind of row (deposit, withdrawal, yield)
importacao-opcsv-col-id = Operation id
importacao-opcsv-col-hora = Time
importacao-opcsv-col-situacao = Status
importacao-opcsv-col-operacao = Operation
importacao-opcsv-col-valor = Value
importacao-opcsv-formato-auto = Automatic
importacao-opcsv-cripto = The file is from a crypto exchange
importacao-opcsv-cripto-dica = An asset that is not registered yet comes in as a crypto asset.
importacao-opcsv-ver-previa = See preview
importacao-opcsv-linhas = Rows
importacao-opcsv-resumo = { $novas } to write, { $repetidas } already recorded, { $fora } left out
importacao-opcsv-ativos-rotulo = New assets
importacao-opcsv-ativos-novos = { $n ->
    [one] 1 asset will be registered
   *[other] { $n } assets will be registered
}
importacao-opcsv-situacao-nova = New
importacao-opcsv-situacao-repetida = Already recorded
importacao-opcsv-situacao-fora = Left out
importacao-opcsv-acao-compra = Purchase
importacao-opcsv-acao-venda = Sale
importacao-opcsv-acao-troca = Swap
importacao-opcsv-acao-recebimento = Received
importacao-opcsv-recebe = receives { $quantidade } { $ativo }
importacao-opcsv-cadastra = registers the asset
importacao-opcsv-linha-n = row { $n }
importacao-opcsv-tabela = Trades of the file
importacao-opcsv-filtrar = Filter the rows
importacao-opcsv-gravar = Write
importacao-opcsv-gravar-linha = Write row { $n }
importacao-opcsv-gravar-n = { $n ->
    [one] Write 1 trade
   *[other] Write { $n } trades
}
importacao-opcsv-caixa = Move the account's cash
importacao-opcsv-caixa-dica = Records the money going in or out with each purchase and sale. Leave it off if the account statement is imported apart.
importacao-opcsv-resultado = { $n ->
    [one] 1 trade written to { $conta }.
   *[other] { $n } trades written to { $conta }.
}
importacao-opcsv-gravadas = { $n ->
    [one] 1 trade imported
   *[other] { $n } trades imported
}
importacao-opcsv-desfeita = Import undone

## Bring from another app (docs/migration-from-another-app.md)

importacao-migrar-entrada = Bring from another app
importacao-migrar-entrada-dica = A spreadsheet or CSV from another app, with several accounts and categories.
importacao-migrar-titulo = Bring the history from another app
    .simples = Bring what you kept somewhere else
importacao-migrar-descricao = Accounts, categories and transactions at once, undone in one step.
    .simples = The accounts, categories and spending come together. If you don't like it, you can undo it all.
importacao-migrar-explicacao = Export the history of the app you used (or use your own spreadsheet) as CSV or Excel. Treasury recognises the columns by their name: date, amount or in and out, description, category, subcategory, account, tags, notes, type and member. You check everything before saving.
    .simples = Save the history of the other app (or your spreadsheet) as CSV or Excel and pick the file here. You check everything before saving.
importacao-migrar-etapa-arquivo = File
importacao-migrar-etapa-colunas = Columns
importacao-migrar-etapa-contas = Accounts
importacao-migrar-etapa-categorias = Categories
importacao-migrar-etapa-previa = Preview
importacao-migrar-etapa-saldos = Balances
importacao-migrar-arquivo = File from the other app
importacao-migrar-arquivo-dica = CSV, .xlsx, .xls or .ods. In a spreadsheet, the sheet with the most rows is read.
importacao-migrar-colunas-reconhecidas = { $n } rows. The columns were recognised by their name; check them and adjust what you need.
importacao-migrar-colunas-nao-reconhecidas = I could not recognise the columns by their name. Choose which column is the date, the description and the amount.
importacao-migrar-col-conta = Account
importacao-migrar-col-categoria = Category
importacao-migrar-col-subcategoria = Subcategory
importacao-migrar-col-tags = Tags
importacao-migrar-col-notas = Notes
importacao-migrar-col-tipo = Type (income, expense, transfer)
importacao-migrar-col-membro = Family member
importacao-migrar-col-entrada = In
importacao-migrar-col-saida = Out
importacao-migrar-entrada-saida = In and out in separate columns
importacao-migrar-amostra = First rows of the file
importacao-migrar-continuar = Continue
importacao-migrar-contas-dica = { $n } transactions from { $inicio } to { $fim }. Say where each account of the file goes.
importacao-migrar-sem-conta = No account in the file
importacao-migrar-n-lancamentos = { $n ->
    [one] { $n } transaction
   *[other] { $n } transactions
}
importacao-migrar-usar-conta = Goes to
importacao-migrar-criar-conta = Create a new account
importacao-migrar-deixar-fora = Leave out
importacao-migrar-conta-nova-nome = Imported account
importacao-migrar-nome-conta = Account name
importacao-migrar-moeda = Currency
importacao-migrar-fechamento = Closing day
importacao-migrar-vencimento = Due day
importacao-migrar-membros-desconhecidos = People in the file who are not in the family: { $nomes }. Those transactions keep the account holder.
importacao-migrar-erros = { $n ->
    [one] { $n } row could not be read and is left out.
   *[other] { $n } rows could not be read and are left out.
}
importacao-migrar-categorias-dica = Categories with the same name as yours are already chosen. The others are created, or you pick one of yours or leave them uncategorised. “A > B” becomes category A with subcategory B.
importacao-migrar-encontrada = already exists
importacao-migrar-categoria-de = Category for { $nome }
importacao-migrar-criar-categoria = Create this category
importacao-migrar-sem-categoria = Leave uncategorised
importacao-migrar-resumo = { $novos } new · { $anotados } already noted by hand · { $existentes } already in the vault · { $erros } with errors
    .simples = { $novos } new · { $anotados } you had already noted · { $existentes } were already here · { $erros } with a problem
importacao-migrar-a-criar = { $contas } accounts and { $categorias } categories will be created.
importacao-migrar-por-conta = Transactions per account
importacao-migrar-conta = Account
importacao-migrar-novos = New
importacao-migrar-ja-existem = Already there
importacao-migrar-com-erro = With errors
importacao-migrar-nova = new
importacao-migrar-erro-linha = { $conta }, row { $linha }: { $erro }
importacao-migrar-incluir-possiveis = Also save the { $n } possible repeats
importacao-migrar-transferencias = Transfers between the accounts
importacao-migrar-transferencias-dica = Money out of one account and the same amount into another on the same day: they are linked as one transfer. Untick the ones that are not.
importacao-migrar-par = { $data }: { $valor } from { $de } to { $para }
importacao-migrar-backup = This is a large import: a backup of the vault is made before saving.
importacao-migrar-trazer = { $n ->
    [one] Bring { $n } transaction
   *[other] Bring { $n } transactions
}
importacao-migrar-concluida = { $n ->
    [one] { $n } transaction brought
   *[other] { $n } transactions brought
}
importacao-migrar-concluida-dica = To undo it all at once, use the change history.
importacao-migrar-trazidos = { $n } transactions brought, { $transferencias } transfers linked.
importacao-migrar-confira-saldos = Check the balance of each account
importacao-migrar-confira-saldos-dica = Type the balance the account has at the bank today. The difference goes in as an adjustment on the first day of the history, so the balance is right from the start.
    .simples = Type how much the account has today. If it differs, Treasury fixes the starting balance.
importacao-migrar-saldo-calculado = From the history:
importacao-migrar-saldo-hoje = Balance today
importacao-migrar-conferir = Check
importacao-migrar-saldo-bate = The balance matches.
importacao-migrar-saldo-ajustado = Balance adjusted from the first day.
importacao-migrar-concluir = Done
