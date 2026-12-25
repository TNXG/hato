#![forbid(unsafe_code)]

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hato_proto::{ProtoError, SmtpClient, encode_xoauth2};
use hato_secret::AccountCredentials;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

async fn read_line(reader: &mut BufReader<TcpStream>) -> String {
    let mut line = String::new();
    let read = reader.read_line(&mut line).await.unwrap();
    assert!(read > 0, "client closed the connection unexpectedly");
    line
}

async fn send(reader: &mut BufReader<TcpStream>, bytes: &[u8]) {
    reader.get_mut().write_all(bytes).await.unwrap();
    reader.get_mut().flush().await.unwrap();
}

#[tokio::test]
async fn smtp_auth_plain_and_dot_stuffed_data() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(stream);
        send(&mut reader, b"220 mock ESMTP\r\n").await;
        assert_eq!(read_line(&mut reader).await, "EHLO localhost\r\n");
        send(&mut reader, b"250-mock\r\n250 AUTH PLAIN XOAUTH2\r\n").await;

        let auth = read_line(&mut reader).await;
        let token = auth
            .strip_prefix("AUTH PLAIN ")
            .expect("expected AUTH PLAIN command")
            .trim_end();
        assert_eq!(
            STANDARD.decode(token).unwrap(),
            b"\0alice@example.com\0app-password".to_vec()
        );
        send(&mut reader, b"235 2.7.0 Authentication successful\r\n").await;

        assert_eq!(
            read_line(&mut reader).await,
            "MAIL FROM:<alice@example.com>\r\n"
        );
        send(&mut reader, b"250 2.1.0 OK\r\n").await;
        assert_eq!(
            read_line(&mut reader).await,
            "RCPT TO:<bob@example.com>\r\n"
        );
        send(&mut reader, b"250 2.1.5 OK\r\n").await;
        assert_eq!(
            read_line(&mut reader).await,
            "RCPT TO:<carol@example.com>\r\n"
        );
        send(&mut reader, b"251 2.1.5 Forwarded\r\n").await;
        assert_eq!(read_line(&mut reader).await, "DATA\r\n");
        send(&mut reader, b"354 End data with <CR><LF>.<CR><LF>\r\n").await;

        let mut received = String::new();
        loop {
            let line = read_line(&mut reader).await;
            if line == ".\r\n" {
                break;
            }
            received.push_str(&line);
        }
        assert!(received.contains("\r\n..hidden dot\r\n"));
        assert!(received.contains("\r\n...two dots\r\n"));
        assert!(!received.contains("\r\n.hidden dot\r\n"));
        send(&mut reader, b"250 2.0.0 Queued as q-42\r\n").await;

        assert_eq!(read_line(&mut reader).await, "QUIT\r\n");
        send(&mut reader, b"221 2.0.0 Bye\r\n").await;
    });

    let stream = TcpStream::connect(addr).await.unwrap();
    let creds = AccountCredentials::Password("app-password".to_owned());
    let mut client = SmtpClient::connect_stream(stream, "alice@example.com", &creds)
        .await
        .unwrap();
    let raw = concat!(
        "From: alice@example.com\r\n",
        "To: bob@example.com\r\n",
        "Subject: Hi\r\n",
        "\r\n",
        "Line one\r\n",
        ".hidden dot\r\n",
        "..two dots",
    );
    let recipients = vec!["bob@example.com".to_owned(), "carol@example.com".to_owned()];

    assert!(matches!(
        client.send_message("alice@example.com", &[], raw).await,
        Err(ProtoError::InvalidInput(_))
    ));
    assert!(matches!(
        client.send_message("alice@example.com", &recipients, "   ").await,
        Err(ProtoError::InvalidInput(_))
    ));
    assert!(matches!(
        client.send_message("not-an-address", &recipients, raw).await,
        Err(ProtoError::InvalidAddress(_))
    ));

    let reply = client
        .send_message("alice@example.com", &recipients, raw)
        .await
        .unwrap();
    assert!(reply.contains("q-42"));
    client.quit().await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn smtp_xoauth2_handles_error_challenge_and_quit() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let expected = encode_xoauth2("alice@gmail.com", "tok-123");
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(stream);
        send(&mut reader, b"220 mock ESMTP\r\n").await;
        assert_eq!(read_line(&mut reader).await, "EHLO localhost\r\n");
        send(&mut reader, b"250 mock\r\n").await;

        let auth = read_line(&mut reader).await;
        let token = auth
            .strip_prefix("AUTH XOAUTH2 ")
            .expect("expected AUTH XOAUTH2 command")
            .trim_end();
        assert_eq!(token, expected);
        assert_eq!(
            STANDARD.decode(token).unwrap(),
            b"user=alice@gmail.com\x01auth=Bearer tok-123\x01\x01".to_vec()
        );
        send(&mut reader, b"334 eyJzdGF0dXMiOiI0MDAifQ==\r\n").await;
        assert_eq!(read_line(&mut reader).await, "\r\n");
        send(&mut reader, b"235 2.7.0 Authentication successful\r\n").await;

        assert_eq!(read_line(&mut reader).await, "QUIT\r\n");
        send(&mut reader, b"221 2.0.0 Bye\r\n").await;
    });

    let creds = AccountCredentials::OAuth2 {
        access_token: "tok-123".to_owned(),
        refresh_token: None,
        expires_at_epoch: None,
    };
    let stream = TcpStream::connect(addr).await.unwrap();
    let client = SmtpClient::connect_stream(stream, "alice@gmail.com", &creds)
        .await
        .unwrap();
    client.quit().await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn smtp_rejects_invalid_credentials() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(stream);
        send(&mut reader, b"220 mock ESMTP\r\n").await;
        assert_eq!(read_line(&mut reader).await, "EHLO localhost\r\n");
        send(&mut reader, b"250 mock\r\n").await;
        let _auth = read_line(&mut reader).await;
        send(&mut reader, b"535 5.7.8 Authentication failed\r\n").await;
    });

    let creds = AccountCredentials::Password("wrong".to_owned());
    let stream = TcpStream::connect(addr).await.unwrap();
    let result = SmtpClient::connect_stream(stream, "alice@example.com", &creds).await;
    match result {
        Err(ProtoError::Auth(message)) => assert!(message.contains("535")),
        Err(other) => panic!("expected SMTP auth error, got {other:?}"),
        Ok(_) => panic!("expected SMTP auth error, got success"),
    }
    server.await.unwrap();
}
