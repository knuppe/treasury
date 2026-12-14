# Simulador consórcio × invertir × financiar (núcleo, `debt::consortium`): errores y los avisos
# fijos que acompañan el resultado en la pantalla y en la herramienta del agente. Solo Brasil.
# Errores en minúsculas, como frase de registro (la interfaz pone la inicial en mayúscula).

## Errores

nucleo-consorcio-erro-so-brasil = el simulador de consórcio solo existe para cofres de Brasil
nucleo-consorcio-erro-valor = indica el valor del bien, mayor que cero
nucleo-consorcio-erro-prazo = plazo fuera del límite: el grupo va de 1 a 480 meses y el horizonte hasta 600 meses
nucleo-consorcio-erro-taxa = tasa fuera del límite: revisa la tasa de administración, el fondo de reserva, el seguro, el anticipo, la multa y los intereses
nucleo-consorcio-erro-lance = la puja libre y la puja embutida, sumadas, no pueden superar el 100% de la carta
nucleo-consorcio-erro-mes = el mes de la adjudicación y el mes de la salida deben estar dentro del plazo del grupo

## Avisos fijos del resultado

nucleo-consorcio-nota-parcela = La cuota del consórcio es una fracción de la carta: sube cada año junto con el índice del contrato, incluso después de la adjudicación.
nucleo-consorcio-nota-desistencia = Quien se retira recupera solo la parte del fondo común, sin la tasa de administración ni el fondo de reserva, y solo cuando sale sorteado entre los excluidos o al final del grupo (Ley 11.795/2008, art. 30).
nucleo-consorcio-nota-garantia = Para usar la carta, la administradora analiza tu registro y exige garantía. El bien suele quedar gravado hasta la última cuota.
nucleo-consorcio-nota-embutido = La puja embutida sale de la propia carta: el crédito recibido es menor, y la cuenta supone que completas el precio del bien con tu dinero.
nucleo-consorcio-nota-sem-espera = Sin un costo de esperar (alquiler, por ejemplo), la cuenta no da valor a tener el bien antes. Completa ese campo para comparar los meses de adjudicación de forma justa.
nucleo-consorcio-nota-nao-alcanca = Con estos números, invertir la misma cuota no alcanza el precio del bien dentro del horizonte. El costo del camino "invertir" incluye completar lo que falta al final.
nucleo-consorcio-nota-imposto = El dinero invertido paga impuesto a la renta por la tabla regresiva (22,5% a 15%) sobre la ganancia de cada depósito. Para llevar los valores a dinero de hoy, la cuenta usa el rendimiento con 15% de impuesto.
nucleo-consorcio-nota-rendimento-medio = El rendimiento de tu dinero es el promedio del CDI en diez años, que está por debajo del CDI de hoy: la cuenta usa la misma tasa durante todo el plazo, y los intereses de hoy pueden no durar tanto. Si tu inversión rinde otra cosa, indica la tasa.
nucleo-consorcio-nota-sorteio = La probabilidad de sorteo es una aproximación para quien nunca puja: usa las adjudicaciones por mes del grupo, o la parte de adjudicaciones por sorteo divulgada por el Banco Central cuando no se informó el grupo.
nucleo-consorcio-nota-estimativa = Simulación con tasas constantes y el precio del bien siguiendo el mismo índice de la carta. No es una recomendación: los números reales dependen del contrato y de lo que ocurra con los intereses y los precios.
