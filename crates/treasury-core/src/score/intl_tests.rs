use super::*;
use crate::score::config::methodology;

#[test]
fn segments_from_sic_and_bdr_underlying() {
    let m = methodology();
    assert_eq!(segment_of(m, Some("7372"), false), "tech");
    assert_eq!(segment_of(m, Some("6021"), false), "financial");
    assert_eq!(segment_of(m, Some("4911"), false), "utilities");
    assert_eq!(segment_of(m, Some("9999"), false), "default");
    assert_eq!(segment_of(m, None, true), "reit");
    let c = rusqlite::Connection::open_in_memory().unwrap();
    assert_eq!(
        bdr_underlying(&c, "AAPL34").unwrap().as_deref(),
        Some("AAPL")
    );
    assert_eq!(
        bdr_underlying(&c, "GOGL34").unwrap().as_deref(),
        Some("GOOGL")
    );
    assert_eq!(bdr_underlying(&c, "XPTO").unwrap(), None);
}
