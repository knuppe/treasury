"""Brazil's consumption tax reform dataset (CBS, IBS, Imposto Seletivo, cashback).

Writes `crates/treasury-core/src/tax_burden/data/br_reform.json` from two inputs:

1. `docs/tax-data/research/br_reform.json`: the hand-kept part (calendar, rates per period,
   cashback rules, Imposto Seletivo rates of 2027, treatment range per consumption group and per
   product category), every entry with the law article and a source id.
2. A checkout of the Receita Federal calculator
   (https://github.com/ReceitaFederal/calculadora-rtc-regime-regular, MIT license), from which
   only tables are read: the tax classifications (`cClassTrib`) with their rate reductions and
   the NCM codes of the annexes a household buys from. The SQL migrations of the calculator are
   loaded into an in-memory SQLite; no code of the calculator runs.

It also derives, from the IBGE Supply and Use Tables already in the repository, the share of the
consumer price that is ICMS plus import tax for each consumption group: the taxes that stay
embedded in the price while the reform phases in.

What is deliberately NOT copied from the calculator: the Imposto Seletivo rates (the calculator
flags them as simulated data) and the reference rates (it only has those of 2026).

Usage: python3 -I scripts/tax-data/br_reform.py <path to calculadora-rtc-regime-regular>
"""
import glob
import json
import os
import re
import sqlite3
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RESEARCH = os.path.join(ROOT, 'docs/tax-data/research/br_reform.json')
TRU = os.path.join(ROOT, 'docs/tax-data/research/br_ibge_tru_2021.json')
OUT = os.path.join(ROOT, 'crates/treasury-core/src/tax_burden/data/br_reform.json')

# Classifications whose NCM lists matter to a household, and the annex they come from.
NCM_CLASSES = {
    '200003': 'I',     # Cesta Básica Nacional de Alimentos (zero)
    '200014': 'XV',    # produtos hortícolas, frutas e ovos (zero)
    '200004': 'XII',   # dispositivos médicos (zero)
    '200007': 'XIII',  # dispositivos de acessibilidade (zero)
    '200034': 'VII',   # alimentos (60%)
    '200035': 'VIII',  # higiene pessoal e limpeza (60%)
    '200030': 'IV',    # dispositivos médicos (60%)
    '200031': 'V',     # dispositivos de acessibilidade (60%)
    '200033': 'VI',    # nutrição enteral e parenteral (60%)
}
TREATMENTS = ['zero', 'exempt', 'not_taxed', 'reduced_80', 'reduced_70', 'reduced_60', 'reduced_50',
              'reduced_40', 'reduced_30', 'standard', 'fuel', 'financial']


def load_calculator(path):
    """The calculator's reference tables in an in-memory SQLite (baseline plus migrations)."""
    sql_dir = os.path.join(path, 'flyway', 'sql')
    files = [os.path.join(sql_dir, 'criacao', 'B0001__sistema_tributario_completo.sql')]
    files += sorted(glob.glob(os.path.join(sql_dir, 'manutencao', 'V*.sql')))
    con = sqlite3.connect(':memory:')
    for f in files:
        sql = open(f, encoding='utf-8').read()
        # Flyway runs everything on one connection with the checks of its own baseline; here
        # the tables are only read, so foreign keys stay off.
        sql = re.sub(r'PRAGMA\s+foreign_keys\s*=\s*ON\s*;', '', sql, flags=re.I)
        con.execute('PRAGMA foreign_keys=OFF')
        con.executescript(sql)
    con.commit()
    return con, len(files)


def upstream(path, con, files):
    commit = subprocess.run(['git', '-C', path, 'rev-parse', 'HEAD'], capture_output=True, text=True,
                            check=True).stdout.strip()
    date = subprocess.run(['git', '-C', path, 'log', '-1', '--format=%cs'], capture_output=True, text=True,
                          check=True).stdout.strip()
    release = re.search(r'^## \[([0-9.]+)\]', open(os.path.join(path, 'CHANGELOG.md'), encoding='utf-8').read(),
                        re.M).group(1)
    table = con.execute(
        "SELECT VRBD_DESCRICAO FROM VERSAO_BASE_DADO WHERE VRBD_DESCRICAO LIKE '%Classifica%' "
        'ORDER BY VRBD_ID DESC LIMIT 1').fetchone()
    return {
        'repository': 'https://github.com/ReceitaFederal/calculadora-rtc-regime-regular',
        'license': 'MIT',
        'copyright': 'Copyright (c) 2026 Receita Federal do Brasil',
        'commit': commit,
        'date': date,
        'release': release,
        'migrations': files,
        'table': table[0] if table else None,
    }


