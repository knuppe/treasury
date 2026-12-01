# Taxes › what the employer paid because of the CLT job (Brazilian vault only;
# docs/brazil/employer-charges.md): the card, the top summary, the screen's notice, the dialog
# with the three questions and the CNPJ lookup (OpenCNPJ) in Family, the payslip and the FGTS
# account. Neutral wording. Official terms (INSS, FGTS, RAT, FAP, CNAE, MEI, Simples Nacional)
# stay as they are. Revision: AI draft, not yet reviewed by a native speaker.

## Screen and summary

impostos-empregador-aviso-tela = It is an approximate estimate, computed from the public laws and tables.
impostos-empregador-resumo = Paid by the employer because of your job
    .simples = Paid by the company because of your job
impostos-empregador-resumo-dica = Estimate, outside the total above. FGTS is apart.
impostos-empregador-resumo-pendente = Answer the job's questions on the employer card.

## Card

impostos-empregador-titulo = Paid by the employer because of the job
    .simples = What the company paid on top of your salary
impostos-empregador-frase = For each { $cem } of gross salary, the employer paid about { $publico } to social security and other entities and deposited { $fgts } in your FGTS.
    .simples = For each { $cem } of salary, the company paid about { $publico } to social security and other entities and put { $fgts } in your FGTS.
impostos-empregador-frase-fgts = For each { $cem } of gross salary, the employer deposited { $fgts } in your FGTS.
    .simples = For each { $cem } of salary, the company put { $fgts } in your FGTS.
impostos-empregador-faixa = Depending on the kind of company, the employer also paid between { $de } (Simples Nacional, where the contribution is on revenue) and { $ate } (general rule).
impostos-empregador-publico = To social security and other entities
impostos-empregador-publico-dica = It did not come out of the salary.
impostos-empregador-publico-pendente = The kind of employer is not known yet.
impostos-empregador-fgts = Deposited in your FGTS
impostos-empregador-fgts-dica = Your money, not a tax.
impostos-empregador-aviso = Approximate estimate: the employer paid these amounts because of the salary, without withholding them from it, and they are not in the total above. The actual amounts depend on data only the company has.
impostos-empregador-como = How we calculate and sources
impostos-empregador-ver-detalhes = See details
impostos-empregador-ocultar-detalhes = Hide details
impostos-empregador-perguntas = Answer 3 questions about { $emprego }
impostos-empregador-editar = Employer profile
impostos-empregador-emprego = { $membro } · { $emprego }
impostos-empregador-base = Approximate base: { $valor } ({ $origem })
impostos-empregador-origem-extrato = FGTS statement
impostos-empregador-origem-holerites = payslips
impostos-empregador-origem-cadastro = registered salary
impostos-empregador-parcial = part from the registered salary
impostos-empregador-sem-base = Register the job's gross salary or import a payslip to estimate.
impostos-empregador-falta-empregador = Who the employer is and the company's size are not known yet: until then, only the FGTS counts.
impostos-empregador-falta-setor = The company's activity was not given: the most common range is used.
impostos-empregador-nao-atribuido-simples = The company is in Simples Nacional and pays the social security contribution on its revenue: that part cannot be attributed to the salary.
impostos-empregador-nao-atribuido-desoneracao = Part of the contribution is paid on revenue (payroll relief) and cannot be attributed to the salary.
impostos-empregador-nao-atribuido-rural = Rural employers contribute on production: that part cannot be attributed to the salary.
impostos-empregador-linhas = Lines of { $emprego }
impostos-empregador-taxa = { $taxa } of the base

## How we calculate and sources

impostos-empregador-fontes-descricao = Each part of the calculation, the rule in one sentence and the law. Links open in the browser.
impostos-empregador-fontes-base-titulo = Base
impostos-empregador-fontes-base = The year's remuneration: salary, overtime, 13th and vacation with the one-third bonus. Profit sharing, transport voucher and benefits are left out (Lei 8.212/1991, art. 28). Order of preference: FGTS statement deposits ÷ 8%, payslips, registered salary.
impostos-empregador-fontes-regras-titulo = Rules
impostos-empregador-fontes-regra-geral = Company outside Simples: 20% employer INSS (22.5% at banks and financial companies), accident insurance of 1% to 3% times the FAP, third parties by activity and 8% FGTS.
impostos-empregador-fontes-regra-simples = Simples Nacional: the social security contribution is inside the single payment on revenue; FGTS is paid apart. Construction, security, cleaning and law firms pay the employer INSS and the accident insurance outside Simples.
impostos-empregador-fontes-regra-mei = MEI with an employee: 3% employer INSS and 8% FGTS.
impostos-empregador-fontes-regra-desoneracao = Payroll relief: part of the contribution on revenue; on payroll, 5% in 2025, 10% in 2026, 15% in 2027 and 20% from 2028, not on the 13th from 2025 to 2027.
impostos-empregador-fontes-regra-domestico = Domestic employer: 8% INSS, 0.8% accident insurance, 8% FGTS and 3.2% deposited for the compensation on dismissal.
impostos-empregador-fontes-regra-outros = Charity with the exemption: FGTS only. Government body: 20%, accident insurance of 2% times the FAP, no third parties. Rural producer: 2.7% of third parties and the FGTS; the contribution is on production.
impostos-empregador-fontes-cenarios-titulo = Scenarios
impostos-empregador-fontes-cenarios = The accident insurance varies with the company's FAP (0.5 to 2.0), which is not public: conservative uses the activity's lowest rate × 0.5, likely the most common × 1.0 and high the highest × 2.0. With the CNAE the rate is exact; with the FAP the three are equal. With no answer about the payroll relief, conservative uses it.
impostos-empregador-fontes-versao = Data { $versao }, reviewed on { $data }.
impostos-empregador-fontes-lista = Sources ({ $n })

