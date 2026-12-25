//! Local models: which ones fit this computer and each kind of work, and getting or removing them through Ollama.
use crate::{
    app::S,
    auth::User,
    err::{ApiError, R, bad, gone},
    http::Body,
    llm::s,
};
use axum::{
    Json,
    extract::{Path, State},
};
use futures::StreamExt;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::Duration,
};
use tokio_util::sync::CancellationToken;

/// The kinds of work that can have a model of their own.
pub const WORK: [&str; 4] = ["coding", "review", "thinking", "design"];
struct Known {
    name: &'static str,
    /// Size of the download, in GB, as the Ollama library showed it in December 2026.
    gb: f64,
    /// Memory with which it runs well, in GB.
    needs: u64,
    good_for: &'static [&'static str],
    about: &'static str,
}
const KNOWN: [Known; 11] = [
    Known {
        name: "qwen3.5:4b",
        gb: 3.3,
        needs: 8,
        good_for: &["chat", "thinking"],
        about: "Small and quick. Reads pictures and uses tools.",
    },
    Known {
        name: "qwen3.5:9b",
        gb: 6.6,
        needs: 16,
        good_for: &["coding", "review", "thinking", "design"],
        about: "The best all-round choice for 16 GB of memory.",
    },
    Known {
        name: "gemma4:12b",
        gb: 8.0,
        needs: 16,
        good_for: &["design", "thinking", "review"],
        about: "Writes well and reads pictures, from Google. With 16 GB of memory, close other large apps.",
    },
    Known {
        name: "gemma4:26b",
        gb: 18.7,
        needs: 32,
        good_for: &["design", "thinking", "review"],
        about: "The larger Gemma, for long designs and hard questions.",
    },
    Known {
        name: "medgemma2:e4b",
        gb: 6.6,
        needs: 16,
        good_for: &["medical questions"],
        about: "Trained on medical texts and pictures. It does not replace a doctor.",
    },
    Known {
        name: "medgemma2:26b",
        gb: 18.7,
        needs: 32,
        good_for: &["medical questions"],
        about: "The larger medical Gemma. It does not replace a doctor.",
    },
    Known {
        name: "gpt-oss:20b",
        gb: 14.0,
        needs: 24,
        good_for: &["thinking", "review", "design"],
        about: "Strong at thinking in steps, from OpenAI, with open weights.",
    },
    Known {
        name: "devstral-small-2:24b",
        gb: 15.0,
        needs: 32,
        good_for: &["coding"],
        about: "Made for agents that change code, from Mistral.",
    },
    Known {
        name: "qwen3-coder:30b",
        gb: 19.0,
        needs: 32,
        good_for: &["coding", "review"],
        about: "Made for long coding tasks with tools.",
    },
    Known {
        name: "qwen3.5:35b",
        gb: 22.0,
        needs: 48,
        good_for: &["design", "thinking"],
        about: "For large designs, when there is memory for it.",
    },
    Known {
        name: "nomic-embed-text",
        gb: 0.3,
        needs: 8,
        good_for: &["search"],
        about: "Finds code and documents by meaning. It does not chat.",
    },
];

#[derive(Default)]
pub struct Pulls(Mutex<HashMap<String, Pull>>);
struct Pull {
    by: String,
    status: String,
    done: u64,
    total: u64,
    error: Option<String>,
    ended: bool,
    cancel: CancellationToken,
}

pub fn work_of(agent: &str) -> &'static str {
    match agent {
        "engineer" | "github-engineer" | "test-writer" | "refactorer" => "coding",
        "code-reviewer" | "security-auditor" => "review",
        "architect" => "design",
        _ => "thinking",
    }
}
/// The model that the person chose for a kind of work.
pub fn for_work(app: &S, user: &str, work: &str) -> Option<String> {
    app.settings(user)["preferences"]["work_models"][work]
        .as_str()
        .filter(|m| !m.is_empty())
        .map(str::to_string)
}

