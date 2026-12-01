# Evolução dos impostos (núcleo, `tax_burden::history` e `tax_burden::changes`): a série ano a
# ano, as notas, as frases das mudanças de regra e o erro do período
nucleo-evolucao-erro-ate = A data final precisa estar dentro de { $ano }.
nucleo-evolucao-erro-anos = O número de anos vai de 1 a 10.
nucleo-evolucao-nota-mes-sem-tabela =
    { $n ->
        [one] { $n } mês de salário ficou sem imposto de renda e contribuição estimados: o app só tem as tabelas a partir de { $desde }.
       *[other] { $n } meses de salário ficaram sem imposto de renda e contribuição estimados: o app só tem as tabelas a partir de { $desde }.
    }
nucleo-evolucao-nota-consumo = O imposto do consumo usa os mesmos percentuais em todos os anos (dados { $versao }): a fonte oficial não tem um número por ano nesse detalhe.
nucleo-evolucao-nota-sem-tabela = Antes de { $desde }, o app não tem tabela de imposto de renda e contribuição: o salário desses meses só entra com holerite ou informe de rendimentos.
nucleo-evolucao-nota-sem-inflacao = Sem dado de inflação para { $anos }: esses valores ficam sem correção.
nucleo-evolucao-mudanca-generica = Mudança de regra ({ $area }, { $chave }).
nucleo-evolucao-mudanca-income-tax-exempt-up-to = Imposto de renda: faixa isenta de { $de } para { $para } por mês.
nucleo-evolucao-mudanca-income-tax-brackets = Imposto de renda: faixas e alíquotas da tabela mensal alteradas.
nucleo-evolucao-mudanca-income-tax-simplified-discount =
    { $tem_de ->
        [sim] Imposto de renda: desconto simplificado mensal de { $de } para { $para }.
       *[nao] Imposto de renda: desconto simplificado mensal passa a existir, de { $para }.
    }
nucleo-evolucao-mudanca-income-tax-dependent-deduction = Imposto de renda: dedução por dependente de { $de } para { $para } por mês.
nucleo-evolucao-mudanca-income-tax-reduction-added =
    { $tem_de ->
        [sim] Imposto de renda: redução do imposto mensal para renda de até { $de } (total) e até { $para } (parcial).
       *[nao] Imposto de renda: redução do imposto mensal para renda de até { $para }.
    }
nucleo-evolucao-mudanca-income-tax-reduction-removed = Imposto de renda: a redução do imposto mensal deixa de valer.
nucleo-evolucao-mudanca-income-tax-reduction-changed = Imposto de renda: limites da redução do imposto mensal alterados.
nucleo-evolucao-mudanca-social-security-ceiling = Contribuição previdenciária do empregado: teto de { $de } para { $para }.
nucleo-evolucao-mudanca-social-security-first-band = Contribuição previdenciária do empregado: primeira faixa de { $de } para { $para }.
nucleo-evolucao-mudanca-social-security-bands = Contribuição previdenciária do empregado: limites das faixas intermediárias atualizados.
nucleo-evolucao-mudanca-social-security-rates = Contribuição previdenciária do empregado: alíquotas das faixas alteradas.
nucleo-evolucao-mudanca-employer-relief-cpp = Contribuição patronal sobre a folha, para empresas com desoneração: de { $de } para { $para }.
nucleo-evolucao-mcp-resumo =
    { $anos ->
        [one] Impostos estimados de { $anos } ano.
       *[other] Impostos estimados de { $anos } anos.
    }
