//! Low-level IMAP wire reader that understands RFC 3501 `{N}` literals.

use std::io;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

use crate::backend::ProtoError;

pub(crate) struct ImapWire<S> {
    reader: BufReader<S>,
}

impl<S: AsyncRead + AsyncWrite + Unpin> ImapWire<S> {
    pub(crate) fn new(stream: S) -> Self {
        Self {
            reader: BufReader::new(stream),
        }
    }

    pub(crate) async fn write_line(&mut self, line: &[u8]) -> Result<(), ProtoError> {
        let stream = self.reader.get_mut();
        stream.write_all(line).await?;
        stream.flush().await?;
        Ok(())
    }

    /// Read one logical response frame, pulling any literal byte blocks inline.
    pub(crate) async fn read_frame(&mut self) -> Result<Vec<u8>, ProtoError> {
        let mut frame = Vec::new();
        loop {
            let mut line = Vec::new();
            let read = self.reader.read_until(b'\n', &mut line).await?;
            if read == 0 {
                if frame.is_empty() {
                    return Err(ProtoError::Io(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "connection closed while reading IMAP response",
                    )));
                }
                break;
            }
            frame.extend_from_slice(&line);
            let Some(length) = trailing_literal_len(&line) else {
                break;
            };
            let mut literal = vec![0u8; length];
            self.reader.read_exact(&mut literal).await?;
            frame.extend_from_slice(&literal);
        }
        Ok(frame)
    }
}

/// Lossy UTF-8 text of the first CRLF-terminated line of a frame.
pub(crate) fn first_line(frame: &[u8]) -> String {
    let end = frame
        .windows(2)
        .position(|pair| pair == b"\r\n")
        .unwrap_or(frame.len());
    String::from_utf8_lossy(&frame[..end]).into_owned()
}

fn trailing_literal_len(line: &[u8]) -> Option<usize> {
    let trimmed = line
        .strip_suffix(b"\r\n")
        .or_else(|| line.strip_suffix(b"\n"))
        .unwrap_or(line);
    let without_close = trimmed.strip_suffix(b"}")?;
    let open = without_close.iter().rposition(|byte| *byte == b'{')?;
    let digits = &without_close[open + 1..];
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// Byte span `(start, end)` of the first literal body inside a frame.
pub(crate) fn literal_span(frame: &[u8]) -> Option<(usize, usize)> {
    let line_end = frame.windows(2).position(|pair| pair == b"\r\n")?;
    let without_close = frame[..line_end].strip_suffix(b"}")?;
    let open = without_close.iter().rposition(|byte| *byte == b'{')?;
    let digits = &without_close[open + 1..];
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let length: usize = std::str::from_utf8(digits).ok()?.parse().ok()?;
    let start = line_end + 2;
    let end = start.checked_add(length)?;
    (end <= frame.len()).then_some((start, end))
}
