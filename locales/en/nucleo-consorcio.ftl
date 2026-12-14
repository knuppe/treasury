# Consórcio × invest × finance simulator (core, `debt::consortium`): errors and the fixed notes
# that go with the result on the screen and in the agent's tool. Brazil only. Errors in lower
# case, like a log sentence (the interface capitalises the first letter).

## Errors

nucleo-consorcio-erro-so-brasil = the consórcio simulator only exists for vaults set to Brazil
nucleo-consorcio-erro-valor = enter the price of the asset, greater than zero
nucleo-consorcio-erro-prazo = term out of range: the group runs from 1 to 480 months and the horizon up to 600 months
nucleo-consorcio-erro-taxa = rate out of range: check the administration fee, the reserve fund, the insurance, the up-front fee, the penalty and the interest
nucleo-consorcio-erro-lance = the free bid and the embedded bid together cannot exceed 100% of the credit
nucleo-consorcio-erro-mes = the contemplation month and the exit month must be within the group's term

## Fixed notes of the result

nucleo-consorcio-nota-parcela = The consórcio installment is a share of the credit: it goes up every year with the contract's index, even after the contemplation.
nucleo-consorcio-nota-desistencia = Whoever leaves gets back only the common-fund share, without the administration fee and the reserve fund, and only when drawn among the excluded members or at the end of the group (Law 11,795/2008, art. 30).
nucleo-consorcio-nota-garantia = To use the credit, the administrator reviews your records and requires collateral. The asset usually stays pledged until the last installment.
nucleo-consorcio-nota-embutido = The embedded bid comes out of the credit itself: the credit received is smaller, and the simulation assumes you complete the price of the asset with your own money.
nucleo-consorcio-nota-sem-espera = Without a cost of waiting (rent, for example), the simulation gives no value to having the asset sooner. Fill in that field to compare the contemplation months fairly.
nucleo-consorcio-nota-nao-alcanca = With these numbers, investing the same installment does not reach the price of the asset within the horizon. The cost of the "invest" path includes paying what is missing at the end.
nucleo-consorcio-nota-imposto = The invested money pays income tax by the regressive table (22.5% to 15%) on the gain of each deposit. To bring the amounts to today's money, the simulation uses the return with 15% tax.
nucleo-consorcio-nota-rendimento-medio = The return of your money is the CDI's ten-year average, which is below today's CDI: the simulation holds one rate for the whole term, and today's interest rates may not last that long. If your investment yields something else, enter its rate.
nucleo-consorcio-nota-sorteio = The odds of a draw are an approximation for someone who never bids: they use the group's contemplations per month, or the share of contemplations by draw published by the Banco Central when the group was not informed.
nucleo-consorcio-nota-estimativa = Simulation with constant rates and the price of the asset following the same index as the credit. It is not a recommendation: the real numbers depend on the contract and on what happens to interest rates and prices.
