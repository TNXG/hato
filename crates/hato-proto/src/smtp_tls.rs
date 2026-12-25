//! Real async SMTP over implicit TLS (465) or STARTTLS (587).

use std::io;

use hato_domain::{SmtpConfig, TlsMode};
use hato_secret::AccountCredentials;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::backend::ProtoError;
use crate::framing::{SmtpReply, parse_smtp_line, parse_smtp_reply, smtp_ehlo};
use crate::smtp_client::SmtpClient;
use crate::tcp::connect_tcp;
use crate::tls::{TlsStream, connect_implicit_tls, upgrade_starttls};

/// SMTP client bound to a pure-Rust TLS stream.
pub struct SmtpTlsClient {
    inner: SmtpClient<TlsStream>,
}

impl SmtpTlsClient {
    /// Connect over implicit TLS (465) or STARTTLS (587), then authenticate.
    pub async fn connect(
        cfg: &SmtpConfig,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<Self, ProtoError> {
        cfg.validate()
            .map_err(|err| ProtoError::InvalidInput(err.to_string()))?;
        match cfg.tls {
            TlsMode::ImplicitTls => {
                let tls = connect_implicit_tls(&cfg.host, cfg.port, "smtps").await?;
                let inner = SmtpClient::connect_stream(tls, username, creds).await?;
                Ok(Self { inner })
            }
            TlsMode::StartTls => {
                let mut tcp = connect_tcp(&cfg.host, cfg.port, "smtp").await?;
                let greeting = read_reply_unbuffered(&mut tcp).await?;
                if greeting.code != 220 {
                    return Err(ProtoError::InvalidResponse(format!(
                        "SMTP expected 220, got {} {}",
                        greeting.code,
                        greeting.message()
                    )));
                }
                let ehlo = smtp_ehlo("localhost");
                tcp.write_all(ehlo.as_bytes()).await?;
                tcp.flush().await?;
                let capability = read_reply_unbuffered(&mut tcp).await?;
                if capability.code != 250 {
                    return Err(ProtoError::InvalidResponse(format!(
                        "SMTP EHLO failed: {} {}",
                        capability.code,
                        capability.message()
                    )));
                }
                tcp.write_all(b"STARTTLS\r\n").await?;
                tcp.flush().await?;
                let starttls = read_reply_unbuffered(&mut tcp).await?;
                if starttls.code != 220 {
                    return Err(ProtoError::InvalidResponse(format!(
                        "SMTP STARTTLS rejected: {} {}",
                        starttls.code,
                        starttls.message()
                    )));
                }
                let tls = upgrade_starttls(tcp, &cfg.host, cfg.port).await?;
                let mut inner = SmtpClient::new(tls);
                inner.ehlo().await?;
                inner.authenticate(username, creds).await?;
                Ok(Self { inner })
            }
        }
    }

    /// Connect, authenticate, and quit to verify SMTP credentials.
    pub async fn test_connection(
        cfg: &SmtpConfig,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<(), ProtoError> {
        let client = Self::connect(cfg, username, creds).await?;
        client.quit().await
    }

    /// Submit a raw RFC 5322 message and return the server's accepted reply.
    pub async fn send_message(
        &mut self,
        from: &str,
        recipients: &[String],
        raw_rfc5322: &str,
    ) -> Result<String, ProtoError> {
        self.inner.send_message(from, recipients, raw_rfc5322).await
    }

    /// Send `QUIT` and close the TLS session.
    pub async fn quit(self) -> Result<(), ProtoError> {
        self.inner.quit().await
    }
}

async fn read_reply_unbuffered(tcp: &mut TcpStream) -> Result<SmtpReply, ProtoError> {
    let mut lines = Vec::new();
    loop {
        let mut line = Vec::new();
        loop {
            let mut byte = [0u8; 1];
            let read = tcp.read(&mut byte).await?;
            if read == 0 {
                return Err(ProtoError::Io(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "connection closed while waiting for SMTP reply",
                )));
            }
            line.push(byte[0]);
            if line.ends_with(b"\r\n") {
                break;
            }
            if line.len() > 16 * 1024 {
                return Err(ProtoError::InvalidResponse("SMTP reply line too long".to_owned()));
            }
        }
        let text = String::from_utf8_lossy(&line).into_owned();
        let (_, more, _) = parse_smtp_line(&text)?;
        lines.push(text);
        if !more {
            break;
        }
    }
    parse_smtp_reply(&lines)
}
