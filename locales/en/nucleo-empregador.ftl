# Employer charges on a CLT salary (core, `tax_burden::employer`, `income::employer` and `cnpj`):
# line names, where each amount goes, notes, errors (lowercase, like a log line) and the origin of
# the CNPJ data. Official terms (INSS, FGTS, RAT, FAP, INCRA, SENAI, SESC…) stay as they are.
# Revision: AI draft, not yet reviewed by a native speaker.

## Lines

nucleo-empregador-linha-cpp = INSS patronal (employer contribution)
nucleo-empregador-linha-cpp-surcharge = Surcharge of financial institutions
nucleo-empregador-linha-rat = Work-accident insurance (RAT × FAP)
nucleo-empregador-linha-education = Salário-educação
nucleo-empregador-linha-incra = INCRA
nucleo-empregador-linha-senai = SENAI
nucleo-empregador-linha-sesi = SESI
nucleo-empregador-linha-senac = SENAC
nucleo-empregador-linha-sesc = SESC
nucleo-empregador-linha-sest = SEST
nucleo-empregador-linha-senat = SENAT
nucleo-empregador-linha-sebrae = SEBRAE
nucleo-empregador-linha-system-s = Sistema S and SEBRAE (sector not given)
nucleo-empregador-linha-fgts = FGTS
nucleo-empregador-linha-fgts-compensation = FGTS: advance deposit for the dismissal compensation (domestic)

## Where it goes

nucleo-empregador-destino-cpp = General social security fund: retirements, pensions and sick pay.
nucleo-empregador-destino-cpp-surcharge = General social security fund.
nucleo-empregador-destino-rat = Work-accident benefits and special retirement.
nucleo-empregador-destino-education = Public basic education (FNDE, shared with states and municipalities).
nucleo-empregador-destino-incra = Land reform.
nucleo-empregador-destino-senai = Professional training for industry, run by a private entity.
nucleo-empregador-destino-sesi = Social services for industry, run by a private entity.
nucleo-empregador-destino-senac = Professional training for commerce and services, run by a private entity.
nucleo-empregador-destino-sesc = Social services for commerce and services, run by a private entity.
nucleo-empregador-destino-sest = Social services for transport, run by a private entity.
nucleo-empregador-destino-senat = Professional training for transport, run by a private entity.
nucleo-empregador-destino-sebrae = Support for micro and small businesses.
nucleo-empregador-destino-system-s = Professional training and social services of the sector, run by private entities, and SEBRAE.
nucleo-empregador-destino-fgts = The worker's FGTS account: the money is theirs.
nucleo-empregador-destino-fgts-compensation = The worker's FGTS account, for the compensation on dismissal.

## Notes

nucleo-empregador-nota-sem-tabela = Employer charges are only estimated from January 2023 on: earlier months were left out.
nucleo-empregador-nota-desoneracao = In a sector that may use the payroll relief, with no answer about it: the conservative scenario uses the relief, the likely and high ones use the general rule.
nucleo-empregador-nota-sem-base = There is a CLT job with no registered salary or payslip: register the salary or import a payslip to estimate the employer charges.
nucleo-empregador-nota-perguntas = { $n ->
    [one] The kind of employer of 1 job is not known yet: until it is answered, only the FGTS enters the estimate.
   *[other] The kind of employer of { $n } jobs is not known yet: until they are answered, only the FGTS enters the estimate.
}

## CNPJ data

nucleo-empregador-cnpj-origem = CNPJ data: Receita Federal (open data), via OpenCNPJ, published on { $data }.
nucleo-empregador-cnpj-origem-sem-data = CNPJ data: Receita Federal (open data), via OpenCNPJ.

## History

nucleo-empregador-motivo = Employer profile of { $renda }

## Errors

nucleo-empregador-erro-brasil = the employer profile and the CNPJ lookup only exist in a Brazilian vault
nucleo-empregador-erro-clt = the employer profile only applies to a CLT job
nucleo-empregador-erro-setor = unknown sector: { $setor }
nucleo-empregador-erro-cnae = CNAE { $cnae } is not in Anexo V of Decreto 3.048/1999: check the 7 digits on the CNPJ card
nucleo-empregador-erro-fap = the FAP goes from 0.5 to 2.0
nucleo-empregador-erro-cnpj = invalid CNPJ: check the 14 characters and the check digits
nucleo-empregador-erro-resposta = OpenCNPJ answered in an unexpected format
nucleo-empregador-erro-consulta = could not reach OpenCNPJ: { $erro }
nucleo-empregador-erro-cnpj-ausente = CNPJ { $cnpj } is not in the Federal Revenue's open data published by OpenCNPJ
nucleo-empregador-erro-so-interface = the CNPJ lookup can only be done by you, in the app's interface
