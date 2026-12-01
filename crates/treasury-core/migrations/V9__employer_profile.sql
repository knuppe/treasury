-- Employer charges on a CLT salary (Brazil; docs/brazil/employer-charges.md).

-- The employer profile of a CLT job: the three plain questions and the optional details. NULL
-- in any column means "I don't know". A table of its own, because `income.update_source`
-- rewrites the whole row of `income_source`.
--   kind: company, household (domestic work), charity (with the social security exemption),
--         public (government body) or rural (rural producer).
--   regime: general (not in Simples Nacional), simples or mei; only for a company.
--   sector: a key of the sector list embedded in the app (tax_burden/data/br_employer.json).
--   cnae: the 7 digits of the company's CNAE subclass (Anexo V of Decreto 3.048/1999).
--   fap: the company's FAP as text ("1.2345"), from 0.5 to 2.0.
CREATE TABLE income_employer (
    source_id       TEXT PRIMARY KEY REFERENCES income_source (id) ON DELETE CASCADE,
    kind            TEXT CHECK (kind IN ('company', 'household', 'charity', 'public', 'rural')),
    regime          TEXT CHECK (regime IN ('general', 'simples', 'mei')),
    sector          TEXT,
    cnae            TEXT,
    payroll_relief  INTEGER CHECK (payroll_relief IN (0, 1)),
    fap             TEXT,
    updated_at      TEXT NOT NULL
) STRICT;

-- Public registration data of a company, looked up by CNPJ at the person's request (OpenCNPJ,
-- which republishes Receita Federal's open data). Only these fields are kept: never partners,
-- e-mail, phones or the address. A technical cache, outside the history, so the lookup is not
-- repeated and other screens can reuse it.
CREATE TABLE cnpj_info (
    cnpj               TEXT PRIMARY KEY,
    legal_name         TEXT NOT NULL,
    trade_name         TEXT,
    -- Registration status as published ("Ativa", "Baixada"...).
    status             TEXT,
    -- 1 = head office, 0 = branch.
    head_office        INTEGER CHECK (head_office IN (0, 1)),
    -- Main CNAE subclass, 7 digits.
    cnae               TEXT,
    legal_nature_code  TEXT,
    legal_nature       TEXT,
    size               TEXT,
    -- Simples Nacional and MEI options (1 = yes, 0 = no, NULL = not published) and their dates.
    simples            INTEGER CHECK (simples IN (0, 1)),
    simples_since      TEXT,
    mei                INTEGER CHECK (mei IN (0, 1)),
    mei_since          TEXT,
    municipality       TEXT,
    uf                 TEXT,
    -- Publication date of the open data the answer came from, and the day of the lookup.
    published_at       TEXT,
    fetched_at         TEXT NOT NULL
) STRICT;
