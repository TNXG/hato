//! Minimal HTTP/1.1 client over rustls or plain loopback TCP.
//!
//! The client is intentionally small: OAuth token requests, Gmail API and
//! Microsoft Graph need only GET/POST with JSON or form bodies. Connections
//! use `Connection: close`, so responses end at either Content-Length,
//! chunked framing, or EOF.

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url::Url;

use crate::backend::ProtoError;
use crate::tls::connect_implicit_tls;

/// Status and body returned by an HTTP request.
pub(crate) struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// Builder for a single HTTP/1.1 request.
pub(crate) struct HttpRequest {
    method: &'static str,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<(String, Vec<u8>)>,
}

impl HttpRequest {
    pub fn new(method: &'static str, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn body(mut self, content_type: &str, body: Vec<u8>) -> Self {
        self.body = Some((content_type.to_owned(), body));
        self
    }

    pub async fn send(self) -> Result<HttpResponse, ProtoError> {
        for (name, value) in &self.headers {
            if name.contains(['\r', '\n']) || value.contains(['\r', '\n']) {
                return Err(ProtoError::InvalidInput(
                    "HTTP header must not contain CR or LF".to_owned(),
                ));
            }
        }
        let url = Url::parse(&self.url).map_err(|err| {
            ProtoError::InvalidInput(format!("invalid HTTP URL '{}': {err}", self.url))
        })?;
        let host = url
            .host_str()
            .ok_or_else(|| ProtoError::InvalidInput(format!("URL missing host: {}", self.url)))?
            .to_owned();
        let port = url.port_or_known_default().ok_or_else(|| {
            ProtoError::InvalidInput(format!("URL missing port: {}", self.url))
        })?;
        let scheme = url.scheme().to_owned();
        let target = url
            .query()
            .map(|query| format!("{}?{query}", url.path()))
            .unwrap_or_else(|| url.path().to_owned());
        let default_port = matches!((scheme.as_str(), port), ("https", 443) | ("http", 80));
        let host_header = if default_port {
            host.clone()
        } else {
            format!("{host}:{port}")
        };
        let mut request = format!(
            "{} {target} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: hato/0.2\r\nAccept: application/json\r\nConnection: close\r\n",
            self.method
        );
        for (name, value) in &self.headers {
            request.push_str(name);
            request.push_str(": ");
            request.push_str(value);
            request.push_str("\r\n");
        }
        let body = self.body.as_ref().map_or(&[][..], |(_, body)| body.as_slice());
        if let Some((content_type, _)) = &self.body {
            request.push_str(&format!("Content-Type: {content_type}\r\n"));
            request.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        request.push_str("\r\n");
        let mut bytes = request.into_bytes();
        bytes.extend_from_slice(body);

        let raw = match scheme.as_str() {
            "https" => {
                let mut stream = connect_implicit_tls(&host, port, "https").await?;
                stream.write_all(&bytes).await?;
                stream.flush().await?;
                read_response(&mut stream).await?
            }
            "http" => {
                let mut stream = TcpStream::connect((host.as_str(), port)).await?;
                stream.write_all(&bytes).await?;
                stream.flush().await?;
                read_response(&mut stream).await?
            }
            other => {
                return Err(ProtoError::InvalidInput(format!(
                    "unsupported HTTP URL scheme: {other}"
                )));
            }
        };
        parse_http_response(&raw)
    }
}

async fn read_response<R: AsyncRead + Unpin>(stream: &mut R) -> Result<Vec<u8>, ProtoError> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        let Some((header_end, body_start)) = header_split(&buffer) else {
            continue;
        };
        let header = String::from_utf8_lossy(&buffer[..header_end]).to_ascii_lowercase();
        let body = &buffer[body_start..];
        if header.contains("transfer-encoding: chunked") {
            if decode_chunked(body).is_ok() {
                break;
            }
        } else if let Some(length) = content_length(&header)
            && body.len() >= length
        {
            break;
        }
    }
    Ok(buffer)
}

fn header_split(raw: &[u8]) -> Option<(usize, usize)> {
    raw.windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|position| (position, position + 4))
        .or_else(|| {
            raw.windows(2)
                .position(|window| window == b"\n\n")
                .map(|position| (position, position + 2))
        })
}

fn parse_http_response(raw: &[u8]) -> Result<HttpResponse, ProtoError> {
    let split = header_split(raw)
        .ok_or_else(|| ProtoError::InvalidResponse("malformed HTTP response".to_owned()))?;
    let header = String::from_utf8_lossy(&raw[..split.0]);
    let body = &raw[split.1..];
    let status_line = header.lines().next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| {
            ProtoError::InvalidResponse(format!("malformed HTTP status line: {status_line}"))
        })?;
    let lower_header = header.to_ascii_lowercase();
    let decoded = if lower_header.contains("transfer-encoding: chunked") {
        decode_chunked(body)?
    } else if let Some(length) = content_length(&lower_header) {
        let take = body.len().min(length);
        body[..take].to_vec()
    } else {
        body.to_vec()
    };
    Ok(HttpResponse { status, body: decoded })
}

fn content_length(header: &str) -> Option<usize> {
    header.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse().ok())
            .flatten()
    })
}

fn decode_chunked(mut data: &[u8]) -> Result<Vec<u8>, ProtoError> {
    let mut out = Vec::new();
    loop {
        let Some(line_end) = data.windows(2).position(|window| window == b"\r\n") else {
            return Err(ProtoError::InvalidResponse(
                "truncated chunked HTTP body".to_owned(),
            ));
        };
        let size_line = String::from_utf8_lossy(&data[..line_end]);
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16).map_err(|_| {
            ProtoError::InvalidResponse(format!("invalid HTTP chunk size: {size_hex}"))
        })?;
        data = &data[line_end + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size {
            return Err(ProtoError::InvalidResponse(
                "truncated HTTP chunk data".to_owned(),
            ));
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Ok(out)
}
