//! Newer versions of the desktop app. The engine looks for a release and downloads it. The desktop app puts it in place, because
//! only that can end and start itself. Nothing is downloaded before the owner presses the button.
use crate::{
    app::S,
    auth::User,
    err::{ApiError, R, bad},
    host::Here,
    llm::s,
};
use axum::{Json, extract::State};
use futures::StreamExt;
use serde_json::{Value, json};
use sha2::Digest;
use std::{path::PathBuf, sync::Mutex, time::Duration};

pub const RELEASES: &str = "https://api.github.com/repos/ekanatha-urivakili/eomaraai/releases";
const FILES: &str = "https://github.com/ekanatha-urivakili/eomaraai/releases/download/";
const PAGES: &str = "https://github.com/ekanatha-urivakili/eomaraai/releases/tag/";
/// The folder in the data of the app where a download lies until the desktop app has taken it.
pub const FOLDER: &str = "updates";
const MOST: u64 = 500 << 20;

pub type Version = (u64, u64, u64);
/// `1.2.3` or `v1.2.3`, and nothing else: the text becomes part of an address and of a file name.
pub fn version(t: &str) -> Option<Version> {
    let mut n = t
        .strip_prefix('v')
        .unwrap_or(t)
        .split('.')
        .map(|p| match p {
            "" => None,
            p if p.len() > 6 || !p.bytes().all(|c| c.is_ascii_digit()) => None,
            p => p.parse().ok(),
        });
    let v = (n.next()??, n.next()??, n.next()??);
    n.next().is_none().then_some(v)
}
fn current() -> Version {
    version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

/// How this engine can be renewed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Place {
    /// It was started from a terminal or from source: there is no app to put in place.
    #[default]
    Elsewhere,
    /// The desktop app started it, and can replace itself.
    App,
    /// The desktop app started it from a disk image or a folder that it cannot write in.
    Fixed,
}
impl Place {
    /// What the desktop app says about itself when it starts the engine.
    pub fn from_word(w: Option<&str>) -> Self {
        match w {
            Some("yes") => Self::App,
            Some("fixed") => Self::Fixed,
            _ => Self::Elsewhere,
        }
    }
    fn word(self) -> &'static str {
        match self {
            Self::App => "yes",
            Self::Fixed => "fixed",
            Self::Elsewhere => "no",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Asset {
    name: String,
    url: String,
    size: u64,
    sha256: String,
}
#[derive(Clone, Debug, PartialEq)]
struct Found {
    version: Version,
    tag: String,
    asset: Option<Asset>,
}
impl Found {
    fn name(&self) -> String {
        let (a, b, c) = self.version;
        format!("{a}.{b}.{c}")
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Idle,
    /// How much of a hundred is here.
    Loading(u8),
    /// The download is complete, and something still works that a restart would cut off.
    Waiting,
    /// The desktop app has it now.
    Handed,
}
#[derive(Default)]
struct Now {
    checked: Option<String>,
    found: Option<Found>,
    error: String,
    /// Why the desktop app could not put a version in place. It stays until the next try.
    problem: String,
    step: Step,
}
#[derive(Default)]
pub struct Updates(Mutex<Now>);

/// The installer for this kind of computer, as the workflow `installers.yml` names it.
fn installer() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("EomaraAI-macOS-arm64.dmg")
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        Some("EomaraAI-Windows-x64-setup.exe")
    } else {
        None
    }
}
/// Reads what GitHub says about the newest release. `files` is where its files have to be.
fn read(v: &Value, wanted: Option<&str>, files: &str) -> Option<Found> {
    let tag = s(&v["tag_name"]);
    let version = version(&tag)?;
    if v["draft"] == true || v["prerelease"] == true {
        return None;
    }
    let asset = v["assets"].as_array().into_iter().flatten().find_map(|a| {
        let name = s(&a["name"]);
        let url = s(&a["browser_download_url"]);
        let sha256 = s(&a["digest"]).strip_prefix("sha256:")?.to_lowercase();
        let size = a["size"].as_u64()?;
        (Some(name.as_str()) == wanted
            && url == format!("{files}{tag}/{name}")
            && sha256.len() == 64
            && sha256.bytes().all(|c| c.is_ascii_hexdigit())
            && (1..=MOST).contains(&size))
        .then_some(Asset {
            name,
            url,
            size,
            sha256,
        })
    });
    Some(Found {
        version,
        tag,
        asset,
    })
}
fn client(test: bool) -> R<reqwest::Client> {
    // GitHub sends a download on to its file server. It must not lead anywhere else.
    let follow = reqwest::redirect::Policy::custom(move |a| {
        let host = a.url().host_str().unwrap_or("");
        let theirs = a.url().scheme() == "https"
            && (host == "github.com" || host.ends_with(".githubusercontent.com"));
        if a.previous().len() < 5 && (theirs || test) {
            a.follow()
        } else {
            a.stop()
        }
    });
    reqwest::Client::builder()
        .redirect(follow)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .user_agent("EomaraAI")
        .build()
        .map_err(crate::err::internal)
}
/// Where to ask, and where the files have to be. A test has both on this computer.
fn places(app: &S) -> R<(String, String, bool)> {
    match app.cfg.updates.as_deref() {
        None => Err(ApiError::new(409, "Looking for updates is switched off.")),
        Some(RELEASES) => Ok((format!("{RELEASES}/latest"), FILES.into(), false)),
        Some(own) => Ok((format!("{own}/latest"), format!("{own}/download/"), true)),
    }
}
async fn ask(app: &S) -> R<Option<Found>> {
    let (at, files, test) = places(app)?;
    let r = client(test)?
        .get(at)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|_| ApiError::new(502, "GitHub did not answer. Try again later."))?;
    if r.status() == 404 {
        return Ok(None); // there is no release yet
    }
    if !r.status().is_success() {
        let n = r.status().as_u16();
        return Err(ApiError::new(
            502,
            format!("GitHub answered with status {n}. Try again later."),
        ));
    }
    let v: Value = r
        .json()
        .await
        .map_err(|_| ApiError::new(502, "The answer of GitHub could not be read."))?;
    Ok(read(&v, installer(), &files))
}
pub async fn look(app: &S) -> R<()> {
    let r = ask(app).await;
    let mut n = app.updates.0.lock().unwrap();
    n.checked = Some(crate::db::now());
    match r {
        Ok(found) => {
            // What is being installed stays what it is.
            if n.step == Step::Idle {
                n.found = found;
            }
            n.error.clear();
            Ok(())
        }
        Err(e) => {
            n.error = e.msg.clone();
            Err(e)
        }
    }
}
/// Whether the engine looks by itself. The owner can switch that off under Settings, Updates.
fn by_itself(app: &S) -> bool {
    app.cfg.updates.is_some() && crate::prefs::desktop(app)["updates"] != false
}
/// Looks soon after the start and then every six hours.
pub async fn clock(app: S) {
    take_problem(&app);
    let _ = tokio::fs::remove_dir_all(folder(&app)).await; // what an earlier update left
    tokio::time::sleep(Duration::from_secs(10)).await;
    loop {
        if by_itself(&app)
            && let Err(e) = look(&app).await
        {
            tracing::info!(event = "update_check_failed", "{}", e.msg);
        }
        tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
    }
}
fn folder(app: &S) -> PathBuf {
    app.cfg.data.join(FOLDER)
}
/// The desktop app leaves a line in the folder when it could not put the new version in place.
fn take_problem(app: &S) {
    let Ok(p) = std::fs::read_to_string(folder(app).join("problem.txt")) else {
        return;
    };
    let _ = std::fs::remove_dir_all(folder(app));
    let mut n = app.updates.0.lock().unwrap();
    n.step = Step::Idle;
    n.problem = crate::guard::clip(p.trim(), 300);
}
fn shown(app: &S) -> Value {
    take_problem(app);
    let n = app.updates.0.lock().unwrap();
    let newer = n.found.as_ref().filter(|f| f.version > current());
    json!({
        "current": env!("CARGO_PKG_VERSION"),
        "latest": n.found.as_ref().map(Found::name),
        "newer": newer.is_some(),
        "page": newer.map(|f| format!("{PAGES}{}", f.tag)),
        // Without a file for this computer, or without its checksum, only the page is offered.
        "install": if newer.is_some_and(|f| f.asset.is_none()) { "no" } else { app.cfg.place.word() },
        "size": newer.and_then(|f| f.asset.as_ref()).map(|a| a.size),
        "auto": by_itself(app), "possible": app.cfg.updates.is_some(),
        "checked_at": n.checked, "error": if n.problem.is_empty() { &n.error } else { &n.problem },
        "step": match n.step { Step::Idle => "idle", Step::Loading(_) => "loading", Step::Waiting => "waiting", Step::Handed => "installing" },
        "percent": match n.step { Step::Loading(p) => p, Step::Idle => 0, _ => 100 },
    })
}
pub async fn state(State(app): State<S>, u: User) -> R<Json<Value>> {
    u.admin()?;
    Ok(Json(shown(&app)))
}
pub async fn check(State(app): State<S>, _: Here) -> R<Json<Value>> {
    look(&app).await?;
    Ok(Json(shown(&app)))
}
/// Downloads the newest version, and hands it to the desktop app.
pub async fn install(State(app): State<S>, Here(u): Here) -> R<Json<Value>> {
    match app.cfg.place {
        Place::App => {}
        Place::Fixed => {
            return Err(bad(
                "The app cannot replace itself where it is. Move Eomara AI to the Applications folder, and start it from there.",
            ));
        }
        Place::Elsewhere => {
            return Err(bad(
                "This engine was not started by the desktop app. Download the new version from its page.",
            ));
        }
    }
    let (found, asset) = {
        let mut n = app.updates.0.lock().unwrap();
        if n.step != Step::Idle {
            return Err(ApiError::new(409, "The update is already on its way."));
        }
        let f = n
            .found
            .clone()
            .filter(|f| f.version > current())
            .ok_or_else(|| ApiError::new(409, "There is no newer version."))?;
        let a = f
            .asset
            .clone()
            .ok_or_else(|| bad("This version has no installer for this computer."))?;
        n.step = Step::Loading(0);
        n.error.clear();
        n.problem.clear();
        (f, a)
    };
    app.audit(&u.id, "update.install", None, None, Some(&found.name()));
    let on = app.clone();
    tokio::spawn(async move {
        if let Err(e) = fetch(&on, &found, &asset).await {
            tracing::warn!(event = "update_failed", "{}", e.msg);
            let _ = tokio::fs::remove_dir_all(folder(&on)).await;
            let mut n = on.updates.0.lock().unwrap();
            n.step = Step::Idle;
            n.error = e.msg;
        }
    });
    Ok(Json(shown(&app)))
}
/// Something that a restart would cut off.
fn busy(app: &S) -> bool {
    app.gens.running() > 0 || app.runs.any() || app.teams.any() || app.pilot.now.id().is_some()
}
async fn fetch(app: &S, found: &Found, a: &Asset) -> R<()> {
    use tokio::io::AsyncWriteExt;
    let lost = |_| ApiError::new(502, "The download was cut off. Try again.");
    let step = |s: Step| app.updates.0.lock().unwrap().step = s;
    let dir = folder(app);
    let _ = tokio::fs::remove_dir_all(&dir).await;
    tokio::fs::create_dir_all(&dir).await?;
    let r = client(places(app)?.2)?
        .get(&a.url)
        .send()
        .await
        .map_err(lost)?;
    if !r.status().is_success() {
        return Err(ApiError::new(502, "The new version could not be read."));
    }
    let at = dir.join(&a.name);
    let mut file = tokio::fs::File::create(&at).await?;
    let (mut sum, mut n, mut body) = (sha2::Sha256::new(), 0u64, r.bytes_stream());
    while let Some(part) = body.next().await {
        let part = part.map_err(lost)?;
        n += part.len() as u64;
        if n > a.size {
            break;
        }
        sum.update(&part);
        file.write_all(&part).await?;
        step(Step::Loading((n * 100 / a.size) as u8));
    }
    file.sync_all().await?;
    drop(file); // Windows does not start a file that is still open
    if n != a.size || hex::encode(sum.finalize()) != a.sha256 {
        return Err(ApiError::new(
            502,
            "The download is not the file that was published, so it was thrown away.",
        ));
    }
    while busy(app) {
        step(Step::Waiting);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    // Written beside it and then moved, so that the desktop app never reads half a file.
    let note = json!({ "version": found.name(), "file": a.name });
    tokio::fs::write(dir.join("ready.new"), note.to_string()).await?;
    tokio::fs::rename(dir.join("ready.new"), dir.join("ready.json")).await?;
    step(Step::Handed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_are_numbers_and_compare_as_numbers() {
        assert_eq!(version("v1.10.0"), Some((1, 10, 0)));
        assert!(version("1.10.0") > version("1.9.9"));
        for wrong in [
            "",
            "1.2",
            "1.2.3.4",
            "1.2.3-beta",
            "1.2.x",
            "+1.2.3",
            "../1.2.3",
            "1..3",
        ] {
            assert_eq!(version(wrong), None, "{wrong}");
        }
        assert!(current() > (0, 0, 0));
    }
    #[test]
    fn only_a_file_of_this_repository_with_a_checksum_can_be_installed() {
        let name = "EomaraAI-macOS-arm64.dmg";
        let good = json!({ "tag_name": "2.0.0", "assets": [{ "name": name, "size": 5, "digest": format!("sha256:{}", "a".repeat(64)),
            "browser_download_url": format!("{FILES}2.0.0/{name}") }] });
        let read = |v: &Value| read(v, Some(name), FILES);
        assert!(read(&good).unwrap().asset.is_some());
        for (key, wrong) in [
            (
                "browser_download_url",
                json!("https://example.com/2.0.0/EomaraAI-macOS-arm64.dmg"),
            ),
            ("digest", Value::Null),
            ("digest", json!("sha256:abc")),
            ("size", json!(MOST + 1)),
            ("size", json!(0)),
            ("name", json!("other.dmg")),
        ] {
            let mut v = good.clone();
            v["assets"][0][key] = wrong.clone();
            let f = read(&v).expect("the version is still told");
            assert!(f.asset.is_none(), "{key} {wrong}");
        }
        for (key, wrong) in [
            ("draft", json!(true)),
            ("prerelease", json!(true)),
            ("tag_name", json!("nightly")),
        ] {
            let mut v = good.clone();
            v[key] = wrong;
            assert!(read(&v).is_none(), "{key}");
        }
    }
    #[test]
    fn only_the_desktop_app_can_be_replaced() {
        assert_eq!(Place::from_word(Some("yes")), Place::App);
        assert_eq!(Place::from_word(Some("fixed")), Place::Fixed);
        assert_eq!(Place::from_word(None), Place::Elsewhere);
        assert_eq!(Place::from_word(Some("1")), Place::Elsewhere);
    }
}
