use super::*;

#[test]
fn catalog_and_autoconfig() {
    let g = from_catalog("Familia@Gmail.com").unwrap().unwrap();
    assert_eq!(
        (g.host.as_str(), g.port, g.username.as_str()),
        ("imap.gmail.com", 993, "familia@gmail.com")
    );
    let i = from_catalog("ana@icloud.com").unwrap().unwrap();
    assert_eq!(i.username, "ana");
    assert!(from_catalog("x@hotmail.com").is_err());
    assert!(from_catalog("x@exemplo.com.br").unwrap().is_none());
    let xml = r#"<clientConfig version="1.1"><emailProvider id="x">
            <incomingServer type="pop3"><hostname>pop.x.com</hostname><port>995</port><socketType>SSL</socketType></incomingServer>
            <incomingServer type="imap"><hostname>imap.x.com</hostname><port>993</port><socketType>SSL</socketType>
            <username>%EMAILLOCALPART%</username></incomingServer></emailProvider></clientConfig>"#;
    let d = parse_autoconfig(xml, "ana@x.com").unwrap();
    assert_eq!(
        (d.host.as_str(), d.port, d.security, d.username.as_str()),
        ("imap.x.com", 993, Security::Tls, "ana")
    );
    assert_eq!(
        flag_by_name(Some("icloud"), "deleted messages"),
        Some("\\Trash")
    );
    assert_eq!(flag_by_name(Some("gmail"), "Trash"), None);
}
