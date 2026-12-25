#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use hato_domain::MessageId;
use hato_mime::build_rfc5322_message;
use hato_proto::{LocalMaildirBackend, MailBackend, ProtoError, SyncCursor};

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "hato-proto-{label}-{}-{nanos}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_eml(dir: &Path, name: &str, contents: &str) {
    fs::write(dir.join(name), contents).unwrap();
}

fn html_eml() -> String {
    concat!(
        "From: Aoi Kaze <aoi@example.org>\r\n",
        "To: Me <me@example.org>\r\n",
        "Cc: bob@example.org\r\n",
        "Subject: HTML digest\r\n",
        "Date: Thu, 25 Dec 2026 10:24:00 +0000\r\n",
        "Message-ID: <msg-html@example.org>\r\n",
        "MIME-Version: 1.0\r\n",
        "Content-Type: multipart/alternative; boundary=\"alt\"\r\n",
        "\r\n",
        "--alt\r\n",
        "Content-Type: text/plain; charset=utf-8\r\n",
        "\r\n",
        "Plain version\r\n",
        "--alt\r\n",
        "Content-Type: text/html; charset=utf-8\r\n",
        "\r\n",
        "<html><body><p>Hello reader</p>",
        "<img src=\"https://track.example/pixel.gif\" width=\"1\" height=\"1\" alt=\"\">",
        "<blockquote><p>Earlier note</p></blockquote></body></html>\r\n",
        "--alt--\r\n",
    )
    .to_owned()
}

fn attachment_eml() -> String {
    concat!(
        "From: Bob <bob@example.org>\r\n",
        "To: me@example.org\r\n",
        "Subject: Attached\r\n",
        "Date: Thu, 25 Dec 2026 12:00:00 +0000\r\n",
        "Message-ID: <msg-attach@example.org>\r\n",
        "MIME-Version: 1.0\r\n",
        "Content-Type: multipart/mixed; boundary=\"mix\"\r\n",
        "\r\n",
        "--mix\r\n",
        "Content-Type: text/plain; charset=utf-8\r\n",
        "\r\n",
        "See attached.\r\n",
        "--mix\r\n",
        "Content-Type: text/plain; name=\"hello.txt\"\r\n",
        "Content-Disposition: attachment; filename=\"hello.txt\"\r\n",
        "Content-Transfer-Encoding: base64\r\n",
        "\r\n",
        "SGVsbG8=\r\n",
        "--mix--\r\n",
    )
    .to_owned()
}

#[test]
fn open_creates_directories_and_empty_sync_returns_cursor() {
    let dir = TempDir::new("open");
    let backend = LocalMaildirBackend::open(dir.path().join("mail")).unwrap();
    assert!(backend.root().is_dir());
    assert!(backend.sent_dir().is_dir());
    assert_eq!(backend.account_id().as_str(), "local");
    assert_eq!(backend.folder_id().as_str(), "inbox");
    let batch = backend.sync_delta(&SyncCursor::initial()).unwrap();
    assert!(batch.added.is_empty());
    assert!(batch.removed.is_empty());
    assert_eq!(
        batch.next_cursor,
        SyncCursor {
            uid_validity: 1,
            last_uid: 0,
            highest_modseq: 0,
        }
    );
    let reply = backend.sync_delta(&batch.next_cursor).unwrap();
    assert!(reply.is_empty());
}

#[test]
fn imports_plain_html_and_attachment_messages() {
    let dir = TempDir::new("import");
    let dir = dir.path();
    let plain = build_rfc5322_message(
        "Aoi Kaze <aoi@example.org>",
        &["me@example.org".to_owned()],
        &[],
        "Plain hello",
        "First line\nSecond line",
        None,
    );
    write_eml(dir, "a-plain.eml", &plain);
    write_eml(dir, "b-html.eml", &html_eml());
    write_eml(dir, "c-attach.eml", &attachment_eml());
    write_eml(dir, "ignore.txt", "not an email");

    let backend = LocalMaildirBackend::new(dir).with_account("acc-1");
    let batch = backend.sync_delta(&SyncCursor::initial()).unwrap();
    assert_eq!(batch.added.len(), 3);
    assert!(batch.removed.is_empty());
    assert_eq!(batch.next_cursor.uid_validity, 1);
    assert_eq!(batch.next_cursor.last_uid, 3);
    assert_eq!(batch.next_cursor.highest_modseq, 3);

    let plain_detail = &batch.added[0];
    assert_eq!(plain_detail.summary.id.as_str(), "acc-1:a-plain");
    assert_eq!(plain_detail.summary.account_id.as_str(), "acc-1");
    assert_eq!(plain_detail.summary.folder_id.as_str(), "inbox");
    assert_eq!(plain_detail.summary.from.name.as_deref(), Some("Aoi Kaze"));
    assert_eq!(plain_detail.summary.from.address, "aoi@example.org");
    assert_eq!(plain_detail.summary.to.len(), 1);
    assert_eq!(plain_detail.summary.subject, "Plain hello");
    assert!(plain_detail.body_text.contains("First line"));
    assert!(plain_detail.body_text.contains("Second line"));
    assert!(plain_detail.body_html.is_none());
    assert!(!plain_detail.summary.has_attachments);
    assert_eq!(plain_detail.blocked_remote_images, 0);
    assert_eq!(plain_detail.quoted_history_count, 0);
    assert!(plain_detail.summary.validate().is_ok());
    assert!(plain_detail.validate().is_ok());
    assert!(plain_detail.summary.snippet.starts_with("First line Second line"));

    let html_detail = &batch.added[1];
    assert_eq!(html_detail.summary.subject, "HTML digest");
    assert_eq!(html_detail.summary.from.name.as_deref(), Some("Aoi Kaze"));
    assert_eq!(html_detail.summary.cc[0].address, "bob@example.org");
    assert!(html_detail.body_html.is_some());
    assert!(html_detail.body_text.contains("Plain version"));
    assert_eq!(html_detail.blocked_remote_images, 1);
    assert_eq!(html_detail.quoted_history_count, 1);
    assert_eq!(html_detail.quoted_preview.as_deref(), Some("Earlier note"));
    assert_eq!(html_detail.summary.display_time, "10:24");
    assert!(html_detail.summary.sent_at_epoch > 0);
    assert_eq!(html_detail.header("Subject"), Some("HTML digest"));
    assert_eq!(html_detail.header("message-id"), Some("<msg-html@example.org>"));
    assert_eq!(html_detail.summary.thread_id.as_str(), "msg-html@example.org");
    assert!(html_detail.summary.validate().is_ok());
    assert!(html_detail.validate().is_ok());

    let attach_detail = &batch.added[2];
    assert!(attach_detail.summary.has_attachments);
    assert_eq!(attach_detail.attachments.len(), 1);
    let attachment = &attach_detail.attachments[0];
    assert_eq!(attachment.filename, "hello.txt");
    assert_eq!(attachment.mime_type, "text/plain");
    assert_eq!(attachment.size_bytes, 5);
    assert!(attachment.id.contains("att-1"));
    assert!(attach_detail.body_text.contains("See attached."));
    assert!(attach_detail.summary.validate().is_ok());
    assert!(attach_detail.validate().is_ok());
}

