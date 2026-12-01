# Cargas del empleador sobre el salario CLT (núcleo, `tax_burden::employer`, `income::employer` y
# `cnpj`): nombres de las líneas, adónde va cada valor, notas, errores (en minúsculas, como línea
# de log) y el origen de los datos del CNPJ. Los términos oficiales (INSS, FGTS, RAT, FAP, INCRA,
# SENAI, SESC…) quedan como están.
# Revisión: borrador de IA, aún sin revisión de un hablante nativo.

## Líneas

nucleo-empregador-linha-cpp = INSS patronal (contribución del empleador)
nucleo-empregador-linha-cpp-surcharge = Adicional de las instituciones financieras
nucleo-empregador-linha-rat = Seguro de accidentes de trabajo (RAT × FAP)
nucleo-empregador-linha-education = Salário-educação
nucleo-empregador-linha-incra = INCRA
nucleo-empregador-linha-senai = SENAI
nucleo-empregador-linha-sesi = SESI
nucleo-empregador-linha-senac = SENAC
nucleo-empregador-linha-sesc = SESC
nucleo-empregador-linha-sest = SEST
nucleo-empregador-linha-senat = SENAT
nucleo-empregador-linha-sebrae = SEBRAE
nucleo-empregador-linha-system-s = Sistema S y SEBRAE (sector no informado)
nucleo-empregador-linha-fgts = FGTS
nucleo-empregador-linha-fgts-compensation = FGTS: depósito anticipado de la indemnización (doméstico)

## Adónde va

nucleo-empregador-destino-cpp = Fondo del régimen general de la Previsión: jubilaciones, pensiones y auxilios.
nucleo-empregador-destino-cpp-surcharge = Fondo del régimen general de la Previsión.
nucleo-empregador-destino-rat = Beneficios por accidente de trabajo y jubilación especial.
nucleo-empregador-destino-education = Educación básica pública (FNDE, repartido con estados y municipios).
nucleo-empregador-destino-incra = Reforma agraria.
nucleo-empregador-destino-senai = Formación profesional de la industria, por una entidad privada.
nucleo-empregador-destino-sesi = Servicio social de la industria, por una entidad privada.
nucleo-empregador-destino-senac = Formación profesional del comercio y los servicios, por una entidad privada.
nucleo-empregador-destino-sesc = Servicio social del comercio y los servicios, por una entidad privada.
nucleo-empregador-destino-sest = Servicio social del transporte, por una entidad privada.
nucleo-empregador-destino-senat = Formación profesional del transporte, por una entidad privada.
nucleo-empregador-destino-sebrae = Apoyo a las micro y pequeñas empresas.
nucleo-empregador-destino-system-s = Formación profesional y servicio social del sector, por entidades privadas, y SEBRAE.
nucleo-empregador-destino-fgts = Cuenta del FGTS del trabajador: el dinero es suyo.
nucleo-empregador-destino-fgts-compensation = Cuenta del FGTS del trabajador, para la indemnización en el despido.

## Notas

nucleo-empregador-nota-sem-tabela = Las cargas del empleador solo se estiman desde enero de 2023: los meses anteriores quedaron fuera.
nucleo-empregador-nota-desoneracao = En un sector que puede usar la desgravación de la nómina, sin respuesta sobre ella: el escenario conservador usa la desgravación, el probable y el elevado usan la regla general.
nucleo-empregador-nota-sem-base = Hay un empleo CLT sin salario registrado ni recibo de sueldo: registra el salario o importa un recibo para estimar las cargas del empleador.
nucleo-empregador-nota-perguntas = { $n ->
    [one] Falta saber el tipo de empleador de 1 empleo: hasta la respuesta, solo el FGTS entra en la estimación.
   *[other] Falta saber el tipo de empleador de { $n } empleos: hasta la respuesta, solo el FGTS entra en la estimación.
}

## Datos del CNPJ

nucleo-empregador-cnpj-origem = Datos del CNPJ: Receita Federal (datos abiertos), vía OpenCNPJ, publicados el { $data }.
nucleo-empregador-cnpj-origem-sem-data = Datos del CNPJ: Receita Federal (datos abiertos), vía OpenCNPJ.

## Historial

nucleo-empregador-motivo = Perfil del empleador de { $renda }

## Errores

nucleo-empregador-erro-brasil = el perfil del empleador y la consulta del CNPJ solo existen en una bóveda de Brasil
nucleo-empregador-erro-clt = el perfil del empleador solo vale para un empleo CLT
nucleo-empregador-erro-setor = sector desconocido: { $setor }
nucleo-empregador-erro-cnae = el CNAE { $cnae } no está en el Anexo V del Decreto 3.048/1999: revisa los 7 dígitos en la tarjeta del CNPJ
nucleo-empregador-erro-fap = el FAP va de 0,5 a 2,0
nucleo-empregador-erro-cnpj = CNPJ inválido: revisa los 14 caracteres y los dígitos verificadores
nucleo-empregador-erro-resposta = la respuesta de OpenCNPJ llegó en un formato inesperado
nucleo-empregador-erro-consulta = no se pudo consultar OpenCNPJ: { $erro }
nucleo-empregador-erro-cnpj-ausente = el CNPJ { $cnpj } no está en los datos abiertos de la Receita publicados por OpenCNPJ
nucleo-empregador-erro-so-interface = la consulta del CNPJ solo la puedes hacer tú, en la interfaz de la app
