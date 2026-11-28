# Reforma tributaria del consumo en Brasil (interfaz): la tarjeta del calendario y la del
# impuesto destacado en las facturas en la pantalla Impuestos, la marca del tratamiento en los
# tickets y en la pantalla Consumo, y el cashback. Solo aparece en una bóveda de Brasil. Sin
# previsión de precios y sin juicios de valor. Borrador de IA a partir del pt-BR; sin revisión
# nativa. CBS, IBS, Imposto Seletivo, ICMS, ISS, CadÚnico y NCM quedan como están.

reforma-titulo = Reforma tributaria: qué cambia y cuándo
reforma-texto = El cambio de los impuestos sobre el consumo va de 2026 a 2033. Cada paso trae la ley de donde sale.
reforma-carregando = Cargando el calendario…
reforma-hoje = Hoy vale
reforma-em-ano = En { $ano } vale
reforma-cbs = CBS
reforma-ibs = IBS
reforma-soma = CBS + IBS en la alícuota completa
reforma-icms-iss = ICMS e ISS
reforma-icms-iss-valor = { $fator }% de las alícuotas de cada ley
reforma-icms-iss-extintos = extintos
reforma-sem-aliquota = aún no definida
reforma-status-law = en ley
reforma-status-provisional = provisional
reforma-status-undefined = no definido
reforma-marco-vale = ya vale
reforma-calendario = Calendario
reforma-aberto-titulo = Lo que aún no está definido
reforma-fontes = Fuentes
reforma-tabelas = Tablas de clasificación de la Receita Federal (calculadora de tributos { $versao }, de { $data }), bajo licencia MIT.
reforma-base-legal = Base legal: { $texto }
reforma-dados-de = Datos de { $data }

## Impuesto destacado en las facturas
reforma-destacado-titulo = Destacado en las facturas
reforma-destacado-texto = CBS, IBS e Imposto Seletivo escritos en las facturas leídas del período. Ya forman parte del impuesto de los tickets de arriba; no se suman a la estimación.
reforma-destacado-notas = Facturas con impuesto destacado
reforma-destacado-total = Total destacado
reforma-destacado-do-pago = { $pct } de lo que costaron esas compras
reforma-seletivo = Imposto Seletivo
reforma-devolvido = Devuelto en la propia factura
reforma-destacado-vazio = Ninguna factura leída en el período trae CBS o IBS destacados. El archivo XML de la factura (el que la tienda envía por correo) es el que trae esos valores.

## Tratamiento de un grupo o de un ítem
reforma-coluna = En la reforma
reforma-coluna-dica = Cómo la CBS y el IBS tratan lo que cae en este grupo
reforma-seletivo-all = Tiene Imposto Seletivo.
reforma-seletivo-some = Parte de los ítems tiene Imposto Seletivo.
reforma-cashback-utilities = Cashback de 100% de la CBS para familias del CadÚnico.
reforma-cashback-other = Cashback de 20% de la CBS para familias del CadÚnico.
reforma-cashback-none = Sin cashback.
reforma-origem-document = Por la clasificación escrita en la factura.
reforma-origem-ncm = Por el código NCM del producto.
reforma-origem-category = Probable, por la categoría del producto.
reforma-origem-group = Rango posible para el grupo.
reforma-anexo = Anexo { $anexo } de la LC 214/2025

## En la revisión de la compra (una factura que destaca los impuestos nuevos)
reforma-nota-destacado = Destacado en la factura: CBS { $cbs }, IBS { $ibs }.
reforma-nota-seletivo = Imposto Seletivo { $valor }.
reforma-nota-devolvido = Devuelto en la propia factura (cashback): { $valor }.
reforma-item-destacado = CBS { $cbs } · IBS { $ibs }
reforma-item-seletivo = Imposto Seletivo { $valor }
reforma-nota-misto = (lo destacado en la factura más la estimación de lo que sigue incluido en el precio)

## Cashback
reforma-cashback-titulo = Cashback de impuestos
reforma-cashback-texto = Las familias del CadÚnico con ingreso de hasta medio salario mínimo por persona reciben de vuelta parte de la CBS de las compras con factura y CPF, desde enero de 2027, y del IBS desde 2029.
reforma-cashback-pergunta = ¿La familia está en el CadÚnico?
reforma-cashback-sim = Sí
reforma-cashback-nao = No
reforma-cashback-nao-sei = No lo sé
reforma-cashback-renda = Ingreso por persona registrado aquí
reforma-cashback-renda-dica = promedio de { $de } a { $ate }, { $pessoas } en la familia
reforma-cashback-limite = Límite: medio salario mínimo de { $ano }
reforma-cashback-dentro = dentro del límite
reforma-cashback-acima = por encima del límite
reforma-cashback-sem-renda = Sin ingresos registrados en los últimos tres meses: la app no puede comparar con el límite.
reforma-cashback-pode = La familia puede tener derecho, si está en el CadÚnico. Quien decide es el registro oficial.
reforma-cashback-de-lado = Con la respuesta "No", la app deja el cashback de lado. Puedes cambiar la respuesta cuando quieras.
reforma-cashback-acima-texto = El ingreso registrado aquí pasa del límite. Si la familia está en el CadÚnico de todos modos, responde "Sí" para ver los valores.
reforma-cashback-recebido = Recibido en { $ano }
reforma-cashback-indicado = Indicado por las facturas leídas
reforma-cashback-notas-cpf = Facturas con CPF que cuentan
reforma-cashback-na-nota = Devuelto en la propia factura
reforma-cashback-sem-cpf = Facturas sin CPF, que no cuentan
reforma-cashback-sem-cpf-valor = { $notas } (dejaron de indicar { $valor })
reforma-cashback-sem-categoria = Para registrar lo que entre, agrega la categoría "Cashback de impuestos (CBS e IBS)" en Ajustes › Categorías.
reforma-cashback-erro = No se pudo guardar la respuesta
reforma-nota-sem-cpf = Factura sin consumidor identificado: esta compra no cuenta para el cashback.

## Pantalla Consumo
reforma-consumo-titulo = Las compras del mes en la reforma tributaria
reforma-consumo-texto = Cómo la CBS y el IBS tratan los ítems de las compras del mes.
reforma-consumo-zero = Alícuota cero
reforma-consumo-reduzida = Alícuota reducida
reforma-consumo-cheia = Alícuota completa
reforma-consumo-incerto = Depende del producto
reforma-consumo-da-nota = { $pct } del valor clasificado tiene el tratamiento tomado de la propia factura. El resto es el probable por la categoría del producto.
reforma-consumo-destacado = Destacado en las facturas del mes: CBS { $cbs }, IBS { $ibs }, Imposto Seletivo { $seletivo }.
reforma-consumo-seletivo = { $valor } en ítems con Imposto Seletivo, que no generan cashback.
reforma-produto = En la reforma tributaria
reforma-preco-sem-imposto = Sin impuesto destacado

## Trabajo por cuenta propia y alquileres
reforma-negocio-titulo = Trabajo por cuenta propia y alquileres
reforma-negocio-mei = MEI: sigue con el valor fijo mensual; tope de { $valor } en { $ano }.
reforma-negocio-nano = Quien factura hasta { $valor } en { $ano } sin ser MEI queda fuera de la CBS y del IBS (conductores y repartidores de aplicación, hasta { $motoristas }).
reforma-negocio-aluguel = Alquileres: la persona física solo pasa a ser contribuyente de CBS e IBS si recibió más de { $valor } en el año anterior y tenía más de { $imoveis } inmuebles alquilados.
