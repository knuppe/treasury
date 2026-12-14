//! Company lookup by CNPJ with made-up answers in the shape of OpenCNPJ's public schema
//! (`https://api.opencnpj.org/schema`), with no network; one live test runs only on request.

use std::sync::Mutex;

use chrono::NaiveDate;
use serde_json::{Value, json};

use super::*;
use crate::research::net::{FetchResult, FileMeta};

/// A made-up CNPJ with valid check digits.
fn cnpj(base: &str) -> String {
    let b = base.as_bytes();
    let d1 = check_digit(b);
    let mut v = b.to_vec();
    v.push(b'0' + d1);
    let d2 = check_digit(&v);
    v.push(b'0' + d2);
    String::from_utf8(v).unwrap()
}

/// An answer with every field of the schema, partners, e-mail and phones included (the app must
/// drop them).
fn answer(cnpj: &str, overrides: Value) -> Value {
    let mut v = json!({
        "cnpj": cnpj,
        "updated_at": "2026-11-17T03:00:00Z",
        "razao_social": "MERCADO EXEMPLO LTDA",
        "nome_fantasia": "MERCADO EXEMPLO",
        "situacao_cadastral": "Ativa",
        "data_situacao_cadastral": "2015-03-02",
        "matriz_filial": "Matriz",
        "data_inicio_atividade": "2015-03-02",
        "cnae_principal": "4711302",
        "cnaes_secundarios": ["4712100"],
        "codigo_natureza_juridica": "2062",
        "natureza_juridica": "Sociedade Empresária Limitada",
        "tipo_logradouro": "RUA",
        "logradouro": "DAS FLORES",
        "numero": "100",
        "complemento": "",
        "bairro": "CENTRO",
        "cep": "00000000",
        "uf": "SP",
        "municipio": "VILA EXEMPLO",
        "email": "contato@exemplo.invalid",
        "telefones": [{"ddd": "11", "numero": "00000000", "is_fax": false}],
        "capital_social": "100000,00",
        "porte_empresa": "Empresa de Pequeno Porte (EPP)",
        "opcao_simples": "S",
        "data_opcao_simples": "2015-03-02",
        "opcao_mei": "N",
        "data_opcao_mei": "",
        "QSA": [{"nome_socio": "FULANO DE TAL", "cnpj_cpf_socio": "***000000**"}],
        "licitacoes": null
    });
    if let (Some(o), Some(m)) = (overrides.as_object(), v.as_object_mut()) {
        for (k, x) in o {
            m.insert(k.clone(), x.clone());
        }
    }
    v
}

struct Fake {
    reply: Mutex<Vec<FetchResult>>,
    urls: Mutex<Vec<String>>,
}

impl Fake {
    fn new(reply: Vec<FetchResult>) -> Self {
        Self {
            reply: Mutex::new(reply),
            urls: Mutex::new(vec![]),
        }
    }
    fn body(v: &Value) -> FetchResult {
        Ok(Fetched::Body {
            bytes: v.to_string().into_bytes(),
            meta: FileMeta::default(),
        })
    }
    fn calls(&self) -> usize {
        self.urls.lock().unwrap().len()
    }
}

impl Fetcher for Fake {
    fn get(&self, url: &str, _cond: Option<&FileMeta>, user_agent: &str) -> FetchResult {
        // The default user agent of the project, nothing of the family.
        assert!(user_agent.is_empty());
        self.urls.lock().unwrap().push(url.to_string());
        self.reply.lock().unwrap().remove(0)
    }
}

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
}

#[test]
fn a_cnpj_is_checked_with_its_digits_numeric_or_alphanumeric() {
    let c = cnpj("123456780001");
    let masked = format!(
        "{}.{}.{}/{}-{}",
        &c[..2],
        &c[2..5],
        &c[5..8],
        &c[8..12],
        &c[12..]
    );
    assert_eq!(normalize(&masked).unwrap(), c);
    // The alphanumeric CNPJ of the schema's example.
    assert_eq!(normalize("12.ABC.345/01DE-35").unwrap(), "12ABC34501DE35");
    let wrong = format!("{}{}", &c[..13], (c.as_bytes()[13] - b'0' + 1) % 10);
    assert!(normalize(&wrong).is_err());
    assert!(normalize("00000000000000").is_err());
    assert!(normalize("1234").is_err());
}