## Dialog with the three questions

impostos-empregador-dialogo-titulo = Employer of { $emprego }
impostos-empregador-dialogo-descricao = Three questions about the employer, all with "I don't know". You can change them later.
impostos-empregador-q1 = Who is the employer?
impostos-empregador-q1-company = A company
impostos-empregador-q1-household = A family or a person (domestic work)
impostos-empregador-q1-charity = A charity with the exemption (non-profit hospital, school or association)
impostos-empregador-q1-public = A government body
impostos-empregador-q1-rural = A farm or rural producer
impostos-empregador-nao-sei = I don't know
impostos-empregador-q2 = How big is the company?
impostos-empregador-q2-simples = Small, in Simples Nacional
impostos-empregador-q2-mei = Micro-entrepreneur (MEI)
impostos-empregador-q2-general = Medium or large (not in Simples)
impostos-empregador-q2-ajuda = Banks, listed companies, multinationals and companies earning more than 4.8 million reais a year cannot be in Simples. The company's HR department knows.
impostos-empregador-q2-receita = Check on the Federal Revenue's site
impostos-empregador-q2-cnpj = The job's CNPJ: { $cnpj }
impostos-empregador-q3 = What does the company do?
impostos-empregador-setor-commerce = Shop, supermarket, restaurant, hotel
impostos-empregador-setor-industry = Factory, energy, telecommunications
impostos-empregador-setor-construction = Construction
impostos-empregador-setor-technology = Technology, software, call center
impostos-empregador-setor-bank = Bank
impostos-empregador-setor-finance = Insurer, broker, other financial company
impostos-empregador-setor-transport = Transport and logistics
impostos-empregador-setor-health = Hospital, clinic, laboratory
impostos-empregador-setor-education = School, college, courses
impostos-empregador-setor-services = Office and services in general (consulting, accounting, real estate)
impostos-empregador-setor-cleaning-security = Cleaning, security, building services
impostos-empregador-setor-media = Press, radio, TV, advertising
impostos-empregador-setor-association = Condominium, club, association, union
impostos-empregador-setor-other = Other / I don't know
impostos-empregador-setor-escolha = Choose the activity
impostos-empregador-cnae = Company's CNAE code
impostos-empregador-cnae-dica = 7 digits, on the CNPJ card: gives the exact accident-insurance rate.
impostos-empregador-cnae-cartao = See the CNPJ card on the Federal Revenue's site
impostos-empregador-desoneracao = Does the company use the payroll relief?
impostos-empregador-sim = Yes
impostos-empregador-nao = No
impostos-empregador-fap = Company's FAP
impostos-empregador-fap-dica = From 0.5 to 2.0. Only the company knows it.
impostos-empregador-salvar = Save
impostos-empregador-cancelar = Cancel
impostos-empregador-salvo = Employer profile saved
impostos-empregador-erro-salvar = Could not save the employer profile

## CNPJ lookup (OpenCNPJ)

impostos-empregador-consultar = Look up the company
impostos-empregador-consultando = Looking up…
impostos-empregador-consultar-aviso = Only the CNPJ goes to OpenCNPJ, which republishes the Federal Revenue's open data. The service learns that this internet address looked up this company.
impostos-empregador-consultar-sem-cnpj = Enter the job's CNPJ in the income record to look up the company.
impostos-empregador-consultar-erro = Could not look up the company
impostos-empregador-cadastro = From the registration: { $nome }
impostos-empregador-sugestao-usar = Use the suggested answers
impostos-empregador-sugestao-aplicada = Suggested answers applied: check and save.
impostos-empregador-confirmar-entidade = Non-profit entity: confirm whether it has the contribution exemption; if not, choose "A company".
impostos-empregador-confirmar-rural = The main activity is farming: confirm whether the employer contributes on production.
impostos-empregador-confirmar-filial = The CNPJ is a branch's: the activity (CNAE) is that establishment's.
impostos-empregador-confirmar-inativo = The registration is not active.
impostos-empregador-usar-nome = Use the official name: { $nome }
impostos-empregador-botao-familia = Employer
impostos-empregador-holerite-usar = Also save the employer profile suggested by the registration
impostos-empregador-fgts-nome = Look up the official name by the CNPJ
impostos-empregador-fgts-nome-salvo = Employer name updated
