#![forbid(unsafe_code)]
use hato_mime::{build_quoted_reply, build_rfc5322_message, parse_rfc5322};

#[test]
fn quoted_reply_prefixes_every_line_and_keeps_attribution() {
    let reply = build_quoted_reply("Alice <alice@example.com>", "Thu, 25 Dec 2026 10:00", "First line\r\n\r\nThird line\r\n");
    assert_eq!(
        reply,
        "\n\nOn Thu, 25 Dec 2026 10:00, Alice <alice@example.com> wrote:\n> First line\n>\n> Third line\n"
    );
    assert_eq!(build_quoted_reply("Bob", "today", ""), "\n\nOn today, Bob wrote:\n");
}

#[test]
fn builds_ascii_message_with_cc_reply_and_7bit_body() {
    let raw = build_rfc5322_message(
        "Alice <alice@example.com>",
        &["bob@example.com".into()],
        &["Carol <carol@example.com>".into()],
        "Hello\r\nBcc: evil@example.com",
        "Line one\nLine two",
        Some("<parent@example.com>"),
    );
    assert!(raw.starts_with("From: Alice <alice@example.com>\r\n"));
    assert!(raw.contains("To: bob@example.com\r\n"));
    assert!(raw.contains("Cc: Carol <carol@example.com>\r\n"));
    assert!(raw.contains("In-Reply-To: <parent@example.com>\r\n"));
    assert!(!raw.contains("\r\nBcc:"));
    assert!(raw.contains("Content-Transfer-Encoding: 7bit\r\n\r\nLine one\r\nLine two"));
    let mail = parse_rfc5322(raw.as_bytes()).unwrap();
    assert_eq!(mail.subject, "Hello Bcc: evil@example.com");
    assert_eq!(mail.text_body, "Line one\nLine two");
    assert_eq!(mail.headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case("Bcc")).count(), 0);
    let date = mail.date.expect("date header");
    assert!(date.ends_with(" +0000"));
    assert!(date.contains(':'));
}

#[test]
fn base64_encodes_utf8_body_and_encoded_headers_roundtrip() {
    let body = "一列目\n二列目 — long enough to wrap really ".repeat(3);
    let raw = build_rfc5322_message(
        "山田 <yamada@example.com>",
        &["sato@example.com".into()],
        &[],
        "週刊 hato ニュース",
        &body,
        Some("bare-id@example.com"),
    );
    assert!(raw.contains("Content-Transfer-Encoding: base64\r\n"));
    assert!(!raw.contains("Cc:"));
    assert!(raw.contains("In-Reply-To: <bare-id@example.com>\r\n"));
    let (_, encoded_body) = raw.split_once("\r\n\r\n").expect("header/body separator");
    assert!(encoded_body.lines().all(|line| !line.is_empty() && line.len() <= 76));
    assert!(encoded_body.lines().count() > 1);
    let mail = parse_rfc5322(raw.as_bytes()).unwrap();
    assert_eq!(mail.from, "山田 <yamada@example.com>");
    assert_eq!(mail.subject, "週刊 hato ニュース");
    assert_eq!(mail.text_body, body);
    assert!(mail.html_body.is_none());
}

#[test]
fn encodes_header_injection_and_literal_encoded_words_safely() {
    let raw = build_rfc5322_message(
        "a@example.com",
        &["b@example.com".into()],
        &[],
        "日本語の件名\r\nBcc: evil@example.com",
        "body",
        None,
    );
    assert!(!raw.contains("\r\nBcc:"));
    assert_eq!(raw.lines().filter(|line| line.starts_with("Subject:")).count(), 1);
    assert_eq!(parse_rfc5322(raw.as_bytes()).unwrap().subject, "日本語の件名 Bcc: evil@example.com");
    let plain = build_rfc5322_message("a@example.com", &["b@example.com".into()], &[], "Plain subject", "body", None);
    assert!(plain.contains("Subject: Plain subject\r\n"));
    let literal = build_rfc5322_message(
        "a@example.com",
        &["b@example.com".into()],
        &[],
        "literal =?UTF-8?B?QQ==?=",
        "body",
        None,
    );
    assert!(literal.contains("Subject: =?UTF-8?B?bGl0ZXJhbCA9P1VURi04P0I/UVE9PT89?=\r\n"));
    assert_eq!(parse_rfc5322(literal.as_bytes()).unwrap().subject, "literal =?UTF-8?B?QQ==?=");
    let injected = build_rfc5322_message(
        "Alice <alice@example.com>\r\nBcc: evil@example.com",
        &["b@example.com".into()],
        &[],
        "Hi",
        "body",
        Some("bare\r\nBcc: x@example.com"),
    );
    assert!(!injected.contains("\r\nBcc:"));
    assert_eq!(injected.lines().filter(|line| line.starts_with("Bcc:")).count(), 0);
    assert_eq!(injected.lines().filter(|line| line.starts_with("In-Reply-To:")).count(), 1);
}

#[test]
fn base64_encodes_exact_payload() {
    let raw = build_rfc5322_message("a@example.com", &["b@example.com".into()], &[], "utf8", "hato mime 📨", None);
    assert!(raw.contains("Content-Transfer-Encoding: base64\r\n\r\n"));
    assert!(raw.contains("aGF0byBtaW1lIPCfk6g=\r\n"));
    assert_eq!(parse_rfc5322(raw.as_bytes()).unwrap().text_body, "hato mime 📨");
}

#[test]
fn builder_output_reparses_cleanly() {
    let raw = build_rfc5322_message(
        "Alice <alice@example.com>",
        &["Bob <bob@example.com>".into(), "carol@example.com".into()],
        &["dave@example.com".into()],
        "こんにちは hato",
        "本文です。\nsecond line",
        Some("parent@example.com"),
    );
    let parsed = parse_rfc5322(raw.as_bytes()).expect("builder output parses");
    assert_eq!(parsed.subject, "こんにちは hato");
    assert_eq!(parsed.text_body, "本文です。\nsecond line");
    assert_eq!(parsed.to.len(), 2);
    assert_eq!(parsed.cc, vec!["dave@example.com".to_string()]);
    assert_eq!(parsed.in_reply_to.as_deref(), Some("<parent@example.com>"));
    assert!(parsed.message_id.is_some());
    assert!(parsed.date.is_some());
    assert!(!parsed.has_pgp_signature);
    assert!(parsed.attachments.is_empty());
}
