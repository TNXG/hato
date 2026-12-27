#![forbid(unsafe_code)]

use hato_domain::{AccountId, FolderId, MessageId};
use hato_proto::{ImapClient, ProtoError, SyncCursor, encode_xoauth2};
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
async fn imap_login_list_and_sync_with_uid_fetch_literal() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let message = concat!(
        "From: Alice <alice@example.com>\r\n",
        "To: Bob <bob@example.com>\r\n",
        "Subject: Hello 世界\r\n",
        "Date: Mon, 01 Jan 2024 10:30:00 +0000\r\n",
        "Message-ID: <m1@example.com>\r\n",
        "Content-Type: text/html; charset=utf-8\r\n",
        "\r\n",
        "<h1>Hi</h1><p>Hello from HTML</p>",
        "<img src=\"https://tracker.example/pixel.png\">",
    )
    .as_bytes()
    .to_vec();

    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(stream);
        send(&mut reader, b"* OK [CAPABILITY IMAP4rev1] mock ready\r\n").await;

        assert_eq!(
            read_line(&mut reader).await,
            "A0001 LOGIN \"alice@example.com\" \"app-password\"\r\n"
        );
        send(&mut reader, b"A0001 OK LOGIN completed\r\n").await;

        assert_eq!(read_line(&mut reader).await, "A0002 LIST \"\" \"*\"\r\n");
        send(
            &mut reader,
            b"* LIST (\\HasNoChildren) \"/\" \"INBOX\"\r\n* LIST () \"/\" \"Sent\"\r\nA0002 OK LIST completed\r\n",
        )
        .await;

        assert_eq!(read_line(&mut reader).await, "A0003 SELECT \"INBOX\"\r\n");
        send(
            &mut reader,
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 42] UIDs valid\r\n* OK [UIDNEXT 101] next\r\nA0003 OK [READ-WRITE] SELECT completed\r\n",
        )
        .await;

        assert_eq!(read_line(&mut reader).await, "A0004 UID SEARCH ALL\r\n");
        send(
            &mut reader,
            b"* SEARCH 100\r\nA0004 OK SEARCH completed\r\n",
        )
        .await;

        assert_eq!(
            read_line(&mut reader).await,
            "A0005 UID FETCH 100 (UID BODY.PEEK[] FLAGS)\r\n"
        );
        let header = format!(
            "* 1 FETCH (UID 100 FLAGS (\\Seen) BODY[] {{{}}}\r\n",
            message.len()
        );
        send(&mut reader, header.as_bytes()).await;
        send(&mut reader, &message).await;
        send(
            &mut reader,
            b")\r\nA0005 OK FETCH completed\r\n",
        )
        .await;

        assert_eq!(read_line(&mut reader).await, "A0006 SELECT \"INBOX\"\r\n");
        send(
            &mut reader,
            b"A0006 OK [READ-WRITE] SELECT completed\r\n",
        )
        .await;
        assert_eq!(
            read_line(&mut reader).await,
            "A0007 UID STORE 100 +FLAGS.SILENT (\\Seen \\Flagged)\r\n"
        );
        send(&mut reader, b"A0007 OK STORE completed\r\n").await;

        assert_eq!(read_line(&mut reader).await, "A0008 LOGOUT\r\n");
        send(
            &mut reader,
            b"* BYE logging out\r\nA0008 OK LOGOUT completed\r\n",
        )
        .await;
    });

    let stream = TcpStream::connect(addr).await.unwrap();
    let creds = AccountCredentials::Password("app-password".to_owned());
    let mut client = ImapClient::connect_stream(stream, "alice@example.com", &creds)
        .await
        .unwrap();

    let mailboxes = client.list_mailboxes().await.unwrap();
    assert_eq!(mailboxes, vec!["INBOX".to_owned(), "Sent".to_owned()]);

    let account_id = AccountId::new("acc-1");
    let folder_id = FolderId::new("inbox");
    let batch = client
        .sync_mailbox("INBOX", &account_id, &folder_id, &SyncCursor::initial(), 10)
        .await
        .unwrap();
    assert_eq!(batch.added.len(), 1);
    assert!(batch.removed.is_empty());
    assert_eq!(batch.next_cursor.uid_validity, 42);
    assert_eq!(batch.next_cursor.last_uid, 100);

    let detail = &batch.added[0];
    assert_eq!(detail.summary.id, MessageId::new("imap:5:acc-1:5:INBOX:42:100"));
    assert_eq!(detail.summary.subject, "Hello 世界");
    assert_eq!(detail.summary.from.name.as_deref(), Some("Alice"));
    assert_eq!(detail.summary.from.address, "alice@example.com");
    assert_eq!(detail.summary.to[0].address, "bob@example.com");
    assert!(detail.summary.is_read);
    assert!(!detail.summary.is_starred);
    assert!(detail.body_html.is_some());
    assert!(detail.blocked_remote_images >= 1);
    assert!(detail.summary.sent_at_epoch > 0);
    assert_eq!(detail.summary.display_time, "10:30");

    client
        .store_flags("INBOX", 100, true, &["\\Seen", "\\Flagged"])
        .await
        .unwrap();
    client.logout().await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn mailbox_uid_generation_reset_does_not_keep_old_high_water_mark() {
    let (stream, server_stream) = tokio::io::duplex(4096);
    let server = tokio::spawn(async move {
        let mut reader = BufReader::new(server_stream);
        reader.get_mut().write_all(b"* PREAUTH ready\r\n").await.unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        assert_eq!(line, "A0001 SELECT \"废纸篓\"\r\n");
        reader.get_mut().write_all(
            b"* 0 EXISTS\r\n* OK [UIDVALIDITY 8] valid\r\nA0001 OK selected\r\n"
        ).await.unwrap();
        line.clear();
        reader.read_line(&mut line).await.unwrap();
        assert_eq!(line, "A0002 UID SEARCH ALL\r\n");
        reader.get_mut().write_all(b"* SEARCH\r\nA0002 OK searched\r\n").await.unwrap();
    });
    let mut client = ImapClient::connect_stream(
        stream, "unused", &AccountCredentials::Password("unused".into())
    ).await.unwrap();
    let batch = client.sync_mailbox(
        "废纸篓", &AccountId::from("acc"), &FolderId::from("trash"),
        &SyncCursor::new(7, 900, 12), 50
    ).await.unwrap();
    assert!(batch.is_empty());
    assert_eq!(batch.next_cursor, SyncCursor::new(8, 0, 0));
    server.await.unwrap();
}

