use super::fixtures::*;
use super::*;

fn d(s: &str) -> NaiveDate {
    crate::time::parse_date(s).unwrap()
}

#[test]
fn reads_the_list_of_active_documents() {
    let p = parse_list(LIST.as_bytes()).unwrap();
    assert_eq!(p.total, 3);
    assert_eq!(p.docs.len(), 3);
    assert_eq!(p.docs[1].id, 900002);
    assert_eq!(p.docs[1].version, 2);
    assert_eq!(p.docs[1].ref_date, Some(d("2025-10-31")));
    assert_eq!(p.docs[1].delivered_at.as_deref(), Some("03/11/2025 15:48"));
}

#[test]
fn reads_the_current_layout_with_units_and_receipts() {
    let n = parse_notice(NOTICE_NEW.as_bytes(), "XMPL11").unwrap();
    assert_eq!(n.len(), 2);
    assert_eq!(n[0].ticker, "XMPL11");
    assert_eq!(n[0].isin.as_deref(), Some("BRXMPLCTF001"));
    assert_eq!(n[0].kind, "fii_income");
    assert_eq!(n[0].ex_date, d("2025-11-28"));
    assert_eq!(n[0].value.to_string(), "0.100000001");
    assert_eq!(n[0].pay_date, Some(d("2025-12-12")));
    assert_eq!(n[0].period.as_deref(), Some("Novembro-2025"));
    assert_eq!(n[0].exempt, Some(true));
    assert_eq!(n[1].ticker, "XMPL13");
    assert_eq!(n[1].exempt, Some(false));
}

#[test]
fn reads_an_amortization_with_its_type() {
    let n = parse_notice(NOTICE_AMORTIZATION.as_bytes(), "XMPL11").unwrap();
    assert_eq!(n.len(), 1);
    assert_eq!(n[0].kind, "amortization");
    assert_eq!(n[0].amortization.as_deref(), Some("Total"));
    assert_eq!(n[0].value.to_string(), "0.330560945");
    assert_eq!(n[0].exempt, None);
}

#[test]
fn reads_the_old_layout_and_skips_the_empty_amortization() {
    let n = parse_notice(NOTICE_OLD.as_bytes(), "OTHER11").unwrap();
    assert_eq!(n.len(), 1);
    assert_eq!(n[0].ticker, "XMPL11");
    assert_eq!(n[0].isin.as_deref(), Some("BRXMPLCTF001"));
    assert_eq!(n[0].value.to_string(), "0.6");
    assert_eq!(n[0].period.as_deref(), Some("Fevereiro-2021"));
    assert_eq!(n[0].exempt, Some(true));
}

#[test]
fn rejects_a_document_without_the_report() {
    assert!(parse_notice(b"<html>erro</html>", "XMPL11").is_err());
}

#[test]
fn the_latest_filing_wins_and_inactive_documents_are_pruned() {
    let dir = tempfile::tempdir().unwrap();
    let db =
        crate::storage::Db::create(&dir.path().join("t.db"), "s", crate::vault::KDF_TEST).unwrap();
    let c = db.conn();
    let now = "2025-12-01T00:00:00Z";
    let notice = |v: &str| Notice {
        ticker: "XMPL11".into(),
        isin: None,
        kind: "fii_income",
        amortization: None,
        ex_date: d("2025-10-31"),
        value: v.parse().unwrap(),
        pay_date: Some(d("2025-11-14")),
        period: None,
        exempt: Some(true),
    };
    let first = DocRef {
        id: 1,
        version: 1,
        ref_date: Some(d("2025-10-31")),
        delivered_at: Some("31/10/2025 17:00".into()),
    };
    let again = DocRef {
        id: 2,
        version: 2,
        ref_date: Some(d("2025-10-31")),
        delivered_at: Some("03/11/2025 15:48".into()),
    };
    store(c, "11222333000144", &first, &[notice("0.09")], now).unwrap();
    store(c, "11222333000144", &again, &[notice("0.10")], now).unwrap();
    let got = notices(c, "xmpl11", d("2025-01-01")).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].value.to_string(), "0.1");
    // The fund lists only the corrected document: the old one goes away.
    let active: HashSet<i64> = [2].into_iter().collect();
    assert_eq!(
        prune(c, "11222333000144", &active, d("2025-01-01")).unwrap(),
        1
    );
    assert_eq!(
        notices(c, "XMPL11", d("2025-01-01")).unwrap()[0].document_id,
        2
    );
}
