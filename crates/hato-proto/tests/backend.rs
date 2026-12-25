#![forbid(unsafe_code)]

use hato_domain::MessageId;
use hato_proto::{DeltaBatch, LocalMaildirBackend, MailBackend, ProtoError, SyncCursor};

#[test]
fn trait_is_object_safe_and_cursor_defaults_to_initial() {
    fn takes_backend(_backend: &dyn MailBackend) {}

    let backend = LocalMaildirBackend::new("unused-path");
    takes_backend(&backend);
    assert!(SyncCursor::default().is_initial());
    assert_eq!(
        SyncCursor::new(7, 3, 9),
        SyncCursor {
            uid_validity: 7,
            last_uid: 3,
            highest_modseq: 9,
        }
    );
}

#[test]
fn cursor_initial_and_equality() {
    let initial = SyncCursor::initial();
    assert!(initial.is_initial());
    assert_eq!(initial, SyncCursor::default());
    let cursor = SyncCursor::new(42, 10, 99);
    assert!(!cursor.is_initial());
    assert_eq!(cursor.uid_validity, 42);
    assert_eq!(cursor.last_uid, 10);
    assert_eq!(cursor.highest_modseq, 99);
}

#[test]
fn delta_batch_emptiness_and_constructor() {
    let empty = DeltaBatch::new(Vec::new(), Vec::new(), SyncCursor::initial());
    assert!(empty.is_empty());
    let non_empty = DeltaBatch::new(
        Vec::new(),
        vec![MessageId::from("m-1")],
        SyncCursor::initial(),
    );
    assert!(!non_empty.is_empty());
}

#[test]
fn proto_errors_render_context() {
    let io = ProtoError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"));
    assert!(io.to_string().contains("missing"));
    let mime = ProtoError::Mime(hato_mime::MimeError::EmptyMessage);
    assert!(mime.to_string().contains("message is empty"));
    let addr = ProtoError::InvalidAddress("bad".to_owned());
    assert_eq!(addr.to_string(), "invalid email address: bad");
    let input = ProtoError::InvalidInput("nope".to_owned());
    assert!(input.to_string().contains("nope"));
    let response = ProtoError::InvalidResponse("garbage".to_owned());
    assert!(response.to_string().contains("garbage"));
}
