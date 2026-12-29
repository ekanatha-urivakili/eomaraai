//! Everything the engine shares between requests.
use crate::{
    chat::Gens,
    db::{Db, new_id, now},
    err::R,
    keys::{self, SealBox},
    llm::Llm,
    logs::LogRing,
};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

/// The https address on the own network, such as `https://my-mac.local:5343`.
#[derive(Clone)]
pub struct LanAt {
    pub name: String,
    pub port: u16,
    /// Every network of this computer, unless one address is given.
    pub bind: std::net::IpAddr,
}
/// The host and the port of an https address, without a path.
fn https(url: &str) -> Option<(String, u16)> {
    let u = url::Url::parse(url.trim()).ok()?;
    let host = u.host_str()?.to_lowercase();
    (u.scheme() == "https" && u.path() == "/" && host.contains('.'))
        .then(|| (host, u.port().unwrap_or(443)))
}

pub struct Config {
    pub port: u16,
    pub data: PathBuf,
    pub ollama: String,
    pub model: String,
    pub hosts: Vec<String>,
    pub web: Option<PathBuf>,
    pub engine: Option<PathBuf>,
    pub whisper: PathBuf,
    /// The model for speech. It lies beside the pictures' models, but works without the picture engine.
    pub speech: PathBuf,
    pub engine_port: u16,
    /// An own `sd-server`, in place of the picture engine that this app starts. It makes pictures only.
    pub images_url: Option<String>,
    /// A stand-in for the video engine on this computer, for tests.
    pub videos_url: Option<String>,
    /// Joins the clips of a longer video.
    pub ffmpeg: PathBuf,
    pub lan: Option<LanAt>,
    /// The host name of a Cloudflare Tunnel.
    pub tunnel: Option<String>,
    /// A stand-in for Buffer on this computer, for tests.
    pub buffer: Option<String>,
    /// A stand-in for GitHub on this computer, for tests.
    pub github: Option<String>,
    /// The program of GitHub, whose sign-in can be used in place of a token.
    pub gh: PathBuf,
    /// Where repositories from GitHub are downloaded to.
    pub repos: PathBuf,
    pub smtp: Option<String>,
    pub mail_from: String,
    /// The page of a local mail catcher such as Mailpit, for a link in the app.
    pub mailbox: Option<String>,
    /// An OpenTelemetry collector. Nothing is sent without it.
    pub otlp: Option<String>,
    /// Where newer versions are listed. None: never look.
    pub updates: Option<String>,
    /// Whether the desktop app started this engine, and can replace itself.
    pub place: crate::updates::Place,
}
/// The home folder of the person.
pub fn home() -> PathBuf {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map_or_else(|| ".".into(), PathBuf::from)
}
/// Where the media engine and models are kept without `EOMARA_ENGINE`.
pub fn default_engine() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").filter(|d| cfg!(windows) && !d.is_empty());
    engine_in(local.map(PathBuf::from), &home())
}
/// Engines at an earlier place are used there and not moved: those of the earlier app, which can still be in use,
/// and on Windows those from before it had a place of its own.
fn engine_in(local: Option<PathBuf>, home: &Path) -> PathBuf {
    let support = home.join("Library/Application Support");
    let earlier = [support.join("Eomara AI"), support.join("EminentAI")];
    let now = local.map_or_else(|| earlier[0].clone(), |d| d.join("EomaraAI").join("engine"));
    if now.exists() {
        return now;
    }
    earlier.into_iter().find(|p| p.exists()).unwrap_or(now)
}
/// Where everything is kept without `EOMARA_DATA`.
pub fn default_data() -> PathBuf {
    match std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows)) {
        Some(d) => PathBuf::from(d).join("EomaraAI").join("data"),
        None => home().join(".local/share/eomara"),
    }
}
/// Where a program for media is: on the path, or where Homebrew puts it, which an app that starts by itself does not see.
fn media_program(name: &str) -> PathBuf {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()])
        .map(|d| d.join(&name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("/opt/homebrew/bin").join(&name))
}
impl Config {
    /// Where the app is on this very computer. Some things work only there.
    pub fn local_url(&self) -> String {
        format!("http://localhost:{}", self.port)
    }
    /// Whether the app may be opened under this name. Others are refused, which stops DNS rebinding.
    pub fn knows(&self, host: &str) -> bool {
        self.hosts.iter().any(|h| h == host)
            || self.lan.as_ref().is_some_and(|l| l.name == host)
            || self.tunnel.as_deref() == Some(host)
    }
    pub fn from_env() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        let engine = var("EOMARA_ENGINE")
            .map(PathBuf::from)
            .unwrap_or_else(default_engine);
        let port = var("EOMARA_PORT")
            .and_then(|p| p.parse().ok())
            .unwrap_or(5310);
        let lan = var("EOMARA_LAN_URL")
            .and_then(|u| https(&u))
            .map(|(name, port)| LanAt {
                name,
                port,
                bind: var("EOMARA_LAN_BIND")
                    .and_then(|b| b.parse().ok())
                    .unwrap_or(std::net::Ipv4Addr::UNSPECIFIED.into()),
            });
        Self {
            lan,
            tunnel: var("EOMARA_TUNNEL_URL")
                .and_then(|u| https(&u))
                .map(|x| x.0),
            images_url: var("EOMARA_IMAGE_URL")
                .map(|u| u.trim().trim_end_matches('/').to_string())
                .filter(|u| u.starts_with("http://") || u.starts_with("https://")),
            port,
            data: var("EOMARA_DATA")
                .map(PathBuf::from)
                .unwrap_or_else(default_data),
            ollama: var("OLLAMA_URL")
                .unwrap_or_else(|| "http://127.0.0.1:11434".into())
                .trim_end_matches('/')
                .into(),
            model: var("EOMARA_MODEL").unwrap_or_else(|| "qwen3.5:4b".into()),
            hosts: var("EOMARA_HOSTS")
                .map(|h| {
                    h.split(',')
                        .map(|x| x.trim().to_lowercase())
                        .filter(|x| !x.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            web: var("EOMARA_WEB").map(PathBuf::from),
            speech: engine.join("models/whisper/ggml-small-q5_1.bin"),
            engine: engine
                .join(if cfg!(windows) {
                    "bin/sd-server.exe"
                } else {
                    "bin/sd-server"
                })
                .is_file()
                .then_some(engine),
            whisper: var("EOMARA_WHISPER")
                .map(PathBuf::from)
                .unwrap_or_else(|| media_program("whisper-cli")),
            ffmpeg: var("EOMARA_FFMPEG")
                .map(PathBuf::from)
                .unwrap_or_else(|| media_program("ffmpeg")),
            videos_url: None,
            engine_port: port.saturating_add(2),
            otlp: var("EOMARA_OTLP_URL"),
            // `off`, or a stand-in on this computer for tests. Anything else could send a stranger's program.
            updates: match var("EOMARA_UPDATES_URL").as_deref().map(str::trim) {
                None => Some(crate::updates::RELEASES.into()),
                Some(u) if u.starts_with("http://127.0.0.1:") => {
                    Some(u.trim_end_matches('/').into())
                }
                Some(_) => None,
            },
            place: crate::updates::Place::from_word(var("EOMARA_REPLACEABLE").as_deref()),
            buffer: var("EOMARA_BUFFER_URL")
                .map(|b| b.trim_end_matches('/').to_string())
                .filter(|b| {
                    b.starts_with("http://127.0.0.1:") || b.starts_with("http://localhost:")
                }),
            github: var("EOMARA_GITHUB_URL")
                .map(|b| b.trim_end_matches('/').to_string())
                .filter(|b| {
                    b.starts_with("http://127.0.0.1:") || b.starts_with("http://localhost:")
                }),
            gh: var("EOMARA_GH").map_or_else(crate::github::program, PathBuf::from),
            repos: var("EOMARA_REPOS")
                .map_or_else(|| crate::app::home().join("Eomara projects"), PathBuf::from),
            smtp: var("EOMARA_SMTP_URL"),
            mailbox: var("EOMARA_MAILBOX_URL").filter(|b| {
                b.starts_with("http://127.0.0.1:") || b.starts_with("http://localhost:")
            }),
            mail_from: var("EOMARA_MAIL_FROM")
                .unwrap_or_else(|| "Eomara AI <eomara@localhost>".into()),
        }
    }
}

pub struct App {
    pub cfg: Config,
    pub db: Arc<Db>,
    pub seal: Arc<SealBox>,
    pub llm: Llm,
    pub gens: Gens,
    pub logs: LogRing,
    pub runs: crate::agents::Runs,
    pub teams: crate::teams::Teams,
    pub missions: crate::missions::Missions,
    pub limits: crate::auth::Limits,
    pub buffer: crate::buffer::Buffer,
    pub sign_ins: crate::mcp_auth::SignIns,
    pub pulls: crate::models::Pulls,
    pub reading: crate::knowledge::Reading,
    pub pilot: crate::pilot::Pilot,
    pub ears: crate::ears::Ears,
    pub updates: crate::updates::Updates,
    pub started: Instant,
    pub cli_token: String,
    pub stopping: AtomicBool,
}
pub type S = Arc<App>;

impl App {
    pub fn start(cfg: Config, logs: LogRing) -> R<S> {
        std::fs::create_dir_all(&cfg.data)?;
        keys::only_owner(&cfg.data)?;
        let db = Db::open(&cfg.data.join("eomara.db"))?;
        let seal = SealBox::open(&cfg.data)?;
        let cli_token = keys::private_file(&cfg.data.join("cli.token"), keys::token)?;
        Self::build(cfg, logs, db, seal, cli_token)
    }
    /// An engine that keeps nothing on disk, for tests.
    pub fn in_memory(cfg: Config) -> R<S> {
        Self::build(
            cfg,
            LogRing::default(),
            Db::memory()?,
            SealBox::random(),
            keys::token(),
        )
    }

    fn build(cfg: Config, logs: LogRing, db: Db, seal: SealBox, cli_token: String) -> R<S> {
        let (db, seal) = (Arc::new(db), Arc::new(seal));
        // Work that a stop of the engine cut off cannot go on: it says so instead of looking busy for ever.
        db.exec("UPDATE runs SET state='halted', halt_reason='The engine was restarted.', pending=NULL WHERE state NOT IN ('done','halted')", [])?;
        crate::teams::after_a_restart(&db)?;
        db.exec("UPDATE reviews SET status='failed', error='The engine was restarted.', finished_at=?1 WHERE status='running'", [now()])?;
        crate::missions::after_a_restart(&db)?;
        db.exec("DELETE FROM sessions WHERE expires_at < ?1", [now()])?;
        db.exec("DELETE FROM pairing_codes WHERE expires_at < ?1", [now()])?;
        crate::auth::ensure_local_profile(&db)?;
        db.exec(
            "DELETE FROM idempotency WHERE created_at < ?1",
            [crate::db::after(-86400)],
        )?;
        db.exec("DELETE FROM github WHERE expires_at<=?1", [now()])?;
        let trace = crate::trace::Tracer::new(cfg.otlp.as_deref());
        let llm = Llm::new(
            cfg.ollama.clone(),
            cfg.model.clone(),
            db.clone(),
            seal.clone(),
            trace,
        );
        Ok(Arc::new(Self {
            cfg,
            db,
            seal,
            llm,
            gens: Default::default(),
            logs,
            runs: Default::default(),
            teams: Default::default(),
            missions: Default::default(),
            limits: Default::default(),
            buffer: Default::default(),
            sign_ins: Default::default(),
            pulls: Default::default(),
            reading: Default::default(),
            pilot: Default::default(),
            ears: Default::default(),
            updates: Default::default(),
            started: Instant::now(),
            cli_token,
            stopping: AtomicBool::new(false),
        }))
    }
    pub fn audit(
        &self,
        user: &str,
        action: &str,
        agent: Option<&str>,
        decision: Option<&str>,
        detail: Option<&str>,
    ) {
        let _ = self.db.exec("INSERT INTO audit(user_id,time,action,agent,decision,detail) VALUES(?1,?2,?3,?4,?5,?6)", (user, now(), action, agent, decision, detail));
    }
    pub fn notify(
        &self,
        user: &str,
        kind: &str,
        title: &str,
        body: &str,
        resource: Option<(&str, &str)>,
    ) {
        let _ = self.db.exec("INSERT INTO notifications(id,user_id,title,body,kind,resource_type,resource_id,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            (new_id(), user, title, body.chars().take(500).collect::<String>(), kind, resource.map(|r| r.0), resource.map(|r| r.1), now()));
    }
    pub fn settings(&self, user: &str) -> Value {
        self.db
            .text("SELECT settings FROM users WHERE id=?1", [user])
            .ok()
            .flatten()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| serde_json::json!({}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_engine_has_a_place_on_each_system_and_an_earlier_one_stays_in_use() {
        let dir = crate::media::Temp(std::env::temp_dir().join(format!("eomara-{}", new_id())));
        let (home, local) = (dir.0.join("home"), dir.0.join("local"));
        let support = home.join("Library/Application Support");
        let windows = local.join("EomaraAI").join("engine");
        assert_eq!(engine_in(Some(local.clone()), &home), windows);
        assert_eq!(engine_in(None, &home), support.join("Eomara AI"));
        for name in ["EminentAI", "Eomara AI"] {
            std::fs::create_dir_all(support.join(name)).unwrap();
            assert_eq!(engine_in(None, &home), support.join(name));
            assert_eq!(engine_in(Some(local.clone()), &home), support.join(name));
        }
        std::fs::create_dir_all(&windows).unwrap();
        assert_eq!(engine_in(Some(local), &home), windows);
    }
}
