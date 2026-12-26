//! Speech for Pilot. The speech model stays in memory for a while after it was used, in place of a new start for each sentence.
//! It runs on this computer, on an address that only this computer reaches and below a path that nobody else is told.
use crate::media::Temp;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

/// It goes out of the memory after this long without a word.
const STAYS: Duration = Duration::from_secs(300);
struct Server {
    child: tokio::process::Child,
    base: String,
    used: Instant,
    /// The program wants a folder with pages to serve. This one is empty.
    _public: Temp,
}
#[derive(Clone, Default)]
pub struct Ears(Arc<Mutex<Option<Server>>>);

impl Ears {
    /// Stops any resident whisper-server and waits for it to exit so its temp folder is cleaned up cleanly.
    pub async fn stop(&self) {
        let old = self.0.lock().await.take();
        if let Some(mut srv) = old {
            let _ = srv.child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(3), srv.child.wait()).await;
        }
    }
    /// The words of a recording, or nothing when this way does not work here. Then the caller starts the program for one sentence.
    pub async fn hear(
        &self,
        program: &Path,
        model: &Path,
        hint: &str,
        wav: &[u8],
    ) -> Option<String> {
        let mut s = self.0.lock().await;
        if let Some(x) = s.as_mut()
            && x.child.try_wait().map_or(true, |e| e.is_some())
            && let Some(mut old) = s.take()
        {
            let _ = old.child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(2), old.child.wait()).await;
        }
        if s.is_none() {
            *s = Some(begin(program, model).await?);
            self.forget_later();
        }
        let x = s.as_mut()?;
        x.used = Instant::now();
        let form = reqwest::multipart::Form::new()
            .part(
                "file",
                reqwest::multipart::Part::bytes(wav.to_vec()).file_name("a.wav"),
            )
            .text("response_format", "json")
            .text("temperature", "0")
            .text("prompt", hint.to_string());
        let sent = http()?
            .post(format!("{}/inference", x.base))
            .multipart(form)
            .timeout(Duration::from_secs(60))
            .send()
            .await;
        let text = match sent {
            Ok(r) if r.status().is_success() => r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v["text"].as_str().map(str::to_string)),
            _ => None,
        };
        if text.is_none()
            && let Some(mut old) = s.take()
        {
            let _ = old.child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(2), old.child.wait()).await;
        }
        text
    }
    fn forget_later(&self) {
        let me = self.0.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(20)).await;
                let mut s = me.lock().await;
                match s.as_ref() {
                    Some(x) if x.used.elapsed() < STAYS => {}
                    _ => {
                        if let Some(mut old) = s.take() {
                            let _ = old.child.start_kill();
                            let _ = tokio::time::timeout(Duration::from_secs(2), old.child.wait())
                                .await;
                        }
                        return;
                    }
                }
            }
        });
    }
}
fn http() -> Option<reqwest::Client> {
    // Never through a proxy: the recording stays on this computer.
    reqwest::Client::builder().no_proxy().build().ok()
}
/// The program that stays, which comes with the one for single recordings.
pub fn server_beside(cli: &Path) -> Option<PathBuf> {
    let p = cli.with_file_name(format!("whisper-server{}", std::env::consts::EXE_SUFFIX));
    p.is_file().then_some(p)
}
async fn begin(program: &Path, model: &Path) -> Option<Server> {
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .ok()?
        .port();
    let path = format!("/{}", hex::encode(crate::keys::random::<16>()));
    let public = Temp(std::env::temp_dir().join(format!("eomara-{}", crate::db::new_id())));
    std::fs::create_dir_all(&public.0).ok()?;
    let mut cmd = tokio::process::Command::new(program);
    crate::tools::no_window(&mut cmd);
    let mut child = cmd
        .args(["--host", "127.0.0.1", "--port", &port.to_string()])
        .args(["--request-path", &path, "-l", "auto", "-nt", "-sns"])
        .arg("--public")
        .arg(&public.0)
        .arg("-m")
        .arg(model)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    let base = format!("http://127.0.0.1:{port}{path}");
    let (client, begun) = (http()?, Instant::now());
    while begun.elapsed() < Duration::from_secs(20) {
        if child.try_wait().map_or(true, |e| e.is_some()) {
            return None;
        }
        // Any answer means that the model is loaded: before that, nobody listens on the port.
        let r = client
            .get(format!("{base}/"))
            .timeout(Duration::from_secs(2));
        if r.send().await.is_ok() {
            return Some(Server {
                child,
                base,
                used: Instant::now(),
                _public: public,
            });
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    None
}
