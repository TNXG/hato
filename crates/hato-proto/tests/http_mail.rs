#![forbid(unsafe_code)]

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hato_domain::{AccountId, Draft, EmailAddress, FolderId};
use hato_proto::{HttpMailClient, HttpMailProvider, SyncCursor};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const RAW: &str = "From: Alice <alice@example.com>\r\nTo: Bob <bob@example.com>\r\nSubject: HTTP sync\r\nMessage-ID: <http-1@example.com>\r\nDate: Wed, 25 Dec 2026 10:00:00 +0000\r\n\r\nHello over HTTP.\r\n";

async fn read_request(stream: &mut TcpStream) -> (String, String) {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk).await.unwrap();
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let header = String::from_utf8_lossy(&buffer[..position]).into_owned();
        let mut body = buffer[position + 4..].to_vec();
        let length = header
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.trim()
                    .eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        while body.len() < length {
            let read = stream.read(&mut chunk).await.unwrap();
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read]);
        }
        return (header, String::from_utf8_lossy(&body).into_owned());
    }
    (String::from_utf8_lossy(&buffer).into_owned(), String::new())
}

async fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();
}

#[tokio::test]
async fn gmail_sync_lists_and_fetches_raw_inbox_messages() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let raw = URL_SAFE_NO_PAD.encode(RAW.as_bytes());
    let server = tokio::spawn(async move {
        let (mut list, _) = listener.accept().await.unwrap();
        let (header, _) = read_request(&mut list).await;
        assert!(
            header.starts_with("GET /gmail/v1/users/me/messages?labelIds=INBOX&maxResults=25 HTTP/1.1"),
            "{header}"
        );
        assert!(header.contains("Authorization: Bearer access-token"), "{header}");
        respond(
            &mut list,
            "200 OK",
            r#"{"messages":[{"id":"m1","threadId":"t1"}]}"#,
        )
        .await;

        let (mut message, _) = listener.accept().await.unwrap();
        let (header, _) = read_request(&mut message).await;
        assert!(
            header.starts_with("GET /gmail/v1/users/me/messages/m1?format=raw HTTP/1.1"),
            "{header}"
        );
        let body = format!(
            r#"{{"id":"m1","threadId":"t1","labelIds":["UNREAD","STARRED"],"raw":"{raw}"}}"#
        );
        respond(&mut message, "200 OK", &body).await;
    });
    let client = HttpMailClient::with_base_url(
        HttpMailProvider::Gmail,
        format!("http://127.0.0.1:{port}/gmail/v1"),
        "access-token",
    );
    let batch = client
        .sync_inbox(
            &AccountId::from("acc"),
            &FolderId::from("inbox"),
            &SyncCursor::initial(),
            25,
        )
        .await
        .unwrap();
    assert_eq!(batch.added.len(), 1);
    let detail = &batch.added[0];
    assert_eq!(detail.summary.id.as_str(), "gmail:m1");
    assert_eq!(detail.summary.thread_id.as_str(), "gmail:t1");
    assert_eq!(detail.summary.subject, "HTTP sync");
    assert_eq!(detail.summary.from.address, "alice@example.com");
    assert!(detail.summary.is_starred);
    assert!(!detail.summary.is_read);
    assert_eq!(batch.next_cursor, SyncCursor::new(1, 0, 0));
    server.await.unwrap();
}

#[tokio::test]
async fn graph_sync_lists_inbox_and_fetches_mime_value() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut list, _) = listener.accept().await.unwrap();
        let (header, _) = read_request(&mut list).await;
        assert!(
            header.starts_with("GET /v1.0/me/mailFolders/inbox/messages?"),
            "{header}"
        );
        assert!(header.contains("Authorization: Bearer graph-token"), "{header}");
        respond(
            &mut list,
            "200 OK",
            r#"{"value":[{"id":"g1","conversationId":"c1","isRead":true,"flag":{"flagStatus":"flagged"}}]}"#,
        )
        .await;

        let (mut message, _) = listener.accept().await.unwrap();
        let (header, _) = read_request(&mut message).await;
        assert!(
            header.starts_with("GET /v1.0/me/messages/g1/$value HTTP/1.1"),
            "{header}"
        );
        respond(&mut message, "200 OK", RAW).await;
    });
    let client = HttpMailClient::with_base_url(
        HttpMailProvider::MicrosoftGraph,
        format!("http://127.0.0.1:{port}/v1.0"),
        "graph-token",
    );
    let batch = client
        .sync_inbox(
            &AccountId::from("acc"),
            &FolderId::from("inbox"),
            &SyncCursor::initial(),
            25,
        )
        .await
        .unwrap();
    assert_eq!(batch.added.len(), 1);
    let detail = &batch.added[0];
    assert_eq!(detail.summary.id.as_str(), "graph:g1");
    assert_eq!(detail.summary.thread_id.as_str(), "graph:c1");
    assert_eq!(detail.summary.subject, "HTTP sync");
    assert!(detail.summary.is_starred);
    assert!(detail.summary.is_read);
    server.await.unwrap();
}

#[tokio::test]
async fn gmail_send_posts_base64url_raw_message() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (header, body) = read_request(&mut stream).await;
        assert!(header.starts_with("POST /gmail/v1/users/me/messages/send HTTP/1.1"), "{header}");
        assert!(header.contains("Content-Type: application/json"), "{header}");
        let payload: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            payload["raw"].as_str().unwrap(),
            URL_SAFE_NO_PAD.encode(RAW.as_bytes())
        );
        respond(&mut stream, "200 OK", r#"{"id":"sent-1"}"#).await;
    });
    let client = HttpMailClient::with_base_url(
        HttpMailProvider::Gmail,
        format!("http://127.0.0.1:{port}/gmail/v1"),
        "token",
    );
    let draft = draft();
    assert_eq!(client.send_message(&draft, RAW).await.unwrap(), "sent-1");
    server.await.unwrap();
}

#[tokio::test]
async fn graph_send_posts_json_recipients_and_subject() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (header, body) = read_request(&mut stream).await;
        assert!(header.starts_with("POST /v1.0/me/sendMail HTTP/1.1"), "{header}");
        let payload: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(payload["message"]["subject"], "Graph send");
        assert_eq!(
            payload["message"]["toRecipients"][0]["emailAddress"]["address"],
            "bob@example.com"
        );
        respond(&mut stream, "202 Accepted", "").await;
    });
    let client = HttpMailClient::with_base_url(
        HttpMailProvider::MicrosoftGraph,
        format!("http://127.0.0.1:{port}/v1.0"),
        "token",
    );
    let draft = draft();
    assert!(client.send_message(&draft, RAW).await.is_ok());
    server.await.unwrap();
}

fn draft() -> Draft {
    Draft {
        id: "draft-http".to_owned(),
        account_id: AccountId::from("acc"),
        in_reply_to: None,
        to: vec![EmailAddress::new(Some("Bob"), "bob@example.com")],
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: "Graph send".to_owned(),
        body_markdown: "Sent over HTTP".to_owned(),
        quoted_original: None,
        pgp_encrypt: false,
        pgp_sign: false,
        attachments: Vec::new(),
    }
}
