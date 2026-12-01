# Impostos › o que o empregador pagou por causa do emprego CLT (só em cofre do Brasil;
# docs/brazil/employer-charges.md): o cartão, o resumo do topo, o aviso da tela, o diálogo das
# três perguntas e a consulta do CNPJ (OpenCNPJ) na Família, no holerite e na conta FGTS.
# Linguagem neutra: nada de juízo sobre o valor dos encargos. Termos oficiais (INSS, FGTS, RAT,
# FAP, CNAE, MEI, Simples Nacional) ficam como estão. pt-BR é o idioma de origem.

## Tela e resumo

impostos-empregador-aviso-tela = É uma estimativa aproximada, calculada a partir das leis e tabelas públicas.
impostos-empregador-resumo = Pago pelo empregador por causa do seu emprego
    .simples = Pago pela empresa por causa do seu emprego
impostos-empregador-resumo-dica = Estimativa, fora do total acima. O FGTS fica à parte.
impostos-empregador-resumo-pendente = Responda as perguntas do emprego no cartão do empregador.

## Cartão

impostos-empregador-titulo = Pago pelo empregador por causa do emprego
    .simples = O que a empresa pagou além do seu salário
impostos-empregador-frase = Para cada { $cem } de salário bruto, o empregador pagou cerca de { $publico } à Previdência e a outras entidades e depositou { $fgts } no seu FGTS.
    .simples = A cada { $cem } de salário, a empresa pagou cerca de { $publico } à Previdência e a outras entidades e pôs { $fgts } no seu FGTS.
impostos-empregador-frase-fgts = Para cada { $cem } de salário bruto, o empregador depositou { $fgts } no seu FGTS.
    .simples = A cada { $cem } de salário, a empresa pôs { $fgts } no seu FGTS.
impostos-empregador-faixa = Conforme o tipo de empresa, o empregador também pagou entre { $de } (Simples Nacional, onde a contribuição é sobre o faturamento) e { $ate } (regra geral).
impostos-empregador-publico = À Previdência e a outras entidades
impostos-empregador-publico-dica = Não saiu do salário.
impostos-empregador-publico-pendente = Falta saber o tipo de empregador.
impostos-empregador-fgts = Depositado no seu FGTS
impostos-empregador-fgts-dica = Dinheiro seu, não é imposto.
impostos-empregador-aviso = Estimativa aproximada: o empregador pagou estes valores por causa do salário, sem desconto no salário, e eles não estão no total acima. Os valores reais dependem de dados que só a empresa tem.
impostos-empregador-como = Como calculamos e fontes
impostos-empregador-ver-detalhes = Ver detalhes
impostos-empregador-ocultar-detalhes = Ocultar detalhes
impostos-empregador-perguntas = Responder 3 perguntas sobre { $emprego }
impostos-empregador-editar = Perfil do empregador
impostos-empregador-emprego = { $membro } · { $emprego }
impostos-empregador-base = Base aproximada: { $valor } ({ $origem })
impostos-empregador-origem-extrato = extrato do FGTS
impostos-empregador-origem-holerites = holerites
impostos-empregador-origem-cadastro = salário cadastrado
impostos-empregador-parcial = parte pelo salário cadastrado
impostos-empregador-sem-base = Cadastre o salário bruto do emprego ou importe um holerite para estimar.
impostos-empregador-falta-empregador = Falta saber quem é o empregador e o tamanho da empresa: até lá, só o FGTS entra.
impostos-empregador-falta-setor = Atividade da empresa não informada: usamos a faixa mais comum.
impostos-empregador-nao-atribuido-simples = A empresa está no Simples Nacional e paga a contribuição previdenciária sobre o faturamento: essa parte não dá para atribuir ao salário.
impostos-empregador-nao-atribuido-desoneracao = Parte da contribuição é paga sobre o faturamento (desoneração da folha) e não dá para atribuir ao salário.
impostos-empregador-nao-atribuido-rural = Empregadores rurais contribuem sobre a produção: essa parte não dá para atribuir ao salário.
impostos-empregador-linhas = Linhas de { $emprego }
impostos-empregador-taxa = { $taxa } da base