def treatment_of(cst, reduction):
    """Treatment key of a CBS/IBS classification, from its tax situation and rate reduction."""
    if cst == '620':
        return 'fuel'
    if cst in ('400', '410'):
        return 'exempt'
    if reduction >= 100:
        return 'zero'
    if reduction > 0:
        key = 'reduced_%d' % round(reduction)
        assert key in TREATMENTS, (cst, reduction)
        return key
    return 'standard'


def classes(con):
    """CBS/IBS classifications in force: code, official description, CBS and IBS reduction."""
    rows = con.execute('''
        SELECT c.CLTR_ID, c.CLTR_CD, c.CLTR_DESCRICAO, s.SITR_CD, c.CLTR_ANEXO
        FROM CLASSIFICACAO_TRIBUTARIA c
        JOIN SITUACAO_TRIBUTARIA s ON s.SITR_ID = c.CLTR_SITR_ID
        WHERE c.CLTR_FIM_VIGENCIA IS NULL
          AND EXISTS (SELECT 1 FROM TRIBUTO_SITUACAO_TRIBUTARIA t
                      WHERE t.TRST_SITR_ID = s.SITR_ID AND t.TRST_TBTO_ID = 2)
        ORDER BY c.CLTR_CD''').fetchall()
    out = []
    for cid, code, desc, cst, annex in rows:
        red = {sigla: valor for sigla, valor in con.execute('''
            SELECT t.TBTO_SIGLA, p.PERE_VALOR FROM PERCENTUAL_REDUCAO p
            JOIN TRIBUTO t ON t.TBTO_ID = p.PERE_TBTO_ID
            WHERE p.PERE_CLTR_ID = ? AND p.PERE_FIM_VIGENCIA IS NULL''', (cid,))}
        cbs = float(red.get('CBS', 0.0))
        ibs = float(red.get('IBSUF', 0.0))
        entry = {
            'code': code,
            'cst': cst,
            'description': ' '.join(desc.split()),
            'cbs_reduction': cbs,
            'ibs_reduction': ibs,
            'treatment': treatment_of(cst, cbs),
        }
        if code in NCM_CLASSES:
            entry['annex'] = NCM_CLASSES[code]
        out.append(entry)
    codes = [c['code'] for c in out]
    assert len(codes) == len(set(codes)), 'classification code repeated'
    return out


def ncm_rules(con):
    """NCM prefix → classification, for the household annexes, with the exceptions inside each
    prefix (codes the annex leaves out)."""
    rules = {}
    for code, annex in NCM_CLASSES.items():
        rows = con.execute('''
            SELECT n.NCMA_ID, n.NCMA_NCM_CD FROM NCM_APLICAVEL n
            JOIN CLASSIFICACAO_TRIBUTARIA c ON c.CLTR_ID = n.NCMA_CLTR_ID
            WHERE c.CLTR_CD = ? AND c.CLTR_FIM_VIGENCIA IS NULL AND n.NCMA_FIM_VIGENCIA IS NULL
            ORDER BY n.NCMA_NCM_CD''', (code,)).fetchall()
        for nid, prefix in rows:
            prefix = re.sub(r'\D', '', prefix)
            if not prefix:
                continue
            # The same prefix can come in several rows of an annex (one per item): the
            # exceptions of all of them apply.
            excl = rules.setdefault((code, prefix), set())
            excl.update(re.sub(r'\D', '', e) for (e,) in con.execute(
                'SELECT ENCM_NCM_CD FROM EXCECAO_NCM_APLICAVEL WHERE ENCM_NCMA_ID = ? '
                'AND ENCM_FIM_VIGENCIA IS NULL', (nid,)))
    out = []
    for (code, prefix), excl in sorted(rules.items()):
        entry = {'prefix': prefix, 'class': code, 'annex': NCM_CLASSES[code]}
        if excl:
            entry['except'] = sorted(excl)
        out.append(entry)
    return out


