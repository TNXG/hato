#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use hato_mime::build_rfc5322_message;
use hato_proto::{LocalMaildirBackend, MailBackend, ProtoError};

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

#[test]
fn send_raw_message_writes_unique_sent_files() {
    let dir = TempDir::new("send");
    let backend = LocalMaildirBackend::open(dir.path()).unwrap();
    let raw = build_rfc5322_message(
        "me@example.org",
        &["bob@example.org".to_owned()],
        &[],
        "Sent subject",
        "Sent body",
        None,
    );
    let first = backend
        .send_raw_message("me@example.org", &["bob@example.org".to_owned()], &raw)
        .unwrap();
    let second = backend
        .send_raw_message(
            "Me <me@example.org>",
            &["Bob <bob@example.org>".to_owned()],
            &raw,
        )
        .unwrap();
    assert_ne!(first, second);
    assert!(first.starts_with("sent-"));
    assert_eq!(fs::read_dir(backend.sent_dir()).unwrap().count(), 2);
    let stored = fs::read_to_string(backend.sent_dir().join(format!("{first}.eml"))).unwrap();
    assert_eq!(stored, raw);
    let stored_second =
        fs::read_to_string(backend.sent_dir().join(format!("{second}.eml"))).unwrap();
    assert_eq!(stored_second, raw);
}

#[test]
fn send_raw_message_rejects_invalid_input_without_writing() {
    let dir = TempDir::new("send-errors");
    let backend = LocalMaildirBackend::open(dir.path()).unwrap();
    let raw = build_rfc5322_message(
        "me@example.org",
        &["bob@example.org".to_owned()],
        &[],
        "Hi",
        "Body",
        None,
    );
    let bad_from = backend.send_raw_message("nope", &["bob@example.org".to_owned()], &raw);
    assert!(matches!(bad_from, Err(ProtoError::InvalidAddress(_))));
    let no_recipients = backend.send_raw_message("me@example.org", &[], &raw);
    assert!(matches!(no_recipients, Err(ProtoError::InvalidInput(_))));
    let bad_recipient = backend.send_raw_message("me@example.org", &["oops".to_owned()], &raw);
    assert!(matches!(bad_recipient, Err(ProtoError::InvalidAddress(_))));
    let empty_raw = backend.send_raw_message(
        "me@example.org",
        &["bob@example.org".to_owned()],
        "  \r\n ",
    );
    assert!(matches!(empty_raw, Err(ProtoError::InvalidInput(_))));
    let injected = backend.send_raw_message(
        "me@example.org\r\nDATA",
        &["bob@example.org".to_owned()],
        &raw,
    );
    assert!(matches!(injected, Err(ProtoError::InvalidAddress(_))));
    assert_eq!(fs::read_dir(backend.sent_dir()).unwrap().count(), 0);
}