## Como calculamos e fontes

impostos-empregador-fontes-descricao = Cada parte do cálculo, a regra em uma frase e a lei. Os links abrem no navegador.
impostos-empregador-fontes-base-titulo = Base
impostos-empregador-fontes-base = A remuneração do ano: salário, horas extras, 13º e férias com o terço. PLR, vale-transporte e benefícios ficam de fora (Lei 8.212/1991, art. 28). Ordem de preferência: depósitos do extrato do FGTS ÷ 8%, holerites, salário cadastrado.
impostos-empregador-fontes-regras-titulo = Regras
impostos-empregador-fontes-regra-geral = Empresa fora do Simples: 20% de INSS patronal (22,5% em bancos e financeiras), seguro de acidente de 1% a 3% vezes o FAP, terceiros conforme a atividade e 8% de FGTS.
impostos-empregador-fontes-regra-simples = Simples Nacional: a contribuição previdenciária vai no pagamento único sobre o faturamento; o FGTS é pago à parte. Construção, vigilância, limpeza e advocacia pagam o INSS patronal e o seguro de acidente fora do Simples.
impostos-empregador-fontes-regra-mei = MEI com empregado: 3% de INSS patronal e 8% de FGTS.
impostos-empregador-fontes-regra-desoneracao = Desoneração da folha: parte da contribuição sobre o faturamento; sobre a folha, 5% em 2025, 10% em 2026, 15% em 2027 e 20% a partir de 2028, sem o 13º de 2025 a 2027.
impostos-empregador-fontes-regra-domestico = Empregador doméstico: 8% de INSS, 0,8% de seguro de acidente, 8% de FGTS e 3,2% depositados para a indenização na dispensa.
impostos-empregador-fontes-regra-outros = Entidade beneficente com isenção: só o FGTS. Órgão do governo: 20%, seguro de acidente de 2% vezes o FAP, sem terceiros. Produtor rural: 2,7% de terceiros e o FGTS; a contribuição é sobre a produção.
impostos-empregador-fontes-cenarios-titulo = Cenários
impostos-empregador-fontes-cenarios = O seguro de acidente varia com o FAP da empresa (0,5 a 2,0), que não é público: o conservador usa a menor alíquota da atividade × 0,5, o provável a mais comum × 1,0 e o elevado a maior × 2,0. Com o CNAE, a alíquota é exata; com o FAP, os três ficam iguais. Sem resposta sobre a desoneração, o conservador a usa.
impostos-empregador-fontes-versao = Dados { $versao }, revisados em { $data }.
impostos-empregador-fontes-lista = Fontes ({ $n })

## Diálogo das três perguntas