def selective_ncm(con):
    """NCM prefixes the law puts under the Imposto Seletivo (rates are not taken from here)."""
    rows = con.execute('''
        SELECT DISTINCT n.NCMA_NCM_CD FROM NCM_APLICAVEL n
        JOIN CLASSIFICACAO_TRIBUTARIA c ON c.CLTR_ID = n.NCMA_CLTR_ID
        JOIN TRIBUTO_SITUACAO_TRIBUTARIA t ON t.TRST_SITR_ID = c.CLTR_SITR_ID
        WHERE t.TRST_TBTO_ID = 1 AND n.NCMA_FIM_VIGENCIA IS NULL''').fetchall()
    return sorted({re.sub(r'\D', '', r[0]) for r in rows})


def legacy_shares():
    """Per consumption group, the % of the consumer price that is ICMS plus import tax (IBGE,
    Supply and Use Tables of 2021), weighted by household consumption: what stays embedded in
    the price after PIS, Cofins and IPI leave."""
    sys.dont_write_bytecode = True
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import br_consumo_ibge as ibge
    tru = json.load(open(TRU, encoding='utf-8'))
    prod = {p['code']: p for p in tru['products']}
    out = {}
    for group, codes in ibge.MAP.items():
        weight = sum(prod[c]['household_consumption'] for c in codes)
        share = sum(100.0 * (prod[c]['icms'] + prod[c]['import_tax']) / prod[c]['supply_consumer_price']
                    * prod[c]['household_consumption'] for c in codes) / weight
        out[group] = round(share, 2)
    return out


def main():
    if len(sys.argv) != 2 or not os.path.isdir(os.path.join(sys.argv[1], 'flyway', 'sql')):
        sys.exit(__doc__)
    path = os.path.abspath(sys.argv[1])
    d = json.load(open(RESEARCH, encoding='utf-8'))
    d.pop('note', None)
    con, files = load_calculator(path)
    d['upstream'] = upstream(path, con, files)
    d['classes'] = classes(con)
    d['ncm'] = ncm_rules(con)
    official = selective_ncm(con)
    d['selective']['ncm'] = official

    legacy = legacy_shares()
    for g in d['groups']:
        g['legacy'] = legacy.get(g['group'])
        g['source_ids'] = ['lc_214_2025'] + (['ibge_scn_tru_2021'] if g['legacy'] is not None else [])

    # Checks: every reference resolves and every value is in range.
    known = {s['id'] for s in d['sources']} | {'ibge_scn_tru_2021'}
    used = set()
    for part in ('milestones', 'periods', 'open_points', 'groups'):
        for e in d[part]:
            used.update(e['source_ids'])
    for part in ('cashback', 'selective', 'business'):
        used.update(d[part]['source_ids'])
    assert used <= known, used - known
    for e in d['groups']:
        assert e['low'] in TREATMENTS and e['high'] in TREATMENTS, e
    for e in d['product_categories']:
        assert e['low'] in TREATMENTS and e['high'] in TREATMENTS, e
    codes = {c['code'] for c in d['classes']}
    assert all(n['class'] in codes for n in d['ncm'])
    for r in d['selective']['rates']:
        for n in r['ncm']:
            assert any(n.startswith(o) or o.startswith(n) for o in official), (r['key'], n)
    assert d['periods'] == sorted(d['periods'], key=lambda p: p['from'])

    open(OUT, 'w', encoding='utf-8').write(json.dumps(d, ensure_ascii=False, indent=1) + '\n')
    print('upstream', d['upstream']['commit'][:7], d['upstream']['release'], d['upstream']['table'])
    print('classes', len(d['classes']), 'ncm', len(d['ncm']), 'selective ncm', len(official))
    by = {}
    for c in d['classes']:
        by[c['treatment']] = by.get(c['treatment'], 0) + 1
    print('treatments', by)


if __name__ == '__main__':
    main()
