# Employer charges on a CLT salary

On top of a CLT salary the employer pays amounts that never appear on the payslip: the employer
social security contribution (INSS patronal), the work-accident insurance (RAT times the
company's FAP), the contributions to third parties (salário-educação, INCRA, Sistema S, SEBRAE)
and the FGTS deposit. The **Taxes** screen estimates them for each CLT job of the family, in a
card of their own and as a second number in the top summary, only in a Brazilian vault.

The estimate stays **outside** the taxes the family paid: it never enters the total, the parts,
the work days or "where the tax goes" ([taxes.md](../taxes.md)), because none of it came out of
the salary. FGTS is not a tax: the money goes to the worker's own account and is shown apart.
The study that led to this feature, with every decision, is
`docs/avaliacoes/EMPLOYER-CHARGES-PLAN.md` (outside git).

## The employer profile: three plain questions

Asked in a dialog opened from the card ("Answer 3 questions about …", or "Employer profile" in
the details) and from the CLT job in **Family** ("Employer"). Every question has "I don't know"
(`NULL`) and can be changed later.

1. **Who is the employer?** A company; a family or a person (domestic work); a charity with the
   exemption; a government body; a farm or rural producer.
2. **How big is the company?** (only for a company) Small, in Simples Nacional; micro-entrepreneur
   (MEI); medium or large (not in Simples). The help text and the link to Receita Federal's
   "Consulta Optantes" show the job's CNPJ to copy.
3. **What does the company do?** One of 13 sectors or "Other / I don't know".

Under "More options" (folded below the full level): the company's **CNAE** (7 digits, from the
CNPJ card; gives the exact accident-insurance rate), the **payroll relief** (yes / no / I don't
know, only for the sectors where it exists) and the **FAP** (0.5 to 2.0).

### Company lookup by CNPJ

"Look up the company", in the dialog, in the income record (next to the CNPJ), in the payslip
import and in the FGTS account, asks **OpenCNPJ** (`GET https://api.opencnpj.org/{CNPJ}`), an
open, non-profit project that republishes Receita Federal's open CNPJ data. It is the one source
of this feature that is not official, approved as an exception because it republishes official
open data; it only fills in the profile, never a rate or a law.

- Only in a Brazilian vault, only on the person's click, never in the background, never for the
  agent or the MCP (`cnpj.lookup` refuses any actor other than the interface). The request carries
  only the CNPJ, with the app's default user agent. A line next to the button says so.
- The answer suggests the profile; the person sees what came (with the publication date of the
  open data) and confirms or corrects it:
  - legal nature `1xxx` (public administration) → government body; `4120` (rural producer) →
    rural; `3085` (condominium) and `3034` (notary office) → company; other `3xxx` (non-profit
    entities) → charity, **to confirm** (not every one has the exemption); `2xxx` → company;
  - a company with the main CNAE in farming (divisions 01 to 03) → rural, to confirm;
  - `opcao_mei = S` → MEI; `opcao_simples = S` → Simples; `opcao_simples = N` → medium or large;
    empty → unknown;
  - the main CNAE gives the sector and the exact accident-insurance rate (Anexo V);
  - a branch and a registration that is not active are flagged.
- Only these fields are kept, in the table `cnpj_info` (a technical cache outside the history):
  legal and trade name, registration status, head office or branch, main CNAE, legal nature,
  size, Simples and MEI options with their dates, municipality, state, publication date and
  lookup date. Never the partners, e-mail, phones or the address.
- A stored answer is reused without a new request.
- Source "OpenCNPJ (dados abertos da Receita Federal)" in Settings › Data sources, with its terms,
  on by default in Brazil and off elsewhere; failures count like any other source's
  ([data-sources.md](../data-sources.md)).
- The payslip import can save the suggested profile with the payslip when the job has none yet
  (`employer_profile` in `income.payslip_import`). The FGTS account can take the official name.

## The rules

All rates are dated (`from`, `YYYY-MM`) and start in January 2023; each one carries its source in
`docs/tax-data/research/br_employer.json`. Read on 2026-11-30.

- **Company, medium or large:** CPP 20% of the remuneration, no ceiling (Lei 8.212/1991, art. 22,
  I); 2.5% more for banks, insurers and similar (art. 22, § 1); RAT 1%, 2% or 3% by the risk of
  the activity (art. 22, II; Decreto 3.048/1999, Anexo V) times the FAP (art. 202-A); third
  parties by the FPAS of the sector (eSocial, Tabela 04); FGTS 8% (Lei 8.036/1990, art. 15).
- **Payroll relief** (Lei 12.546/2011, arts. 7 to 9-A, Lei 14.973/2024): the payroll part of the
  CPP is 0% until 2024, 5% in 2025, 10% in 2026, 15% in 2027 and 20% from 2028, not on the 13th
  from 2025 to 2027. The rest is paid on revenue and is not attributed to the salary. Not answered,
  in a sector where it exists: the conservative scenario uses it, the other two the general rule.
