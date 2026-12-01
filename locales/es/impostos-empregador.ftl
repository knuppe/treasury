# Impuestos › lo que el empleador pagó por el empleo CLT (solo en una bóveda de Brasil;
# docs/brazil/employer-charges.md): la tarjeta, el resumen de arriba, el aviso de la pantalla, el
# diálogo de las tres preguntas y la consulta del CNPJ (OpenCNPJ) en Familia, el recibo de sueldo
# y la cuenta FGTS. Lenguaje neutro. Los términos oficiales (INSS, FGTS, RAT, FAP, CNAE, MEI,
# Simples Nacional) quedan como están.
# Revisión: borrador de IA, aún sin revisión de un hablante nativo.

## Pantalla y resumen

impostos-empregador-aviso-tela = Es una estimación aproximada, calculada a partir de las leyes y tablas públicas.
impostos-empregador-resumo = Pagado por el empleador por tu empleo
    .simples = Pagado por la empresa por tu empleo
impostos-empregador-resumo-dica = Estimación, fuera del total de arriba. El FGTS va aparte.
impostos-empregador-resumo-pendente = Responde las preguntas del empleo en la tarjeta del empleador.

## Tarjeta

impostos-empregador-titulo = Pagado por el empleador por el empleo
    .simples = Lo que la empresa pagó además de tu salario
impostos-empregador-frase = Por cada { $cem } de salario bruto, el empleador pagó cerca de { $publico } a la Previsión y a otras entidades y depositó { $fgts } en tu FGTS.
    .simples = Por cada { $cem } de salario, la empresa pagó cerca de { $publico } a la Previsión y a otras entidades y puso { $fgts } en tu FGTS.
impostos-empregador-frase-fgts = Por cada { $cem } de salario bruto, el empleador depositó { $fgts } en tu FGTS.
    .simples = Por cada { $cem } de salario, la empresa puso { $fgts } en tu FGTS.
impostos-empregador-faixa = Según el tipo de empresa, el empleador también pagó entre { $de } (Simples Nacional, donde la contribución es sobre la facturación) y { $ate } (regla general).
impostos-empregador-publico = A la Previsión y a otras entidades
impostos-empregador-publico-dica = No salió del salario.
impostos-empregador-publico-pendente = Falta saber el tipo de empleador.
impostos-empregador-fgts = Depositado en tu FGTS
impostos-empregador-fgts-dica = Dinero tuyo, no es un impuesto.
impostos-empregador-aviso = Estimación aproximada: el empleador pagó estos valores por el salario, sin descontarlos del salario, y no están en el total de arriba. Los valores reales dependen de datos que solo la empresa tiene.
impostos-empregador-como = Cómo calculamos y fuentes
impostos-empregador-ver-detalhes = Ver detalles
impostos-empregador-ocultar-detalhes = Ocultar detalles
impostos-empregador-perguntas = Responder 3 preguntas sobre { $emprego }
impostos-empregador-editar = Perfil del empleador
impostos-empregador-emprego = { $membro } · { $emprego }
impostos-empregador-base = Base aproximada: { $valor } ({ $origem })
impostos-empregador-origem-extrato = extracto del FGTS
impostos-empregador-origem-holerites = recibos de sueldo
impostos-empregador-origem-cadastro = salario registrado
impostos-empregador-parcial = parte por el salario registrado
impostos-empregador-sem-base = Registra el salario bruto del empleo o importa un recibo de sueldo para estimar.
impostos-empregador-falta-empregador = Falta saber quién es el empleador y el tamaño de la empresa: hasta entonces, solo cuenta el FGTS.
impostos-empregador-falta-setor = Actividad de la empresa no informada: usamos el rango más común.
impostos-empregador-nao-atribuido-simples = La empresa está en el Simples Nacional y paga la contribución previsional sobre la facturación: esa parte no se puede atribuir al salario.
impostos-empregador-nao-atribuido-desoneracao = Parte de la contribución se paga sobre la facturación (desgravación de la nómina) y no se puede atribuir al salario.
impostos-empregador-nao-atribuido-rural = Los empleadores rurales contribuyen sobre la producción: esa parte no se puede atribuir al salario.
impostos-empregador-linhas = Líneas de { $emprego }
impostos-empregador-taxa = { $taxa } de la base

