#![forbid(unsafe_code)]
use hato_mime::{MimeError, parse_rfc5322};

#[test]
fn parses_folded_headers_and_quoted_printable_utf8() {
    let raw = concat!(
        "From: =?UTF-8?Q?Caf=C3=A9_Owner?= <cafe@example.com>\r\nTo: \"Doe, Jane\" <jane@example.com>, bob@example.com\r\n",
        "Subject: Hello\r\n world\r\nDate: Thu, 25 Dec 2026 10:00:00 +0000\r\nMessage-ID: <m1@example.com>\r\n",
        "In-Reply-To: <m0@example.com>\r\nContent-Type: text/plain; charset=utf-8\r\n",
        "Content-Transfer-Encoding: quoted-printable\r\n\r\nHello =E4=BD=A0=E5=A5=BD=\r\nline two"
    );
    let mail = parse_rfc5322(raw.as_bytes()).unwrap();
    assert_eq!(mail.from, "Café Owner <cafe@example.com>");
    assert_eq!(mail.to, vec!["\"Doe, Jane\" <jane@example.com>".to_string(), "bob@example.com".to_string()]);
    assert_eq!((mail.subject.as_str(), mail.date.as_deref()), ("Hello world", Some("Thu, 25 Dec 2026 10:00:00 +0000")));
    assert_eq!((mail.message_id.as_deref(), mail.in_reply_to.as_deref()), (Some("<m1@example.com>"), Some("<m0@example.com>")));
    assert_eq!(mail.text_body, "Hello 你好line two");
    assert!(mail.html_body.is_none() && !mail.has_pgp_signature);
    assert_eq!(mail.headers.len(), 8);
}

#[test]
fn parses_mixed_multipart_attachments_lf_headers_and_rfc2231_filename() {
    let raw = concat!(
        "From: a@example.com\nTo: b@example.com\nSubject: =?utf-8?B?5Lu25ZCN?=\nContent-Type: multipart/mixed; boundary=xyz\n\n",
        "preamble\n--xyz\nContent-Type: text/plain; charset=utf-8\n\nBody text\n",
        "--xyz\nContent-Type: application/pdf; name=\"=?UTF-8?Q?R=C3=A9sum=C3=A9.pdf?=\"\n",
        "Content-Disposition: attachment; filename*=UTF-8''%E6%97%A5%E5%BF%97.txt\nContent-Transfer-Encoding: base64\n\n",
        "aGVsbG8=\n--xyz--\nepilogue"
    );
    let mail = parse_rfc5322(raw.as_bytes()).unwrap();
    assert_eq!(mail.subject, "件名");
    assert_eq!(mail.text_body, "Body text");
    assert_eq!(mail.attachments.len(), 1);
    let att = &mail.attachments[0];
    assert_eq!((att.filename.as_str(), att.mime_type.as_str()), ("日志.txt", "application/pdf"));
    assert_eq!((att.size_bytes, att.data.as_slice()), (5, b"hello".as_slice()));
}

#[test]
fn parses_multipart_signed_pgp_and_alternative_html() {
    let pgp = concat!(
        "From: signer@example.com\r\nContent-Type: multipart/signed; protocol=\"application/pgp-signature\"; boundary=sig\r\n\r\n",
        "--sig\r\nContent-Type: text/plain\r\n\r\nSigned text\r\n",
        "--sig\r\nContent-Type: application/pgp-signature; name=\"sig.asc\"\r\n\r\n-----BEGIN PGP SIGNATURE-----\r\n\r\n--sig--\r\n"
    );
    let mail = parse_rfc5322(pgp.as_bytes()).unwrap();
    assert!(mail.has_pgp_signature && mail.attachments.is_empty());
    assert_eq!(mail.text_body, "Signed text");
    let inline = b"From: x@example.com\r\n\r\nbody\r\n-----BEGIN PGP SIGNATURE-----\r\nabc\r\n";
    assert!(parse_rfc5322(inline).unwrap().has_pgp_signature);
    let alt = concat!(
        "From: x@example.com\r\nContent-Type: multipart/alternative; boundary=alt\r\n\r\n",
        "--alt\r\nContent-Type: text/plain\r\n\r\nplain\r\n",
        "--alt\r\nContent-Type: text/html\r\nContent-Transfer-Encoding: base64\r\n\r\nPGI+aGk8L2I+\r\n--alt--\r\n"
    );
    let mail = parse_rfc5322(alt.as_bytes()).unwrap();
    assert_eq!((mail.text_body.as_str(), mail.html_body.as_deref()), ("plain", Some("<b>hi</b>")));
}

