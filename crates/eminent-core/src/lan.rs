//! The app over https on the own network, for phones. It is off unless `EMINENT_LAN_URL` is set and there is a certificate.
use crate::err::{ApiError, R};
use axum::{extract::connect_info::Connected, serve::IncomingStream};
use std::{net::SocketAddr, path::Path, sync::Arc, time::Duration};
use tokio::{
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
    /// `dir` holds `server.crt` and `server.key`.
    pub async fn open(at: SocketAddr, dir: &Path) -> R<Self> {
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
                let (tls, tx) = (tls.clone(), tx.clone());
                tokio::spawn(async move {
                    let done = tokio::time::timeout(Duration::from_secs(10), tls.accept(s)).await;
                    drop(slot);
                    if let Ok(Ok(s)) = done {
                        let _ = tx.send((s, from)).await;
                    }
                });
            }
        });
        Ok(Self { ready, addr })
    }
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