impostos-empregador-dialogo-titulo = Empregador de { $emprego }
impostos-empregador-dialogo-descricao = Três perguntas sobre o empregador, todas com "Não sei". Dá para mudar depois.
impostos-empregador-q1 = Quem é o empregador?
impostos-empregador-q1-company = Uma empresa
impostos-empregador-q1-household = Uma família ou pessoa (trabalho doméstico)
impostos-empregador-q1-charity = Entidade beneficente com isenção (hospital, escola ou associação sem fins lucrativos)
impostos-empregador-q1-public = Um órgão do governo
impostos-empregador-q1-rural = Fazenda ou produtor rural
impostos-empregador-nao-sei = Não sei
impostos-empregador-q2 = Qual o tamanho da empresa?
impostos-empregador-q2-simples = Pequena, no Simples Nacional
impostos-empregador-q2-mei = Microempreendedor (MEI)
impostos-empregador-q2-general = Média ou grande (fora do Simples)
impostos-empregador-q2-ajuda = Bancos, empresas na bolsa, multinacionais e empresas que faturam mais de 4,8 milhões de reais por ano não podem estar no Simples. O RH da empresa sabe.
impostos-empregador-q2-receita = Conferir no site da Receita Federal
impostos-empregador-q2-cnpj = CNPJ do emprego: { $cnpj }
impostos-empregador-q3 = O que a empresa faz?
impostos-empregador-setor-commerce = Loja, supermercado, restaurante, hotel
impostos-empregador-setor-industry = Fábrica, energia, telecomunicações
impostos-empregador-setor-construction = Construção
impostos-empregador-setor-technology = Tecnologia, software, call center
impostos-empregador-setor-bank = Banco
impostos-empregador-setor-finance = Seguradora, corretora, outra financeira
impostos-empregador-setor-transport = Transporte e logística
impostos-empregador-setor-health = Hospital, clínica, laboratório
impostos-empregador-setor-education = Escola, faculdade, cursos
impostos-empregador-setor-services = Escritório e serviços em geral (consultoria, contabilidade, imobiliária)
impostos-empregador-setor-cleaning-security = Limpeza, segurança, serviços prediais
impostos-empregador-setor-media = Imprensa, rádio, TV, publicidade
impostos-empregador-setor-association = Condomínio, clube, associação, sindicato
impostos-empregador-setor-other = Outra / não sei
impostos-empregador-setor-escolha = Escolha a atividade
impostos-empregador-cnae = Código CNAE da empresa
impostos-empregador-cnae-dica = 7 dígitos, no cartão do CNPJ: dá a alíquota exata do seguro de acidente.
impostos-empregador-cnae-cartao = Ver o cartão do CNPJ na Receita Federal
impostos-empregador-desoneracao = A empresa usa a desoneração da folha?
impostos-empregador-sim = Sim
impostos-empregador-nao = Não
impostos-empregador-fap = FAP da empresa
impostos-empregador-fap-dica = De 0,5 a 2,0. Só a empresa sabe.
impostos-empregador-salvar = Salvar
impostos-empregador-cancelar = Cancelar
impostos-empregador-salvo = Perfil do empregador salvo
impostos-empregador-erro-salvar = Não deu para salvar o perfil do empregador

## Consulta do CNPJ (OpenCNPJ)

impostos-empregador-consultar = Consultar a empresa
impostos-empregador-consultando = Consultando…
impostos-empregador-consultar-aviso = Só o CNPJ vai para o OpenCNPJ, que republica os dados abertos da Receita Federal. O serviço fica sabendo que este endereço consultou esta empresa.
impostos-empregador-consultar-sem-cnpj = Informe o CNPJ do emprego no cadastro da renda para consultar a empresa.
impostos-empregador-consultar-erro = Não deu para consultar a empresa
impostos-empregador-cadastro = Pelo cadastro: { $nome }
impostos-empregador-sugestao-usar = Usar as respostas sugeridas
impostos-empregador-sugestao-aplicada = Respostas sugeridas aplicadas: confira e salve.
impostos-empregador-confirmar-entidade = Entidade sem fins lucrativos: confirme se ela tem a isenção da contribuição; se não tiver, escolha "Uma empresa".
impostos-empregador-confirmar-rural = A atividade principal é agropecuária: confirme se o empregador contribui sobre a produção.
impostos-empregador-confirmar-filial = O CNPJ é de uma filial: a atividade (CNAE) é a desse estabelecimento.
impostos-empregador-confirmar-inativo = O cadastro não está ativo.
impostos-empregador-usar-nome = Usar o nome oficial: { $nome }
impostos-empregador-botao-familia = Empregador
impostos-empregador-holerite-usar = Gravar também o perfil do empregador sugerido pelo cadastro
impostos-empregador-fgts-nome = Buscar o nome oficial pelo CNPJ
impostos-empregador-fgts-nome-salvo = Nome do empregador atualizado