#[tokio::test]
async fn incremental_search_does_not_refetch_last_uid_below_requested_range() {
    let (stream, server_stream) = tokio::io::duplex(4096);
    let server = tokio::spawn(async move {
        let mut reader = BufReader::new(server_stream);
        reader.get_mut().write_all(b"* PREAUTH ready\r\n").await.unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        assert_eq!(line, "A0001 SELECT \"INBOX\"\r\n");
        reader.get_mut().write_all(
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\nA0001 OK selected\r\n"
        ).await.unwrap();
        line.clear();
        reader.read_line(&mut line).await.unwrap();
        assert_eq!(line, "A0002 UID SEARCH UID 8:*\r\n");
        reader.get_mut().write_all(b"* SEARCH 7\r\nA0002 OK searched\r\n").await.unwrap();
        line.clear();
        reader.read_line(&mut line).await.unwrap();
        assert_eq!(line, "A0003 LOGOUT\r\n");
        reader.get_mut().write_all(b"A0003 OK logout\r\n").await.unwrap();
    });
    let mut client = ImapClient::connect_stream(
        stream, "unused", &AccountCredentials::Password("unused".into())
    ).await.unwrap();
    let batch = client.sync_mailbox(
        "INBOX", &AccountId::from("acc"), &FolderId::from("inbox"),
        &SyncCursor::new(7, 7, 2), 50
    ).await.unwrap();
    assert!(batch.is_empty());
    assert_eq!(batch.next_cursor, SyncCursor::new(7, 7, 2));
    client.logout().await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn remote_ids_are_scoped_by_account_exact_mailbox_and_uid_validity() {
    let (stream, server_stream) = tokio::io::duplex(8192);
    let cases = [
        ("acc-a", "项目", 7_u64),
        ("acc-a", "废纸篓", 7),
        ("acc-b", "项目", 7),
        ("acc-a", "项目", 8),
    ];
    let server = tokio::spawn(async move {
        let mut reader = BufReader::new(server_stream);
        reader.get_mut().write_all(b"* PREAUTH ready\r\n").await.unwrap();
        let body = b"From: a@example.com\r\nTo: b@example.com\r\nSubject: shared UID\r\n\r\nBody";
        for (index, (_, mailbox, validity)) in cases.iter().enumerate() {
            let tag = index * 3 + 1;
            let mut line = String::new();
            reader.read_line(&mut line).await.unwrap();
            assert_eq!(line, format!("A{tag:04} SELECT \"{mailbox}\"\r\n"));
            reader.get_mut().write_all(format!(
                "* 1 EXISTS\r\n* OK [UIDVALIDITY {validity}] valid\r\nA{tag:04} OK selected\r\n"
            ).as_bytes()).await.unwrap();
            line.clear();
            reader.read_line(&mut line).await.unwrap();
            assert_eq!(line, format!("A{:04} UID SEARCH ALL\r\n", tag + 1));
            reader.get_mut().write_all(format!(
                "* SEARCH 1\r\nA{:04} OK searched\r\n", tag + 1
            ).as_bytes()).await.unwrap();
            line.clear();
            reader.read_line(&mut line).await.unwrap();
            assert_eq!(line, format!("A{:04} UID FETCH 1 (UID BODY.PEEK[] FLAGS)\r\n", tag + 2));
            reader.get_mut().write_all(format!(
                "* 1 FETCH (UID 1 FLAGS () BODY[] {{{}}}\r\n", body.len()
            ).as_bytes()).await.unwrap();
            reader.get_mut().write_all(body).await.unwrap();
            reader.get_mut().write_all(format!(
                ")\r\nA{:04} OK fetched\r\n", tag + 2
            ).as_bytes()).await.unwrap();
        }
    });
    let mut client = ImapClient::connect_stream(
        stream, "unused", &AccountCredentials::Password("unused".into())
    ).await.unwrap();
    let mut ids = std::collections::HashSet::new();
    for (account, mailbox, _) in cases {
        let batch = client.sync_mailbox(mailbox, &AccountId::from(account),
            &FolderId::from("same-local-id"), &SyncCursor::initial(), 50).await.unwrap();
        assert!(ids.insert(batch.added[0].summary.id.clone()), "UID identity collision");
    }
    server.await.unwrap();
}

#[tokio::test]
async fn imap_set_read_checks_uid_validity_and_changes_only_seen_in_both_directions() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(stream);
        send(&mut reader, b"* PREAUTH ready\r\n").await;
        for (select_tag, store_tag, operation) in [
            ("A0001", "A0002", "+FLAGS.SILENT"),
            ("A0003", "A0004", "-FLAGS.SILENT"),
        ] {
            assert_eq!(
                read_line(&mut reader).await,
                format!("{select_tag} SELECT \"项目\"\r\n")
            );
            send(&mut reader, format!(
                "* 1 EXISTS\r\n* OK [UIDVALIDITY 42] valid\r\n{select_tag} OK selected\r\n"
            ).as_bytes()).await;
            assert_eq!(
                read_line(&mut reader).await,
                format!("{store_tag} UID STORE 100 {operation} (\\Seen)\r\n")
            );
            send(&mut reader, format!("{store_tag} OK stored\r\n").as_bytes()).await;
        }
        assert_eq!(read_line(&mut reader).await, "A0005 LOGOUT\r\n");
        send(&mut reader, b"A0005 OK logout\r\n").await;
    });
    let stream = TcpStream::connect(addr).await.unwrap();
    let mut client = ImapClient::connect_stream(
        stream, "unused", &AccountCredentials::Password("unused".into())
    ).await.unwrap();
    client.set_read("项目", 42, 100, true).await.unwrap();
    client.set_read("项目", 42, 100, false).await.unwrap();
    client.logout().await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn imap_set_read_never_stores_when_uid_validity_changed_or_is_missing() {
    for validity in [Some(43), None] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut reader = BufReader::new(stream);
            send(&mut reader, b"* PREAUTH ready\r\n").await;
            assert_eq!(read_line(&mut reader).await, "A0001 SELECT \"INBOX\"\r\n");
            if let Some(validity) = validity {
                send(&mut reader, format!(
                    "* OK [UIDVALIDITY {validity}] valid\r\n"
                ).as_bytes()).await;
            }
            send(&mut reader, b"A0001 OK selected\r\n").await;
            // Logout must be the next command: even a reused UID must not be mutated.
            assert_eq!(read_line(&mut reader).await, "A0002 LOGOUT\r\n");
            send(&mut reader, b"A0002 OK logout\r\n").await;
        });
        let stream = TcpStream::connect(addr).await.unwrap();
        let mut client = ImapClient::connect_stream(
            stream, "unused", &AccountCredentials::Password("unused".into())
        ).await.unwrap();
        let error = client.set_read("INBOX", 42, 100, true).await.unwrap_err();
        assert!(matches!(error, ProtoError::InvalidResponse(_)), "{error:?}");
        assert!(error.to_string().contains("UIDVALIDITY"), "{error}");
        client.logout().await.unwrap();
        server.await.unwrap();
    }
}

