# Reforma tributaria del consumo en Brasil (núcleo, `tax_burden::reform`): el calendario de 2026
# a 2033, el tratamiento de la CBS y del IBS, el Imposto Seletivo, el cashback y lo que aún no
# está definido. Solo aparece en una bóveda de Brasil. Los textos dicen lo que dice la ley, sin
# prever precios y sin juicios de valor. Borrador de IA a partir del pt-BR; sin revisión nativa.
#
# Quedan como están: CBS, IBS, Imposto Seletivo, ICMS, ISS, PIS, Cofins, IPI, CadÚnico, MEI,
# NCM, NFC-e, SEFAZ, TCU, y las bases legales.

nucleo-reforma-erro-brasil = la reforma tributaria del consumo solo vale para familias que viven en Brasil
nucleo-reforma-erro-ncm = indica un NCM con al menos cuatro dígitos
nucleo-reforma-erro-categoria = categoría no encontrada
nucleo-reforma-erro-sem-alvo = indica la clasificación de la factura, el NCM, el producto, la categoría o el grupo de consumo
nucleo-reforma-aviso = Resumen de la reforma tributaria del consumo hecho a partir de las leyes y de las tablas oficiales de la Receita Federal. Es información, no asesoría fiscal. Las alícuotas que aún dependen del Senado, del Congreso o de reglamento aparecen como provisionales o no definidas.

## Tratamiento de la CBS y del IBS
nucleo-reforma-tratamento-not-taxed = fuera de la CBS y del IBS
nucleo-reforma-tratamento-exempt = exento
nucleo-reforma-tratamento-zero = alícuota cero
nucleo-reforma-tratamento-reduced-80 = alícuota reducida en 80%
nucleo-reforma-tratamento-reduced-70 = alícuota reducida en 70%
nucleo-reforma-tratamento-reduced-60 = alícuota reducida en 60%
nucleo-reforma-tratamento-reduced-50 = alícuota reducida en 50%
nucleo-reforma-tratamento-reduced-40 = alícuota reducida en 40%
nucleo-reforma-tratamento-reduced-30 = alícuota reducida en 30%
nucleo-reforma-tratamento-fuel = valor fijo por litro o kilo
nucleo-reforma-tratamento-financial = régimen de los servicios financieros
nucleo-reforma-tratamento-standard = alícuota completa
nucleo-reforma-tratamento-faixa = de { $de } a { $ate }

## Calendario
nucleo-reforma-marco-teste = Año de prueba
nucleo-reforma-marco-teste-detalhe = CBS de 0,9% e IBS de 0,1% solo para probar los sistemas. El valor se compensa con PIS y Cofins y no cambia lo que paga la familia.
nucleo-reforma-marco-cbs = La CBS entra en vigor
nucleo-reforma-marco-cbs-detalhe = La CBS reemplaza al PIS y a la Cofins, que dejan de existir. El IPI baja a cero, salvo para lo que tiene producción incentivada en la Zona Franca de Manaus. El IBS se cobra al 0,1%. El ICMS y el ISS siguen completos.
nucleo-reforma-marco-cashback-cbs = Empieza el cashback de la CBS
nucleo-reforma-marco-cashback-cbs-detalhe = Las familias del CadÚnico con ingreso de hasta medio salario mínimo por persona reciben de vuelta parte de la CBS de las compras hechas desde este mes, con factura y CPF.
nucleo-reforma-marco-seletivo = Empieza el Imposto Seletivo
nucleo-reforma-marco-seletivo-detalhe = Impuesto sobre cigarrillos, bebidas alcohólicas, bebidas azucaradas, vehículos, embarcaciones, aeronaves y apuestas. En 2027 las alícuotas repiten el IPI de hoy, por medida provisional.
nucleo-reforma-marco-transicao = ICMS e ISS bajan a { $fator }%
nucleo-reforma-marco-transicao-detalhe = Las alícuotas del ICMS y del ISS pasan a { $fator }% de lo que prevé cada ley, y el IBS sube en la misma medida.
nucleo-reforma-marco-cashback-ibs = Empieza el cashback del IBS
nucleo-reforma-marco-cashback-ibs-detalhe = La devolución pasa a incluir el IBS de las compras hechas desde este mes.
nucleo-reforma-marco-completo = Modelo nuevo completo
nucleo-reforma-marco-completo-detalhe = El ICMS y el ISS dejan de existir. Sobre el consumo quedan la CBS, el IBS y el Imposto Seletivo.