#[test]
fn only_the_listed_fields_are_kept() {
    let c = cnpj("123456780001");
    let i = parse(answer(&c, json!({})).to_string().as_bytes(), "2026-11-30")
        .unwrap()
        .unwrap();
    assert_eq!(i.cnpj, c);
    assert_eq!(i.legal_name, "MERCADO EXEMPLO LTDA");
    assert_eq!(i.cnae.as_deref(), Some("4711302"));
    assert_eq!(i.head_office, Some(true));
    assert_eq!((i.simples, i.mei), (Some(true), Some(false)));
    assert_eq!(i.simples_since.as_deref(), Some("2015-03-02"));
    assert_eq!(i.mei_since, None);
    assert_eq!(i.published_at.as_deref(), Some("2026-11-17"));
    // A company that left the regime keeps the old option date in the answer: it is not a
    // "since".
    let left = json!({"opcao_simples": "N", "data_opcao_simples": "2007-07-01",
                      "data_exclusao_simples": "2007-07-01"});
    let gone = parse(answer(&c, left).to_string().as_bytes(), "2026-11-30")
        .unwrap()
        .unwrap();
    assert_eq!((gone.simples, gone.simples_since), (Some(false), None));
    // Nothing about people, e-mail, phones or the address goes through.
    let kept = serde_json::to_string(&i).unwrap();
    for gone in ["FULANO", "contato@", "DAS FLORES", "00000000", "100000"] {
        assert!(!kept.contains(gone), "{gone} in {kept}");
    }
    // No legal name: nothing to show; not JSON: an error.
    let empty = parse(
        answer(&c, json!({"razao_social": ""}))
            .to_string()
            .as_bytes(),
        "2026-11-30",
    )
    .unwrap();
    assert!(empty.is_none());
    assert!(parse(b"<html>", "2026-11-30").is_err());
    assert!(parse(b"[]", "2026-11-30").is_err());
}

fn suggestion(overrides: Value) -> EmployerSuggestion {
    let c = cnpj("123456780001");
    suggest(
        &parse(answer(&c, overrides).to_string().as_bytes(), "2026-11-30")
            .unwrap()
            .unwrap(),
    )
}

#[test]
fn the_registration_suggests_the_profile() {
    // A shop in Simples Nacional.
    let s = suggestion(json!({}));
    assert_eq!(s.profile.kind, Some(EmployerKind::Company));
    assert_eq!(s.profile.regime, Some(EmployerRegime::Simples));
    assert_eq!(s.profile.sector.as_deref(), Some("commerce"));
    assert_eq!(s.profile.cnae.as_deref(), Some("4711302"));
    assert!(s.confirm.is_empty());
    // Not in Simples: the general rule. MEI (individual entrepreneur).
    let s = suggestion(json!({"opcao_simples": "N", "data_opcao_simples": ""}));
    assert_eq!(s.profile.regime, Some(EmployerRegime::General));
    let s = suggestion(json!({"codigo_natureza_juridica": "2135", "opcao_mei": "S",
                              "data_opcao_mei": "2021-03-08"}));
    assert_eq!(s.profile.regime, Some(EmployerRegime::Mei));
    // Simples not published: the size stays unknown.
    let s = suggestion(json!({"opcao_simples": "", "data_opcao_simples": ""}));
    assert_eq!(s.profile.regime, None);
    // A government body, a non-profit (to confirm), a condominium, a rural producer.
    let s = suggestion(json!({"codigo_natureza_juridica": "1244", "cnae_principal": "8411600"}));
    assert_eq!(s.profile.kind, Some(EmployerKind::Public));
    assert_eq!(s.profile.regime, None);
    let s = suggestion(json!({"codigo_natureza_juridica": "3999", "cnae_principal": "9430800"}));
    assert_eq!(s.profile.kind, Some(EmployerKind::Charity));
    assert_eq!(s.confirm, ["kind_charity"]);
    let s = suggestion(
        json!({"codigo_natureza_juridica": "3085", "cnae_principal": "8112500",
                              "opcao_simples": "N"}),
    );
    assert_eq!(s.profile.kind, Some(EmployerKind::Company));
    assert_eq!(s.profile.sector.as_deref(), Some("association"));
    let s = suggestion(json!({"codigo_natureza_juridica": "4120", "cnae_principal": "0111301"}));
    assert_eq!(s.profile.kind, Some(EmployerKind::Rural));
    let s = suggestion(json!({"cnae_principal": "0151201"}));
    assert_eq!(s.profile.kind, Some(EmployerKind::Rural));
    assert_eq!(s.confirm, ["kind_rural"]);
    // A branch whose registration is closed.
    let s = suggestion(json!({"matriz_filial": "Filial", "situacao_cadastral": "Baixada"}));
    assert_eq!(s.confirm, ["branch", "inactive"]);
    // A CNAE outside Anexo V is not suggested.
    let s = suggestion(json!({"cnae_principal": "9999999"}));
    assert_eq!(s.profile.cnae, None);
}

