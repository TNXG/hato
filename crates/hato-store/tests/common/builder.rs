#![forbid(unsafe_code)]
#![allow(dead_code)]

use hato_domain::{
    AttachmentMeta, EmailAddress, MessageDetail, MessageId, MessageSummary, PgpStatus, TagId,
    ThreadId,
};

/// Fluent builder for store test messages.
pub(crate) struct MessageBuilder {
    id: String,
    thread_id: String,
    account_id: String,
    folder_id: String,
    from: EmailAddress,
    to: Vec<EmailAddress>,
    cc: Vec<EmailAddress>,
    subject: String,
    snippet: String,
    sent_at_epoch: i64,
    display_time: String,
    size_bytes: u64,
    is_read: bool,
    is_starred: bool,
    thread_count: u32,
    tags: Vec<TagId>,
    pgp: PgpStatus,
    body_text: String,
    body_html: Option<String>,
    headers: Vec<(String, String)>,
    attachments: Vec<AttachmentMeta>,
    blocked_remote_images: u32,
    quoted_history_count: u32,
    quoted_preview: Option<String>,
}

impl MessageBuilder {
    pub(crate) fn new(id: &str, thread: &str, account: &str, folder: &str) -> Self {
        Self {
            id: id.to_owned(),
            thread_id: thread.to_owned(),
            account_id: account.to_owned(),
            folder_id: folder.to_owned(),
            from: EmailAddress::new(None, "noreply@example.com"),
            to: Vec::new(),
            cc: Vec::new(),
            subject: String::new(),
            snippet: String::new(),
            sent_at_epoch: 0,
            display_time: "00:00".to_owned(),
            size_bytes: 0,
            is_read: false,
            is_starred: false,
            thread_count: 1,
            tags: Vec::new(),
            pgp: PgpStatus::None,
            body_text: String::new(),
            body_html: None,
            headers: Vec::new(),
            attachments: Vec::new(),
            blocked_remote_images: 0,
            quoted_history_count: 0,
            quoted_preview: None,
        }
    }

    pub(crate) fn from(mut self, name: Option<&str>, address: &str) -> Self {
        self.from = EmailAddress::new(name, address);
        self
    }

    pub(crate) fn to(mut self, name: Option<&str>, address: &str) -> Self {
        self.to.push(EmailAddress::new(name, address));
        self
    }

    pub(crate) fn subject(mut self, subject: &str) -> Self {
        self.subject = subject.to_owned();
        self
    }

    pub(crate) fn snippet(mut self, snippet: &str) -> Self {
        self.snippet = snippet.to_owned();
        self
    }

    pub(crate) fn time(mut self, epoch: i64, display: &str) -> Self {
        self.sent_at_epoch = epoch;
        self.display_time = display.to_owned();
        self
    }

    pub(crate) fn size(mut self, bytes: u64) -> Self {
        self.size_bytes = bytes;
        self
    }

    pub(crate) fn read(mut self) -> Self {
        self.is_read = true;
        self
    }

    pub(crate) fn starred(mut self) -> Self {
        self.is_starred = true;
        self
    }

    pub(crate) fn thread_count(mut self, count: u32) -> Self {
        self.thread_count = count;
        self
    }

    pub(crate) fn tag(mut self, tag_id: &str) -> Self {
        self.tags.push(TagId::from(tag_id));
        self
    }

    pub(crate) fn pgp(mut self, pgp: PgpStatus) -> Self {
        self.pgp = pgp;
        self
    }

    pub(crate) fn signed(mut self, key_id: &str) -> Self {
        self.pgp = PgpStatus::Verified {
            key_id: key_id.to_owned(),
        };
        self
    }

    pub(crate) fn body(mut self, body: &str) -> Self {
        self.body_text = body.to_owned();
        self
    }

    pub(crate) fn html(mut self, html: &str) -> Self {
        self.body_html = Some(html.to_owned());
        self
    }

    pub(crate) fn attachment(
        mut self,
        id: &str,
        filename: &str,
        mime_type: &str,
        size_bytes: u64,
    ) -> Self {
        self.attachments.push(AttachmentMeta {
            id: id.to_owned(),
            filename: filename.to_owned(),
            mime_type: mime_type.to_owned(),
            size_bytes,
        });
        self
    }

    pub(crate) fn blocked_images(mut self, count: u32) -> Self {
        self.blocked_remote_images = count;
        self
    }

    pub(crate) fn quoted(mut self, count: u32, preview: &str) -> Self {
        self.quoted_history_count = count;
        self.quoted_preview = Some(preview.to_owned());
        self
    }

    pub(crate) fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub(crate) fn build(self) -> MessageDetail {
        let mut headers = vec![
            ("From".to_owned(), self.from.to_string()),
            ("To".to_owned(), join_addresses(&self.to)),
            ("Subject".to_owned(), self.subject.clone()),
        ];
        if !self.cc.is_empty() {
            headers.push(("Cc".to_owned(), join_addresses(&self.cc)));
        }
        headers.extend(self.headers);

        let summary = MessageSummary {
            id: MessageId::from(self.id),
            thread_id: ThreadId::from(self.thread_id),
            account_id: self.account_id.into(),
            folder_id: self.folder_id.into(),
            from: self.from,
            to: self.to,
            cc: self.cc,
            subject: self.subject,
            snippet: self.snippet,
            sent_at_epoch: self.sent_at_epoch,
            display_time: self.display_time,
            size_bytes: self.size_bytes,
            is_read: self.is_read,
            is_starred: self.is_starred,
            has_attachments: !self.attachments.is_empty(),
            thread_count: self.thread_count,
            tags: self.tags,
            pgp: self.pgp,
        };
        MessageDetail {
            summary,
            body_text: self.body_text,
            body_html: self.body_html,
            headers,
            attachments: self.attachments,
            blocked_remote_images: self.blocked_remote_images,
            quoted_history_count: self.quoted_history_count,
            quoted_preview: self.quoted_preview,
        }
    }
}

fn join_addresses(addresses: &[EmailAddress]) -> String {
    addresses
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
