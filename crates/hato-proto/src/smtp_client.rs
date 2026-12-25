//! Generic async SMTP client over any `AsyncRead + AsyncWrite + Unpin` stream.

use hato_secret::AccountCredentials;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

use crate::backend::ProtoError;
use crate::framing::{
    SmtpReply, parse_smtp_line, parse_smtp_reply, smtp_data, smtp_data_payload, smtp_ehlo,
    smtp_mail_from, smtp_quit, smtp_rcpt_to,
};
use crate::xoauth2::{encode_auth_plain, encode_xoauth2};

/// Generic async SMTP client over any `AsyncRead + AsyncWrite + Unpin` stream.
pub struct SmtpClient<S> {
    reader: BufReader<S>,
}

impl<S: AsyncRead + AsyncWrite + Unpin> SmtpClient<S> {
    pub(crate) fn new(stream: S) -> Self {
        Self {
            reader: BufReader::new(stream),
        }
    }

    /// Read the 220 greeting, run EHLO, and authenticate on a fresh stream.
    pub async fn connect_stream(
        stream: S,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<Self, ProtoError> {
        let mut client = Self::new(stream);
        client.read_reply_expect(220).await?;
        client.ehlo().await?;
        client.authenticate(username, creds).await?;
        Ok(client)
    }

    async fn write_line(&mut self, line: &[u8]) -> Result<(), ProtoError> {
        let stream = self.reader.get_mut();
        stream.write_all(line).await?;
        stream.flush().await?;
        Ok(())
    }

    async fn read_reply(&mut self) -> Result<SmtpReply, ProtoError> {
        let mut lines = Vec::new();
        loop {
            let mut line = String::new();
            let read = self.reader.read_line(&mut line).await?;
            if read == 0 {
                return Err(ProtoError::InvalidResponse(
                    "connection closed while waiting for SMTP reply".to_owned(),
                ));
            }
            let (_, more, _) = parse_smtp_line(&line)?;
            lines.push(line);
            if !more {
                break;
            }
        }
        parse_smtp_reply(&lines)
    }

    async fn read_reply_expect(&mut self, expected: u16) -> Result<SmtpReply, ProtoError> {
        let reply = self.read_reply().await?;
        if reply.code == expected {
            Ok(reply)
        } else {
            Err(ProtoError::InvalidResponse(format!(
                "SMTP expected {expected}, got {} {}",
                reply.code,
                reply.message()
            )))
        }
    }

    pub(crate) async fn ehlo(&mut self) -> Result<(), ProtoError> {
        let command = smtp_ehlo("localhost");
        self.write_line(command.as_bytes()).await?;
        self.read_reply_expect(250).await?;
        Ok(())
    }

    pub(crate) async fn authenticate(
        &mut self,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<(), ProtoError> {
        match creds {
            AccountCredentials::Password(password) => {
                let token = encode_auth_plain(username, password);
                let command = format!("AUTH PLAIN {token}\r\n");
                self.write_line(command.as_bytes()).await?;
                let mut reply = self.read_reply().await?;
                if reply.code == 334 {
                    let response = format!("{token}\r\n");
                    self.write_line(response.as_bytes()).await?;
                    reply = self.read_reply().await?;
                }
                if reply.code == 235 {
                    Ok(())
                } else {
                    Err(ProtoError::Auth(format!(
                        "SMTP AUTH PLAIN failed: {} {}",
                        reply.code,
                        reply.message()
                    )))
                }
            }
            AccountCredentials::OAuth2 { access_token, .. } => {
                let token = encode_xoauth2(username, access_token);
                let command = format!("AUTH XOAUTH2 {token}\r\n");
                self.write_line(command.as_bytes()).await?;
                let mut reply = self.read_reply().await?;
                if reply.code == 334 {
                    self.write_line(b"\r\n").await?;
                    reply = self.read_reply().await?;
                }
                if reply.code == 235 {
                    Ok(())
                } else {
                    Err(ProtoError::Auth(format!(
                        "SMTP AUTH XOAUTH2 failed: {} {}",
                        reply.code,
                        reply.message()
                    )))
                }
            }
        }
    }

    /// Submit a raw RFC 5322 message with RFC 5321 dot-stuffing.
    pub async fn send_message(
        &mut self,
        from: &str,
        recipients: &[String],
        raw_rfc5322: &str,
    ) -> Result<String, ProtoError> {
        if recipients.is_empty() {
            return Err(ProtoError::InvalidInput("message has no recipients".to_owned()));
        }
        if raw_rfc5322.trim().is_empty() {
            return Err(ProtoError::InvalidInput("message is empty".to_owned()));
        }
        let mail = smtp_mail_from(from)?;
        self.write_line(mail.as_bytes()).await?;
        self.read_reply_expect(250).await?;
        for recipient in recipients {
            let rcpt = smtp_rcpt_to(recipient)?;
            self.write_line(rcpt.as_bytes()).await?;
            let reply = self.read_reply().await?;
            if !matches!(reply.code, 250 | 251) {
                return Err(ProtoError::InvalidResponse(format!(
                    "SMTP RCPT rejected: {} {}",
                    reply.code,
                    reply.message()
                )));
            }
        }
        let data = smtp_data();
        self.write_line(data.as_bytes()).await?;
        self.read_reply_expect(354).await?;
        let payload = smtp_data_payload(raw_rfc5322);
        self.write_line(payload.as_bytes()).await?;
        let reply = self.read_reply_expect(250).await?;
        Ok(reply.message())
    }

    /// Send `QUIT` and close the session.
    pub async fn quit(mut self) -> Result<(), ProtoError> {
        let command = smtp_quit();
        self.write_line(command.as_bytes()).await?;
        let reply = self.read_reply().await?;
        if reply.is_positive() {
            Ok(())
        } else {
            Err(ProtoError::InvalidResponse(format!(
                "SMTP QUIT failed: {} {}",
                reply.code,
                reply.message()
            )))
        }
    }
}
