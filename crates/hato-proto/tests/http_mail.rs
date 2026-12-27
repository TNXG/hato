#![forbid(unsafe_code)]

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hato_domain::{AccountId, AuthMethod, Draft, EmailAddress, FolderId, FolderKind, ProviderPresetId};
use hato_proto::{HttpMailClient, HttpMailProvider, ProtoError, ProviderPreset, SyncCursor};
use serde_json::{Value, json};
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
        .sync_folder(
            &AccountId::from("acc"),
            &FolderId::from("inbox"),
            FolderKind::Inbox,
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
        .sync_folder(
            &AccountId::from("acc"),
            &FolderId::from("inbox"),
            FolderKind::Inbox,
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
async fn gmail_sync_fetches_non_inbox_system_labels_and_archived_mail() {
    let cases = [
        (FolderKind::Junk, "labelIds=SPAM&maxResults=1&includeSpamTrash=true"),
        (FolderKind::Trash, "labelIds=TRASH&maxResults=1&includeSpamTrash=true"),
        (FolderKind::Sent, "labelIds=SENT&maxResults=1"),
        (FolderKind::Drafts, "labelIds=DRAFT&maxResults=1"),
        (FolderKind::Archive, "q=-in%3Ainbox+-in%3Asent+-in%3Adrafts&maxResults=1"),
    ];
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}/gmail/v1", listener.local_addr().unwrap());
    let raw = URL_SAFE_NO_PAD.encode(RAW.as_bytes());
    let server = tokio::spawn(async move {
        for (_, query) in cases {
            let (mut list, _) = listener.accept().await.unwrap();
            let (header, _) = read_request(&mut list).await;
            assert_eq!(header.lines().next(), Some(format!(
                "GET /gmail/v1/users/me/messages?{query} HTTP/1.1"
            ).as_str()));
            respond(&mut list, "200 OK", r#"{"messages":[{"id":"m1"}]}"#).await;

            let (mut message, _) = listener.accept().await.unwrap();
            let (header, _) = read_request(&mut message).await;
            assert!(header.starts_with("GET /gmail/v1/users/me/messages/m1?format=raw "));
            respond(&mut message, "200 OK", &format!(r#"{{"raw":"{raw}"}}"#)).await;
        }
    });
    let client = HttpMailClient::with_base_url(HttpMailProvider::Gmail, base_url, "token");
    let account = AccountId::from("acc");
    let mut local_ids = std::collections::HashSet::new();
    for (kind, _) in cases {
        let folder = FolderId::from(kind.as_str());
        let batch = client.sync_folder(&account, &folder, kind, 1).await.unwrap();
        let [detail] = batch.added.as_slice() else { panic!("expected one {kind} message") };
        assert_eq!(detail.summary.folder_id, folder);
        assert_eq!(detail.summary.subject, "HTTP sync");
        assert_ne!(detail.summary.id.as_str(), "gmail:m1");
        assert!(local_ids.insert(detail.summary.id.clone()), "folder sync must not overwrite another Gmail label");
    }
    server.await.unwrap();
}

#[tokio::test]
async fn graph_sync_uses_locale_independent_system_folder_names() {
    let cases = [
        (FolderKind::Junk, "junkemail"),
        (FolderKind::Trash, "deleteditems"),
        (FolderKind::Sent, "sentitems"),
        (FolderKind::Drafts, "drafts"),
        (FolderKind::Archive, "archive"),
    ];
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}/v1.0", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for (_, mailbox) in cases {
            let (mut list, _) = listener.accept().await.unwrap();
            let (header, _) = read_request(&mut list).await;
            assert!(header.starts_with(&format!("GET /v1.0/me/mailFolders/{mailbox}/messages?")), "{header}");
            respond(&mut list, "200 OK", r#"{"value":[{"id":"g1","isRead":false}]}"#).await;

            let (mut message, _) = listener.accept().await.unwrap();
            let (header, _) = read_request(&mut message).await;
            assert!(header.starts_with("GET /v1.0/me/messages/g1/$value "));
            respond(&mut message, "200 OK", RAW).await;
        }
    });
    let client = HttpMailClient::with_base_url(HttpMailProvider::MicrosoftGraph, base_url, "token");
    let account = AccountId::from("acc");
    for (kind, _) in cases {
        let folder = FolderId::new(format!("account/本地/{kind}"));
        let batch = client.sync_folder(&account, &folder, kind, 1).await.unwrap();
        let [detail] = batch.added.as_slice() else { panic!("expected one {kind} message") };
        assert_eq!(detail.summary.folder_id, folder);
        assert_eq!(detail.summary.subject, "HTTP sync");
        assert!(detail.summary.is_unread());
    }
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

#[test]
fn read_write_scope_requires_provider_mail_mutation_permission() {
    let cases = [
        (HttpMailProvider::Gmail, ProviderPresetId::Gmail, "https://mail.google.com/", true),
        (HttpMailProvider::Gmail, ProviderPresetId::Gmail, "https://www.googleapis.com/auth/gmail.modify", true),
        (HttpMailProvider::Gmail, ProviderPresetId::Gmail, "https://www.googleapis.com/auth/gmail.readonly", false),
        (HttpMailProvider::Gmail, ProviderPresetId::Gmail, "https://www.googleapis.com/auth/gmail.send", false),
        (HttpMailProvider::MicrosoftGraph, ProviderPresetId::Outlook, "https://graph.microsoft.com/Mail.ReadWrite", true),
        (HttpMailProvider::MicrosoftGraph, ProviderPresetId::Outlook, "Mail.ReadWrite", true),
        (HttpMailProvider::MicrosoftGraph, ProviderPresetId::Outlook, "https://graph.microsoft.com/Mail.Read", false),
        (HttpMailProvider::MicrosoftGraph, ProviderPresetId::Outlook, "Mail.Read", false),
        (HttpMailProvider::MicrosoftGraph, ProviderPresetId::Outlook, "Mail.ReadWrite.Shared", false),
        (HttpMailProvider::Gmail, ProviderPresetId::Gmail, "Mail.ReadWrite", false),
        (HttpMailProvider::MicrosoftGraph, ProviderPresetId::Outlook, "https://mail.google.com/", false),
        (HttpMailProvider::Gmail, ProviderPresetId::Gmail, "", false),
    ];
    for (provider, preset_id, scope, expected) in cases {
        let preset = ProviderPreset::for_id(preset_id);
        let mut oauth = preset.oauth2_config("client", None).unwrap();
        oauth.scopes = vec![scope.to_owned()];
        let mut server = preset.server_config("alice@example.com", AuthMethod::OAuth2(oauth));
        assert_eq!(provider.has_read_write_scope(&server), expected, "{scope}");
        if let AuthMethod::OAuth2(oauth) = &mut server.auth {
            oauth.scopes.clear();
        }
        assert!(!provider.has_read_write_scope(&server));
        server.auth = AuthMethod::Password;
        assert!(!provider.has_read_write_scope(&server));
    }
}

#[tokio::test]
async fn gmail_set_read_adds_or_removes_unread_without_replacing_other_labels() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}/gmail/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for expected in [
            json!({"removeLabelIds": ["UNREAD"]}),
            json!({"addLabelIds": ["UNREAD"]}),
        ] {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (header, body) = read_request(&mut stream).await;
            assert_eq!(
                header.lines().next(),
                Some("POST /gmail/v1/users/me/messages/m%2F1%3Fx%23f/modify HTTP/1.1")
            );
            assert!(header.contains("Authorization: Bearer write-token"), "{header}");
            assert!(header.contains("Content-Type: application/json"), "{header}");
            assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), expected);
            respond(&mut stream, "200 OK", r#"{"id":"m/1?x#f"}"#).await;
        }
    });
    let client = HttpMailClient::with_base_url(HttpMailProvider::Gmail, base_url, "write-token");
    client.set_read("m/1?x#f", true).await.unwrap();
    client.set_read("m/1?x#f", false).await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn graph_set_read_patches_both_states_without_replacing_other_fields() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}/v1.0", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for expected in [json!({"isRead": true}), json!({"isRead": false})] {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (header, body) = read_request(&mut stream).await;
            assert_eq!(
                header.lines().next(),
                Some("PATCH /v1.0/me/messages/g%2F1%3Fx%23f HTTP/1.1")
            );
            assert!(header.contains("Authorization: Bearer graph-write-token"), "{header}");
            assert!(header.contains("Content-Type: application/json"), "{header}");
            assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), expected);
            respond(&mut stream, "204 No Content", "").await;
        }
    });
    let client = HttpMailClient::with_base_url(
        HttpMailProvider::MicrosoftGraph, base_url, "graph-write-token"
    );
    client.set_read("g/1?x#f", true).await.unwrap();
    client.set_read("g/1?x#f", false).await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn set_read_surfaces_provider_permission_and_missing_message_errors() {
    for provider in [HttpMailProvider::Gmail, HttpMailProvider::MicrosoftGraph] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for status in ["403 Forbidden", "404 Not Found"] {
                let (mut stream, _) = listener.accept().await.unwrap();
                read_request(&mut stream).await;
                respond(&mut stream, status, r#"{"error":"write denied"}"#).await;
            }
        });
        let client = HttpMailClient::with_base_url(provider, base_url, "token");
        for (is_read, status) in [(true, "403"), (false, "404")] {
            let error = client.set_read("remote-id", is_read).await.unwrap_err();
            match error {
                ProtoError::InvalidResponse(message) => {
                    assert!(message.contains(provider.label()), "{message}");
                    assert!(message.contains(status), "{message}");
                    assert!(message.contains("write denied"), "{message}");
                }
                other => panic!("expected provider HTTP error, got {other:?}"),
            }
        }
        server.await.unwrap();
    }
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