#[tokio::test]
async fn imap_xoauth2_sends_sasl_payload_after_continuation() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let expected = encode_xoauth2("alice@gmail.com", "tok-123");
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(stream);
        send(&mut reader, b"* OK mock ready\r\n").await;
        assert_eq!(
            read_line(&mut reader).await,
            "A0001 AUTHENTICATE XOAUTH2\r\n"
        );
        send(&mut reader, b"+ \r\n").await;
        assert_eq!(read_line(&mut reader).await.trim_end(), expected);
        send(&mut reader, b"A0001 OK authenticated\r\n").await;
        assert_eq!(read_line(&mut reader).await, "A0002 LIST \"\" \"*\"\r\n");
        send(
            &mut reader,
            b"* LIST () \"/\" \"INBOX\"\r\nA0002 OK LIST completed\r\n",
        )
        .await;
        assert_eq!(read_line(&mut reader).await, "A0003 LOGOUT\r\n");
        send(&mut reader, b"A0003 OK LOGOUT completed\r\n").await;
    });

    let creds = AccountCredentials::OAuth2 {
        access_token: "tok-123".to_owned(),
        refresh_token: None,
        expires_at_epoch: None,
    };
    let stream = TcpStream::connect(addr).await.unwrap();
    let mut client = ImapClient::connect_stream(stream, "alice@gmail.com", &creds)
        .await
        .unwrap();
    assert_eq!(
        client.list_mailboxes().await.unwrap(),
        vec!["INBOX".to_owned()]
    );
    client.logout().await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn imap_xoauth2_surfaces_rejected_credentials() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(stream);
        send(&mut reader, b"* OK mock ready\r\n").await;
        assert_eq!(
            read_line(&mut reader).await,
            "A0001 AUTHENTICATE XOAUTH2\r\n"
        );
        send(&mut reader, b"+ \r\n").await;
        let _payload = read_line(&mut reader).await;
        send(&mut reader, b"+ eyJzdGF0dXMiOiI0MDAifQ==\r\n").await;
        assert_eq!(read_line(&mut reader).await, "\r\n");
        send(
            &mut reader,
            b"A0001 NO [AUTHENTICATIONFAILED] Invalid credentials\r\n",
        )
        .await;
    });

    let creds = AccountCredentials::OAuth2 {
        access_token: "expired".to_owned(),
        refresh_token: None,
        expires_at_epoch: None,
    };
    let stream = TcpStream::connect(addr).await.unwrap();
    let result = ImapClient::connect_stream(stream, "alice@gmail.com", &creds).await;
    match result {
        Err(ProtoError::Auth(message)) => assert!(message.contains("Invalid credentials")),
        Err(other) => panic!("expected IMAP auth error, got {other:?}"),
        Ok(_) => panic!("expected IMAP auth error, got success"),
    }
    server.await.unwrap();
}
