use super::*;
use crate::time::parse_date;
use rust_decimal_macros::dec;

#[test]
fn hicp_index_sparse_values() {
    let v = parse_json(include_str!("fixtures/eurostat_hicp.json")).unwrap();
    // Four periods, the last (September) still with no published value.
    assert_eq!(v.len(), 3);
    assert_eq!(v[0], (parse_date("2026-06-01").unwrap(), dec!(129.98)));
    assert_eq!(v[2].0, parse_date("2026-08-01").unwrap());
}

#[test]
fn rejects_multi_series_and_garbage() {
    let multi = r#"{"id":["geo","time"],"size":[2,1],"value":{"0":1,"1":2},
            "dimension":{"geo":{"category":{"index":{"PT":0,"ES":1}}},"time":{"category":{"index":{"2026-01":0}}}}}"#;
    assert!(parse_json(multi).is_err());
    assert!(parse_json("{}").is_err());
    let arr = r#"{"id":["geo","time"],"size":[1,2],"value":[1.5,null],
            "dimension":{"geo":{"category":{"index":{"PT":0}}},"time":{"category":{"index":["2026-01","2026-02"]}}}}"#;
    assert_eq!(
        parse_json(arr).unwrap(),
        vec![(parse_date("2026-01-01").unwrap(), dec!(1.5))]
    );
}