#[test]
fn rejects_empty_malformed_and_broken_multipart() {
    assert_eq!(parse_rfc5322(b""), Err(MimeError::EmptyMessage));
    assert_eq!(parse_rfc5322(b"  \r\n"), Err(MimeError::EmptyMessage));
    assert!(matches!(parse_rfc5322(b"From x@example.com\r\n\r\nbody"), Err(MimeError::MalformedHeader(_))));
    assert!(matches!(parse_rfc5322(b" orphan\r\nFrom: x\r\n\r\n"), Err(MimeError::MalformedHeader(_))));
    let no_boundary = b"From: x@example.com\r\nContent-Type: multipart/mixed\r\n\r\n--x--\r\n";
    assert!(matches!(parse_rfc5322(no_boundary), Err(MimeError::MalformedMultipart(_))));
    let bad_b64 = b"From: x@example.com\r\nContent-Transfer-Encoding: base64\r\n\r\n!!!!\r\n";
    assert!(matches!(parse_rfc5322(bad_b64), Err(MimeError::InvalidBase64(_))));
    let missing = b"From: x@example.com\r\nContent-Type: multipart/mixed; boundary=zz\r\n\r\nbody";
    assert!(matches!(parse_rfc5322(missing), Err(MimeError::MalformedMultipart(_))));
}

#[test]
fn decodes_rfc2047_subjects_and_keeps_malformed_words_literal() {
    let cases = [
        ("=?UTF-8?B?5pel?= =?UTF-8?B?5pys6Kqe?=", "日本語"),
        ("=?UTF-8?Q?Caf=C3=A9_au_lait?=", "Café au lait"),
        ("=?UTF-8*en?B?5pel5pys?=", "日本"),
        ("prefix =?UTF-8?Q?ok?= suffix", "prefix ok suffix"),
        ("=?UTF-8?X?bad?= stays", "=?UTF-8?X?bad?= stays"),
        ("no words", "no words"),
        ("=?UTF-8?Q?bad=ZZ?=", "bad=ZZ"),
        ("=?ISO-8859-1?Q?Caf=E9?=", "Café"),
    ];
    for (raw, expected) in cases {
        let msg = format!("From: a@example.com\r\nSubject: {raw}\r\n\r\nbody");
        let mail = parse_rfc5322(msg.as_bytes()).unwrap();
        assert_eq!(mail.subject, expected);
    }
}

#[test]
fn decodes_base64_and_quoted_printable_bodies_and_rejects_bad_base64() {
    let mk = |encoding: &str, body: &str| {
        format!("From: a@example.com\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: {encoding}\r\n\r\n{body}")
    };
    let text = |encoding: &str, body: &str| parse_rfc5322(mk(encoding, body).as_bytes()).unwrap().text_body;
    assert_eq!(text("base64", "aGVsbG8="), "hello");
    assert_eq!(text("base64", "aGVsbG8"), "hello");
    assert_eq!(text("base64", "aGVs\nbG8="), "hello");
    assert_eq!(text("base64", "aGF0byBtaW1lIPCfk6g="), "hato mime 📨");
    assert_eq!(text("base64", "TQ=="), "M");
    assert_eq!(text("quoted-printable", "Caf=C3=A9 =3D ok"), "Café = ok");
    assert_eq!(text("quoted-printable", "=e4=bd=a0"), "你");
    assert_eq!(text("quoted-printable", "a=\r\nb"), "ab");
    assert_eq!(text("quoted-printable", "bad=ZZ"), "bad=ZZ");
    assert_eq!(text("8bit", "plain"), "plain");
    for bad in ["!!!!", "TQ=", "TWE==", "TQ==AAAA", "====", "A"] {
        assert!(
            matches!(parse_rfc5322(mk("base64", bad).as_bytes()), Err(MimeError::InvalidBase64(_))),
            "expected invalid base64 error for {bad}"
        );
    }
}

#[test]
fn decodes_latin1_charset_and_defaults_missing_charset_to_lossy_utf8() {
    let latin = b"From: a@example.com\r\nContent-Type: text/plain; charset=ISO-8859-1\r\nContent-Transfer-Encoding: 8bit\r\n\r\nCaf\xE9";
    assert_eq!(parse_rfc5322(latin).unwrap().text_body, "Café");
    let utf8 = "From: a@example.com\r\n\r\n日本".as_bytes();
    assert_eq!(parse_rfc5322(utf8).unwrap().text_body, "日本");
}
