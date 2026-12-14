use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::super::net::{FetchResult, Fetched, Fetcher, FileMeta};
use super::super::sync::{SyncArgs, SyncSource, SyncStatus, run_with};
use super::super::{Issuer, IssuerKind, Layout, Security, store};
use super::*;
use crate::api::Api;
use crate::paths::TreasuryPaths;

#[derive(Default)]
struct Fixture {
    files: HashMap<String, Vec<u8>>,
    errors: HashMap<String, String>,
    calls: Mutex<Vec<String>>,
}

impl Fetcher for Fixture {
    fn get(&self, url: &str, _cond: Option<&FileMeta>, _ua: &str) -> FetchResult {
        self.calls.lock().unwrap().push(url.to_string());
        if let Some(e) = self.errors.get(url) {
            return Err(e.clone());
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

fn issuer(id: &str, kind: IssuerKind, name: &str) -> Issuer {
    Issuer {
        id: id.into(),
        kind,
        name: name.into(),
        cvm_code: None,
        sector: None,
        segment: None,
        mandate: None,
        layout: if kind == IssuerKind::Fii {
            Layout::Fund
        } else {
            Layout::Industrial
        },
        currency: "BRL".into(),
        source: "teste".into(),
    }
}

fn security(t: &str, issuer: &str, class: &str, kind: &str) -> Security {
    Security {
        ticker: t.into(),
        issuer_id: issuer.into(),
        class: class.into(),
        share_kind: Some(kind.into()),
        unit_composition: None,
        isin: None,
        listing_segment: None,
        active: true,
        source: "teste".into(),
    }
}

#[test]
fn rolling_sync_stores_official_dividends_and_skips_on_second_run() {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = Arc::new(Api::new_unlocked_process(paths).unwrap());
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "Família Teste"}),
    )
    .unwrap();
    let petr = api
        .call(
            "assets.create",
            json!({"ticker": "PETR4", "name": "Petrobras PN", "class": "stock_br"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    api.call(
        "assets.create",
        json!({"ticker": "HGLG11", "name": "CSHG Logística", "class": "fii"}),
    )
    .unwrap();
    api.with_session(|s, _| {
        let c = s.db.conn();
        let now = "2026-10-15T10:00:00Z";
        store::upsert_issuer(c, &issuer("33000167000101", IssuerKind::CompanyBr, "PETROBRAS"), now)?;
        store::upsert_issuer(c, &issuer("33592510000154", IssuerKind::CompanyBr, "VALE"), now)?;
        store::upsert_issuer(c, &issuer("11222333000100", IssuerKind::Fii, "XPTO FII"), now)?;
        store::upsert_security(c, &security("PETR3", "33000167000101", "stock_br", "ON"), now)?;
        store::upsert_security(c, &security("PETR4", "33000167000101", "stock_br", "PN"), now)?;
        store::upsert_security(c, &security("VALE3", "33592510000154", "stock_br", "ON"), now)?;
        store::upsert_security(c, &security("XPTO11", "11222333000100", "fii", "CTF"), now)?;
        store::upsert_security(c, &security("SEMN3", "33592510000154", "stock_br", "ON"), now)?;
        for (t, close) in [("PETR4", "40"), ("PETR3", "42"), ("VALE3", "60"), ("XPTO11", "95")] {
            c.execute(
                "INSERT INTO research_quote (ticker, date, close, volume, trades, source, fetched_at)
                     VALUES (?1, '2026-10-15', ?2, '1000000', 10, 'b3_cotahist', 'x')",
                params![t, close],
            )?;
        }
        // Yahoo calendar different from B3's (wrong sum on the ex date).
        c.execute(
            "INSERT INTO dividend_event (id, asset_id, kind, ex_date, amount_per_share, currency, estimated, source, fetched_at)
                 VALUES ('y1', ?1, 'dividend', '2026-08-24', '1.0', 'BRL', 0, 'yahoo', 'x')",
            [&petr],
        )?;
        Ok(())
    })
    .unwrap();

    let mut f = Fixture::default();
    f.files.insert(
        company_url("PETR"),
        fixtures::COMPANY_PETR.as_bytes().to_vec(),
    );
    f.files.insert(
        cash_url("PETROBRAS", 1),
        fixtures::cash_page(
            2,
            &[
                ("ON", "JRS CAP PROPRIO", "21/08/2026", "0,67407131"),
                ("PN", "JRS CAP PROPRIO", "21/08/2026", "0,67407131"),
                ("PN", "DIVIDENDO", "22/12/2025", "0,29642144"),
                ("PN", "DIVIDENDO", "16/04/2024", "1,0"),
            ],
        )
        .into_bytes(),
    );
    f.files.insert(
        cash_url("PETROBRAS", 2),
        fixtures::cash_page(2, &[("PN", "DIVIDENDO", "10/05/2023", "0,5")]).into_bytes(),
    );
    f.files
        .insert(fund_url("HGLG"), fixtures::FUND_HGLG.as_bytes().to_vec());
    f.errors
        .insert(company_url("VALE"), "tempo esgotado".into());
    // Fund with no B3 data: 200 with no content (twice) is not a collection error.
    f.files.insert(fund_url("XPTO"), b"  ".to_vec());
    let args = SyncArgs {
        force: None,
        sources: Some(vec![SyncSource::B3Listados]),
    };
    let today = crate::time::parse_date("2026-10-16").unwrap();
    let rep = run_with(&api, &args, &f, today).unwrap();
    let calls = f.calls.lock().unwrap().clone();
    assert_eq!(
        calls.len(),
        7,
        "PETR + 2 pages, HGLG, VALE and XPTO (twice): {calls:#?}"
    );
    assert!(
        !rep.items.iter().any(|i| i.label.contains("XPTO")),
        "no content does not become an item with a problem"
    );
    let summary = rep
        .items
        .iter()
        .find(|i| {
            i.source == SyncSource::B3Listados && i.url.is_none() && i.status != SyncStatus::Error
        })
        .unwrap();
    assert_eq!(summary.status, SyncStatus::Updated);
    assert!(
        rep.items
            .iter()
            .any(|i| i.error.as_deref() == Some("tempo esgotado"))
    );
    assert!(!rep.ok);

    api.with_session(|s, _| {
        let c = s.db.conn();
        let rows = |t: &str| -> Vec<(String, String, String, Option<String>)> {
            c.prepare("SELECT ex_date, kind, value, pay_date FROM research_dividend WHERE ticker = ?1 ORDER BY ex_date, kind, seq")
                .unwrap()
                .query_map([t], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        // PETR4: history (before 21/08/2026) + supplement (from 21/08/2026,
        // with payment date).
        let p4 = rows("PETR4");
        assert_eq!(p4.len(), 4, "{p4:#?}");
        assert_eq!(p4[0].0, "2023-05-10");
        assert_eq!(p4[3], ("2026-08-21".into(), "dividend".into(), "0.47156696".into(), Some("2026-12-21".into())));
        // PETR3: JCP in two equal installments becomes two rows.
        let p3 = rows("PETR3");
        assert_eq!(p3.iter().filter(|r| r.0 == "2026-06-01").count(), 2, "{p3:#?}");
        assert!(p3.iter().any(|r| r.1 == "other"), "RENDIMENTO of a company");
        // FII: shares (without the subscription receipt), with the amortization separate.
        let h = rows("HGLG11");
        assert_eq!(h.len(), 3, "{h:#?}");
        assert!(h.iter().any(|r| r.1 == "amortization"));
        let ev: i64 = c.query_row("SELECT count(*) FROM research_stock_event WHERE ticker IN ('PETR3', 'HGLG11')", [], |r| r.get(0))?;
        assert_eq!(ev, 2);
        let log: HashMap<String, String> = c
            .prepare("SELECT key, status FROM research_fetch_log WHERE source = 'b3_listados'")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        assert_eq!(log["cia:PETR"], "ok");
        assert_eq!(log["hist:PETR"], "ok");
        assert_eq!(log["fii:HGLG"], "ok");
        assert_eq!(log["cia:VALE"], "error");
        assert_eq!(log["fii:XPTO"], "empty");
        assert!(!log.contains_key("cia:SEMN"), "no quote: outside the universe");
        // Fund that B3 answered with no income: no yield (source without points); what
        // came back empty, or queried long ago, stays with no source (the estimate applies).
        c.execute(
            "INSERT INTO research_fetch_log (source, key, fetched_at, status) VALUES
                   ('b3_listados', 'fii:ZERO', '2026-10-15T10:00:00Z', 'ok'),
                   ('b3_listados', 'fii:VELH', '2026-06-01T10:00:00Z', 'ok')",
            [],
        )?;
        let sel = |t: &str| super::super::dividends::select(c, None, Some(t), today).unwrap();
        let (pts, src) = sel("ZERO11");
        assert!(pts.is_empty() && src.is_some_and(|s| s.contains("B3")));
        assert_eq!(sel("XPTO11").1, None);
        assert_eq!(sel("VELH11").1, None);
        // A repeated yield row counts once; the amortization (share at 80 the day before
        // the record date) puts the previous yield on the scale of what is left.
        c.execute_batch(
            "INSERT INTO research_dividend (ticker, kind, ex_date, value, per_shares, pay_date, label, seq, source, fetched_at) VALUES
                   ('AMRT11', 'fii_income', '2025-12-30', '15.3', 1, '2026-03-27', 'RENDIMENTO', 0, 'b3_listados', 'x'),
                   ('AMRT11', 'fii_income', '2025-12-30', '15.3', 1, '2026-03-27', 'RENDIMENTO', 1, 'b3_listados', 'x'),
                   ('AMRT11', 'amortization', '2026-04-07', '76.5', 1, '2026-04-14', 'AMORTIZACAO RF', 0, 'b3_listados', 'x');
                 INSERT INTO research_quote (ticker, date, close, volume, source, fetched_at) VALUES
                   ('AMRT11', '2026-04-06', '80', '1000', 'b3_cotahist', 'x');",
        )?;
        let off = super::super::dividends::Official::load(c, "AMRT11")?;
        assert_eq!(off.cash.len(), 2, "{off:#?}");
        assert_eq!(off.capital.len(), 1);
        let pts = off.points(today);
        assert_eq!(pts.len(), 1);
        assert_eq!(pts[0].amount.round_dp(6), Decimal::new(669375, 6), "15,30 × 3,5 ÷ 80");
        let (_, src) = sel("AMRT11");
        assert!(src.unwrap().contains("07/04/2026"));
        Ok(())
    })
    .unwrap();

    // Second collection right after: nothing overdue, no requests.
    let rep2 = run_with(&api, &args, &f, today).unwrap();
    assert_eq!(f.calls.lock().unwrap().len(), 7);
    assert!(
        rep2.items
            .iter()
            .any(|i| i.source == SyncSource::B3Listados && i.status == SyncStatus::Unchanged)
    );

    // Indicators: the calendar (Yahoo) diverges, B3 becomes the DY reference.
    let v = api
        .call("research.indicators", json!({"asset_id": petr}))
        .unwrap();
    let dy = v["indicators"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["key"] == "dy")
        .unwrap()
        .clone();
    assert!(
        (dy["value"].as_f64().unwrap() - 0.7679884 / 40.0).abs() < 1e-9,
        "{dy}"
    );
    assert!(dy["source"].as_str().unwrap().contains("B3"), "{dy}");
    // Security only in the universe: B3's DY.
    let p3 = api
        .call("research.indicators", json!({"ticker": "PETR3"}))
        .unwrap();
    let dy3 = p3["indicators"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["key"] == "dy")
        .unwrap()
        .clone();
    assert!(dy3["value"].as_f64().unwrap() > 0.0, "{dy3}");
    let chk = api
        .call("research.dividends_check", json!({"asset_id": petr}))
        .unwrap();
    assert_eq!(chk["material"], true, "{chk:#}");
    assert_eq!(chk["reference"], "b3");
    assert_eq!(chk["b3_status"], "ok");
    assert_eq!(chk["value_diffs"], 1, "{chk:#}");
}
