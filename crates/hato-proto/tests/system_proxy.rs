#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use std::{fs, future::Future, os::unix::fs::PermissionsExt, process::Command, time::Duration};

use hato_domain::{ImapConfig, SmtpConfig, TlsMode};
use hato_proto::{ImapTlsClient, ProtoError, SmtpTlsClient};
use hato_secret::AccountCredentials;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

const CHILD: &str = "HATO_SYSTEM_PROXY_TEST_CHILD";
const HOST: &str = "mail.example.invalid";
const DEADLINE: Duration = Duration::from_secs(5);

#[tokio::test]
async fn imaps_uses_system_socks_proxy() {
    if std::env::var_os(CHILD).is_some() {
        let result = timeout(
            DEADLINE,
            ImapTlsClient::test_connection(
                &ImapConfig {
                    host: HOST.into(),
                    port: 993,
                    tls: TlsMode::ImplicitTls,
                },
                "test@example.invalid",
                &AccountCredentials::Password("unused".into()),
            ),
        )
        .await
        .unwrap();
        assert_handshake_closed(result, 993);
        return;
    }
    with_proxy(
        "imaps_uses_system_socks_proxy",
        "imaps",
        993,
        "socks",
        |mut tcp| async move {
            let mut methods = [0; 3];
            tcp.read_exact(&mut methods).await.unwrap();
            assert_eq!(methods, [5, 1, 0]);
            tcp.write_all(&[5, 0]).await.unwrap();
            let mut connect = [0; 27];
            tcp.read_exact(&mut connect).await.unwrap();
            assert_eq!(
                &connect,
                b"\x05\x01\x00\x03\x14mail.example.invalid\x03\xe1"
            );
            tcp.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0])
                .await
                .unwrap();
            close_during_handshake(tcp).await;
        },
    )
    .await;
}

#[tokio::test]
async fn smtp_starttls_uses_system_http_proxy_without_losing_greeting() {
    if std::env::var_os(CHILD).is_some() {
        let result = timeout(
            DEADLINE,
            SmtpTlsClient::test_connection(
                &SmtpConfig {
                    host: HOST.into(),
                    port: 587,
                    tls: TlsMode::StartTls,
                },
                "test@example.invalid",
                &AccountCredentials::Password("unused".into()),
            ),
        )
        .await
        .unwrap();
        assert_handshake_closed(result, 587);
        return;
    }
    with_proxy(
        "smtp_starttls_uses_system_http_proxy_without_losing_greeting",
        "smtp",
        587,
        "http",
        |tcp| async move {
            let mut tcp = BufReader::new(tcp);
            let mut line = String::new();
            tcp.read_line(&mut line).await.unwrap();
            assert_eq!(line, "CONNECT mail.example.invalid:587 HTTP/1.1\r\n");
            loop {
                line.clear();
                assert_ne!(tcp.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
            }
            tcp.get_mut()
                .write_all(b"HTTP/1.1 200 OK\r\n\r\n220 mail.example.invalid ready\r\n")
                .await
                .unwrap();
            line.clear();
            tcp.read_line(&mut line).await.unwrap();
            assert_eq!(line, "EHLO localhost\r\n");
            tcp.get_mut().write_all(b"250 STARTTLS\r\n").await.unwrap();
            line.clear();
            tcp.read_line(&mut line).await.unwrap();
            assert_eq!(line, "STARTTLS\r\n");
            tcp.get_mut().write_all(b"220 Go ahead\r\n").await.unwrap();
            close_during_handshake(tcp.into_inner()).await;
        },
    )
    .await;
}

async fn close_during_handshake(mut tcp: TcpStream) {
    assert_eq!(
        tcp.read_u8().await.unwrap(),
        22,
        "expected TLS, not plaintext credentials"
    );
    tcp.shutdown().await.unwrap();
    tokio::io::copy(&mut tcp, &mut tokio::io::sink())
        .await
        .unwrap();
}

fn assert_handshake_closed(result: Result<(), ProtoError>, port: u16) {
    let Err(ProtoError::Tls(message)) = result else {
        panic!("expected TLS handshake failure: {result:?}");
    };
    assert!(message.contains(&format!("{HOST}:{port}")), "{message}");
    assert!(
        message.contains("closed before the TLS handshake completed"),
        "{message}"
    );
}

async fn with_proxy<F: Future<Output = ()>>(
    test: &str,
    protocol: &str,
    port: u16,
    proxy_protocol: &str,
    serve: impl FnOnce(TcpStream) -> F,
) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "hato-proxy-test-{}-{}",
        std::process::id(),
        addr.port()
    ));
    fs::create_dir(&dir).unwrap();
    let resolver = dir.join("proxy");
    fs::write(&resolver, format!("#!/bin/sh\n[ \"$1\" = '{protocol}://{HOST}:{port}' ] || exit 2\nprintf '%s\\n' '{proxy_protocol}://{addr}'\n")).unwrap();
    fs::set_permissions(&resolver, fs::Permissions::from_mode(0o700)).unwrap();
    let test = test.to_owned();
    let path = dir.clone();
    let child = tokio::task::spawn_blocking(move || {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &test, "--nocapture"])
            .env(CHILD, "1")
            .env("PATH", path)
            .output()
            .unwrap()
    });
    let proxy = timeout(DEADLINE, async {
        serve(listener.accept().await.unwrap().0).await
    });
    let (child, proxy) = tokio::join!(child, proxy);
    fs::remove_file(resolver).unwrap();
    fs::remove_dir(dir).unwrap();
    let child = child.unwrap();
    assert!(
        child.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    proxy.expect("mail connection never reached the proxy");
}
