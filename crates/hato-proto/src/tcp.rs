//! TCP dialing for mail and OAuth HTTPS. TLS still targets the original server.

use std::io;

use tokio::net::TcpStream;

pub(crate) fn bare_host(host: &str) -> &str {
    let host = host.trim();
    host.strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host)
}

pub(crate) fn authority(host: &str, port: u16) -> String {
    let host = bare_host(host);
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

pub(crate) async fn connect_tcp(host: &str, port: u16, scheme: &str) -> io::Result<TcpStream> {
    let host = bare_host(host);
    #[cfg(target_os = "linux")]
    {
        use rustls::pki_types::ServerName;
        use std::net::IpAddr;

        let name = ServerName::try_from(host)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        let loopback = match name {
            ServerName::IpAddress(ip) => IpAddr::from(ip).to_canonical().is_loopback(),
            _ => host.trim_end_matches('.').eq_ignore_ascii_case("localhost"),
        };
        if !loopback {
            return linux::connect(host, port, scheme).await;
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = scheme;
    TcpStream::connect((host, port)).await
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{borrow::Cow, fmt::Display, io, net::SocketAddr, process::Stdio, time::Duration};

    use io_proxy::coroutine::{ProxyCoroutine, ProxyCoroutineState, ProxyYield};
    use io_proxy::http::connect::{HttpConnect, HttpCredentials};
    use io_proxy::socks::v5::{
        address::Socks5Address, auth::Socks5Credentials, connect::Socks5Connect,
    };
    use percent_encoding::percent_decode_str;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        process::Command,
        time::timeout,
    };
    use url::{Host, Url};

    use super::authority;

    pub(super) async fn connect(host: &str, port: u16, scheme: &str) -> io::Result<TcpStream> {
        let endpoint = authority(host, port);
        let url = format!("{scheme}://{endpoint}");
        // The libproxy CLI consults the desktop's proxy and exclusion rules.
        // No shell, and only the destination authority (never credentials) is passed to it.
        let output = timeout(
            Duration::from_secs(5),
            Command::new("proxy")
                .arg(url)
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .output(),
        )
        .await
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                format!("system proxy lookup timed out for {endpoint}"),
            )
        })?;
        let output = match output {
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return TcpStream::connect((host, port)).await;
            }
            Err(err) => {
                return Err(io::Error::new(
                    err.kind(),
                    format!("system proxy lookup failed for {endpoint}: {err}"),
                ));
            }
            Ok(output) if output.status.success() => output.stdout,
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "system proxy lookup failed for {endpoint}"
                )));
            }
        };
        let routes = std::str::from_utf8(&output).map_err(io::Error::other)?;
        let mut last = None;
        for route in routes.split_ascii_whitespace() {
            // Only fall back to direct when the resolver explicitly allows it.
            let result = timeout(Duration::from_secs(10), async {
                if route == "direct://" {
                    TcpStream::connect((host, port)).await
                } else {
                    tunnel(route, host, port).await
                }
            })
            .await
            .unwrap_or_else(|_| {
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "connection timed out",
                ))
            });
            match result {
                Ok(tcp) => return Ok(tcp),
                Err(err) => last = Some(err),
            }
        }
        Err(match last {
            Some(err) => io::Error::new(
                err.kind(),
                format!("system proxy routing failed for {endpoint}: {err}"),
            ),
            None => io::Error::other(format!(
                "system proxy lookup returned no routes for {endpoint}"
            )),
        })
    }

    async fn tunnel(route: &str, host: &str, port: u16) -> io::Result<TcpStream> {
        let proxy = Url::parse(route).map_err(|_| io::Error::other("invalid system proxy URL"))?;
        let proxy_port = match proxy.scheme() {
            "http" => proxy.port().unwrap_or(80),
            "socks" | "socks5" | "socks5h" => proxy.port().unwrap_or(1080),
            _ => {
                return Err(io::Error::other(
                    "unsupported system proxy protocol (expected HTTP CONNECT or SOCKS5)",
                ));
            }
        };
        let mut tcp = match proxy
            .host()
            .ok_or_else(|| io::Error::other("system proxy missing host"))?
        {
            Host::Domain(domain) => TcpStream::connect((domain, proxy_port)).await?,
            Host::Ipv4(ip) => TcpStream::connect(SocketAddr::from((ip, proxy_port))).await?,
            Host::Ipv6(ip) => TcpStream::connect(SocketAddr::from((ip, proxy_port))).await?,
        };
        let credentials = proxy_credentials(&proxy)?;
        if proxy.scheme() == "http" {
            let credentials = match credentials {
                Some((user, pass)) if !user.contains(':') => {
                    Some(HttpCredentials::new(&user, pass.into()))
                }
                Some(_) => return Err(io::Error::other("invalid HTTP proxy username")),
                None => None,
            };
            let handshake = HttpConnect::new(host, port, credentials).map_err(io::Error::other)?;
            negotiate(&mut tcp, handshake).await?;
        } else {
            let credentials = credentials
                .map(|(user, pass)| Socks5Credentials::new(&user, pass.into()))
                .transpose()
                .map_err(io::Error::other)?;
            let address = Socks5Address::new(host, port).map_err(io::Error::other)?;
            negotiate(&mut tcp, Socks5Connect::new(address, credentials)).await?;
        }
        Ok(tcp)
    }

    fn proxy_credentials(proxy: &Url) -> io::Result<Option<(Cow<'_, str>, String)>> {
        if proxy.username().is_empty() && proxy.password().is_none() {
            return Ok(None);
        }
        let username = percent_decode_str(proxy.username())
            .decode_utf8()
            .map_err(io::Error::other)?;
        let password = percent_decode_str(proxy.password().unwrap_or_default())
            .decode_utf8()
            .map_err(io::Error::other)?;
        Ok(Some((username, password.into_owned())))
    }

    async fn negotiate<E: Display>(
        tcp: &mut TcpStream,
        mut handshake: impl ProxyCoroutine<Yield = ProxyYield, Return = Result<(), E>>,
    ) -> io::Result<()> {
        let mut step = handshake.resume(None);
        // Retain exact handshake boundaries; STARTTLS servers may send a greeting
        // in the same TCP packet as the proxy's success response.
        let mut input = [0; 255 + 2]; // Longest SOCKS5 reply tail: DNS name and port.
        loop {
            step = match step {
                ProxyCoroutineState::Yielded(ProxyYield::WantsRead(n)) => {
                    let bytes = &mut input[..n];
                    tcp.read_exact(bytes).await?;
                    handshake.resume(Some(bytes))
                }
                ProxyCoroutineState::Yielded(ProxyYield::WantsWrite(bytes)) => {
                    tcp.write_all(&bytes).await?;
                    handshake.resume(None)
                }
                ProxyCoroutineState::Complete(result) => {
                    return result.map_err(|err| io::Error::other(err.to_string()));
                }
            };
        }
    }
}
