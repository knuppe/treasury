use super::*;

pub(crate) const FIXTURE: &str = r#"{"page":{"pageNumber":1,"pageSize":120,"totalRecords":3,"totalPages":1},"header":{"date":"16/10/26","text":"Quantidade Teórica Total","part":"100,000"},"results":[{"segment":null,"cod":"ALOS3","asset":"ALLOS","type":"ON      NM","part":"0,580","theoricalQty":"478.975.645"},{"segment":null,"cod":"ABEV3","asset":"AMBEV S/A","type":"ON","part":"2,359","theoricalQty":"4.043.349.180"},{"segment":null,"cod":"VALE3","asset":"VALE","type":"ON      NM","part":"11,061","theoricalQty":"1"}]}"#;

#[test]
fn parses_b3_portfolio() {
    let (date, h) = parse(FIXTURE.as_bytes()).unwrap();
    assert_eq!(date, "16/10/26");
    assert_eq!(h[0].ticker, "VALE3");
    assert!((h[0].weight - 0.11061).abs() < 1e-12);
    assert_eq!(h.len(), 3);
    let p = Portfolio {
        date,
        holdings: h,
        fetched_at: String::new(),
    };
    let total = 0.11061 + 0.02359 + 0.0058;
    assert!((top_weight(&p, 2) - (0.11061 + 0.02359) / total).abs() < 1e-12);
    assert!(parse(b"{\"results\":[]}").is_err());
    assert!(url("IBOV").contains("GetPortfolioDay/eyJ"));
}
