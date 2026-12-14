# Calculadoras › Consórcio × invertir × financiar (docs/calculators.md, solo Brasil): los números
# de una propuesta de consórcio frente a invertir la misma cuota y frente a financiar. Texto
# neutral: números lado a lado, el camino de menor costo con los números dados y el punto de
# equilibrio, sin recomendar producto. Los avisos fijos del
# resultado están en nucleo-consorcio.ftl.

## Entradas

consorcio-tipo = Tipo de bien
consorcio-tipo-imovel = Inmueble
consorcio-tipo-carro = Automóvil
consorcio-tipo-moto = Moto
consorcio-tipo-outro = Otro
consorcio-valor = Valor del bien
consorcio-valor-dica = El precio de hoy, igual al valor de la carta de crédito.
consorcio-prazo = Plazo del grupo (meses)
consorcio-taxa-adm = Tasa de administración total (%)
consorcio-taxa-adm-dica = El total del contrato, no la tasa anual.
consorcio-guardado = Cuánto tengo ahorrado hoy
consorcio-guardado-dica = Entra invertido en el camino "invertir" y como entrada en el financiamiento.
consorcio-rendimento = Cuánto rinde mi dinero al año (%)
consorcio-rendimento-dica = Antes de impuestos.
consorcio-rendimento-media = Usar el promedio de 10 años del CDI
consorcio-rendimento-media-dica = Promedio del CDI en 10 años: { $taxa } al año (hasta { $data })
consorcio-usar-media = Usar el promedio del Banco Central
consorcio-media-prazo = Promedio del Banco Central en { $data }: { $meses } meses
consorcio-media-taxa = Promedio del Banco Central en { $data }: { $taxa }

consorcio-aluguel = Alquiler que pago hoy
consorcio-aluguel-dica = Deja cero si no pagas alquiler. Cuenta como coste mientras el inmueble no llega.

## Lo que la cuenta supone (lo que la persona no informó viene de los promedios oficiales)

consorcio-premissas = Lo que la cuenta supone
consorcio-premissas-dica = ¿Tienes una propuesta en mano? Cambia estos números por los de ella.
consorcio-premissa-prazo = Plazo del grupo
consorcio-premissa-prazo-valor =
    { $meses ->
        [one] { $meses } mes
       *[other] { $meses } meses
    }
consorcio-premissa-taxa = Tasa de administración
consorcio-premissa-taxa-valor = { $taxa } en total
consorcio-premissa-rendimento = Tu dinero rinde
consorcio-premissa-ao-ano = { $taxa } al año
consorcio-premissa-indice = La carta y el precio del bien suben
consorcio-premissa-financiamento = Financiación
consorcio-premissa-financiamento-valor = { $taxa } al año en { $meses } meses
consorcio-premissa-espera = Mientras esperas
consorcio-premissa-espera-valor = { $valor } al mes
consorcio-fonte-media = promedio del Banco Central en { $data }
consorcio-fonte-cdi = CDI en { $data }
consorcio-fonte-cdi-media = promedio del CDI en 10 años, hasta { $data }
consorcio-fonte-indice = { $nome } de 12 meses hasta { $data }
consorcio-fonte-voce = informado por ti
consorcio-fonte-padrao = valor por defecto
consorcio-ajustar = Ajustar los números
consorcio-detalhes = Ver la cuenta en detalle

## Más opciones