#[test]
fn a_lookup_is_stored_and_reused_until_refreshed() {
    let t = crate::reports::fixture::new_db();
    let conn = t.db.conn();
    let c = cnpj("123456780001");
    let fake = Fake::new(vec![
        Fake::body(&answer(&c, json!({}))),
        Fake::body(&answer(
            &c,
            json!({"razao_social": "MERCADO EXEMPLO NOVO LTDA"}),
        )),
    ]);
    let r = lookup(conn, &c, false, &fake, day()).unwrap();
    assert!(!r.cached);
    assert_eq!(
        fake.urls.lock().unwrap()[0],
        format!("https://api.opencnpj.org/{c}")
    );
    assert!(
        r.origin.contains("OpenCNPJ") && r.origin.contains("17/11/2026"),
        "{}",
        r.origin
    );
    // Kept in the vault, with no column for people, e-mail, phones or the address.
    let cols: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('cnpj_info')")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for gone in [
        "email", "phone", "qsa", "partner", "address", "street", "cep",
    ] {
        assert!(!cols.iter().any(|c| c.contains(gone)), "{gone} in {cols:?}");
    }
    let again = lookup(conn, &c, false, &fake, day()).unwrap();
    assert!(again.cached);
    assert_eq!(fake.calls(), 1);
    let fresh = lookup(conn, &c, true, &fake, day()).unwrap();
    assert_eq!(fresh.info.legal_name, "MERCADO EXEMPLO NOVO LTDA");
    assert_eq!(
        stored(conn, &c).unwrap().unwrap().legal_name,
        "MERCADO EXEMPLO NOVO LTDA"
    );
}

#[test]
fn not_found_offline_off_and_outside_brazil() {
    let t = crate::reports::fixture::new_db();
    let conn = t.db.conn();
    let c = cnpj("987654320001");
    // Not in the open data: a clear error, and the source answered fine.
    let fake = Fake::new(vec![
        Ok(Fetched::NotFound),
        Err("connection refused".into()),
    ]);
    let e = lookup(conn, &c, false, &fake, day()).unwrap_err();
    assert!(matches!(e, Error::NotFound(_)), "{e:?}");
    assert!(
        crate::sources::list(conn)
            .unwrap()
            .iter()
            .find(|s| s.id == SourceId::OpenCnpj)
            .unwrap()
            .health
            .is_none()
    );
    // Offline: the failure is recorded for the source.
    assert!(lookup(conn, &c, false, &fake, day()).is_err());
    let health = crate::sources::list(conn)
        .unwrap()
        .into_iter()
        .find(|s| s.id == SourceId::OpenCnpj)
        .unwrap()
        .health
        .unwrap();
    assert_eq!(health.failing_days, 1);
    // Turned off in Settings › Data sources: no request.
    crate::sources::set_enabled(conn, SourceId::OpenCnpj, false).unwrap();
    let none = Fake::new(vec![]);
    assert!(lookup(conn, &c, false, &none, day()).is_err());
    assert_eq!(none.calls(), 0);
    crate::sources::set_enabled(conn, SourceId::OpenCnpj, true).unwrap();
    // An invalid CNPJ never leaves the computer.
    assert!(lookup(conn, "12345678000100", false, &none, day()).is_err());
    assert_eq!(none.calls(), 0);
    // Outside Brazil, nothing.
    conn.execute("UPDATE household SET country = 'PT'", [])
        .unwrap();
    assert!(lookup(conn, &c, false, &none, day()).is_err());
    assert_eq!(none.calls(), 0);
}

#[test]
fn only_the_person_looks_up_a_cnpj() {
    use crate::api::{Actor, Api};
    use crate::paths::TreasuryPaths;
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    for read_only in [true, false] {
        let mcp = Actor::Mcp {
            client: "teste".into(),
            read_only,
        };
        let e = api
            .call_as(&mcp, "cnpj.lookup", json!({"cnpj": cnpj("123456780001")}))
            .unwrap_err();
        assert!(!matches!(e, Error::NotFound(_)), "{e:?}");
    }
    // The profile is read by anyone; it is written through the history.
    let source = api
        .call(
            "income.create_source",
            json!({"member_id": api.call("household.list_members", json!({})).unwrap()[0]["id"],
                   "name": "Salário", "kind": "clt"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mcp = Actor::Mcp {
        client: "teste".into(),
        read_only: true,
    };
    assert!(
        api.call_as(&mcp, "income.employer", json!({"source_id": source}))
            .is_ok()
    );
    let v = api
        .call(
            "income.set_employer",
            json!({"source_id": source, "kind": "company", "regime": "general",
                   "sector": "commerce"}),
        )
        .unwrap();
    assert_eq!(v["profile_state"], "complete");
}

/// Live check against OpenCNPJ: `TREASURY_OPENCNPJ_CNPJ=<cnpj> cargo test -p treasury-core
/// --lib cnpj::tests::live -- --ignored`.
#[test]
#[ignore]
fn live() {
    let c = std::env::var("TREASURY_OPENCNPJ_CNPJ").expect("TREASURY_OPENCNPJ_CNPJ");
    let t = crate::reports::fixture::new_db();
    let f = crate::research::net::HttpFetcher::new();
    let r = lookup(t.db.conn(), &c, true, &f, crate::time::today_local()).unwrap();
    eprintln!("{:#?}", r);
    assert!(!r.info.legal_name.is_empty());
}
