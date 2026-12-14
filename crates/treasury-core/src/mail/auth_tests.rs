use super::*;

#[test]
fn only_the_providers_topmost_header_counts() {
    let good = vec![
        "mx.google.com; dkim=pass header.i=@nubank.com.br header.s=s1 header.b=abc; spf=pass smtp.mailfrom=x@nubank.com.br; dmarc=pass (p=REJECT sp=REJECT dis=NONE) header.from=nubank.com.br".to_string(),
    ];
    let c = check(&good, Some("mx.google.com"), "todomundo@nubank.com.br");
    assert!(c.authenticated, "{c:?}");
    // Another authserv-id on top (written by the sender): does not count.
    let forged = vec![
        "evil.example; dmarc=pass header.from=nubank.com.br".to_string(),
        good[0].clone(),
    ];
    assert!(!check(&forged, Some("mx.google.com"), "todomundo@nubank.com.br").authenticated);
    // DMARC from another domain does not authenticate the "From".
    assert!(!check(&good, Some("mx.google.com"), "x@itau.com.br").authenticated);
    // Aligned DKIM (subdomain of the "From") is enough.
    let dkim = vec!["mx.google.com; dkim=pass header.d=itau.com.br; dmarc=none".to_string()];
    assert!(check(&dkim, Some("mx.google.com"), "a@mail.itau.com.br").authenticated);
    let unaligned = vec!["mx.google.com; dkim=pass header.d=mailchimp.com; dmarc=fail".to_string()];
    assert!(!check(&unaligned, Some("mx.google.com"), "a@itau.com.br").authenticated);
    // Local folder: there is no provider.
    assert!(!check(&good, None, "todomundo@nubank.com.br").authenticated);
    // iCloud: one header per check, all of them on top and from the list.
    let icloud = "spf.icloud.com,dkim-verifier.icloud.com,dmarc.icloud.com";
    let split = vec![
        "dmarc.icloud.com; dmarc=pass header.from=nubank.com.br".to_string(),
        "dkim-verifier.icloud.com; dkim=pass header.d=nubank.com.br".to_string(),
        "spf.icloud.com; spf=pass smtp.mailfrom=nubank.com.br".to_string(),
    ];
    assert!(check(&split, Some(icloud), "a@nubank.com.br").authenticated);
    // The block ends at the first one from another server: the DMARC written below does not
    // count.
    let broken = vec![
        "spf.icloud.com; spf=pass smtp.mailfrom=nubank.com.br".to_string(),
        "evil.example; x=1".to_string(),
        "dmarc.icloud.com; dmarc=pass header.from=nubank.com.br".to_string(),
    ];
    assert!(!check(&broken, Some(icloud), "a@nubank.com.br").authenticated);
    // Yahoo: the server name changes; the suffix counts.
    let yahoo = vec![
        "atlas321.free.mail.ne1.yahoo.com; dmarc=pass(p=REJECT) header.from=itau.com.br"
            .to_string(),
    ];
    assert!(check(&yahoo, Some("*.yahoo.com"), "x@itau.com.br").authenticated);
    assert!(!authserv_matches("*.yahoo.com", "yahoo.com.evil.net"));
}