/// Whether a model of this size leaves enough memory for the system and other apps. It needs some more than its file has.
pub fn fits(bytes: u64, memory_gb: u64) -> bool {
    memory_gb == 0 || bytes as f64 * 1.2 / 1e9 <= memory_gb as f64 * 0.75
}
/// Whether it takes so much that it should not stay in memory for long.
pub fn heavy(bytes: u64, memory_gb: u64) -> bool {
    memory_gb > 0 && bytes as f64 * 1.2 / 1e9 > memory_gb as f64 * 0.4
}
/// The memory of this computer in GB. 0 when it cannot be told.
pub fn memory() -> u64 {
    static GB: LazyLock<u64> = LazyLock::new(|| {
        #[cfg(target_os = "macos")]
        let bytes = std::process::Command::new("/usr/sbin/sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .trim()
                    .parse::<u64>()
                    .ok()
            });
        #[cfg(target_os = "linux")]
        let bytes = std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| {
            t.lines()
                .next()?
                .split_whitespace()
                .nth(1)?
                .parse::<u64>()
                .ok()
                .map(|k| k * 1024)
        });
        #[cfg(windows)]
        let bytes = {
            use windows_sys::Win32::System::SystemInformation::{
                GlobalMemoryStatusEx, MEMORYSTATUSEX,
            };
            // SAFETY: the structure is zeroed and has its length set, as the call needs.
            unsafe {
                let mut m: MEMORYSTATUSEX = std::mem::zeroed();
                m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
                (GlobalMemoryStatusEx(&mut m) != 0).then_some(m.ullTotalPhys)
            }
        };
        #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
        let bytes: Option<u64> = None;
        // Windows and Linux report a little less than what is built in.
        bytes.map_or(0, |b| (b as f64 / (1u64 << 30) as f64).round() as u64)
    });
    *GB
}
/// A name of the Ollama library, or of Hugging Face. Other servers and models that run in a cloud are refused.
fn check(name: &str) -> R<()> {
    static OK: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^(hf\.co/[\w-][\w.-]*/)?([\w-][\w-]*/)?[\w][\w.-]*(:[\w][\w.-]*)?$")
            .expect("static")
    });
    if name.len() > 200 || name.contains("..") || !OK.is_match(name) {
        return Err(bad(
            "This is not a name of the Ollama library, such as qwen3.5:9b.",
        ));
    }
    if crate::llm::is_cloud(name) {
        return Err(bad(
            "This model runs on servers of Ollama, not on this computer.",
        ));
    }
    Ok(())
}