## Cómo calculamos y fuentes

impostos-empregador-fontes-descricao = Cada parte del cálculo, la regla en una frase y la ley. Los enlaces se abren en el navegador.
impostos-empregador-fontes-base-titulo = Base
impostos-empregador-fontes-base = La remuneración del año: salario, horas extras, 13º y vacaciones con el tercio. La participación en las ganancias, el vale de transporte y los beneficios quedan fuera (Lei 8.212/1991, art. 28). Orden de preferencia: depósitos del extracto del FGTS ÷ 8%, recibos de sueldo, salario registrado.
impostos-empregador-fontes-regras-titulo = Reglas
impostos-empregador-fontes-regra-geral = Empresa fuera del Simples: 20% de INSS patronal (22,5% en bancos y financieras), seguro de accidentes del 1% al 3% por el FAP, terceros según la actividad y 8% de FGTS.
impostos-empregador-fontes-regra-simples = Simples Nacional: la contribución previsional va en el pago único sobre la facturación; el FGTS se paga aparte. Construcción, vigilancia, limpieza y abogacía pagan el INSS patronal y el seguro de accidentes fuera del Simples.
impostos-empregador-fontes-regra-mei = MEI con empleado: 3% de INSS patronal y 8% de FGTS.
impostos-empregador-fontes-regra-desoneracao = Desgravación de la nómina: parte de la contribución sobre la facturación; sobre la nómina, 5% en 2025, 10% en 2026, 15% en 2027 y 20% desde 2028, sin el 13º de 2025 a 2027.
impostos-empregador-fontes-regra-domestico = Empleador doméstico: 8% de INSS, 0,8% de seguro de accidentes, 8% de FGTS y 3,2% depositado para la indemnización en el despido.
impostos-empregador-fontes-regra-outros = Entidad benéfica con exención: solo el FGTS. Órgano del gobierno: 20%, seguro de accidentes del 2% por el FAP, sin terceros. Productor rural: 2,7% de terceros y el FGTS; la contribución es sobre la producción.
impostos-empregador-fontes-cenarios-titulo = Escenarios
impostos-empregador-fontes-cenarios = El seguro de accidentes varía con el FAP de la empresa (0,5 a 2,0), que no es público: el conservador usa la menor alícuota de la actividad × 0,5, el probable la más común × 1,0 y el elevado la mayor × 2,0. Con el CNAE la alícuota es exacta; con el FAP los tres quedan iguales. Sin respuesta sobre la desgravación, el conservador la usa.
impostos-empregador-fontes-versao = Datos { $versao }, revisados el { $data }.
impostos-empregador-fontes-lista = Fuentes ({ $n })

## Diálogo de las tres preguntas

