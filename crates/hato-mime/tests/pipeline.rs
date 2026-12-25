#![forbid(unsafe_code)]
use hato_mime::{MimeError, ReaderBlock, build_quoted_reply, parse_rfc5322, sanitize_html_to_blocks};

#[test]
fn error_messages_are_descriptive() {
    assert_eq!(MimeError::EmptyMessage.to_string(), "message is empty");
    assert_eq!(MimeError::MalformedHeader("bad line".into()).to_string(), "malformed header: bad line");
    assert_eq!(MimeError::MalformedMultipart("no boundary".into()).to_string(), "malformed multipart body: no boundary");
    assert_eq!(MimeError::InvalidBase64("junk".into()).to_string(), "invalid base64 payload: junk");
}

#[test]
fn parse_sanitize_and_reply_pipeline() {
    let raw = concat!(
        "From: Alice <alice@example.com>\r\nTo: Bob <bob@example.com>\r\n",
        "Subject: =?UTF-8?Q?Update_=E2=9C=93?=\r\n",
        "Content-Type: multipart/alternative; boundary=\"bnd\"\r\n\r\n",
        "--bnd\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nPlain fallback\r\n",
        "--bnd\r\nContent-Type: text/html; charset=utf-8\r\n\r\n",
        "<h1>Update</h1><p>See <b>details</b>.</p>",
        "<img src=\"https://track.example/open.gif\" width=\"1\" height=\"1\">",
        "<script>steal()</script>\r\n--bnd--\r\n"
    );
    let email = parse_rfc5322(raw.as_bytes()).expect("valid email");
    assert_eq!(email.from, "Alice <alice@example.com>");
    assert_eq!(email.subject, "Update ✓");
    assert_eq!(email.text_body, "Plain fallback");
    let sanitized = sanitize_html_to_blocks(email.html_body.as_deref().expect("html alternative"));
    assert_eq!(sanitized.blocked_remote_images, 1);
    assert_eq!(sanitized.blocks.first(), Some(&ReaderBlock::Heading { level: 1, text: "Update".into() }));
    assert!(sanitized.blocks.iter().any(|b| matches!(b, ReaderBlock::Paragraph(text) if text == "See details.")));
    assert!(sanitized
        .blocks
        .iter()
        .any(|b| matches!(b, ReaderBlock::RemoteImagePlaceholder { src, .. } if src == "https://track.example/open.gif")));
    assert!(!sanitized.plain_snippet.contains("steal"));
    let reply = build_quoted_reply("Alice", "2026-12-25 10:00", &email.text_body);
    assert!(reply.contains("> Plain fallback"));
    assert!(reply.contains("Alice wrote:"));
}
