# Evolution of the taxes (core, `tax_burden::history` and `tax_burden::changes`): the
# year-by-year series, the notes, the sentences of the rule changes and the period error
nucleo-evolucao-erro-ate = The end date must be within { $ano }.
nucleo-evolucao-erro-anos = The number of years goes from 1 to 10.
nucleo-evolucao-nota-mes-sem-tabela = { $n ->
        [one] { $n } month of wages has no estimated income tax or contribution: the app only has the tables from { $desde } on.
       *[other] { $n } months of wages have no estimated income tax or contribution: the app only has the tables from { $desde } on.
    }
nucleo-evolucao-nota-consumo = The tax on consumption uses the same percentages in every year (data { $versao }): the official source has no yearly figure at this detail.
nucleo-evolucao-nota-sem-tabela = Before { $desde }, the app has no income tax or contribution table: wages of those months only count with a payslip or an income statement.
nucleo-evolucao-nota-sem-inflacao = No inflation data for { $anos }: those amounts are not corrected.
nucleo-evolucao-mudanca-generica = Rule change ({ $area }, { $chave }).
nucleo-evolucao-mudanca-income-tax-exempt-up-to = Income tax: exempt bracket from { $de } to { $para } a month.
nucleo-evolucao-mudanca-income-tax-brackets = Income tax: brackets and rates of the monthly table changed.
nucleo-evolucao-mudanca-income-tax-simplified-discount = { $tem_de ->
        [sim] Income tax: monthly simplified discount from { $de } to { $para }.
       *[nao] Income tax: a monthly simplified discount of { $para } starts.
    }
nucleo-evolucao-mudanca-income-tax-dependent-deduction = Income tax: deduction per dependent from { $de } to { $para } a month.
nucleo-evolucao-mudanca-income-tax-reduction-added = { $tem_de ->
        [sim] Income tax: reduction of the monthly tax for income up to { $de } (full) and up to { $para } (partial).
       *[nao] Income tax: reduction of the monthly tax for income up to { $para }.
    }
nucleo-evolucao-mudanca-income-tax-reduction-removed = Income tax: the reduction of the monthly tax ends.
nucleo-evolucao-mudanca-income-tax-reduction-changed = Income tax: limits of the monthly tax reduction changed.
nucleo-evolucao-mudanca-social-security-ceiling = Employee social security contribution: ceiling from { $de } to { $para }.
nucleo-evolucao-mudanca-social-security-first-band = Employee social security contribution: first band from { $de } to { $para }.
nucleo-evolucao-mudanca-social-security-bands = Employee social security contribution: limits of the middle bands updated.
nucleo-evolucao-mudanca-social-security-rates = Employee social security contribution: rates of the bands changed.
nucleo-evolucao-mudanca-employer-relief-cpp = Employer contribution on payroll, for companies with payroll relief: from { $de } to { $para }.
nucleo-evolucao-mcp-resumo = { $anos ->
        [one] Estimated taxes for { $anos } year.
       *[other] Estimated taxes for { $anos } years.
    }
