use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::super::net::{FetchResult, Fetched, Fetcher, FileMeta};
use super::super::sync::{SyncArgs, SyncSource, run_with};
use super::fixtures::*;
use super::*;
use crate::api::Api;
use crate::paths::TreasuryPaths;

#[derive(Default)]
struct Fixture {
    files: HashMap<String, Vec<u8>>,
    calls: Mutex<Vec<String>>,
    /// Locks this vault when the request number `n` (1-based) is made, as the auto-lock
    /// does while a long collection is still downloading.
    lock_at: Option<(usize, Arc<Api>)>,
}

impl Fetcher for Fixture {
    fn get(&self, url: &str, _cond: Option<&FileMeta>, _ua: &str) -> FetchResult {
        let n = {
            let mut calls = self.calls.lock().unwrap();
            calls.push(url.to_string());
            calls.len()
        };
        if let Some((at, api)) = &self.lock_at
            && *at == n
        {
            api.call("vault.lock", json!({})).unwrap();
        }
        match self.files.get(url) {
            None => Ok(Fetched::NotFound),
            Some(b) => Ok(Fetched::Body {
                bytes: b.clone(),
                meta: FileMeta::default(),
            }),
        }
    }
}

const PASSWORD: &str = "senha-mestra-forte";

/// A vault with one fund bought in June 2025 and another never traded.
fn vault_with_a_fund() -> (tempfile::TempDir, Arc<Api>, String) {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = Arc::new(Api::new_unlocked_process(paths).unwrap());
    api.call(
        "vault.create",
        json!({"password": PASSWORD, "household_name": "Família Teste"}),
    )
    .unwrap();
    let fund = api
        .call(
            "assets.create",
            json!({"ticker": "XMPL11", "name": "Fundo Exemplo", "class": "fii", "cnpj": "11.222.333/0001-44"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    // A fund without trades is not collected.
    api.call(
        "assets.create",
        json!({"ticker": "OUTR11", "name": "Outro Fundo", "class": "fii", "cnpj": "99888777000166"}),
    )
    .unwrap();
    api.with_session(|s, _| {
        let c = s.db.conn();
        c.execute(
            "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at)
                 VALUES ('corretora', 'Corretora', 'brokerage', 'BRL', '2025-01-01', 'x', 'x')",
            [],
        )?;
        c.execute(
            "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, currency, created_at, updated_at)
                 VALUES ('t1', ?1, 'corretora', '2025-06-10', 'buy', '100', '9', 'BRL', 'x', 'x')",
            [&fund],
        )?;
        Ok(())
    })
    .unwrap();
    (dir, api, fund)
}

fn site_files() -> HashMap<String, Vec<u8>> {
    let mut files = HashMap::new();
    files.insert(list_url("11222333000144", 0), LIST.as_bytes().to_vec());
    files.insert(document_url(900003), NOTICE_NEW.as_bytes().to_vec());
    files.insert(
        document_url(900002),
        NOTICE_AMORTIZATION.as_bytes().to_vec(),
    );
    files.insert(
        docs_list_url("11222333000144", 7, 0),
        REPORTS.as_bytes().to_vec(),
    );
    files.insert(
        docs_list_url("11222333000144", 1, 0),
        FACTS.as_bytes().to_vec(),
    );
    files
}

fn only_fundos_net() -> SyncArgs {
    SyncArgs {
        force: None,
        sources: Some(vec![SyncSource::FundosNet]),
    }
}

#[test]
fn a_vault_locked_mid_collection_stops_and_resumes_after_unlock() {
    let (_dir, api, _) = vault_with_a_fund();
    let today = crate::time::parse_date("2025-12-01").unwrap();
    // List, first notice, then the vault locks while the second one downloads.
    let f = Fixture {
        files: site_files(),
        lock_at: Some((3, api.clone())),
        ..Default::default()
    };
    use crate::tasks::{self, TaskKind, TaskOrigin, TaskStatus};
    let mut id = None;
    let res = tasks::run(TaskKind::MarketSync, TaskOrigin::Auto, true, || {
        id = tasks::current_id();
        run_with(&api, &only_fundos_net(), &f, today)
    });
    assert!(matches!(res, Err(crate::error::Error::Locked)), "{res:?}");
    assert_eq!(f.calls.lock().unwrap().len(), 3);
    // The task is interrupted, not failed, and its count moved with each request.
    let task = tasks::list()
        .into_iter()
        .find(|t| Some(&t.id) == id.as_ref())
        .unwrap();
    assert_eq!(task.status, TaskStatus::Cancelled);
    assert!(task.error.is_some());
    assert_eq!(task.done, 3);
    api.call("vault.unlock", json!({"password": PASSWORD}))
        .unwrap();
    let stored = |api: &Api| {
        api.with_session(|s, _| {
            let n: i64 = s.db.conn().query_row(
                "SELECT count(DISTINCT document_id) FROM research_fund_notice",
                [],
                |x| x.get(0),
            )?;
            Ok(n)
        })
        .unwrap()
    };
    // What came before the lock was kept.
    assert_eq!(stored(&api), 1);
    // The next run lists again, downloads only the notice that was not stored, then lists
    // each filing category.
    let f2 = Fixture {
        files: site_files(),
        ..Default::default()
    };
    run_with(&api, &only_fundos_net(), &f2, today).unwrap();
    let calls = f2.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 5, "{calls:#?}");
    assert!(calls[1].ends_with("id=900002"), "{calls:#?}");
    assert_eq!(stored(&api), 2);
}

#[test]
fn collects_each_notice_once_for_the_funds_held() {
    let (_dir, api, fund) = vault_with_a_fund();
    let mut f = Fixture {
        files: site_files(),
        ..Default::default()
    };
    // 100001 (2021) is older than the first purchase: not downloaded.
    let args = only_fundos_net();
    let today = crate::time::parse_date("2025-12-01").unwrap();
    run_with(&api, &args, &f, today).unwrap();
    let calls = f.calls.lock().unwrap().clone();
    // The notices list and two notices, then one list per filing category.
    assert_eq!(calls.len(), 6, "{calls:#?}");
    assert!(!calls.iter().any(|u| u.contains("100001")));
    let got = api
        .with_session(|s, _| notices(s.db.conn(), "XMPL11", today - chrono::Duration::days(400)))
        .unwrap();
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0].kind, "amortization");
    assert_eq!(got[1].kind, "fii_income");
    // The receipt's notice is stored under its own code.
    let receipt = api
        .with_session(|s, _| notices(s.db.conn(), "XMPL13", today - chrono::Duration::days(400)))
        .unwrap();
    assert_eq!(receipt.len(), 1);
    // Filings: the management report and the material fact of 2024 on (not the other
    // report, nor the one of 2023), as documents of the fund.
    let docs = api
        .call(
            "research.documents",
            json!({"asset_id": fund, "from": "2024-01-01"}),
        )
        .unwrap();
    let docs = docs.as_array().unwrap();
    assert_eq!(docs.len(), 2, "{docs:#?}");
    assert_eq!(docs[0]["id"], "fnet-910003");
    assert_eq!(docs[0]["category"], "Relatório Gerencial");
    assert_eq!(docs[0]["reference_date"], "2025-10-01");
    assert_eq!(docs[0]["delivered_at"], "2025-11-20");
    assert_eq!(docs[0]["link"], document_url(910003));
    assert_eq!(docs[0]["source"], "fundos_net");
    assert_eq!(docs[0]["tickers"], json!(["XMPL11"]));
    assert_eq!(docs[1]["category"], "Fato Relevante");
    assert!(
        docs[1]["subject"]
            .as_str()
            .unwrap()
            .starts_with("Venda de imóvel")
    );
    let st = api
        .call("research.documents_status", json!({"asset_id": fund}))
        .unwrap();
    assert_eq!(
        (st["reason"].as_str(), st["stored"].as_u64()),
        (Some("ok"), Some(2)),
        "{st}"
    );
    // Second run within the refresh window: nothing is requested.
    run_with(&api, &args, &f, today).unwrap();
    assert_eq!(f.calls.lock().unwrap().len(), 6);
    // Forced: the list again, but the documents already stored are not downloaded.
    let forced = SyncArgs {
        force: Some(true),
        sources: Some(vec![SyncSource::FundosNet]),
    };
    let before = f.calls.lock().unwrap().len();
    run_with(&api, &forced, &f, today).unwrap();
    let after = f.calls.lock().unwrap().clone();
    assert!(after.len() > before);
    // The material fact was withdrawn: the next list no longer has it, and it goes.
    f.files.insert(
        docs_list_url("11222333000144", 1, 0),
        br#"{"recordsTotal":0,"data":[]}"#.to_vec(),
    );
    run_with(&api, &forced, &f, today).unwrap();
    let docs = api
        .call(
            "research.documents",
            json!({"asset_id": fund, "from": "2024-01-01"}),
        )
        .unwrap();
    assert_eq!(docs.as_array().unwrap().len(), 1);
}

#[test]
fn only_the_fundos_net_download_link_is_official() {
    assert!(official_link(&document_url(1367646)));
    assert!(!official_link(
        "https://fnet.bmfbovespa.com.br/fnet/publico/downloadDocumento?id=1&x=2"
    ));
    assert!(!official_link(
        "http://fnet.bmfbovespa.com.br/fnet/publico/downloadDocumento?id=1"
    ));
    assert!(!official_link(
        "https://fnet.bmfbovespa.com.br.exemplo.invalid/fnet/publico/downloadDocumento?id=1"
    ));
    assert_eq!(reference("10/2025").as_deref(), Some("2025-10-01"));
    assert_eq!(reference("2025").as_deref(), Some("2025-01-01"));
    assert_eq!(reference("30/09/2025").as_deref(), Some("2025-09-30"));
    assert_eq!(reference("x"), None);
}
