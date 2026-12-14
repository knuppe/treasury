use super::*;

#[test]
fn blocked_tls_is_explained() {
    let e = connect_error(
        "https://api.coingecko.com/api/v3/coins/bitcoin",
        "io: received fatal alert: HandshakeFailure",
    );
    assert!(
        e.contains("api.coingecko.com") && e.contains("bloqueou"),
        "{e}"
    );
    assert!(e.contains("HandshakeFailure"));
    assert_eq!(connect_error("https://x.com", "timeout"), "timeout");
}

#[test]
fn hosts_gaps_and_backoff() {
    assert_eq!(
        host_of("https://data.sec.gov:443/api/x?y=1"),
        "data.sec.gov"
    );
    // Keyless: about 5 requests per minute; with the person's Demo key, 100 per minute.
    let cg = "https://api.coingecko.com/api/v3/coins";
    assert_eq!(min_gap(cg), Duration::from_millis(13_000));
    assert_eq!(
        keyed_gap(cg, &[(COINGECKO_KEY_HEADER, "CG-chave-de-teste")]),
        Some(Duration::from_millis(700))
    );
    assert_eq!(keyed_gap(cg, &[("Authorization", "x")]), None);
    assert_eq!(
        keyed_gap("https://brapi.dev/api", &[(COINGECKO_KEY_HEADER, "x")]),
        None
    );
    assert_eq!(
        min_gap("https://sistemaswebb3-listados.b3.com.br/listedCompaniesProxy/x"),
        Duration::from_millis(1500)
    );
    assert_eq!(backoff(1, None), Duration::from_secs(2));
    assert_eq!(backoff(3, None), Duration::from_secs(8));
    assert_eq!(backoff(1, Some("30")), Duration::from_secs(30));
    assert_eq!(backoff(1, Some("600")), MAX_BACKOFF);
    // Two consecutive requests to the same site respect the interval.
    let t = std::time::Instant::now();
    pace("https://exemplo.invalid/a");
    pace("https://exemplo.invalid/b");
    assert!(t.elapsed() >= Duration::from_millis(240));
}