impostos-empregador-dialogo-titulo = Empleador de { $emprego }
impostos-empregador-dialogo-descricao = Tres preguntas sobre el empleador, todas con "No sé". Puedes cambiarlas después.
impostos-empregador-q1 = ¿Quién es el empleador?
impostos-empregador-q1-company = Una empresa
impostos-empregador-q1-household = Una familia o persona (trabajo doméstico)
impostos-empregador-q1-charity = Entidad benéfica con exención (hospital, escuela o asociación sin fines de lucro)
impostos-empregador-q1-public = Un órgano del gobierno
impostos-empregador-q1-rural = Hacienda o productor rural
impostos-empregador-nao-sei = No sé
impostos-empregador-q2 = ¿De qué tamaño es la empresa?
impostos-empregador-q2-simples = Pequeña, en el Simples Nacional
impostos-empregador-q2-mei = Microemprendedor (MEI)
impostos-empregador-q2-general = Mediana o grande (fuera del Simples)
impostos-empregador-q2-ajuda = Bancos, empresas en bolsa, multinacionales y empresas que facturan más de 4,8 millones de reales al año no pueden estar en el Simples. El área de personal de la empresa lo sabe.
impostos-empregador-q2-receita = Verificar en el sitio de la Receita Federal
impostos-empregador-q2-cnpj = CNPJ del empleo: { $cnpj }
impostos-empregador-q3 = ¿Qué hace la empresa?
impostos-empregador-setor-commerce = Tienda, supermercado, restaurante, hotel
impostos-empregador-setor-industry = Fábrica, energía, telecomunicaciones
impostos-empregador-setor-construction = Construcción
impostos-empregador-setor-technology = Tecnología, software, centro de llamadas
impostos-empregador-setor-bank = Banco
impostos-empregador-setor-finance = Aseguradora, corredora, otra financiera
impostos-empregador-setor-transport = Transporte y logística
impostos-empregador-setor-health = Hospital, clínica, laboratorio
impostos-empregador-setor-education = Escuela, universidad, cursos
impostos-empregador-setor-services = Oficina y servicios en general (consultoría, contabilidad, inmobiliaria)
impostos-empregador-setor-cleaning-security = Limpieza, seguridad, servicios de edificios
impostos-empregador-setor-media = Prensa, radio, TV, publicidad
impostos-empregador-setor-association = Condominio, club, asociación, sindicato
impostos-empregador-setor-other = Otra / no sé
impostos-empregador-setor-escolha = Elige la actividad
impostos-empregador-cnae = Código CNAE de la empresa
impostos-empregador-cnae-dica = 7 dígitos, en la tarjeta del CNPJ: da la alícuota exacta del seguro de accidentes.
impostos-empregador-cnae-cartao = Ver la tarjeta del CNPJ en la Receita Federal
impostos-empregador-desoneracao = ¿La empresa usa la desgravación de la nómina?
impostos-empregador-sim = Sí
impostos-empregador-nao = No
impostos-empregador-fap = FAP de la empresa
impostos-empregador-fap-dica = De 0,5 a 2,0. Solo la empresa lo sabe.
impostos-empregador-salvar = Guardar
impostos-empregador-cancelar = Cancelar
impostos-empregador-salvo = Perfil del empleador guardado
impostos-empregador-erro-salvar = No se pudo guardar el perfil del empleador

## Consulta del CNPJ (OpenCNPJ)

impostos-empregador-consultar = Consultar la empresa
impostos-empregador-consultando = Consultando…
impostos-empregador-consultar-aviso = Solo el CNPJ va a OpenCNPJ, que republica los datos abiertos de la Receita Federal. El servicio se entera de que esta dirección consultó esta empresa.
impostos-empregador-consultar-sem-cnpj = Indica el CNPJ del empleo en el registro del ingreso para consultar la empresa.
impostos-empregador-consultar-erro = No se pudo consultar la empresa
impostos-empregador-cadastro = Según el registro: { $nome }
impostos-empregador-sugestao-usar = Usar las respuestas sugeridas
impostos-empregador-sugestao-aplicada = Respuestas sugeridas aplicadas: revisa y guarda.
impostos-empregador-confirmar-entidade = Entidad sin fines de lucro: confirma si tiene la exención de la contribución; si no, elige "Una empresa".
impostos-empregador-confirmar-rural = La actividad principal es agropecuaria: confirma si el empleador contribuye sobre la producción.
impostos-empregador-confirmar-filial = El CNPJ es de una sucursal: la actividad (CNAE) es la de ese establecimiento.
impostos-empregador-confirmar-inativo = El registro no está activo.
impostos-empregador-usar-nome = Usar el nombre oficial: { $nome }
impostos-empregador-botao-familia = Empleador
impostos-empregador-holerite-usar = Guardar también el perfil del empleador sugerido por el registro
impostos-empregador-fgts-nome = Buscar el nombre oficial por el CNPJ
impostos-empregador-fgts-nome-salvo = Nombre del empleador actualizado
