# Simulador consórcio × investir × financiar (núcleo, `debt::consortium`): erros e os avisos
# fixos que acompanham o resultado na tela e na ferramenta do agente. Só Brasil. Erros em
# minúsculas, como frase de log (a interface põe a inicial maiúscula). pt-BR é o idioma de origem.

## Erros

nucleo-consorcio-erro-so-brasil = o simulador de consórcio só existe para cofres do Brasil
nucleo-consorcio-erro-valor = informe o valor do bem, maior que zero
nucleo-consorcio-erro-prazo = prazo fora do limite: o grupo vai de 1 a 480 meses e o horizonte até 600 meses
nucleo-consorcio-erro-taxa = taxa fora do limite: confira a taxa de administração, o fundo de reserva, o seguro, a antecipação, a multa e os juros
nucleo-consorcio-erro-lance = o lance livre e o lance embutido, somados, não podem passar de 100% da carta
nucleo-consorcio-erro-mes = o mês da contemplação e o mês da desistência precisam estar dentro do prazo do grupo

## Avisos fixos do resultado

nucleo-consorcio-nota-parcela = A parcela do consórcio é uma fração da carta: ela sobe todo ano junto com o índice do contrato, mesmo depois da contemplação.
nucleo-consorcio-nota-desistencia = Quem desiste recebe de volta só a parte do fundo comum, sem a taxa de administração e o fundo de reserva, e só quando é sorteado entre os excluídos ou no fim do grupo (Lei 11.795/2008, art. 30).
nucleo-consorcio-nota-garantia = Para usar a carta, a administradora analisa o cadastro e exige garantia. O bem costuma ficar alienado até a última parcela.
nucleo-consorcio-nota-embutido = O lance embutido sai da própria carta: o crédito recebido fica menor, e a conta supõe que você completa o preço do bem com dinheiro seu.
nucleo-consorcio-nota-sem-espera = Sem um custo de esperar (aluguel, por exemplo), a conta não dá valor a ter o bem mais cedo. Preencha esse campo para comparar os meses de contemplação de forma justa.
nucleo-consorcio-nota-nao-alcanca = Com estes números, investir a mesma parcela não alcança o preço do bem dentro do horizonte. O custo do caminho "investir" inclui completar o que falta no fim.
nucleo-consorcio-nota-imposto = O dinheiro investido paga Imposto de Renda pela tabela regressiva (22,5% a 15%) sobre o ganho de cada depósito. Para trazer os valores a dinheiro de hoje, a conta usa o rendimento com 15% de imposto.
nucleo-consorcio-nota-rendimento-medio = O rendimento do seu dinheiro é a média do CDI em dez anos, que está abaixo do CDI de hoje: a conta usa a mesma taxa pelo prazo inteiro, e os juros de hoje podem não durar tanto. Se a sua aplicação rende outra coisa, informe a taxa.
nucleo-consorcio-nota-sorteio = A chance de sorteio é uma aproximação para quem nunca dá lance: usa as contemplações por mês do grupo, ou a parcela de contemplações por sorteio divulgada pelo Banco Central quando o grupo não foi informado.
nucleo-consorcio-nota-estimativa = Simulação com taxas constantes e o preço do bem seguindo o mesmo índice da carta. Não é recomendação: os números reais dependem do contrato e do que acontecer com os juros e os preços.