consorcio-grupo-contrato = Contrato
consorcio-reserva = Fondo de reserva total (%)
consorcio-reserva-dica = Está en el contrato, junto a la tasa de administración.
consorcio-seguro = Seguro por mes (% de la carta)
consorcio-seguro-dica = Seguro de vida o de saldo deudor cobrado con la cuota, si lo hay.
consorcio-antecipacao = Tasa anticipada (% de la carta)
consorcio-antecipacao-dica = Parte de la tasa de administración cobrada al inicio. Se descuenta del total de las cuotas.
consorcio-indice = Corrección de la carta al año (%)
consorcio-indice-dica = El índice del contrato. La cuenta usa el mismo para el precio del bien.
consorcio-indice-12m = { $nome } 12 meses
consorcio-indice-10a = { $nome } 10 años
consorcio-indice-usar = Usar { $nome }: { $taxa } al año (hasta { $data })
consorcio-indice-generico = el índice del contrato
consorcio-grupo-dinheiro = Mi dinero
consorcio-grupo-lance = Puja
consorcio-grupo-lance-dica = Supone que la puja gana en el mes de adjudicación elegido en el gráfico.
consorcio-lance-livre = Puja libre (% de la carta)
consorcio-lance-livre-dica = Pagada con tu dinero. El FGTS puede usarse en un consórcio de inmueble.
consorcio-lance-embutido = Puja embutida (% de la carta)
consorcio-lance-embutido-dica = Sale de la propia carta: el crédito recibido es menor.
consorcio-lance-modo = La puja reduce
consorcio-lance-prazo = El plazo
consorcio-lance-parcela = La cuota
consorcio-grupo-meu = Mi grupo
consorcio-grupo-meu-dica = Números del acta de la asamblea, para la probabilidad de sorteo. En blanco, la cuenta usa la parte de adjudicaciones por sorteo divulgada por el Banco Central.
consorcio-cotas = Cuotas aún no adjudicadas
consorcio-sorteios = Adjudicaciones por sorteo, por mes
consorcio-lances = Adjudicaciones por puja, por mes
consorcio-grupo-financiamento = Financiamiento
consorcio-fin-cet = Costo efectivo total al año (%)
consorcio-fin-cet-dica = El CET de la propuesta del banco, con intereses, seguros y tarifas.
consorcio-fin-prazo = Plazo del financiamiento (meses)
consorcio-fin-entrada = Entrada
consorcio-fin-entrada-dica = En blanco: usa lo que tienes ahorrado.
consorcio-grupo-espera = Esperar cuesta
consorcio-grupo-espera-dica = Cuánto gastas por mes mientras no tienes el bien. Es lo que da valor a una adjudicación temprana.
consorcio-espera = Alquiler u otro costo por mes
consorcio-espera-usar = Usar el alquiler de la familia
consorcio-espera-usar-dica = Promedio de los últimos meses en la categoría Alquiler: { $valor }
consorcio-horizonte = Horizonte (años)
consorcio-horizonte-dica = Nunca menor que el plazo del grupo y del financiamiento.
consorcio-imposto = Impuesto sobre el rendimiento
consorcio-imposto-regressivo = Tabla regresiva
consorcio-imposto-isento = Exento
consorcio-grupo-saida = Si me retiro
consorcio-grupo-saida-dica = Completa el mes para ver cuánto vuelve y cuándo.
consorcio-saida-mes = Me retiro en el mes
consorcio-saida-multa = Multa del contrato (%)
consorcio-saida-multa-dica = Sobre el valor a devolver, si el contrato la tiene.

## Resultado: los tres caminos

consorcio-caminho-consorcio = Consórcio, adjudicado en el mes { $mes }
consorcio-caminho-investir = Invertir y comprar al contado
consorcio-caminho-financiar = Financiar hoy
consorcio-custo-hoje = costo en dinero de hoy
consorcio-menor-custo = Menor costo
consorcio-maior-custo = Mayor costo
consorcio-veredito = Con estos números y la adjudicación en el mes { $mes }, el menor costo es { $melhor }: { $valor } menos que { $segundo }.
consorcio-nome-consorcio = el consórcio
consorcio-nome-investir = invertir y comprar al contado
consorcio-nome-financiar = financiar hoy
consorcio-tenho-o-bem = Tengo el bien
consorcio-bem-hoje = Hoy
consorcio-bem-mes = En el mes { $mes }
consorcio-bem-nunca = No alcanza en el horizonte
consorcio-preco-na-compra = Precio del bien en la compra
consorcio-primeira-parcela = Primera cuota
consorcio-ultima-parcela = Última cuota
consorcio-parcelas = Cuotas pagadas
consorcio-tabela = Los tres caminos, lado a lado
consorcio-coluna-consorcio = Consórcio
consorcio-coluna-investir = Invertir
consorcio-coluna-financiar = Financiar
consorcio-total-pago = Total pagado
consorcio-custo-espera = Costo de esperar
consorcio-lance-pago = Puja pagada
consorcio-credito-recebido = Crédito recibido
consorcio-completa = Tú completas
consorcio-como = Costo en dinero de hoy: todo lo que sale de tu bolsillo en cada camino, más el costo de esperar, traído a hoy al { $taxa } al año (el rendimiento neto de tu dinero). Los tres caminos terminan con el mismo bien, así que menor es mejor.

## Punto de equilibrio

