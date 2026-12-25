//! Loopback HTTP callback server for the OAuth2 browser flow.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use url::Url;

use crate::backend::ProtoError;

pub(crate) async fn wait_for_code(
    listener: std::net::TcpListener,
    expected_state: String,
    timeout: Duration,
) -> Result<String, ProtoError> {
    let listener = tokio::net::TcpListener::from_std(listener)?;
    tokio::time::timeout(timeout, accept_loop(listener, expected_state))
        .await
        .map_err(|_| ProtoError::OAuth("timed out waiting for OAuth2 browser callback".to_owned()))?
}

async fn accept_loop(
    listener: tokio::net::TcpListener,
    expected_state: String,
) -> Result<String, ProtoError> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let request = match tokio::time::timeout(Duration::from_secs(5), read_request(&mut stream)).await {
            Ok(Ok(Some(request))) => request,
            Ok(Ok(None)) | Ok(Err(_)) | Err(_) => continue,
        };
        let (method, target) = request;
        if method != "GET" {
            let page = html_page("请求无效", "仅支持 GET 回调请求。");
            let _ = send_response(&mut stream, 405, &page).await;
            continue;
        }
        let Ok(url) = Url::parse(&format!("http://localhost{target}")) else {
            continue;
        };
        if url.path() != "/callback" {
            let page = html_page("页面不存在", "请返回 Hato 邮件客户端继续登录。");
            let _ = send_response(&mut stream, 404, &page).await;
            continue;
        }
        let mut code = None;
        let mut state = None;
        let mut error = None;
        let mut description = None;
        for (key, value) in url::form_urlencoded::parse(url.query().unwrap_or("").as_bytes()) {
            match key.as_ref() {
                "code" => code = Some(value.into_owned()),
                "state" => state = Some(value.into_owned()),
                "error" => error = Some(value.into_owned()),
                "error_description" => description = Some(value.into_owned()),
                _ => {}
            }
        }
        if state.as_deref() != Some(expected_state.as_str()) {
            let page = html_page("授权失败", "state 校验失败，请关闭此页面并重新发起登录。");
            let _ = send_response(&mut stream, 400, &page).await;
            return Err(ProtoError::OAuth("OAuth2 callback state mismatch".to_owned()));
        }
        if let Some(error) = error {
            let detail = description.unwrap_or_default();
            let page = html_page("授权失败", &format!("授权服务返回错误：{error}。{detail}"));
            let _ = send_response(&mut stream, 400, &page).await;
            return Err(ProtoError::OAuth(format!(
                "authorization failed: {error} {detail}"
            )));
        }
        if let Some(code) = code.filter(|value| !value.is_empty()) {
            let page = html_page(
                "授权成功",
                "登录授权已完成，您可以关闭此页面并返回 Hato 邮件客户端。",
            );
            send_response(&mut stream, 200, &page).await?;
            return Ok(code);
        }
        let page = html_page("授权失败", "回调缺少授权码，请重新发起登录。");
        let _ = send_response(&mut stream, 400, &page).await;
        return Err(ProtoError::OAuth(
            "OAuth2 callback missing authorization code".to_owned(),
        ));
    }
}

async fn read_request(
    stream: &mut tokio::net::TcpStream,
) -> Result<Option<(String, String)>, ProtoError> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.windows(4).any(|window| window == b"\r\n\r\n") || buffer.len() > 16 * 1024 {
            break;
        }
    }
    if buffer.is_empty() {
        return Ok(None);
    }
    let head = String::from_utf8_lossy(&buffer);
    let Some(line) = head.lines().next() else {
        return Ok(None);
    };
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Ok(None);
    };
    Ok(Some((method.to_owned(), target.to_owned())))
}

async fn send_response(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    body: &str,
) -> Result<(), ProtoError> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.flush().await?;
    let _ = stream.shutdown().await;
    Ok(())
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn html_page(title: &str, message: &str) -> String {
    let title = escape_html(title);
    let message = escape_html(message);
    format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title><style>body{{font-family:-apple-system,BlinkMacSystemFont,\"Segoe UI\",\"PingFang SC\",\"Microsoft YaHei\",sans-serif;background:#f6f7f9;color:#1f2328;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0}}.card{{background:#fff;padding:40px 48px;border-radius:16px;box-shadow:0 8px 30px rgba(0,0,0,.08);text-align:center;max-width:420px}}h1{{font-size:22px;margin:0 0 12px}}p{{color:#57606a;line-height:1.6;margin:0}}</style></head><body><main class=\"card\"><h1>{title}</h1><p>{message}</p></main></body></html>"
    )
}
