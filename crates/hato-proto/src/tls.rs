//! Pure-Rust TLS transport using `rustls` + `webpki-roots` over tokio TCP.

use std::io;
use std::sync::Arc;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::backend::ProtoError;
use crate::tcp::{authority, bare_host, connect_tcp};

/// TLS stream type shared by the IMAP and OAuth2 clients.
pub type TlsStream = tokio_rustls::client::TlsStream<TcpStream>;

/// Build a rustls client configuration trusting the Mozilla root store.
pub fn client_config_with_webpki() -> ClientConfig {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("rustls ring provider supports the default protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth()
}

fn server_name(host: &str) -> Result<ServerName<'static>, ProtoError> {
    let trimmed = bare_host(host);
    if trimmed.is_empty() {
        return Err(ProtoError::Tls("TLS server name must not be empty".to_owned()));
    }
    ServerName::try_from(trimmed.to_owned())
        .map_err(|err| ProtoError::Tls(format!("invalid TLS server name '{host}': {err}")))
}

/// Connect to `host:port` and negotiate TLS before any application data.
pub(crate) async fn connect_implicit_tls(
    host: &str,
    port: u16,
    scheme: &str,
) -> Result<TlsStream, ProtoError> {
    let tcp = connect_tcp(host, port, scheme).await?;
    upgrade_starttls(tcp, host, port).await
}

/// Upgrade a TCP stream or proxy tunnel, verifying the original destination.
pub(crate) async fn upgrade_starttls(
    tcp: TcpStream,
    host: &str,
    port: u16,
) -> Result<TlsStream, ProtoError> {
    let name = server_name(host)?;
    let connector = TlsConnector::from(Arc::new(client_config_with_webpki()));
    connector.connect(name, tcp).await.map_err(|err| {
        let endpoint = authority(host, port);
        let message = match err.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset => {
                format!("{endpoint}: connection closed before the TLS handshake completed ({err})")
            }
            _ => format!("{endpoint}: handshake failed: {err}"),
        };
        ProtoError::Tls(message)
    })
}
