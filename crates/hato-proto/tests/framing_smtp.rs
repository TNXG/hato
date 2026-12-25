#![forbid(unsafe_code)]

use hato_proto::{
    ProtoError, dot_stuff, normalize_crlf, parse_smtp_line, parse_smtp_reply,
    parse_smtp_response, smtp_data, smtp_data_payload, smtp_ehlo, smtp_mail_from, smtp_quit,
    smtp_rcpt_to, smtp_rset,
};

fn lines(raw: &[&str]) -> Vec<String> {
    raw.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn smtp_command_builders_validate_addresses() {
    assert_eq!(smtp_ehlo("client.example"), "EHLO client.example\r\n");
    assert_eq!(smtp_ehlo("bad host\r\nX"), "EHLO badhostX\r\n");
    assert_eq!(smtp_ehlo("   "), "EHLO localhost\r\n");
    assert_eq!(
        smtp_mail_from("me@example.org").unwrap(),
        "MAIL FROM:<me@example.org>\r\n"
    );
    assert_eq!(
        smtp_rcpt_to(" bob@example.org ").unwrap(),
        "RCPT TO:<bob@example.org>\r\n"
    );
    assert_eq!(smtp_data(), "DATA\r\n");
    assert_eq!(smtp_quit(), "QUIT\r\n");
    assert_eq!(smtp_rset(), "RSET\r\n");
    for bad in ["", "nope", "a@b\r\nRCPT TO:<evil@x>", "a<b@c", "a@b>", "a b@c"] {
        assert!(
            matches!(smtp_mail_from(bad), Err(ProtoError::InvalidAddress(_))),
            "{bad}"
        );
        assert!(smtp_rcpt_to(bad).is_err(), "{bad}");
    }
}

#[test]
fn smtp_dot_stuffing_and_data_payload() {
    assert_eq!(normalize_crlf("a\nb\rc\r\nd"), "a\r\nb\r\nc\r\nd");
    assert_eq!(dot_stuff("hello\n.world\n..two"), "hello\r\n..world\r\n...two");
    assert_eq!(dot_stuff("trailing."), "trailing.");
    assert_eq!(smtp_data_payload("."), "..\r\n.\r\n");
    assert_eq!(smtp_data_payload("hello"), "hello\r\n.\r\n");
    assert_eq!(smtp_data_payload("hello\r\n"), "hello\r\n.\r\n");
    assert_eq!(smtp_data_payload(""), ".\r\n");
    let payload = smtp_data_payload("line1\r\n.hidden\r\nline3");
    assert!(payload.ends_with("\r\n.\r\n"));
    assert!(payload.contains("\r\n..hidden\r\n"));
}

#[test]
fn parses_smtp_single_and_multiline_replies() {
    assert_eq!(
        parse_smtp_line("250 OK\r\n").unwrap(),
        (250, false, "OK".to_owned())
    );
    assert_eq!(
        parse_smtp_line("250-ESCALATION").unwrap(),
        (250, true, "ESCALATION".to_owned())
    );
    assert_eq!(parse_smtp_line("250").unwrap(), (250, false, String::new()));
    for bad in ["", "25", "abc OK", "999 nope", "250+weird"] {
        assert!(parse_smtp_line(bad).is_err(), "{bad}");
    }
    let reply = parse_smtp_reply(&lines(&[
        "250-mail.example",
        "250-PIPELINING",
        "250 8BITMIME",
    ]))
    .unwrap();
    assert_eq!(reply.code, 250);
    assert_eq!(reply.lines, vec!["mail.example", "PIPELINING", "8BITMIME"]);
    assert!(reply.is_positive());
    assert!(!reply.is_error());
    assert!(!reply.is_intermediate());
    assert_eq!(reply.message(), "mail.example\nPIPELINING\n8BITMIME");

    let data = parse_smtp_response("354 Start mail input; end with <CRLF>.<CRLF>\r\n").unwrap();
    assert!(data.is_intermediate());
    assert!(!data.is_positive());
    assert!(!data.is_error());
    let failure = parse_smtp_response("550 5.1.1 No such user\n").unwrap();
    assert!(failure.is_error());
    assert_eq!(failure.code, 550);

    assert!(parse_smtp_reply(&[]).is_err());
    assert!(parse_smtp_reply(&lines(&["250 one", "250 two"])).is_err());
    assert!(parse_smtp_reply(&lines(&["250 one", "550 two"])).is_err());
    assert!(parse_smtp_reply(&lines(&["250-more"])).is_err());
    assert!(parse_smtp_reply(&lines(&["250-one", "250 two", "250 three"])).is_err());
}
