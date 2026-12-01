# Evolución de los impuestos (núcleo, `tax_burden::history` y `tax_burden::changes`): la serie
# año a año, las notas, las frases de los cambios de regla y el error del período
nucleo-evolucao-erro-ate = La fecha final debe estar dentro de { $ano }.
nucleo-evolucao-erro-anos = El número de años va de 1 a 10.
nucleo-evolucao-nota-mes-sem-tabela = { $n ->
        [one] { $n } mes de sueldo quedó sin impuesto sobre la renta ni contribución estimados: la app solo tiene las tablas desde { $desde }.
       *[other] { $n } meses de sueldo quedaron sin impuesto sobre la renta ni contribución estimados: la app solo tiene las tablas desde { $desde }.
    }
nucleo-evolucao-nota-consumo = El impuesto del consumo usa los mismos porcentajes en todos los años (datos { $versao }): la fuente oficial no tiene una cifra por año con ese detalle.
nucleo-evolucao-nota-sem-tabela = Antes de { $desde }, la app no tiene tabla del impuesto sobre la renta ni de la contribución: el sueldo de esos meses solo cuenta con recibo de sueldo o constancia de ingresos.
nucleo-evolucao-nota-sem-inflacao = Sin dato de inflación para { $anos }: esos montos quedan sin corrección.
nucleo-evolucao-mudanca-generica = Cambio de regla ({ $area }, { $chave }).
nucleo-evolucao-mudanca-income-tax-exempt-up-to = Impuesto sobre la renta: tramo exento de { $de } a { $para } por mes.
nucleo-evolucao-mudanca-income-tax-brackets = Impuesto sobre la renta: tramos y alícuotas de la tabla mensual modificados.
nucleo-evolucao-mudanca-income-tax-simplified-discount = { $tem_de ->
        [sim] Impuesto sobre la renta: descuento simplificado mensual de { $de } a { $para }.
       *[nao] Impuesto sobre la renta: empieza un descuento simplificado mensual de { $para }.
    }
nucleo-evolucao-mudanca-income-tax-dependent-deduction = Impuesto sobre la renta: deducción por dependiente de { $de } a { $para } por mes.
nucleo-evolucao-mudanca-income-tax-reduction-added = { $tem_de ->
        [sim] Impuesto sobre la renta: reducción del impuesto mensual para ingresos de hasta { $de } (total) y hasta { $para } (parcial).
       *[nao] Impuesto sobre la renta: reducción del impuesto mensual para ingresos de hasta { $para }.
    }
nucleo-evolucao-mudanca-income-tax-reduction-removed = Impuesto sobre la renta: la reducción del impuesto mensual deja de valer.
nucleo-evolucao-mudanca-income-tax-reduction-changed = Impuesto sobre la renta: límites de la reducción del impuesto mensual modificados.
nucleo-evolucao-mudanca-social-security-ceiling = Contribución a la seguridad social del empleado: tope de { $de } a { $para }.
nucleo-evolucao-mudanca-social-security-first-band = Contribución a la seguridad social del empleado: primer tramo de { $de } a { $para }.
nucleo-evolucao-mudanca-social-security-bands = Contribución a la seguridad social del empleado: límites de los tramos intermedios actualizados.
nucleo-evolucao-mudanca-social-security-rates = Contribución a la seguridad social del empleado: alícuotas de los tramos modificadas.
nucleo-evolucao-mudanca-employer-relief-cpp = Contribución patronal sobre la nómina, para empresas con desoneración de la nómina: de { $de } a { $para }.
nucleo-evolucao-mcp-resumo = { $anos ->
        [one] Impuestos estimados de { $anos } año.
       *[other] Impuestos estimados de { $anos } años.
    }
