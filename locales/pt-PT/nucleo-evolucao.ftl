# Evolução dos impostos (núcleo, `tax_burden::history` e `tax_burden::changes`): a série ano a
# ano, as notas, as frases das alterações de regra e o erro do período
nucleo-evolucao-erro-ate = A data final tem de estar dentro de { $ano }.
nucleo-evolucao-erro-anos = O número de anos vai de 1 a 10.
nucleo-evolucao-nota-mes-sem-tabela =
    { $n ->
        [one] { $n } mês de salário ficou sem imposto sobre o rendimento e contribuição estimados: a aplicação só tem as tabelas a partir de { $desde }.
       *[other] { $n } meses de salário ficaram sem imposto sobre o rendimento e contribuição estimados: a aplicação só tem as tabelas a partir de { $desde }.
    }
nucleo-evolucao-nota-consumo = O imposto do consumo usa as mesmas percentagens em todos os anos (dados { $versao }): a fonte oficial não tem um número por ano com esse detalhe.
nucleo-evolucao-nota-sem-tabela = Antes de { $desde }, a aplicação não tem tabela de imposto sobre o rendimento nem de contribuição: o salário desses meses só entra com recibo de vencimento ou declaração de rendimentos.
nucleo-evolucao-nota-sem-inflacao = Sem dado de inflação para { $anos }: esses valores ficam sem correção.
nucleo-evolucao-mudanca-generica = Alteração de regra ({ $area }, { $chave }).
nucleo-evolucao-mudanca-income-tax-exempt-up-to = Imposto sobre o rendimento: escalão isento de { $de } para { $para } por mês.
nucleo-evolucao-mudanca-income-tax-brackets = Imposto sobre o rendimento: escalões e taxas da tabela mensal alterados.
nucleo-evolucao-mudanca-income-tax-simplified-discount =
    { $tem_de ->
        [sim] Imposto sobre o rendimento: desconto simplificado mensal de { $de } para { $para }.
       *[nao] Imposto sobre o rendimento: passa a existir um desconto simplificado mensal de { $para }.
    }
nucleo-evolucao-mudanca-income-tax-dependent-deduction = Imposto sobre o rendimento: dedução por dependente de { $de } para { $para } por mês.
nucleo-evolucao-mudanca-income-tax-reduction-added =
    { $tem_de ->
        [sim] Imposto sobre o rendimento: redução do imposto mensal para rendimentos até { $de } (total) e até { $para } (parcial).
       *[nao] Imposto sobre o rendimento: redução do imposto mensal para rendimentos até { $para }.
    }
nucleo-evolucao-mudanca-income-tax-reduction-removed = Imposto sobre o rendimento: a redução do imposto mensal deixa de se aplicar.
nucleo-evolucao-mudanca-income-tax-reduction-changed = Imposto sobre o rendimento: limites da redução do imposto mensal alterados.
nucleo-evolucao-mudanca-social-security-ceiling = Contribuição para a segurança social do trabalhador: teto de { $de } para { $para }.
nucleo-evolucao-mudanca-social-security-first-band = Contribuição para a segurança social do trabalhador: primeiro escalão de { $de } para { $para }.
nucleo-evolucao-mudanca-social-security-bands = Contribuição para a segurança social do trabalhador: limites dos escalões intermédios atualizados.
nucleo-evolucao-mudanca-social-security-rates = Contribuição para a segurança social do trabalhador: taxas dos escalões alteradas.
nucleo-evolucao-mudanca-employer-relief-cpp = Contribuição da entidade empregadora sobre a folha salarial, para empresas com desoneração: de { $de } para { $para }.
nucleo-evolucao-mcp-resumo =
    { $anos ->
        [one] Impostos estimados de { $anos } ano.
       *[other] Impostos estimados de { $anos } anos.
    }
