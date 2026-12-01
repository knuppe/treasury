# Encargos do empregador sobre o salário CLT (núcleo, `tax_burden::employer`, `income::employer`
# e `cnpj`): nomes das linhas, para onde vai cada valor, notas, erros (em minúsculas, como frase
# de log) e a origem dos dados do CNPJ. Termos oficiais (INSS, FGTS, RAT, FAP, INCRA, SENAI,
# SESC…) ficam como estão. pt-BR é o idioma de origem.

## Linhas

nucleo-empregador-linha-cpp = INSS patronal (contribuição do empregador)
nucleo-empregador-linha-cpp-surcharge = Adicional de instituições financeiras
nucleo-empregador-linha-rat = Seguro de acidente de trabalho (RAT × FAP)
nucleo-empregador-linha-education = Salário-educação
nucleo-empregador-linha-incra = INCRA
nucleo-empregador-linha-senai = SENAI
nucleo-empregador-linha-sesi = SESI
nucleo-empregador-linha-senac = SENAC
nucleo-empregador-linha-sesc = SESC
nucleo-empregador-linha-sest = SEST
nucleo-empregador-linha-senat = SENAT
nucleo-empregador-linha-sebrae = SEBRAE
nucleo-empregador-linha-system-s = Sistema S e SEBRAE (setor não informado)
nucleo-empregador-linha-fgts = FGTS
nucleo-empregador-linha-fgts-compensation = FGTS: depósito antecipado da indenização (doméstico)

## Para onde vai

nucleo-empregador-destino-cpp = Fundo do regime geral da Previdência: aposentadorias, pensões e auxílios.
nucleo-empregador-destino-cpp-surcharge = Fundo do regime geral da Previdência.
nucleo-empregador-destino-rat = Benefícios por acidente de trabalho e aposentadoria especial.
nucleo-empregador-destino-education = Educação básica pública (FNDE, dividido com estados e municípios).
nucleo-empregador-destino-incra = Reforma agrária.
nucleo-empregador-destino-senai = Formação profissional da indústria, por entidade privada.
nucleo-empregador-destino-sesi = Serviço social da indústria, por entidade privada.
nucleo-empregador-destino-senac = Formação profissional do comércio e serviços, por entidade privada.
nucleo-empregador-destino-sesc = Serviço social do comércio e serviços, por entidade privada.
nucleo-empregador-destino-sest = Serviço social do transporte, por entidade privada.
nucleo-empregador-destino-senat = Formação profissional do transporte, por entidade privada.
nucleo-empregador-destino-sebrae = Apoio às micro e pequenas empresas.
nucleo-empregador-destino-system-s = Formação profissional e serviço social do setor, por entidades privadas, e SEBRAE.
nucleo-empregador-destino-fgts = Conta do FGTS do trabalhador: o dinheiro é dele.
nucleo-empregador-destino-fgts-compensation = Conta do FGTS do trabalhador, para a indenização na dispensa.

## Notas

nucleo-empregador-nota-sem-tabela = Os encargos do empregador só são estimados a partir de janeiro de 2023: os meses anteriores ficaram de fora.
nucleo-empregador-nota-desoneracao = Num setor que pode usar a desoneração da folha, sem resposta sobre ela: o cenário conservador usa a desoneração, o provável e o elevado usam a regra geral.
nucleo-empregador-nota-sem-base = Há emprego CLT sem salário cadastrado nem holerite: cadastre o salário ou importe um holerite para estimar os encargos do empregador.
nucleo-empregador-nota-perguntas = { $n ->
    [one] Falta saber o tipo de empregador de 1 emprego: até a resposta, só o FGTS entra na estimativa.
   *[other] Falta saber o tipo de empregador de { $n } empregos: até a resposta, só o FGTS entra na estimativa.
}

## Dados do CNPJ

nucleo-empregador-cnpj-origem = Dados do CNPJ: Receita Federal (dados abertos), via OpenCNPJ, publicados em { $data }.
nucleo-empregador-cnpj-origem-sem-data = Dados do CNPJ: Receita Federal (dados abertos), via OpenCNPJ.

## Histórico

nucleo-empregador-motivo = Perfil do empregador de { $renda }

## Erros

nucleo-empregador-erro-brasil = o perfil do empregador e a consulta do CNPJ só existem num cofre do Brasil
nucleo-empregador-erro-clt = o perfil do empregador vale só para emprego CLT
nucleo-empregador-erro-setor = setor desconhecido: { $setor }
nucleo-empregador-erro-cnae = o CNAE { $cnae } não está no Anexo V do Decreto 3.048/1999: confira os 7 dígitos no cartão do CNPJ
nucleo-empregador-erro-fap = o FAP vai de 0,5 a 2,0
nucleo-empregador-erro-cnpj = CNPJ inválido: confira os 14 caracteres e os dígitos verificadores
nucleo-empregador-erro-resposta = a resposta do OpenCNPJ veio num formato inesperado
nucleo-empregador-erro-consulta = não deu para consultar o OpenCNPJ: { $erro }
nucleo-empregador-erro-cnpj-ausente = o CNPJ { $cnpj } não está na base aberta da Receita publicada pelo OpenCNPJ
nucleo-empregador-erro-so-interface = a consulta do CNPJ só pode ser feita por você, na interface do app