consorcio-virada-titulo = Punto de equilibrio
consorcio-virada-investir-ate = Con estos números, el consórcio cuesta menos que invertir si la adjudicación sale hasta el mes { $mes }.
consorcio-virada-investir-entre = Con estos números, el consórcio cuesta menos que invertir si la adjudicación sale entre los meses { $de } y { $ate }.
consorcio-virada-investir-todos = Con estos números, el consórcio cuesta menos que invertir en cualquier mes de adjudicación.
consorcio-virada-investir-nenhum = Con estos números, el consórcio cuesta más que invertir en cualquier mes de adjudicación.
consorcio-virada-financiar-ate = El consórcio cuesta menos que financiar si la adjudicación sale hasta el mes { $mes }.
consorcio-virada-financiar-entre = El consórcio cuesta menos que financiar si la adjudicación sale entre los meses { $de } y { $ate }.
consorcio-virada-financiar-todos = El consórcio cuesta menos que financiar en cualquier mes de adjudicación.
consorcio-virada-financiar-nenhum = El consórcio cuesta más que financiar en cualquier mes de adjudicación.
consorcio-chance = Quien no puja tiene cerca de { $chance } de probabilidad de salir sorteado hasta el mes { $mes }.

## Gráfico

consorcio-grafico-titulo = Diferencia según el mes de la adjudicación
consorcio-grafico-leitura = Por encima de cero, el consórcio cuesta menos que la alternativa. Por debajo, cuesta más. Valores en dinero de hoy.
consorcio-grafico-investir = Frente a invertir
consorcio-grafico-financiar = Frente a financiar
consorcio-grafico-sorteio = Probabilidad de sorteo hasta aquí
consorcio-grafico-mes = Adjudicado en el mes { $mes }
consorcio-grafico-nota = Positivo: el consórcio cuesta menos.
consorcio-grafico-reto = Sin puja y sin costo de esperar, el mes de la adjudicación no cambia esta cuenta: la diferencia es la misma en cualquier mes, así que no hay curva que dibujar.
consorcio-grafico-reto-dica = Para ver la diferencia mes a mes, indica cuánto cuesta esperar por el bien (un alquiler, por ejemplo) o una puja.
consorcio-grafico-degraus = Los escalones cada 12 meses son la corrección anual de la carta: la puja es una parte de la carta, así que crece después de cada reajuste.
consorcio-mes-escolhido = Mes de la adjudicación: { $mes } de { $total }
consorcio-mes-menos = cuesta { $valor } menos que
consorcio-mes-mais = cuesta { $valor } más que
consorcio-mes-igual = cuesta lo mismo que
consorcio-mes-resumo = Adjudicado en el mes { $mes }, el consórcio { $investir } invertir la misma cuota. Probabilidad de sorteo hasta ese mes, sin pujar: cerca de { $chance }.
consorcio-mes-resumo-financiar = Y { $financiar } financiar.

## La carrera

consorcio-corrida-titulo = Invirtiendo la misma cuota
consorcio-corrida-mes = Compras el bien al contado en el mes { $mes } de { $prazo }. La probabilidad de salir sorteado antes, sin pujar, es de cerca de { $chance }.
consorcio-corrida-hoje = Lo que tienes ahorrado ya compra el bien al contado hoy.
consorcio-corrida-nao = El saldo no alcanza el precio dentro del horizonte. En el mes { $prazo }, el fin del grupo, tendrías { $saldo } para una carta de { $carta }.

## Costo equivalente

consorcio-equivalente-titulo = Cuánto cuesta, en los dos extremos
consorcio-equivalente-primeiro = Adjudicado en el primer mes, este consórcio equivale a un préstamo que cuesta { $indice } + { $taxa } al año.
consorcio-equivalente-primeiro-abaixo = Adjudicado en el primer mes, este consórcio equivale a un préstamo que cuesta { $indice } − { $taxa } al año.
consorcio-equivalente-ultimo = Adjudicado en el último mes, equivale a una inversión que rinde { $indice } − { $taxa } al año.
consorcio-equivalente-ultimo-acima = Adjudicado en el último mes, equivale a una inversión que rinde { $indice } + { $taxa } al año.
consorcio-equivalente-nota = Para los meses del medio vale la diferencia en reales del gráfico: el flujo cambia de signo más de una vez y no tiene una tasa única.

## Salida

consorcio-saida-titulo = Si me retiro
consorcio-saida-titulo-mes = Si me retiro en el mes { $mes }
consorcio-saida-pago = Pagado hasta entonces
consorcio-saida-pct = { $valor } ({ $pct } de la carta)
consorcio-saida-taxas = Tasas que no vuelven
consorcio-saida-da-carta = { $pct } de la carta
consorcio-saida-volta = Vuelve
consorcio-saida-quando = El valor vuelve cuando la cuota sale sorteada entre los excluidos o, a más tardar, al final del grupo (mes { $mes }), corregido por la carta: cerca de { $fim } si es solo al final.

consorcio-avisos-titulo = Antes de decidir
