//! Starts the engine and stops it in order.
use eomara_core::{
    app::{App, Config},
    jobs,
    logs::LogRing,
    server,
};
use std::{net::SocketAddr, sync::atomic::Ordering, time::Duration};
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

/// Reads `keys.env` of the data folder into the environment. Lines look like NAME=value.
pub fn load_keys(cfg: &Config) {
    let p = cfg.data.join("keys.env");
    let Ok(text) = std::fs::read_to_string(&p) else {
        return;
    };
    #[cfg(unix)]
    if std::fs::metadata(&p)
        .is_ok_and(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o077 != 0)
    {
        eprintln!(
            "{} can be read by other users of this computer. Run: chmod 600 {}",
            p.display(),
            p.display()
        );
    }
    for (k, v) in text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.trim().trim_start_matches("export ").split_once('='))
    {
        // SAFETY: this runs before any thread starts.
        if std::env::var_os(k.trim()).is_none() {
            unsafe {
                std::env::set_var(k.trim(), v.trim().trim_matches(['"', '\'']));
            }
        }
    }
}
pub fn run() -> Result<(), String> {
    if std::env::var_os("EOMARA_DATA").is_none() {
        eomara_core::earlier_name::adopt().map_err(|e| e.msg)?;
    }
    load_keys(&Config::from_env());
    tokio::runtime::Runtime::new()
        .map_err(|e| e.to_string())?
        .block_on(serve())
}
async fn serve() -> Result<(), String> {
    let cfg = Config::from_env();
    let logs = LogRing::default();
    let filter = EnvFilter::try_from_env("EOMARA_LOG")
        .unwrap_or_else(|_| "eomara_core=info,eomara=info,eomarad=info".into());
    tracing_subscriber::registry()
        .with(logs.clone())
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(false)
                .with_filter(filter),
        )
        .init();
    let port = cfg.port;
    // Only this computer can connect. A tunnel or a proxy has to be set up on purpose.
    let listen = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))
        .await
        .map_err(|e| format!("Port {port} cannot be used: {e}. Set EOMARA_PORT to another one."))?;
    let app = App::start(cfg, logs).map_err(|e| e.msg)?;
    tokio::spawn(jobs::clock(app.clone()));
    tokio::spawn(eomara_core::schedules::clock(app.clone()));
    tokio::spawn(eomara_core::updates::clock(app.clone()));
    tokio::spawn(eomara_core::host::renew_extensions(app.clone()));
    tracing::info!(
        event = "started",
        "Eomara AI runs at http://localhost:{port}/app/"
    );
    if !app.llm.up().await {
        tracing::warn!(
            event = "ollama_down",
            "Ollama does not answer at {}",
            app.llm.ollama
        );
    }
    if let Some(at) = app.cfg.lan.clone() {
        // The app on this computer has to work also when the network part does not.
        match eomara_core::lan::Lan::open(
            (at.bind, at.port).into(),
            &app.cfg.data.join("tls"),
            &at.name,
        )
        .await
        {
            Ok(l) => {
                tracing::info!(
                    event = "lan_open",
                    "Phones on this network can use https://{}:{}/app/",
                    at.name,
                    at.port
                );
                let r = server::router(app.clone())
                    .into_make_service_with_connect_info::<eomara_core::lan::Peer>();
                tokio::spawn(async move { axum::serve(l, r).await });
            }
            Err(e) => tracing::warn!(event = "lan_failed", "{}", e.msg),
        }
    }
    let stop = app.clone();
    axum::serve(listen, server::router(app.clone()))
        .with_graceful_shutdown(async move {
            let term = async {
                #[cfg(unix)]
                if let Ok(mut t) =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                {
                    t.recv().await;
                    return;
                }
                std::future::pending::<()>().await;
            };
            // The desktop app holds the other end of a pipe. It closes when that app ends, also when it crashes.
            let owner = async {
                if std::env::var_os("EOMARA_OWNED").is_none() {
                    return std::future::pending().await;
                }
                let mut nothing = [0; 1];
                while matches!(tokio::io::AsyncReadExt::read(&mut tokio::io::stdin(), &mut nothing).await, Ok(n) if n > 0) {}
            };
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, () = term => {}, () = owner => {} }
            tracing::info!(event = "stopping", "stopping");
            stop.stopping.store(true, Ordering::Relaxed);
            stop.gens.cancel_all(); // what was written so far is saved
            stop.runs.cancel_all();
            stop.ears.stop().await;
            tokio::spawn(async {
                tokio::time::sleep(Duration::from_secs(5)).await;
                std::process::exit(0);
            });
        })
        .await
        .map_err(|e| e.to_string())?;
    app.llm.trace.flush().await;
    Ok(())
}
