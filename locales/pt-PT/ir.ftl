# Variante pt-PT (opcional) de Relatórios › IR (só no Brasil): o que faltar cai para pt-BR.
# Revisão: rascunho por IA, ainda sem revisão de um falante nativo.

ir-mes-sem-vendas-dica = Nenhuma venda em bolsa no mês.
ir-aviso = Apuramento auxiliar calculado com os seus dados; confira no programa da Receita Federal. Não é aconselhamento fiscal.
ir-aviso-titulo = Não é aconselhamento fiscal
ir-secao-apuracao = Apuramento mensal
ir-apurando = A apurar o ano
ir-carregando-darfs = A carregar os DARF
ir-copiar-a-mao = Selecione o valor e copie-o manualmente.
ir-meses-vazio = Nenhuma venda em bolsa neste ano.
ir-apuracao-de = Apuramento de { $mes }
ir-darf-gerado-texto = Código { $codigo }, vence a { $vencimento }. Emita a guia no Sicalc com estes valores.
ir-decripto-titulo = DeCripto: cripto fora de corretora brasileira
ir-decripto-carregando = A montar a lista de operações
ir-decripto-tabela-copiada-texto = { $n ->
    [one] 1 operação, com cabeçalho, pronta para colar numa folha de cálculo.
   *[other] { $n } operações, com cabeçalho, prontas para colar numa folha de cálculo.
}
ir-decripto-confirmar-contas = O lugar da cripto destas contas ainda é uma suposição da app: { $contas }. Confirme em "Onde a cripto está custodiada".
ir-decripto-nota = Operações com cripto em corretora no estrangeiro, em plataforma descentralizada ou em carteira própria. Quando a soma do mês passa o limite, quem fez as operações declara à Receita Federal no sistema Coleta Nacional, no e-CAC, até ao último dia útil do mês seguinte. O Treasury só prepara a lista: nada é enviado. A soma considera todas as operações listadas, a leitura mais cautelosa da regra, e o limite é por pessoa: use o filtro de membro.
ir-decripto-arquivo-botao = Ficheiro da Receita
ir-decripto-arquivo-titulo = Ficheiro da DeCripto de { $mes }
ir-decripto-arquivo-descricao = Ficheiro de texto no leiaute da Receita Federal, para enviar pelo sistema Coleta Nacional, no e-CAC.
ir-decripto-arquivo-nota = O ficheiro segue o leiaute { $versao } do manual da Receita. O Treasury não valida o ficheiro no sistema Coleta Nacional: execute a validação do sistema antes de transmitir e confira os registos.
ir-decripto-arquivo-carregando = A montar o ficheiro
ir-decripto-arquivo-exterior = Operações em corretora no estrangeiro
ir-decripto-arquivo-registros = { $n ->
    [one] 1 registo
   *[other] { $n } registos
}
ir-decripto-arquivo-salvar = Guardar ficheiro
ir-decripto-arquivo-salvar-de = Guardar { $arquivo }
ir-decripto-arquivo-salvar-titulo = Guardar o ficheiro da DeCripto
ir-decripto-arquivo-salvo = Ficheiro guardado sem criptografia
ir-decripto-arquivo-erro = Não foi possível guardar o ficheiro
ir-decripto-arquivo-vazio = Nenhuma operação do mês pôde ser escrita no ficheiro. Os motivos estão abaixo.
ir-decripto-arquivo-fora-titulo = Ficaram fora do ficheiro
ir-decripto-arquivo-fora-texto = Introduza estas operações no e-CAC, ou registe o dado em falta e monte o ficheiro de novo.
ir-decripto-arquivo-fora-de = Operações fora do ficheiro
ir-decripto-arquivo-contas-titulo = Dados das contas para o ficheiro
ir-decripto-arquivo-contas-texto = O leiaute pede o nome, o endereço na internet e o país da corretora no estrangeiro. Na carteira própria, pede a outra parte de cada operação: a app só sabe escrever quando ela é uma plataforma descentralizada.
ir-decripto-prestadora-pais-dica = Código de duas letras do país de domicílio fiscal da corretora: US, PT, KY…
ir-decripto-prestadora-plataforma-dica = Nome da plataforma por onde esta carteira opera. Deixe vazio se as operações são com pessoas: essas ficam fora do ficheiro.
ir-decripto-prestadora-salvar = Guardar dados
ir-decripto-prestadora-salvos = Dados da conta guardados
ir-notas-apuracao = Notas do apuramento
ir-periodo-apuracao = Período de apuramento
ir-vendas-apuracao = Vendas que entraram no apuramento
ir-darfs-vazio = Nenhum DARF gerado neste ano. Gere-o pelo apuramento do mês com imposto a pagar.
ir-lancamento = Movimento
ir-cancelar-darf-texto = O DARF de { $periodo } sai da lista e o mês volta a ficar a pagar (pode gerar outro). Pode desfazer pelo histórico de alterações.
ir-despesa-lancada = Despesa registada em Impostos e taxas › Imposto de renda.
ir-lancar-despesa = Registar a despesa na conta
ir-lancar-despesa-dica = Opcional: cria a despesa em Impostos e taxas › Imposto de renda. Se já importou o extrato, deixe em branco.
ir-nao-lancar = Não registar
ir-pago-atrasado = Pago depois do vencimento: o valor com coima e juros (Sicalc) pode ser maior do que o registado aqui.
ir-rendimentos-nota = Valores líquidos recebidos em { $ano }, em reais. O programa pede a entidade pagadora (CNPJ) de cada linha: confira no informe de rendimentos da corretora.
ir-exterior = Aplicações no estrangeiro (Lei 14.754/2023)
ir-ganho-exterior = ganho no estrangeiro
ir-rendimentos-exterior = rendimentos do estrangeiro
ir-imposto-pago-exterior = Imposto pago no estrangeiro
ir-imposto-pago-exterior-rotulo = imposto pago no estrangeiro
ir-exterior-nota = Apurado na declaração anual: 15% sobre o ganho (depois do prejuízo de anos anteriores) e sobre dividendos e juros brutos, menos o imposto pago no estrangeiro, que só vale até o imposto brasileiro de cada rendimento. Inclui no ganho os criptoativos de contas noutra moeda (os de contas em reais são apurados mês a mês, com DARF 4600).