- **Simples Nacional** (LC 123/2006, art. 13): the CPP is inside the single payment on revenue
  (not attributed), no third parties, FGTS as usual. Anexo IV (construction, security, cleaning,
  law firms by CNAE 6911): CPP 20% and RAT outside Simples, still without third parties.
- **MEI with an employee** (LC 123/2006, art. 18-C, § 1, III): 3% and the FGTS.
- **Domestic employer** (LC 150/2015, arts. 22 and 34): 8% + 0.8% + FGTS 8% + 3.2% deposited for
  the dismissal compensation (the last two go to the worker's account).
- **Charity with the exemption:** FGTS only. **Government body:** CPP 20% and RAT 2% (CNAE
  8411-6/00) times the FAP, no third parties. **Rural producer:** 2.7% of third parties and the
  FGTS; the contribution is on production (not attributed).
- **Unknown employer or size:** only the FGTS, and a range in words from R$ 0 (Simples) to the
  general rule (likely scenario). Nothing goes into "paid to social security" until the size is
  known. **Unknown sector:** salário-educação and INCRA (2.7%), plus "Sistema S and SEBRAE" from
  0% to 3.1% (editorial: 2.7% to 5.8% in all), and RAT 1 / 2 / 3.

The small municipalities' reduced rate (Lei 8.212/1991, art. 22, § 17) is recorded in the
research only: the app cannot tell a small municipality apart.

### Sectors

The third-party rate and FPAS come from the eSocial table; the accident-insurance range is the
lowest, most frequent and highest rate among the sector's CNAE subclasses in Anexo V, computed by
`scripts/tax-data/br_employer.py`.

| Sector | CNAE | FPAS | Third parties | RAT |
|---|---|---|---|---|
| commerce | 45–47, 55–56 | 515 | 5.8% | 1 / 2 / 3 |
| industry | 05–39, 61 | 507 | 5.8% | 1 / 3 / 3 |
| construction | 41–43 | 507 | 5.8% | 2 / 3 / 3 |
| technology | 62–63, 8220 | 515 | 5.8% | 1 / 2 / 3 |
| bank | 6421–6438 | 736 | 2.7% | 1 / 3 / 3 (likely: editorial) |
| finance | rest of 64–66 | 736 | 2.7% | 1 / 1 / 3 |
| transport | 49–53 | 612 | 5.8% | 1 / 3 / 3 |
| health | 86–88 | 515 | 5.8% | 1 / 2 / 3 |
| education | 85 | 574 | 4.5% | 1 / 1 / 3 |
| services | 68–72, 74–79, 82 (not 8220) | 515 | 5.8% | 1 / 3 / 3 |
| cleaning_security | 80–81 (not 8112) | 515 | 5.8% | 2 / 3 / 3 |
| media | 58–60, 73 | 566 | 4.5% | 1 / 2 / 3 |
| association | 8112, 93–94 | 566 | 4.5% | 1 / 2 / 3 |

Payroll relief possible: industry, construction, technology, transport, media. Simples Anexo IV:
construction, cleaning_security.

### Scenarios

Only the uncertainty the app cannot remove: the RAT × FAP (conservative = lowest RAT of the sector
× 0.5; likely = likely RAT × 1.0; high = highest × 2.0; with the CNAE the RAT is exact and only the
FAP varies; with the FAP the three are equal) and the unanswered payroll relief. CPP, third
parties and FGTS are the same in the three.

## The base

Per job and per month of the period, in order of preference:

1. **FGTS statement** linked to the job (`fgts_account.income_source_id`): deposits of kind
   `deposit` with the competence in the month, divided by 8%. When every month comes from it, the
   FGTS line shows the real deposits (`estimated: false`).
2. **Payslips** of the job, all kinds except PLR (not remuneration) and the advance (already in
   the month's payslip): the FGTS the payslip prints ÷ 8%, else the gross. For the 13th, always
   the gross, counted once: when the second installment's gross is at least 1.5 times the first,
   it carries the whole 13th and the first is left out.
3. **Registered salary**, for a fixed salary (`variable = false`): the gross in each month fully
   inside the period, plus the 13th in proportion to the months worked in the year once the period
   reaches December (half once it reaches November), plus one third of a salary in the vacation
   month.

Months of a job with payslips but no payslip that month are filled by rule 3 and the job is marked
"partly estimated". A job with none of the above shows no amount, only a prompt. The base of the
13th is kept apart (`base_thirteenth`) because the payroll relief skips it.

Each line is rate × the job's base in the period, rounded half up to cents (exact: the rate is
kept to millionths of a percent); subtotals are sums of lines. The worked examples of the plan
(supermarket, shop in Simples, software company with relief, domestic worker) are tests, to the
cent.

## On the screen

- **Top summary:** "Paid by the employer because of your job", the likely total to social
  security and other entities (or "—" until the size is known), next to the total the family paid
  and never added to it.
- **The screen's notice** gains one sentence: it is an approximate estimate, computed from the
  public laws and tables.
- **Card** (10.13), closed by default: the sentence "for each R$ 100 of gross salary, the employer
  paid about R$ X to social security and other entities and deposited R$ Y in your FGTS", the two
  numbers with the estimated-value marker, one line of notice, "How we calculate and sources" (the
  rule per part and the laws, in the same source list as the screen's sources dialog), the
  questions button while an answer is missing and "See details" with the lines per contribution,
  where each one goes and its legal basis, and what could not be attributed.
- **Glossary** (`?` icons): INSS patronal, RAT, Sistema S, salário-educação, Simples Nacional,
  desoneração da folha.
- **Agent:** the page context carries the two numbers; the MCP tool `estimate_taxes_paid` says
  the `employer` block is an estimate outside the totals and that FGTS is not a tax.

## In the code

- `crates/treasury-core/src/tax_burden/employer.rs`: embedded data (`data/br_employer.json`,
  `data/br_rat_cnae.json`), `charges(profile, base, base_thirteenth, month)`, `unattributed`,
  `range_for`, the job and family assembly (`estimate`, field `TaxEstimate.employer`) and
  `rate_changes(from, to)`, the dated changes for the year-by-year comparison.
- `crates/treasury-core/src/income/employer.rs`: commands `income.employer` (read) and
  `income.set_employer` (through the history; a proposal when it comes from the agent), only in a
  Brazilian vault and for a `clt` source.
- `crates/treasury-core/src/cnpj/`: `cnpj.lookup`, the OpenCNPJ client, the CNPJ check digits
  (numeric and alphanumeric), the suggestion and the `cnpj_info` cache; `SourceId::OpenCnpj`.
- Migration `V9__employer_profile.sql`: tables `income_employer` and `cnpj_info`.
- Data: `scripts/tax-data/br_employer.py` (`anexo-v` reads the Planalto page of Anexo V; `build`
  writes the embedded files) from `docs/tax-data/research/br_employer.json` and
  `br_rat_cnae.json` ([tax-data/br.md](../tax-data/br.md)). Registered in the yearly table
  warning (`datasets::all`, key `employer_charges`; [invariants.md](../invariants.md)).
- Interface: `features/taxburden/EmployerCard.tsx`, `features/income/EmployerDialog.tsx`, the
  mock in `api/mock/employer.ts` and `api/mock/taxBurden/employer.ts`.
- Tests: `tax_burden/tests_employer.rs`, `cnpj/tests.rs`, `features/taxburden/employer.test.tsx`,
  `features/income/employer.test.tsx`, `app/basicMode.test.tsx`.

## Yearly maintenance

- **January:** the payroll relief table (changes every year until 2028); eSocial Tabela 04 (new
  layout notes); any change to Lei 8.212/1991, art. 22. Then `python3 -I
  scripts/tax-data/br_employer.py build docs/tax-data/research
  crates/treasury-core/src/tax_burden/data`, bump `year`, `version` and `generated`.
- **When Decreto 3.048/1999 changes Anexo V:** download the page and run the `anexo-v` step.
- **Always:** new data comes in with `from`; the old value stays.

## Limitations

- It is an estimate. The app does not know the company's FAP, whether it uses the payroll relief
  (unless told) or its exact third-party code.
- For a company in Simples, with payroll relief, or a rural producer, part of the contribution is
  paid on revenue or production and is not attributed; the card shows less than the company paid.
- The base is approximate: the FGTS base and the social security base differ in a few items
  (notice paid out, maternity pay, first days of sick leave). The 13th paid at a dismissal inside
  the year is not counted.
- The profile is not dated: a company that left Simples during the year is estimated with the
  current answer. OpenCNPJ publishes the option dates, not the exclusion dates.
- Apprentices (FGTS 2%), interns, directors, contractors (PJ) and public servants under their own
  regime are out; a `public_servant` income source never enters.
- The dismissal fine (40% of the FGTS) is not a yearly charge and stays in the dismissal
  simulation. Benefits the employer pays (vouchers, health plan) are not taxes and are out.
- A CNPJ with letters (the alphanumeric CNPJ) is accepted by the lookup, but the income record still
  keeps only digits.
- The charity exemption's legal basis (Constitution, art. 195, § 7; LC 187/2021) and IN RFB
  2.110/2022 were not opened; PIS on the payroll of charities is left out.
