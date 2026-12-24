//! The app over https on the own network, for phones. It is off until `scripts/https.sh` has made the certificates.
use crate::err::{ApiError, R};
use axum::{extract::connect_info::Connected, serve::IncomingStream};
use std::{
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{Semaphore, mpsc},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        crypto::aws_lc_rs,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    },
    server::TlsStream,
};

/// Who is on the other end of a connection from the network. Connections of this computer do not have it.
#[derive(Clone, Copy, Debug)]
pub struct Peer(pub SocketAddr);
impl Connected<IncomingStream<'_, Lan>> for Peer {
    fn connect_info(s: IncomingStream<'_, Lan>) -> Self {
        Self(*s.remote_addr())
    }
}

pub struct Lan {
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    addr: SocketAddr,
}
impl Lan {
    /// `dir` holds `server.crt` and `server.key`. `name` is the one in the certificate.
    pub async fn open(at: SocketAddr, dir: &Path, name: &str) -> R<Self> {
        let no = |e: &dyn std::fmt::Display| {
            ApiError::new(
                500,
                format!("The certificate of the https address cannot be used: {e}"),
            )
        };
        let certs = CertificateDer::pem_file_iter(dir.join("server.crt"))
            .map_err(|e| no(&e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| no(&e))?;
        let key = PrivateKeyDer::from_pem_file(dir.join("server.key")).map_err(|e| no(&e))?;
        let mut cfg = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| no(&e))?
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(|e| no(&e))?;
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        let tls = TlsAcceptor::from(Arc::new(cfg));
        let tcp = TcpListener::bind(at).await.map_err(|e| {
            ApiError::new(
                500,
                format!("Port {} cannot be used for https: {e}", at.port()),
            )
        })?;
        let addr = tcp.local_addr()?;
        let (tx, ready) = mpsc::channel(16);
        let base: Arc<str> = format!("https://{name}:{}", addr.port()).into();
        let told = Arc::new(Mutex::new(None));
        tokio::spawn(async move {
            // A device that connects and says nothing must not keep the others waiting.
            let shaking = Arc::new(Semaphore::new(64));
            loop {
                let Ok(slot) = shaking.clone().acquire_owned().await else {
                    return;
                };
                let (s, from) = tokio::select! {
                    () = tx.closed() => return,
                    c = tcp.accept() => match c {
                        Ok(c) => c,
                        Err(_) => { tokio::time::sleep(Duration::from_millis(200)).await; continue; }
                    }
                };
                let (tls, tx, base, told) = (tls.clone(), tx.clone(), base.clone(), told.clone());
                tokio::spawn(async move {
                    let greet = async {
                        // The first byte of a TLS connection is always this one.
                        let mut first = [0; 1];
                        // One that says nothing, or speaks http, says nothing about the certificate either.
                        if !matches!(s.peek(&mut first).await, Ok(1)) {
                            return Ok(None);
                        }
                        if first[0] != 0x16 {
                            let _ = to_https(s, &base).await;
                            return Ok(None);
                        }
                        tls.accept(s).await.map(Some)
                    };
                    let done = tokio::time::timeout(Duration::from_secs(10), greet).await;
                    drop(slot);
                    match done {
                        Ok(Ok(Some(s))) => {
                            let _ = tx.send((s, from)).await;
                        }
                        Ok(Err(e)) => refused(&told, from, &e),
                        _ => {}
                    }
                });
            }
        });
        Ok(Self { ready, addr })
    }
}
/// Safari asks over http when the address is typed without `https://`. It is sent on, always to the name of the
/// certificate, and nothing else is ever answered without encryption.
async fn to_https(mut s: TcpStream, base: &str) -> std::io::Result<()> {
    let mut head = Vec::new();
    while head.len() < 8192 && !head.windows(4).any(|w| w == b"\r\n\r\n") {
        if (&mut s).take(2048).read_buf(&mut head).await? == 0 {
            break;
        }
    }
    let path = path_of(&head);
    s.write_all(
        format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {base}{path}\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")
            .as_bytes(),
    )
    .await?;
    s.shutdown().await
}
/// The path of a request, or the start of the app when it is not a plain one.
fn path_of(head: &[u8]) -> &str {
    let line = head.split(|b| *b == b'\r').next().unwrap_or_default();
    std::str::from_utf8(line)
        .ok()
        .and_then(|l| l.split(' ').nth(1))
        .filter(|p| p.starts_with('/') && p.bytes().all(|b| b.is_ascii_graphic()))
        .unwrap_or("/app/")
}
/// Without this, a phone that does not trust the certificate leaves no trace. Once a minute is enough to find it.
fn refused(told: &Mutex<Option<Instant>>, from: SocketAddr, e: &std::io::Error) {
    let mut last = told.lock().unwrap();
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
        return;
    }
    *last = Some(Instant::now());
    tracing::warn!(
        event = "lan_refused",
        detail = %format!("{}: {e}", from.ip()),
        "A device reached the https address but ended the connection. Turn on the certificate there, see docs/PHONE.md"
    );
}
impl axum::serve::Listener for Lan {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;
    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(x) => x,
            None => std::future::pending().await,
        }
    }
    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        Ok(self.addr)
    }
}

#[cfg(test)]
mod tests {
    use super::path_of;
    #[test]
    fn only_a_plain_path_is_sent_on() {
        assert_eq!(
            path_of(b"GET /app/c/1?x=2 HTTP/1.1\r\nHost: a\r\n\r\n"),
            "/app/c/1?x=2"
        );
        for odd in [
            &b""[..],
            b"\x00\x01",
            b"GET http://evil.test/ HTTP/1.1\r\n",
            b"GET /a\nX: y HTTP/1.1\r\n",
            b"CONNECT evil.test:443 HTTP/1.1\r\n",
        ] {
            assert_eq!(path_of(odd), "/app/");
        }
    }
}