pub async fn local(State(app): State<S>, u: User) -> R<Json<Value>> {
    let (have, loaded) = tokio::join!(app.llm.sizes(), app.llm.loaded());
    let up = have.is_ok();
    let mut have = have.unwrap_or_default();
    let chosen = app.llm.switches();
    for m in &mut have {
        let (name, size) = (s(&m["name"]), m["size"].as_u64().unwrap_or(0));
        m["on"] = json!(app.llm.is_on(&name, size, &chosen));
        m["fits"] = json!(fits(size, memory()));
        m["loaded"] = json!(loaded.iter().any(|l| l.0 == name));
        m["about"] = json!(KNOWN.iter().find(|k| k.name == name).map(|k| k.about));
    }
    let gb = memory();
    let full = |n: &str| {
        if n.contains(':') {
            n.to_string()
        } else {
            format!("{n}:latest")
        }
    };
    let pulls: Vec<Value> = app.pulls.0.lock().unwrap().iter()
        .map(|(n, p)| json!({ "name": n, "status": p.status, "done": p.done, "total": p.total, "error": p.error, "ended": p.ended }))
        .collect();
    Ok(Json(json!({
        "up": up, "memory_gb": gb, "installed": have, "pulls": pulls, "can_manage": u.is_admin,
        "work": WORK, "work_models": app.settings(&u.id)["preferences"]["work_models"],
        "suggested": KNOWN.iter().map(|k| json!({
            "name": k.name, "gb": k.gb, "needs_gb": k.needs, "fits": gb == 0 || gb >= k.needs, "good_for": k.good_for, "about": k.about,
            "installed": have.iter().any(|h| h["name"] == full(k.name).as_str()),
        })).collect::<Vec<_>>(),
    })))
}
pub async fn pull(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.admin()?;
    let name = b.str("model").trim().to_string();
    check(&name)?;
    let cancel = CancellationToken::new();
    {
        let mut l = app.pulls.0.lock().unwrap();
        l.retain(|n, p| !p.ended && *n != name || (*n == name && !p.ended));
        if l.contains_key(&name) {
            return Err(ApiError::new(
                409,
                "This model is being downloaded already.",
            ));
        }
        if l.len() >= 3 {
            return Err(ApiError::new(
                429,
                "Three models are being downloaded. Wait for one to end.",
            ));
        }
        l.insert(
            name.clone(),
            Pull {
                by: u.id.clone(),
                status: "starting".into(),
                done: 0,
                total: 0,
                error: None,
                ended: false,
                cancel: cancel.clone(),
            },
        );
    }
    app.audit(&u.id, "model.pull", None, None, Some(&name));
    let a = app.clone();
    tokio::spawn(async move {
        let r = tokio::select! { biased; _ = cancel.cancelled() => Err(bad("Stopped. Ollama keeps the parts that it has, so the next try goes on from there.")), r = fetch(&a, &name) => r };
        a.llm.forget_lists();
        tracing::info!(
            event = "model_pull_ended",
            ok = r.is_ok(),
            "model download ended"
        );
        let mut by = String::new();
        if let Some(p) = a.pulls.0.lock().unwrap().get_mut(&name) {
            p.ended = true;
            p.error = r.as_ref().err().map(|e| e.msg.clone());
            by = p.by.clone();
        }
        if r.is_ok() {
            a.notify(
                &by,
                "model",
                "Model ready",
                &format!("{name} is on this computer now."),
                None,
            );
        }
    });
    Ok(Json(json!({ "ok": true })))
}
async fn fetch(app: &S, name: &str) -> R<()> {
    let r = app
        .llm
        .ollama_post(
            "/api/pull",
            &json!({ "model": name }),
            Duration::from_secs(6 * 3600),
        )
        .await?;
    let (mut stream, mut rest) = (r.bytes_stream(), Vec::<u8>::new());
    let mut layers: HashMap<String, (u64, u64)> = HashMap::new();
    let mut good = false;
    while let Some(part) = stream.next().await {
        rest.extend_from_slice(&part.map_err(|_| {
            ApiError::new(
                502,
                "The download was cut off. Try again, it goes on from there.",
            )
        })?);
        if rest.len() > 1 << 20 {
            return Err(ApiError::new(502, "Ollama sent something unexpected."));
        }
        while let Some(i) = rest.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = rest.drain(..=i).collect();
            let Ok(v) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            if let Some(e) = v["error"].as_str() {
                return Err(ApiError::new(
                    502,
                    format!("Ollama says: {}", crate::guard::clip(e, 300)),
                ));
            }
            let status = s(&v["status"]);
            good |= status == "success";
            if let Some(d) = v["digest"].as_str() {
                layers.insert(
                    d.into(),
                    (
                        v["completed"].as_u64().unwrap_or(0),
                        v["total"].as_u64().unwrap_or(0),
                    ),
                );
            }
            if let Some(p) = app.pulls.0.lock().unwrap().get_mut(name) {
                p.status = crate::guard::clip(&status, 80);
                (p.done, p.total) = layers.values().fold((0, 0), |a, l| (a.0 + l.0, a.1 + l.1));
            }
        }
    }
    if good {
        Ok(())
    } else {
        Err(ApiError::new(
            502,
            "The download ended too early. Try again, it goes on from there.",
        ))
    }
}
/// Switches a model on or off without deleting it. Off, no chat, agent or review can use it.
pub async fn switch(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.admin()?;
    let name = b.str("model");
    let on = b.0["on"].as_bool().ok_or_else(|| bad("Say on or off."))?;
    if !app
        .llm
        .sizes()
        .await?
        .iter()
        .any(|m| m["name"] == name.as_str())
    {
        return Err(gone("model"));
    }
    app.llm.switch(&name, on)?;
    app.audit(
        &u.id,
        if on { "model.on" } else { "model.off" },
        None,
        None,
        Some(&name),
    );
    if !on
        && let Some(_lane) = app.llm.try_take_lane()
        && app.llm.loaded().await.iter().any(|l| l.0 == name)
    {
        app.llm.unload_one(&name).await;
    }
    Ok(Json(json!({ "ok": true })))
}
/// Takes every model out of memory now, in place of some minutes after its last answer.
pub async fn free(State(app): State<S>, u: User) -> R<Json<Value>> {
    u.admin()?;
    let Some(_lane) = app.llm.try_take_lane() else {
        return Err(ApiError::new(
            409,
            "A model is working right now. Try again when it is done.",
        ));
    };
    app.llm.unload().await;
    Ok(Json(json!({ "ok": true })))
}
pub async fn stop(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.admin()?;
    match app.pulls.0.lock().unwrap().get(&b.str("model")) {
        Some(p) => p.cancel.cancel(),
        None => return Err(gone("download")),
    }
    Ok(Json(json!({ "ok": true })))
}
pub async fn delete(State(app): State<S>, u: User, Path(name): Path<String>) -> R<Json<Value>> {
    u.admin()?;
    check(&name)?;
    app.llm.ollama_delete(&name).await?;
    app.audit(&u.id, "model.delete", None, None, Some(&name));
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_names_of_the_library() {
        for n in [
            "qwen3.5:9b",
            "nomic-embed-text",
            "library/qwen3-coder:30b",
            "x/flux2-klein:4b",
            "hf.co/unsloth/Qwen3-GGUF:Q4_K_M",
        ] {
            assert!(check(n).is_ok(), "{n}");
        }
        for n in [
            "",
            "evil.com/a/b",
            "evil.com:8080/a",
            "http://evil.com/a",
            "../a",
            "a b",
            "gpt-oss:20b-cloud",
            "gemma4:cloud",
            "openai/gpt-5",
        ] {
            assert!(check(n).is_err(), "{n}");
        }
    }
    #[test]
    fn only_what_fits_is_on_by_itself() {
        let gb = |n: f64| (n * 1e9) as u64;
        assert!(fits(gb(8.0), 16) && heavy(gb(8.0), 16));
        assert!(!fits(gb(18.7), 16) && fits(gb(18.7), 32));
        assert!(!heavy(gb(4.1), 16));
        assert!(fits(gb(99.0), 0) && !heavy(gb(99.0), 0), "unknown memory");
        for k in KNOWN.iter() {
            assert!(fits(gb(k.gb), k.needs), "{}", k.name);
        }
    }
    #[test]
    fn every_suggestion_can_be_downloaded() {
        assert!(KNOWN.iter().all(|k| check(k.name).is_ok()));
        assert!(
            WORK.iter()
                .all(|w| KNOWN.iter().any(|k| k.good_for.contains(w)))
        );
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        assert!(memory() > 0);
    }
}
