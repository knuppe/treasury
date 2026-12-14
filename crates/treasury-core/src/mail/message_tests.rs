use super::*;

pub(crate) fn eml(
    from: &str,
    subject: &str,
    body: &str,
    attachment: Option<(&str, &str, &[u8])>,
) -> Vec<u8> {
    use base64::Engine as _;
    let mut s = format!(
        "Authentication-Results: mx.google.com;\r\n       dkim=pass header.i=@{d} header.s=s1;\r\n       spf=pass smtp.mailfrom={from};\r\n       dmarc=pass (p=REJECT) header.from={d}\r\nFrom: Banco <{from}>\r\nTo: familia@gmail.com\r\nSubject: {subject}\r\nDate: Mon, 19 Oct 2026 10:00:00 -0300\r\nMessage-ID: <{id}@exemplo>\r\nMIME-Version: 1.0\r\n",
        d = from.rsplit_once('@').map_or("", |x| x.1),
        id = subject.len() + body.len(),
    );
    match attachment {
        None => s.push_str(&format!(
            "Content-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n"
        )),
        Some((name, mime, bytes)) => {
            let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
            s.push_str(&format!(
                "Content-Type: multipart/mixed; boundary=\"XX\"\r\n\r\n--XX\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n--XX\r\nContent-Type: {mime}; name=\"{name}\"\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{b64}\r\n--XX--\r\n"
            ));
        }
    }
    s.into_bytes()
}

#[test]
fn reads_headers_parts_and_forwarding() {
    let raw = eml(
        "faturas@nubank.com.br",
        "=?UTF-8?Q?Fwd:_Sua_fatura_de_outubro_chegou?=",
        "---------- Forwarded message ---------\r\nDe: Nubank <todomundo@nubank.com.br>\r\nAssunto: fatura\r\n\r\nSegue a fatura.",
        Some((
            "../../etc/fatura.ofx",
            "application/x-ofx",
            b"OFXHEADER:100\r\n",
        )),
    );
    let m = parse(&raw).unwrap();
    assert_eq!(m.headers.from, "faturas@nubank.com.br");
    assert_eq!(m.headers.subject, "Sua fatura de outubro chegou");
    assert_eq!(m.headers.date.as_deref(), Some("2026-10-19"));
    assert_eq!(m.headers.to, ["familia@gmail.com"]);
    assert_eq!(m.headers.auth_results.len(), 1);
    assert!(m.forwarded);
    assert_eq!(m.original_from.as_deref(), Some("todomundo@nubank.com.br"));
    assert_eq!(m.pieces.len(), 1);
    // The name never becomes a path.
    assert_eq!(m.pieces[0].filename, "fatura.ofx");
    assert!(m.pieces[0].bytes.starts_with(b"OFXHEADER"));
    assert!(parse_headers(&raw).unwrap().message_id.is_some());
    // Compressed ones are left out.
    let z = eml(
        "a@b.com",
        "x",
        "y",
        Some(("extratos.zip", "application/zip", b"PK\x03\x04")),
    );
    let m = parse(&z).unwrap();
    assert!(m.pieces.is_empty() && !m.warnings.is_empty());
    assert_eq!(safe_name("..\\..\\x.pdf", "f"), "x.pdf");
    assert_eq!(safe_name("", "anexo-1"), "anexo-1");
}
