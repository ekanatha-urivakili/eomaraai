//! `eomara doctor`: looks at every part and says what to do about it. It changes nothing.
use crate::{Res, t};
use eomara_core::{app::Config, media};
use serde_json::Value;
use std::{
    io::IsTerminal,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq)]
enum Is {
    Good,
    Off,
    Bad,
}
struct Report {
    color: bool,
    bad: usize,
}
impl Report {
    fn say(&mut self, is: Is, name: &str, text: &str) {
        let (mark, c) = match is {
            Is::Good => ("ok", 32),
            Is::Off => ("--", 2),
            Is::Bad => ("!!", 31),
        };
        if self.color {
            println!("\x1b[{c}m{mark}\x1b[0m  {name:<16} {text}");
        } else {
            println!("{mark}  {name:<16} {text}");
        }
        self.bad += usize::from(is == Is::Bad);
    }
    fn check(&mut self, good: bool, name: &str, yes: &str, no: &str) {
        self.say(
            if good { Is::Good } else { Is::Bad },
            name,
            if good { yes } else { no },
        );
    }
}
fn works(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
fn private(p: &Path) -> bool {
    #[cfg(unix)]
    return std::fs::metadata(p)
        .is_ok_and(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o077 == 0);
    #[cfg(not(unix))]
    p.exists() // it is in the profile folder, which other accounts cannot open
}
async fn get(http: &reqwest::Client, url: &str) -> Option<Value> {
    let r = http.get(url).send().await.ok()?;
    r.status().is_success().then_some(())?;
    Some(r.json().await.unwrap_or_default())
}

pub async fn run(cfg: &Config) -> Res<()> {
    let mut r = Report {
        color: std::io::stdout().is_terminal(),
        bad: 0,
    };
    let http = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|e| e.to_string())?;
    data(&mut r, cfg);
    let base = format!("http://127.0.0.1:{}", cfg.port);
    match get(&http, &format!("{base}/api/health")).await {
        Some(h) => {
            let same = t(&h["version"]) == env!("CARGO_PKG_VERSION");
            r.check(
                same,
                "Engine",
                &format!("runs at http://localhost:{}/app/", cfg.port),
                &format!(
                    "version {} runs, and this is {}. Restart it",
                    t(&h["version"]),
                    env!("CARGO_PKG_VERSION")
                ),
            );
            let page = http.get(format!("{base}/app/")).send().await;
            r.check(
                page.is_ok_and(|p| p.status().is_success()),
                "Web app",
                "is built",
                "is not built. Run ./start.sh",
            );
        }
        None => r.say(Is::Bad, "Engine", "does not run. Start it with ./start.sh"),
    }
    models(&mut r, cfg, &http).await;
    media(&mut r, cfg, &http).await;
    r.check(
        works("git", &["--version"]),
        "Git",
        "is installed",
        if cfg!(windows) {
            "is missing. Code reviews need it: https://git-scm.com/download/win"
        } else {
            "is missing. Code reviews need it: xcode-select --install"
        },
    );
    if cfg!(target_os = "macos") {
        r.check(
            Path::new("/usr/bin/sandbox-exec").exists(),
            "Sandbox",
            "commands of agents run in it",
            "is missing, so commands of agents are not fenced in",
        );
    }
    match (&cfg.smtp, &cfg.mailbox) {
        (None, _) => r.say(
            Is::Off,
            "Mail",
            "is off. For a local mailbox: sh scripts/mail.sh on",
        ),
        (Some(_), Some(box_)) => {
            let up = get(&http, &format!("{box_}/readyz")).await.is_some();
            r.check(
                up,
                "Mail",
                &format!("goes to Mailpit, {box_}"),
                "Mailpit does not answer. Run: sh scripts/mail.sh on",
            );
        }
        (Some(_), None) => r.say(Is::Good, "Mail", "goes to your mail server"),
    }
    phone(&mut r, cfg);
    println!(
        "\n{}",
        match r.bad {
            0 => "Everything that is set up works.".into(),
            1 => "One thing needs attention.".into(),
            n => format!("{n} things need attention."),
        }
    );
    if r.bad > 0 {
        std::process::exit(1);
    }
    Ok(())
}
fn data(r: &mut Report, cfg: &Config) {
    let file = cfg.data.join("eomara.db");
    if !file.exists() {
        r.say(
            Is::Off,
            "Data",
            &format!("{} is made at the first start", cfg.data.display()),
        );
        return;
    }
    r.check(
        private(&cfg.data),
        "Data",
        &format!("{}, only for you", cfg.data.display()),
        &format!(
            "other users can look into it. Run: chmod 700 '{}'",
            cfg.data.display()
        ),
    );
    r.check(
        eomara_core::db::healthy(&file),
        "Database",
        "is whole",
        "is damaged. Stop the engine and put a backup of eomara.db in its place",
    );
    let left = eomara_core::work::left_over(&cfg.data);
    if !left.is_empty() {
        let mb = left
            .iter()
            .map(|l| l.bytes)
            .sum::<u64>()
            .div_ceil(1_000_000);
        let (n, are) = match left.len() {
            1 => ("1".into(), "is"),
            n => (n.to_string(), "are"),
        };
        // No fault: nothing is broken, and scripts look at the exit code.
        r.say(
            Is::Off,
            "Copies",
            &format!(
                "{n} {are} left over from tasks of agents, up to {mb} MB in {}. Look at them with: eomara team clean --left",
                eomara_core::work::copies(&cfg.data).display()
            ),
        );
    }
    for f in ["keys.env", "secret.key", "cli.token", "tunnel.token"] {
        let p = cfg.data.join(f);
        if p.exists() && !private(&p) {
            r.say(
                Is::Bad,
                "Secrets",
                &format!(
                    "{f} can be read by other users. Run: chmod 600 '{}'",
                    p.display()
                ),
            );
        }
    }
}
async fn models(r: &mut Report, cfg: &Config, http: &reqwest::Client) {
    let Some(v) = get(http, &format!("{}/api/tags", cfg.ollama)).await else {
        return r.say(
            Is::Bad,
            "Ollama",
            &format!(
                "does not answer at {}. Open Ollama, or install it from https://ollama.com",
                cfg.ollama
            ),
        );
    };
    let names: Vec<&str> = v["models"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| t(&m["name"]))
        .collect();
    r.say(
        Is::Good,
        "Ollama",
        &format!("runs, with {} models", names.len()),
    );
    let has = names
        .iter()
        .any(|n| *n == cfg.model || n.trim_end_matches(":latest") == cfg.model);
    r.check(
        has,
        "First model",
        &format!("{} is installed", cfg.model),
        &format!("{} is missing. Run: ollama pull {}", cfg.model, cfg.model),
    );
}
/// The script for the engines runs only on a Mac. Elsewhere the files are put in place by hand.
fn how_to_add(what: &str) -> String {
    if cfg!(target_os = "macos") {
        return format!("To add: bash scripts/engines.sh {what}");
    }
    let folder = eomara_core::app::default_engine();
    format!(
        "docs/STATUS.md lists the files for {what}. They go into the folder that EOMARA_ENGINE names, or {}",
        folder.display()
    )
}
async fn media(r: &mut Report, cfg: &Config, http: &reqwest::Client) {
    let names: Vec<String> = media::image_models(cfg)
        .iter()
        .map(|m| t(&m["name"]).to_string())
        .collect();
    if let Some(url) = &cfg.images_url {
        let up = http.get(url).send().await.is_ok();
        r.check(
            up,
            "Pictures",
            &format!("come from your server, {url}"),
            &format!("your server {url} does not answer"),
        );
    } else if names.is_empty() {
        r.say(
            Is::Off,
            "Pictures",
            &format!("are not set up. {}", how_to_add("flux")),
        );
    } else {
        r.say(Is::Good, "Pictures", &names.join(", "));
    }
    let (video, voice) = (media::has_video(cfg), media::can_hear(cfg));
    let is = |x: bool| if x { Is::Good } else { Is::Off };
    r.say(
        is(video),
        "GIFs and video",
        &if video {
            match media::longer_videos(cfg) {
                Ok(()) => format!("are ready, videos up to {} seconds", media::MAX_VIDEO_SECS),
                Err(e) => format!(
                    "are ready, videos up to {} seconds. {}",
                    media::CLIP_SECS,
                    e.msg
                ),
            }
        } else {
            format!("are not set up. {}", how_to_add("video"))
        },
    );
    r.say(
        is(voice),
        "Voice",
        &if voice {
            "is ready".to_string()
        } else {
            format!("is not set up. {}", how_to_add("voice"))
        },
    );
}
fn phone(r: &mut Report, cfg: &Config) {
    match &cfg.lan {
        None => r.say(
            Is::Off,
            "Phone at home",
            "is off. To use it: bash scripts/https.sh",
        ),
        Some(l) => {
            let crt: PathBuf = cfg.data.join("tls/server.crt");
            let openssl = if cfg!(unix) && Path::new("/usr/bin/openssl").is_file() {
                "/usr/bin/openssl"
            } else {
                "openssl"
            };
            let lasts = works(
                openssl,
                &[
                    "x509",
                    "-in",
                    &crt.to_string_lossy(),
                    "-noout",
                    "-checkend",
                    "604800",
                ],
            );
            r.check(
                lasts,
                "Phone at home",
                &format!("https://{}:{}/app/", l.name, l.port),
                "the certificate is missing or runs out within a week. Run: bash scripts/https.sh renew",
            );
        }
    }
    match &cfg.tunnel {
        None => r.say(
            Is::Off,
            "Tunnel",
            "is off. To use the app away from home, see docs/PHONE.md",
        ),
        Some(name) => {
            let up = works(
                "docker",
                &[
                    "exec",
                    "eomaraai-cloudflared-1",
                    "cloudflared",
                    "tunnel",
                    "--metrics",
                    "127.0.0.1:20241",
                    "ready",
                ],
            );
            r.check(
                up,
                "Tunnel",
                &format!("https://{name}/app/"),
                "is not connected. Run: bash scripts/tunnel.sh start",
            );
        }
    }
    if cfg.tunnel.is_some() {
        r.say(
            Is::Off,
            "New accounts",
            "can be made by everyone who reaches the tunnel, and they use your models and keys. Let only your own address in, with Cloudflare Access",
        );
    }
}
