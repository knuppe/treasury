use super::*;

#[test]
fn only_https_gov_br() {
    let ok = |s: &str| allowed(&Url::parse(s).unwrap());
    assert!(ok("https://www.fazenda.pr.gov.br/nfce/qrcode?p=1"));
    assert!(ok("https://nfce.sefaz.pe.gov.br/x"));
    assert!(!ok("http://www.fazenda.pr.gov.br/nfce"));
    assert!(!ok("https://gov.br.example.com/"));
    assert!(!ok("https://exemplo.com/?u=gov.br"));
}

#[test]
fn the_captcha_frames_load_and_nothing_else() {
    let ok = |s: &str| allowed_in_window(&Url::parse(s).unwrap());
    // Cloudflare Turnstile (SEFAZ of SC) and empty frames.
    assert!(ok(
        "https://challenges.cloudflare.com/cdn-cgi/challenge-platform/h/b/turnstile/if/ov2/av0/rcv/abc"
    ));
    assert!(ok("about:blank"));
    assert!(ok("about:srcdoc"));
    // reCAPTCHA only through its own paths; hCaptcha.
    assert!(ok("https://www.google.com/recaptcha/api2/anchor?k=x"));
    assert!(ok("https://www.recaptcha.net/recaptcha/api2/bframe"));
    assert!(ok(
        "https://newassets.hcaptcha.com/captcha/v1/abc/static/hcaptcha.html"
    ));
    assert!(!ok("https://www.google.com/search?q=nfce"));
    assert!(!ok("http://challenges.cloudflare.com/x"));
    assert!(!ok("https://exemplo.com/"));
    assert!(!ok("about:config"));
    // The lookup goes on.
    assert!(ok("https://sat.sef.sc.gov.br/nfce/consulta?p=1"));
}

#[test]
fn decodes_the_captured_text() {
    assert_eq!(
        percent_decode("ARROZ%205KG%0AVALOR%20A%20PAGAR%20R%24%2024%2C90%20%C3%A7"),
        "ARROZ 5KG\nVALOR A PAGAR R$ 24,90 ç"
    );
    assert!(capture_script(false).contains("treasury-sefaz://captura/#"));
}