nucleo-reforma-periodo-teste = Prueba de la CBS y del IBS
nucleo-reforma-periodo-cbs = CBS en vigor, IBS al 0,1%
nucleo-reforma-periodo-transicao = Cambio del ICMS y del ISS por el IBS
nucleo-reforma-periodo-completo = CBS, IBS e Imposto Seletivo

## Lo que aún no está definido
nucleo-reforma-aberto-senado-cbs = La alícuota de referencia de la CBS de 2027 fue calculada por el TCU en 11,3% y espera la resolución del Senado. Sin resolución, vale el cálculo del TCU.
nucleo-reforma-aberto-mp-seletivo = Las alícuotas del Imposto Seletivo de 2027 vinieron por medida provisional, que el Congreso aún va a votar y puede cambiar.
nucleo-reforma-aberto-seletivo-2028 = Las alícuotas del Imposto Seletivo de 2028 en adelante dependen de una ley que aún no existe.
nucleo-reforma-aberto-ato-cashback = El límite del cashback por familia, el calendario de pago y la regla para compras en empresas del Simples dependen de un acto de la Receita Federal.
nucleo-reforma-aberto-ibs-referencia = Las alícuotas del IBS de 2029 en adelante aún no se fijaron. Las estimaciones oficiales para la suma de CBS e IBS rondan el 28%.
nucleo-reforma-aberto-consulta-nfce = Aún no se sabe cómo la página de consulta de la NFC-e de cada SEFAZ va a mostrar la CBS, el IBS y el Imposto Seletivo. El archivo XML de la factura ya trae esos valores.

## Imposto Seletivo (reglas provisionales de 2027)
nucleo-reforma-seletivo-bebidas-acucaradas = Bebidas azucaradas
nucleo-reforma-seletivo-cerveja = Cerveza
nucleo-reforma-seletivo-vinho = Vinos y fermentados
nucleo-reforma-seletivo-vermute = Vermuts
nucleo-reforma-seletivo-cachaca = Cachaça
nucleo-reforma-seletivo-destilados = Otros destilados
nucleo-reforma-seletivo-cigarros = Cigarrillos
nucleo-reforma-seletivo-fumo = Otros productos de tabaco
nucleo-reforma-seletivo-veiculos = Vehículos
nucleo-reforma-seletivo-embarcacoes = Embarcaciones
nucleo-reforma-seletivo-aeronaves = Aeronaves
nucleo-reforma-seletivo-apostas = Loterías y apuestas

## Cashback
nucleo-reforma-cashback-nota-cadunico = La app no consulta el CadÚnico. El ingreso por persona es el registrado aquí en los últimos tres meses completos; quien decide el derecho es el registro oficial.
nucleo-reforma-cashback-nota-inicio = El cashback de la CBS vale para compras desde enero de 2027, y el del IBS desde enero de 2029.
nucleo-reforma-cashback-nota-limite = El valor indicado por las facturas es solo una referencia: el límite por familia y el calendario de pago dependen de un acto de la Receita Federal.
nucleo-reforma-cashback-nota-contas = En las cuentas de luz, agua, alcantarillado, gas por red y teléfono, la devolución viene como descuento en la propia cuenta y no aparece aquí.
nucleo-reforma-cashback-nota-sem-cpf = Hay facturas sin consumidor identificado: no cuentan para el cashback. Pide la factura con tu CPF.