#[test]
fn incremental_sync_tracks_additions_and_removals() {
    let dir = TempDir::new("delta");
    let root = dir.path();
    let backend = LocalMaildirBackend::new(root).with_folder("inbox-7");
    let first = backend.sync_delta(&SyncCursor::initial()).unwrap();
    assert!(first.is_empty());
    let cursor = first.next_cursor;

    let message = build_rfc5322_message(
        "a@example.org",
        &["b@example.org".to_owned()],
        &[],
        "One",
        "Body",
        None,
    );
    write_eml(root, "a.eml", &message);
    let second = backend.sync_delta(&cursor).unwrap();
    assert_eq!(second.added.len(), 1);
    assert_eq!(second.added[0].summary.id.as_str(), "local:a");
    assert_eq!(second.added[0].summary.folder_id.as_str(), "inbox-7");
    assert_eq!(second.next_cursor.last_uid, 1);
    let cursor = second.next_cursor;

    let third = backend.sync_delta(&cursor).unwrap();
    assert!(third.added.is_empty());
    assert!(third.removed.is_empty());
    assert_eq!(third.next_cursor, cursor);

    write_eml(root, "b.eml", &message);
    let fourth = backend.sync_delta(&cursor).unwrap();
    assert_eq!(fourth.added.len(), 1);
    assert_eq!(fourth.added[0].summary.id.as_str(), "local:b");
    assert_eq!(fourth.next_cursor.last_uid, 2);
    let cursor = fourth.next_cursor;

    fs::remove_file(root.join("a.eml")).unwrap();
    let fifth = backend.sync_delta(&cursor).unwrap();
    assert_eq!(fifth.removed, vec![MessageId::from("local:a")]);
    assert_eq!(fifth.added.len(), 1);
    assert_eq!(fifth.added[0].summary.id.as_str(), "local:b");
    assert_eq!(fifth.next_cursor.last_uid, 1);
    let cursor = fifth.next_cursor;

    fs::remove_file(root.join("b.eml")).unwrap();
    let sixth = backend.sync_delta(&cursor).unwrap();
    assert!(sixth.added.is_empty());
    assert_eq!(sixth.removed, vec![MessageId::from("local:b")]);
    assert_eq!(sixth.next_cursor.last_uid, 0);
}

#[test]
fn malformed_or_missing_messages_report_errors() {
    let dir = TempDir::new("errors");
    let root = dir.path();
    write_eml(root, "empty.eml", "");
    let backend = LocalMaildirBackend::new(root);
    let batch = backend.sync_delta(&SyncCursor::initial());
    assert!(matches!(batch, Err(ProtoError::Mime(_))));

    fs::remove_file(root.join("empty.eml")).unwrap();
    write_eml(root, "bad.eml", "not a header line\r\n\r\nbody");
    let batch = backend.sync_delta(&SyncCursor::initial());
    assert!(matches!(batch, Err(ProtoError::Mime(_))));

    let missing = backend.load_message(&root.join("missing.eml"));
    assert!(matches!(missing, Err(ProtoError::Io(_))));
}

#[test]
fn load_message_reads_a_single_file() {
    let dir = TempDir::new("load");
    let path = dir.path().join("single.eml");
    fs::write(&path, html_eml()).unwrap();
    let backend = LocalMaildirBackend::new(dir.path()).with_account("acct");
    let detail = backend.load_message(&path).unwrap();
    assert_eq!(detail.summary.id.as_str(), "acct:single");
    assert_eq!(detail.summary.subject, "HTML digest");
    assert_eq!(detail.summary.from.address, "aoi@example.org");
    assert_eq!(detail.blocked_remote_images, 1);
    assert!(detail.validate().is_ok());
}
