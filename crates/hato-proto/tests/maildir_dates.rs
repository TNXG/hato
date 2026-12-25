#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use hato_proto::{LocalMaildirBackend, MailBackend, SyncCursor};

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

fn message_with_date(date_line: Option<&str>) -> String {
    let mut raw = String::from(
        "From: Aoi <aoi@example.org>\r\nTo: me@example.org\r\nSubject: Date test\r\n",
    );
    if let Some(line) = date_line {
        raw.push_str("Date: ");
        raw.push_str(line);
        raw.push_str("\r\n");
    }
    raw.push_str("Message-ID: <date-test@example.org>\r\n\r\nBody line\r\n");
    raw
}

fn write_eml(dir: &Path, name: &str, contents: &str) {
    fs::write(dir.join(name), contents).unwrap();
}

#[test]
fn parses_rfc2822_dates_and_formats_utc_display_time() {
    let dir = TempDir::new("dates");
    let root = dir.path();
    write_eml(root, "a-utc.eml", &message_with_date(Some("Fri, 25 Dec 2026 10:24:00 +0000")));
    write_eml(root, "b-plus2.eml", &message_with_date(Some("25 Dec 2026 10:24:00 +0200")));
    write_eml(root, "c-gmt.eml", &message_with_date(Some("25 Dec 26 10:24 GMT")));
    write_eml(root, "d-minus.eml", &message_with_date(Some("25 Dec 2026 10:24:00 -0530")));

    let backend = LocalMaildirBackend::new(root);
    let batch = backend.sync_delta(&SyncCursor::initial()).unwrap();
    assert_eq!(batch.added.len(), 4);

    let epochs: Vec<i64> = batch.added.iter().map(|detail| detail.summary.sent_at_epoch).collect();
    assert_eq!(
        epochs,
        vec![1_798_194_240, 1_798_187_040, 1_798_194_240, 1_798_214_040]
    );
    let display_times: Vec<&str> = batch
        .added
        .iter()
        .map(|detail| detail.summary.display_time.as_str())
        .collect();
    assert_eq!(display_times, vec!["10:24", "08:24", "10:24", "15:54"]);
}

#[test]
fn invalid_or_missing_date_falls_back_to_raw_header() {
    let dir = TempDir::new("bad-dates");
    let root = dir.path();
    write_eml(root, "a-invalid.eml", &message_with_date(Some("not a date")));
    write_eml(root, "b-missing.eml", &message_with_date(None));
    write_eml(root, "c-bad-month.eml", &message_with_date(Some("30 Feb 2026 10:24:00 +0000")));

    let backend = LocalMaildirBackend::new(root);
    let batch = backend.sync_delta(&SyncCursor::initial()).unwrap();
    assert_eq!(batch.added.len(), 3);
    assert_eq!(batch.added[0].summary.sent_at_epoch, 0);
    assert_eq!(batch.added[0].summary.display_time, "not a date");
    assert_eq!(batch.added[1].summary.sent_at_epoch, 0);
    assert_eq!(batch.added[1].summary.display_time, "");
    assert_eq!(batch.added[2].summary.sent_at_epoch, 0);
    assert_eq!(batch.added[2].summary.display_time, "30 Feb 2026 10:24:00 +0000");
}

#[test]
fn invalid_addresses_are_filtered_and_from_falls_back() {
    let dir = TempDir::new("addresses");
    let root = dir.path();
    let eml = concat!(
        "From: not a valid address\r\n",
        "To: bad, good@example.org\r\n",
        "Cc: also bad\r\n",
        "Subject: Address test\r\n",
        "Message-ID: <addr-test@example.org>\r\n",
        "\r\n",
        "Hello\r\n",
    );
    write_eml(root, "addr.eml", eml);
    let backend = LocalMaildirBackend::new(root);
    let detail = &backend.sync_delta(&SyncCursor::initial()).unwrap().added[0];
    assert_eq!(detail.summary.from.address, "unknown@localhost");
    assert_eq!(detail.summary.from.name, None);
    assert_eq!(detail.summary.to.len(), 1);
    assert_eq!(detail.summary.to[0].address, "good@example.org");
    assert!(detail.summary.cc.is_empty());
    assert!(detail.summary.validate().is_ok());
    assert!(detail.validate().is_ok());
}

#[test]
fn plain_text_quoted_lines_are_counted_with_preview() {
    let dir = TempDir::new("quotes");
    let root = dir.path();
    let eml = concat!(
        "From: Aoi <aoi@example.org>\r\n",
        "To: me@example.org\r\n",
        "Subject: Re: Quoted\r\n",
        "\r\n",
        "Intro\r\n",
        "> First quoted\r\n",
        "> \r\n",
        "> Second quoted\r\n",
        "Outro\r\n",
    );
    write_eml(root, "quoted.eml", eml);
    let backend = LocalMaildirBackend::new(root);
    let detail = &backend.sync_delta(&SyncCursor::initial()).unwrap().added[0];
    assert_eq!(detail.quoted_history_count, 2);
    assert_eq!(detail.quoted_preview.as_deref(), Some("First quoted Second quoted"));
    assert!(detail.validate().is_ok());
}
