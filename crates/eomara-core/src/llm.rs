//! One interface to three kinds of model: Ollama on this machine, Claude, and any server that speaks OpenAI Chat Completions.
//!
//! A model of Ollama has its plain name. A cloud model is `anthropic/<id>` or `openai/<id>`.
use crate::{
    db::{Db, now},
    effort::{self, By, Effort},
    err::{ApiError, R, bad},
    keys::SealBox,
};
use futures::StreamExt;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

#[derive(Clone, Debug, Default)]
pub struct Image {
    pub media_type: String,
    pub data: String,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}
#[derive(Clone, Debug, Default)]
pub struct Msg {
    pub role: &'static str, // user, assistant or tool
    pub content: String,
    pub images: Vec<Image>,
    pub calls: Vec<ToolCall>,
    pub call_id: String,
    pub tool: String,
    /// The provider's own blocks of an answer. Claude needs them back unchanged while it uses tools.
    pub raw: Option<Value>,
}
impl Msg {
    pub fn user(c: impl Into<String>) -> Self {
        Self {
            role: "user",
            content: c.into(),
            ..Default::default()
        }
    }
    pub fn assistant(c: impl Into<String>) -> Self {
        Self {
            role: "assistant",
            content: c.into(),
            ..Default::default()
        }
    }
}
#[derive(Clone, Debug)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub schema: Value,
}
#[derive(Clone, Debug, Default)]
pub struct Req {
    pub model: String,
    pub system: String,
    pub messages: Vec<Msg>,
    pub tools: Vec<ToolDef>,
    /// For apps that know only this switch. A level of effort goes before it.
    pub think: bool,
    pub effort: Option<Effort>,
    pub schema: Option<Value>,
    pub max_tokens: Option<u32>,
}
#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub text: String,
    pub thinking: String,
    pub calls: Vec<ToolCall>,
    pub raw: Option<Value>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub stop: String,
    /// The level that the model really worked with.
    pub effort: Option<Effort>,
}
pub enum Delta<'a> {
    Text(&'a str),
    Think(&'a str),
}
pub type OnDelta<'a> = &'a mut (dyn FnMut(Delta) + Send);

#[derive(Clone, Debug, Serialize)]
pub struct Installed {
    pub name: String,
    pub capabilities: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<&'static str>,
    /// The levels of effort it has, the one it uses by itself, and who makes them.
    pub efforts: Vec<Effort>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    pub effort_by: By,
    /// The most tokens of one answer, or 0 when that is not known.
    #[serde(skip)]
    pub output: u32,
    #[serde(skip)]
    pub context: usize,
    #[serde(skip)]
    pub thinks: &'static str,
    /// Bytes on disk, which is about what it takes in memory. 0 for a cloud model.
    #[serde(skip)]
    pub size: u64,
}

impl Installed {
    /// The level this model works with when that one is wanted.
    pub fn at(&self, wanted: Option<Effort>) -> Option<Effort> {
        wanted.and_then(|e| e.nearest(&self.efforts))
    }
    /// What it has to be told, because it has no such setting.
    pub fn told(&self, wanted: Option<Effort>) -> &'static str {
        self.at(wanted)
            .filter(|_| self.effort_by != By::Model)
            .map_or("", effort::guidance)
    }
    /// Whether it thinks before it answers.
    fn thinks_at(&self, r: &Req) -> bool {
        match self.at(r.effort) {
            None => r.think,
            // It decides itself how much, by the level.
            Some(_) if self.thinks == "adaptive" && self.effort_by == By::Model => true,
            Some(e) if self.thinks == "budget" => effort::budget(e) > 0,
            Some(e) => e >= Effort::High,
        }
    }
}

pub const CLOUD: [&str; 3] = ["anthropic", "openai", "gemini"];
pub fn split(model: &str) -> (&'static str, &str) {
    for p in CLOUD {
        if let Some(rest) = model.strip_prefix(p).and_then(|r| r.strip_prefix('/')) {
            return (p, rest);
        }
    }
    ("ollama", model)
}
pub fn is_cloud(model: &str) -> bool {
    // Ollama passes models with such a tag on to its own servers.
    split(model).0 != "ollama" || model.ends_with("-cloud") || model.ends_with(":cloud")
}

type Cached = Option<(Instant, Vec<Installed>)>;
pub struct Llm {
    http: reqwest::Client,
    pub ollama: String,
    pub default_model: String,
    db: Arc<Db>,
    seal: Arc<SealBox>,
    /// This machine has memory for one local model job at a time: chat, agent, picture or recording.
    lane: Arc<Semaphore>,
    turn: Arc<Semaphore>,
    lists: Mutex<HashMap<&'static str, Cached>>,
    shown: Mutex<HashMap<String, Installed>>,
    /// The first installed model for embeddings.
    embedder: Mutex<Option<String>>,
    pub trace: crate::trace::Tracer,
}

fn env_names(p: &str) -> (&'static str, &'static str, &'static str) {
    if p == "anthropic" {
        (
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_BASE_URL",
            "https://api.anthropic.com",
        )
    } else if p == "gemini" {
        // Google offers the interface of OpenAI for its models.
        (
            "GEMINI_API_KEY",
            "GEMINI_BASE_URL",
            "https://generativelanguage.googleapis.com/v1beta/openai",
        )
    } else {
        (
            "OPENAI_API_KEY",
            "OPENAI_BASE_URL",
            "https://api.openai.com/v1",
        )
    }
}
/// A key may only travel encrypted, or to this machine.
pub fn check_base(url: &str) -> R<()> {
    let u = url::Url::parse(url).map_err(|_| bad("The address of the provider is not valid."))?;
    let local = matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if u.scheme() == "https" || (u.scheme() == "http" && local) {
        Ok(())
    } else {
        Err(bad(
            "The address must start with https, or be on this computer.",
        ))
    }
}

impl Llm {
    pub fn new(
        ollama: String,
        default_model: String,
        db: Arc<Db>,
        seal: Arc<SealBox>,
        trace: crate::trace::Tracer,
    ) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(300))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("http client");
        Self {
            http,
            ollama,
            default_model,
            db,
            seal,
            lane: Arc::new(Semaphore::new(1)),
            turn: Arc::new(Semaphore::new(1)),
            lists: Default::default(),
            shown: Default::default(),
            embedder: Default::default(),
            trace,
        }
    }

    // ---- keys ----
    pub fn key(&self, p: &str) -> Option<String> {
        let (env, _, _) = env_names(p);
        if let Ok(k) = std::env::var(env)
            && !k.trim().is_empty()
        {
            return Some(k.trim().to_string());
        }
        let boxed = self
            .db
            .text("SELECT key_box FROM providers WHERE name=?1", [p])
            .ok()??;
        self.seal.unseal(&boxed).ok()
    }
    /// A key and its address belong together: a key of the environment goes to the address of the environment, a stored key to the stored one.
    pub fn base(&self, p: &str) -> String {
        let (key, env, fallback) = env_names(p);
        let set = if std::env::var(key).is_ok_and(|v| !v.trim().is_empty()) {
            std::env::var(env).ok()
        } else {
            self.db
                .text("SELECT base_url FROM providers WHERE name=?1", [p])
                .ok()
                .flatten()
        };
        set.filter(|v| check_base(v).is_ok())
            .unwrap_or_else(|| fallback.into())
            .trim_end_matches('/')
            .to_string()
    }
    /// What the settings page shows. A key never leaves the engine again, only its last four characters.
    pub fn providers(&self) -> Value {
        json!(CLOUD.map(|p| {
            let from_env = std::env::var(env_names(p).0).is_ok_and(|v| !v.trim().is_empty());
            let key = self.key(p);
            let tail = key.as_deref().filter(|k| k.len() > 12).map(|k| k[k.len() - 4..].to_string());
            json!({ "name": p, "has_key": key.is_some(), "tail": tail, "from_env": from_env, "base_url": self.base(p), "default_base_url": env_names(p).2 })
        }))
    }
    pub fn set_provider(&self, p: &str, key: Option<&str>, base: Option<&str>) -> R<()> {
        if !CLOUD.contains(&p) {
            return Err(bad("Unknown provider."));
        }
        if let Some(b) = base.filter(|b| !b.is_empty()) {
            check_base(b)?;
        }
        // A changed address must not receive a key that was given for another one.
        let moved = base.is_some_and(|b| {
            b.trim_end_matches('/') != self.base(p)
                && !(b.is_empty() && self.base(p) == env_names(p).2)
        });
        if moved && key.is_none_or(str::is_empty) && self.key(p).is_some() {
            return Err(bad("Enter the key again when you change the address."));
        }
        self.db.exec(
            "INSERT OR IGNORE INTO providers(name, updated_at) VALUES(?1, ?2)",
            (p, now()),
        )?;
        if let Some(k) = key {
            let k = k.trim();
            if k.len() > 400 || k.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return Err(bad("That does not look like a key."));
            }
            let boxed = if k.is_empty() {
                None
            } else {
                Some(self.seal.seal(k)?)
            };
            self.db.exec(
                "UPDATE providers SET key_box=?2, updated_at=?3 WHERE name=?1",
                (p, boxed, now()),
            )?;
        }
        if let Some(b) = base {
            self.db.exec(
                "UPDATE providers SET base_url=?2, updated_at=?3 WHERE name=?1",
                (p, b.trim(), now()),
            )?;
        }
        self.lists.lock().unwrap().clear();
        Ok(())
    }

    // ---- lists ----
    pub async fn models(&self) -> Vec<Installed> {
        let (a, b, c, d) = tokio::join!(
            self.list("ollama"),
            self.list("anthropic"),
            self.list("openai"),
            self.list("gemini")
        );
        [
            a.unwrap_or_default(),
            b.unwrap_or_default(),
            c.unwrap_or_default(),
            d.unwrap_or_default(),
        ]
        .concat()
    }
    pub async fn list(&self, p: &'static str) -> R<Vec<Installed>> {
        let fresh = if p == "ollama" { 5 } else { 600 };
        if let Some(Some((at, l))) = self.lists.lock().unwrap().get(p)
            && at.elapsed() < Duration::from_secs(fresh)
        {
            return Ok(l.clone());
        }
        let l = match p {
            "ollama" => self.list_ollama().await?,
            "anthropic" => self.list_claude().await?,
            "openai" => self.list_openai("openai").await?,
            _ => self.list_openai("gemini").await?,
        };
        self.lists
            .lock()
            .unwrap()
            .insert(p, Some((Instant::now(), l.clone())));
        Ok(l)
    }
    async fn list_ollama(&self) -> R<Vec<Installed>> {
        let v = self
            .get(
                &format!("{}/api/tags", self.ollama),
                "ollama",
                Duration::from_secs(4),
            )
            .await?;
        let mut out = vec![];
        let mut embedder = None;
        let chosen = self.switches();
        for m in v["models"].as_array().into_iter().flatten() {
            let key = format!("{}@{}", s(&m["name"]), s(&m["digest"]));
            let known = self.shown.lock().unwrap().get(&key).cloned();
            let item = match known {
                Some(i) => i,
                None => {
                    let show = self
                        .http
                        .post(format!("{}/api/show", self.ollama))
                        .json(&json!({ "model": m["name"] }))
                        .timeout(Duration::from_secs(5))
                        .send()
                        .await
                        .map_err(|_| down())?
                        .json::<Value>()
                        .await
                        .unwrap_or_default();
                    let caps = show["capabilities"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(s)
                        .collect::<Vec<_>>();
                    let words = effort::ollama(&show);
                    let (thinks, by) = match caps.iter().any(|c| c == "thinking") {
                        true if !words.is_empty() => ("words", By::Model),
                        true => ("switch", By::Thinking),
                        false => ("", By::Guidance),
                    };
                    let own = by != By::Model;
                    let i = Installed {
                        name: s(&m["name"]),
                        capabilities: caps,
                        provider: None,
                        effort: show["thinking"]["default"]
                            .as_str()
                            .and_then(Effort::read)
                            .or(own.then_some(Effort::Medium)),
                        efforts: if own { effort::OWN.to_vec() } else { words },
                        effort_by: by,
                        output: 0,
                        context: 0,
                        thinks,
                        size: m["size"].as_u64().unwrap_or(0),
                    };
                    self.shown.lock().unwrap().insert(key, i.clone());
                    i
                }
            };
            if item.capabilities.iter().any(|c| c == "completion") {
                if self.is_on(&item.name, item.size, &chosen) {
                    out.push(item);
                }
            } else if embedder.is_none()
                && item.capabilities.iter().any(|c| c == "embedding")
                && self.is_on(&item.name, item.size, &chosen)
            {
                embedder = Some(item.name);
            }
        }
        *self.embedder.lock().unwrap() = embedder;
        out.sort_by_key(|m| m.name != self.default_model);
        Ok(out)
    }
    pub async fn embedder(&self) -> Option<String> {
        self.list("ollama").await.ok()?;
        self.embedder.lock().unwrap().clone()
    }
    /// One vector for each text. These models are small, so they run beside a chat model and need no lane.
    pub async fn embed(&self, model: &str, texts: &[String]) -> R<Vec<Vec<f32>>> {
        let r = self
            .http
            .post(format!("{}/api/embed", self.ollama))
            .json(&json!({ "model": model, "input": texts, "truncate": true }))
            .timeout(Duration::from_secs(60))
            .send()
            .await
            .map_err(|_| down())?;
        if !r.status().is_success() {
            return Err(explain("ollama", r).await);
        }
        let mut v: Value = r.json().await.map_err(|_| down())?;
        let list: Vec<Vec<f32>> = serde_json::from_value(v["embeddings"].take())?;
        if list.len() != texts.len() {
            return Err(ApiError::new(
                502,
                "The embedding model left out some of the texts.",
            ));
        }
        Ok(list)
    }
    /// The local models that were switched on or off by hand.
    pub fn switches(&self) -> HashMap<String, bool> {
        self.db
            .rows("SELECT name,enabled AS \"enabled!b\" FROM local_models", [])
            .unwrap_or_default()
            .iter()
            .map(|r| (s(&r["name"]), r["enabled"] == true))
            .collect()
    }
    /// A model that does not fit into the memory stays off until somebody switches it on. The default one was chosen already.
    pub fn is_on(&self, name: &str, size: u64, chosen: &HashMap<String, bool>) -> bool {
        chosen.get(name).copied().unwrap_or_else(|| {
            name == self.default_model || crate::models::fits(size, crate::models::memory())
        })
    }
    pub fn switch(&self, name: &str, on: bool) -> R<()> {
        self.db.exec(
            "INSERT INTO local_models(name,enabled,updated_at) VALUES(?1,?2,?3) ON CONFLICT(name) DO UPDATE SET enabled=?2, updated_at=?3",
            (name, on, now()),
        )?;
        self.forget_lists();
        Ok(())
    }
    /// The models that are in memory now, with their size in bytes.
    pub async fn loaded(&self) -> Vec<(String, u64)> {
        self.get(
            &format!("{}/api/ps", self.ollama),
            "ollama",
            Duration::from_secs(3),
        )
        .await
        .ok()
        .and_then(|v| v["models"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|m| (s(&m["name"]), m["size"].as_u64().unwrap_or(0)))
        .collect()
    }
    pub fn forget_lists(&self) {
        self.lists.lock().unwrap().clear();
    }
    /// The local models with their size in bytes, largest first.
    pub async fn sizes(&self) -> R<Vec<Value>> {
        let v = self
            .get(
                &format!("{}/api/tags", self.ollama),
                "ollama",
                Duration::from_secs(4),
            )
            .await?;
        let mut l: Vec<Value> = v["models"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| json!({ "name": m["name"], "size": m["size"].as_u64().unwrap_or(0) }))
            .collect();
        l.sort_by_key(|m| std::cmp::Reverse(m["size"].as_u64()));
        Ok(l)
    }
    pub async fn ollama_post(
        &self,
        path: &str,
        body: &Value,
        limit: Duration,
    ) -> R<reqwest::Response> {
        let r = self
            .http
            .post(format!("{}{path}", self.ollama))
            .json(body)
            .timeout(limit)
            .send()
            .await
            .map_err(|_| down())?;
        if r.status().is_success() {
            Ok(r)
        } else {
            Err(explain("ollama", r).await)
        }
    }
    pub async fn ollama_delete(&self, name: &str) -> R<()> {
        let r = self
            .http
            .delete(format!("{}/api/delete", self.ollama))
            .json(&json!({ "model": name }))
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .map_err(|_| down())?;
        self.forget_lists();
        if r.status().is_success() {
            Ok(())
        } else {
            Err(explain("ollama", r).await)
        }
    }
    async fn list_claude(&self) -> R<Vec<Installed>> {
        if self.key("anthropic").is_none() {
            return Ok(vec![]);
        }
        let v = self
            .get(
                &format!("{}/v1/models?limit=100", self.base("anthropic")),
                "anthropic",
                Duration::from_secs(10),
            )
            .await?;
        Ok(v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| {
                let types = &m["capabilities"]["thinking"]["types"];
                let thinks = if types["adaptive"]["supported"] == true {
                    "adaptive"
                } else if types["enabled"]["supported"] == true {
                    "budget"
                } else {
                    ""
                };
                let mut caps = vec!["completion".to_string(), "tools".into()];
                if m["capabilities"]["image_input"]["supported"] != false {
                    caps.push("vision".into());
                }
                if !thinks.is_empty() {
                    caps.push("thinking".into());
                }
                let (mut efforts, mut level) = effort::claude(&s(&m["id"]), &m["capabilities"]);
                let by = match (efforts.is_empty(), thinks) {
                    (false, _) => By::Model,
                    (true, "") => By::Guidance,
                    (true, _) => By::Thinking,
                };
                if by != By::Model {
                    (efforts, level) = (effort::OWN.to_vec(), Some(Effort::Medium));
                }
                Installed {
                    name: format!("anthropic/{}", s(&m["id"])),
                    capabilities: caps,
                    provider: Some("anthropic"),
                    efforts,
                    effort: level,
                    effort_by: by,
                    output: m["max_tokens"].as_u64().unwrap_or(0) as u32,
                    context: m["max_input_tokens"].as_u64().unwrap_or(200_000) as usize,
                    thinks,
                    size: 0,
                }
            })
            .collect())
    }
    async fn list_openai(&self, p: &'static str) -> R<Vec<Installed>> {
        if self.key(p).is_none() {
            return Ok(vec![]);
        }
        let v = self
            .get(
                &format!("{}/models", self.base(p)),
                p,
                Duration::from_secs(10),
            )
            .await?;
        let skip = [
            "embed",
            "whisper",
            "tts",
            "dall-e",
            "audio",
            "realtime",
            "moderation",
            "image",
            "transcribe",
            "sora",
            "babbage",
            "davinci",
            "instruct",
            "imagen",
            "veo",
            "aqa",
            "live",
        ];
        let mut out: Vec<Installed> = v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| s(&m["id"]).trim_start_matches("models/").to_string())
            .filter(|id| p != "gemini" || id.starts_with("gemini-") || id.starts_with("gemma-"))
            .filter(|id| !skip.iter().any(|w| id.contains(w)))
            .map(|id| {
                let words = if p == "gemini" {
                    effort::gemini(&id)
                } else {
                    effort::openai(&id)
                };
                let own = words.is_empty();
                Installed {
                    name: format!("{p}/{id}"),
                    capabilities: vec!["completion".into(), "tools".into(), "vision".into()],
                    provider: Some(p),
                    efforts: if own { effort::OWN.to_vec() } else { words },
                    // Gemini decides by itself when nobody chooses.
                    effort: (own || p == "openai").then_some(Effort::Medium),
                    effort_by: if own { By::Guidance } else { By::Model },
                    output: 0,
                    context: 128_000,
                    thinks: "",
                    size: 0,
                }
            })
            .collect();
        out.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(out)
    }
    async fn get(&self, url: &str, p: &str, limit: Duration) -> R<Value> {
        let resp = self
            .auth(self.http.get(url), p)?
            .timeout(limit)
            .send()
            .await
            .map_err(|_| {
                if p == "ollama" {
                    down()
                } else {
                    ApiError::new(502, format!("{} could not be reached.", label(p)))
                }
            })?;
        if !resp.status().is_success() {
            return Err(explain(p, resp).await);
        }
        resp.json().await.map_err(|_| {
            ApiError::new(
                502,
                format!("{} sent an answer that could not be read.", label(p)),
            )
        })
    }
    fn auth(&self, b: reqwest::RequestBuilder, p: &str) -> R<reqwest::RequestBuilder> {
        if p == "ollama" {
            return Ok(b);
        }
        let key = self
            .key(p)
            .ok_or_else(|| bad(format!("Add a key for {} in Settings first.", label(p))))?;
        Ok(if p == "anthropic" {
            b.header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
        } else {
            b.bearer_auth(key)
        })
    }
    pub async fn info(&self, model: &str) -> R<Installed> {
        let p = split(model).0;
        let list = self.list(p).await?;
        if let Some(m) = list.into_iter().find(|m| m.name == model) {
            return Ok(m);
        }
        if p == "ollama"
            && let Some(m) = self.sizes().await?.into_iter().find(|m| m["name"] == model)
            && let (size, memory) = (m["size"].as_u64().unwrap_or(0), crate::models::memory())
            && !self.is_on(model, size, &self.switches())
        {
            let why = if crate::models::fits(size, memory) {
                String::new()
            } else {
                format!(
                    " It has {:.0} GB, and this computer has {memory} GB of memory, so it can make the whole computer slow.",
                    size as f64 / 1e9
                )
            };
            return Err(bad(format!(
                "The model {model} is switched off.{why} You can switch it on under All tools, Models and keys."
            ))
            .code("model_off"));
        }
        Err(if p != "ollama" && self.key(p).is_none() {
            bad(format!("Add a key for {} in Settings first.", label(p)))
        } else {
            bad(format!("The model {model} is not available.")).code("model_missing")
        })
    }
    pub async fn pick(&self, wanted: Option<&str>) -> R<Installed> {
        if let Some(m) = wanted.filter(|m| !m.is_empty()) {
            return self.info(m).await;
        }
        if let Ok(m) = self.info(&self.default_model).await {
            return Ok(m);
        }
        // A key alone never moves a local chat to a cloud: fall back only to local Ollama models.
        self.list("ollama")
            .await
            .ok()
            .and_then(|l| l.into_iter().find(|m| !is_cloud(&m.name)))
            .ok_or_else(|| {
                ApiError::new(
                    503,
                    "There is no local model to use. Start Ollama and pull one, switch one on, or choose a cloud model explicitly.",
                )
            })
    }
    pub async fn up(&self) -> bool {
        self.get(
            &format!("{}/api/version", self.ollama),
            "ollama",
            Duration::from_secs(2),
        )
        .await
        .is_ok()
    }

    // ---- the lane ----
    pub async fn take_lane(&self) -> OwnedSemaphorePermit {
        self.lane
            .clone()
            .acquire_owned()
            .await
            .expect("the lane is never closed")
    }
    pub fn try_take_lane(&self) -> Option<OwnedSemaphorePermit> {
        self.lane.clone().try_acquire_owned().ok()
    }
    /// The turn at the local model, which a task of an agent has from its start to its end, or until it waits for the
    /// person. The lane is for one answer, and is always taken after the turn.
    pub async fn take_turn(&self) -> OwnedSemaphorePermit {
        self.turn
            .clone()
            .acquire_owned()
            .await
            .expect("the turn is never closed")
    }
    pub fn try_take_turn(&self) -> Option<OwnedSemaphorePermit> {
        self.turn.clone().try_acquire_owned().ok()
    }
    pub fn lane_busy(&self) -> bool {
        self.lane.available_permits() == 0
    }
    /// How much text a model takes. For Ollama that is known once it is loaded, so this loads it.
    pub async fn context_of(&self, m: &Installed) -> usize {
        if is_cloud(&m.name) {
            return m.context.min(150_000);
        }
        for load in [false, true] {
            if load {
                // Two large models at once would push everything else on this computer out of memory.
                let others: u64 = self.loaded().await.iter().map(|m| m.1).sum();
                if others > 0 && !crate::models::fits(others + m.size, crate::models::memory()) {
                    self.unload().await;
                }
                let _ = self
                    .http
                    .post(format!("{}/api/generate", self.ollama))
                    .json(&json!({ "model": m.name }))
                    .timeout(Duration::from_secs(180))
                    .send()
                    .await;
            }
            if let Ok(v) = self
                .get(
                    &format!("{}/api/ps", self.ollama),
                    "ollama",
                    Duration::from_secs(3),
                )
                .await
                && let Some(n) = v["models"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|x| x["name"] == m.name.as_str())
                    .and_then(|x| x["context_length"].as_u64())
            {
                return n as usize;
            }
        }
        4096
    }
    /// Frees the memory of one loaded Ollama model.
    pub async fn unload_one(&self, name: &str) {
        let _ = self
            .http
            .post(format!("{}/api/generate", self.ollama))
            .json(&json!({ "model": name, "keep_alive": 0 }))
            .timeout(Duration::from_secs(20))
            .send()
            .await;
    }
    /// Frees the memory of every loaded chat model, for the picture engine or another model.
    pub async fn unload(&self) {
        for (name, _) in self.loaded().await {
            self.unload_one(&name).await;
        }
    }

    // ---- one answer ----
    /// Asks a model. Text arrives through `on` while it is written. Dropping the future stops the model.
    pub async fn run(&self, req: &Req, on: OnDelta<'_>) -> R<Reply> {
        let (p, id) = split(&req.model);
        let by = if p == "gemini" { "gcp.gemini" } else { p };
        let mut span = self.trace.begin(
            format!("chat {id}"),
            &[
                ("gen_ai.operation.name", "chat"),
                ("gen_ai.provider.name", by),
                ("gen_ai.request.model", id),
            ],
        );
        let r = self.answer(req, on).await;
        if let Ok(r) = &r {
            span.count("gen_ai.usage.input_tokens", r.input_tokens);
            span.count("gen_ai.usage.output_tokens", r.output_tokens);
        }
        span.end(r.is_ok());
        r
    }
    async fn answer(&self, req: &Req, on: OnDelta<'_>) -> R<Reply> {
        let info = self.info(&req.model).await?;
        let (p, id) = split(&req.model);
        let (url, mut body) = match p {
            "anthropic" => (
                format!("{}/v1/messages", self.base(p)),
                claude_body(id, req, &info),
            ),
            "openai" | "gemini" => (
                format!("{}/chat/completions", self.base(p)),
                openai_body(p, id, req, &info),
            ),
            _ => (
                format!("{}/api/chat", self.ollama),
                ollama_body(id, req, &info),
            ),
        };
        if p == "ollama" && crate::models::heavy(info.size, crate::models::memory()) {
            // Ollama keeps a model for five minutes. A large one gives the memory back sooner.
            body["keep_alive"] = json!("2m");
        }
        let mut used = info.at(req.effort);
        let mut tries = 0;
        let resp = loop {
            let sent = self.auth(self.http.post(&url), p)?.json(&body).send().await;
            match sent {
                Ok(r) if r.status().is_success() => break r,
                Ok(r) => {
                    let code = r.status().as_u16();
                    if code == 400 && !body["reasoning_effort"].is_null() {
                        // The name of a model only suggests its levels. When this one is not among them, the next lower one may be.
                        let (e, about_it) = explain_with(p, r, "reasoning_effort").await;
                        if !about_it {
                            return Err(e);
                        }
                        used = used.and_then(Effort::below);
                        match used {
                            Some(e) => body["reasoning_effort"] = json!(e),
                            None => {
                                if let Some(b) = body.as_object_mut() {
                                    b.remove("reasoning_effort");
                                }
                            }
                        }
                        continue;
                    }
                    if p == "ollama" || tries == 2 || !(code == 429 || code >= 500) {
                        return Err(explain(p, r).await);
                    }
                    let wait = r
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(1 << tries);
                    if wait > 30 {
                        return Err(explain(p, r).await);
                    }
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                }
                Err(_) if p == "ollama" => return Err(down()),
                Err(_) if tries == 2 => {
                    return Err(ApiError::new(
                        502,
                        format!("{} could not be reached.", label(p)),
                    ));
                }
                Err(_) => tokio::time::sleep(Duration::from_secs(1 << tries)).await,
            }
            tries += 1;
        };
        let mut out = Reply {
            effort: used,
            ..Default::default()
        };
        let mut parse = Parser::new(p);
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = vec![];
        while let Some(chunk) = stream.next().await {
            buf.extend(chunk.map_err(|_| {
                ApiError::new(502, format!("The connection to {} was lost.", label(p)))
            })?);
            if buf.len() > 32 << 20 {
                return Err(ApiError::new(502, "The answer of the model is too large."));
            }
            while let Some(end) = buf.iter().position(|b| *b == b'\n') {
                let line = buf.drain(..=end).collect::<Vec<_>>();
                parse.line(String::from_utf8_lossy(&line).trim(), &mut out, on)?;
            }
        }
        if !buf.is_empty() {
            parse.line(String::from_utf8_lossy(&buf).trim(), &mut out, on)?;
        }
        parse.finish(&mut out)?;
        Ok(out)
    }
}

pub fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
pub fn label(p: &str) -> &'static str {
    match p {
        "anthropic" => "Claude",
        "openai" => "OpenAI",
        "gemini" => "Gemini",
        _ => "Ollama",
    }
}
fn down() -> ApiError {
    ApiError::new(503, "Ollama does not answer. Start it, then try again.").code("ollama_down")
}
/// Turns a failed answer into a sentence for the person. The answer may repeat a key, so a refused key gets fixed words.
async fn explain(p: &str, resp: reqwest::Response) -> ApiError {
    explain_with(p, resp, "\0").await.0
}
/// The same, and whether the answer names a certain field.
async fn explain_with(p: &str, resp: reqwest::Response, field: &str) -> (ApiError, bool) {
    let status = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    (explain_text(p, status, &text), text.contains(field))
}
fn explain_text(p: &str, status: u16, text: &str) -> ApiError {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let said = v["error"]["message"]
        .as_str()
        .or(v["error"].as_str())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect::<String>();
    let said = crate::guard::redact(&said).0;
    let who = label(p);
    match status {
        401 | 403 => ApiError::new(
            502,
            format!("{who} did not accept the key. Check it in Settings."),
        )
        .code("provider_key"),
        402 => ApiError::new(502, format!("The account at {who} has no credit left.")),
        429 => ApiError::new(
            429,
            format!("{who} is limiting requests right now. Try again in a moment."),
        )
        .code("provider_busy"),
        s if s >= 500 && p != "ollama" => {
            ApiError::new(502, format!("{who} has a problem right now (status {s})."))
                .code("provider_busy")
        }
        _ if said.is_empty() => ApiError::new(502, format!("{who} answered with status {status}.")),
        _ => ApiError::new(502, format!("{who}: {said}")),
    }
}

// ---- request bodies ----
fn ollama_body(model: &str, r: &Req, info: &Installed) -> Value {
    let mut msgs = vec![];
    if !r.system.is_empty() {
        msgs.push(json!({ "role": "system", "content": r.system }));
    }
    for m in &r.messages {
        let mut v = json!({ "role": m.role, "content": m.content });
        if !m.images.is_empty() {
            v["images"] = json!(m.images.iter().map(|i| &i.data).collect::<Vec<_>>());
        }
        if !m.calls.is_empty() {
            v["tool_calls"] = json!(
                m.calls
                    .iter()
                    .map(|c| json!({ "function": { "name": c.name, "arguments": c.args } }))
                    .collect::<Vec<_>>()
            );
        }
        if m.role == "tool" {
            v["tool_name"] = json!(m.tool);
        }
        msgs.push(v);
    }
    let mut b = json!({ "model": model, "messages": msgs, "stream": true });
    match info.thinks {
        "switch" => b["think"] = json!(info.thinks_at(r)),
        "words" => {
            // Without a level the model takes its own.
            if let Some(e) = info.at(r.effort) {
                b["think"] = json!(e);
            }
        }
        _ => {}
    }
    if !r.tools.is_empty() {
        b["tools"] = function_tools(&r.tools);
    }
    if let Some(f) = &r.schema {
        b["format"] = f.clone();
    }
    if let Some(n) = r.max_tokens {
        b["options"] = json!({ "num_predict": n });
    }
    b
}
fn function_tools(t: &[ToolDef]) -> Value {
    json!(t.iter().map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.schema } })).collect::<Vec<_>>())
}

fn claude_body(model: &str, r: &Req, info: &Installed) -> Value {
    let mut msgs: Vec<Value> = vec![];
    for m in &r.messages {
        let (role, blocks) = match m.role {
            "assistant" => ("assistant", m.raw.clone().unwrap_or_else(|| {
                let mut b = vec![];
                if !m.content.trim().is_empty() { b.push(json!({ "type": "text", "text": m.content.trim_end() })); }
                b.extend(m.calls.iter().map(|c| json!({ "type": "tool_use", "id": c.id, "name": c.name, "input": c.args })));
                json!(b)
            })),
            "tool" => ("user", json!([{ "type": "tool_result", "tool_use_id": m.call_id, "content": m.content }])),
            _ => {
                let mut b: Vec<Value> = m.images.iter().map(|i| json!({ "type": "image", "source": { "type": "base64", "media_type": i.media_type, "data": i.data } })).collect();
                if !m.content.trim().is_empty() { b.push(json!({ "type": "text", "text": m.content })); }
                ("user", json!(b))
            }
        };
        let list = blocks.as_array().cloned().unwrap_or_default();
        if list.is_empty() {
            continue;
        }
        match msgs.last_mut() {
            // the roles must alternate, and all results of one turn belong together
            Some(last) if last["role"] == role => {
                last["content"].as_array_mut().expect("blocks").extend(list)
            }
            _ => msgs.push(json!({ "role": role, "content": list })),
        }
    }
    let level = info.at(r.effort);
    // Thoughts count as output, so the high levels need more room.
    let room = r.max_tokens.unwrap_or(match level {
        Some(Effort::Xhigh | Effort::Max) => 64_000,
        _ => 32_000,
    });
    let room = if info.output > 0 {
        room.min(info.output)
    } else {
        room
    };
    let mut b = json!({ "model": model, "max_tokens": room, "messages": msgs, "stream": true, "cache_control": { "type": "ephemeral" } });
    if !r.system.is_empty() {
        b["system"] = json!(r.system);
    }
    if !r.tools.is_empty() {
        b["tools"] = json!(r.tools.iter().map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.schema })).collect::<Vec<_>>());
    }
    if info.thinks_at(r) {
        match info.thinks {
            "adaptive" => b["thinking"] = json!({ "type": "adaptive", "display": "summarized" }),
            "budget" => {
                let n = level.map_or(4096, effort::budget).min(room / 2);
                if n >= 1024 {
                    b["thinking"] = json!({ "type": "enabled", "budget_tokens": n });
                }
            }
            _ => {}
        }
    }
    if let Some(f) = &r.schema {
        b["output_config"]["format"] = json!({ "type": "json_schema", "schema": f });
    }
    if let Some(e) = level.filter(|_| info.effort_by == By::Model) {
        b["output_config"]["effort"] = json!(e);
    }
    b
}

fn openai_body(p: &str, model: &str, r: &Req, info: &Installed) -> Value {
    let mut msgs = vec![];
    if !r.system.is_empty() {
        msgs.push(json!({ "role": "system", "content": r.system }));
    }
    for m in &r.messages {
        let content = if m.images.is_empty() {
            json!(m.content)
        } else {
            let mut parts = vec![json!({ "type": "text", "text": m.content })];
            parts.extend(m.images.iter().map(|i| json!({ "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", i.media_type, i.data) } })));
            json!(parts)
        };
        let mut v = json!({ "role": m.role, "content": content });
        if !m.calls.is_empty() {
            v["tool_calls"] = json!(m.calls.iter().map(|c| json!({ "id": c.id, "type": "function", "function": { "name": c.name, "arguments": c.args.to_string() } })).collect::<Vec<_>>());
        }
        if let Some(raw) = m
            .raw
            .as_ref()
            .filter(|_| p == "gemini" && !m.calls.is_empty())
        {
            v["tool_calls"] = raw.clone(); // Gemini wants its signatures back
        }
        if m.role == "tool" {
            v["tool_call_id"] = json!(m.call_id);
        }
        msgs.push(v);
    }
    let mut b = json!({ "model": model, "messages": msgs, "stream": true, "stream_options": { "include_usage": true } });
    if !r.tools.is_empty() {
        b["tools"] = function_tools(&r.tools);
    }
    if let Some(n) = r.max_tokens {
        b[if p == "gemini" {
            "max_tokens"
        } else {
            "max_completion_tokens"
        }] = json!(n);
    }
    if let Some(f) = &r.schema {
        b["response_format"] = json!({ "type": "json_schema", "json_schema": { "name": "reply", "schema": f, "strict": true } });
    }
    if let Some(e) = info.at(r.effort).filter(|_| info.effort_by == By::Model) {
        b["reasoning_effort"] = json!(e);
    }
    b
}

// ---- answers ----
struct Parser {
    p: String,
    blocks: Vec<Value>,
    partial: Vec<String>,
    calls: Vec<(String, String, String)>,
    /// What Gemini adds to a call, such as the signature of its thoughts.
    extra: Vec<Value>,
    ended: bool,
}
impl Parser {
    fn new(p: &str) -> Self {
        Self {
            p: p.into(),
            blocks: vec![],
            partial: vec![],
            calls: vec![],
            extra: vec![],
            ended: false,
        }
    }
    fn line(&mut self, line: &str, out: &mut Reply, on: OnDelta<'_>) -> R<()> {
        let data = if self.p == "ollama" {
            line
        } else {
            match line.strip_prefix("data:") {
                Some(d) => d.trim(),
                None => return Ok(()),
            }
        };
        if data.is_empty() {
            return Ok(());
        }
        if data == "[DONE]" {
            self.ended = true;
            return Ok(());
        }
        let v: Value = serde_json::from_str(data).map_err(|_| {
            ApiError::new(
                502,
                format!("{} sent an answer that could not be read.", label(&self.p)),
            )
        })?;
        match self.p.as_str() {
            "ollama" => self.ollama(&v, out, on),
            "anthropic" => self.claude(v, out, on),
            _ => self.openai(&v, out, on),
        }
    }
    fn failed(&self, v: &Value) -> ApiError {
        let said = v["error"]["message"]
            .as_str()
            .or(v["error"].as_str())
            .unwrap_or("the answer failed");
        ApiError::new(
            502,
            format!(
                "{}: {}",
                label(&self.p),
                said.chars().take(300).collect::<String>()
            ),
        )
    }
    fn ollama(&mut self, v: &Value, out: &mut Reply, on: OnDelta<'_>) -> R<()> {
        if !v["error"].is_null() {
            return Err(self.failed(v));
        }
        let m = &v["message"];
        if let Some(t) = m["thinking"].as_str().filter(|t| !t.is_empty()) {
            out.thinking.push_str(t);
            on(Delta::Think(t));
        }
        if let Some(t) = m["content"].as_str().filter(|t| !t.is_empty()) {
            out.text.push_str(t);
            on(Delta::Text(t));
        }
        for c in m["tool_calls"].as_array().into_iter().flatten() {
            let id = c["id"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("call_{}", out.calls.len() + 1));
            out.calls.push(ToolCall {
                id,
                name: s(&c["function"]["name"]),
                args: c["function"]["arguments"].clone(),
            });
        }
        if v["done"] == true {
            self.ended = true;
            out.stop = s(&v["done_reason"]);
            out.output_tokens = v["eval_count"].as_i64().unwrap_or(0);
            out.input_tokens = v["prompt_eval_count"].as_i64().unwrap_or(0);
        }
        Ok(())
    }
    fn claude(&mut self, v: Value, out: &mut Reply, on: OnDelta<'_>) -> R<()> {
        let i = v["index"].as_u64().unwrap_or(0) as usize;
        match v["type"].as_str().unwrap_or("") {
            "error" => return Err(self.failed(&v)),
            "message_start" => {
                let u = &v["message"]["usage"];
                out.input_tokens = [
                    "input_tokens",
                    "cache_read_input_tokens",
                    "cache_creation_input_tokens",
                ]
                .iter()
                .map(|k| u[*k].as_i64().unwrap_or(0))
                .sum();
            }
            "content_block_start" => {
                if i >= 256 {
                    return Ok(());
                }
                while self.blocks.len() <= i {
                    self.blocks.push(Value::Null);
                    self.partial.push(String::new());
                }
                self.blocks[i] = v["content_block"].clone();
            }
            "content_block_delta" if i < self.blocks.len() => {
                let d = &v["delta"];
                let add = |block: &mut Value, key: &str, t: &str| {
                    let n = s(&block[key]) + t;
                    block[key] = json!(n);
                };
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let t = s(&d["text"]);
                        add(&mut self.blocks[i], "text", &t);
                        out.text.push_str(&t);
                        on(Delta::Text(&t));
                    }
                    "thinking_delta" => {
                        let t = s(&d["thinking"]);
                        add(&mut self.blocks[i], "thinking", &t);
                        out.thinking.push_str(&t);
                        on(Delta::Think(&t));
                    }
                    "signature_delta" => {
                        let t = s(&d["signature"]);
                        add(&mut self.blocks[i], "signature", &t);
                    }
                    "input_json_delta" => {
                        self.partial[i].push_str(d["partial_json"].as_str().unwrap_or(""))
                    }
                    _ => {}
                }
            }
            "content_block_stop"
                if i < self.blocks.len() && self.blocks[i]["type"] == "tool_use" =>
            {
                if !self.partial[i].is_empty() {
                    self.blocks[i]["input"] =
                        serde_json::from_str(&self.partial[i]).unwrap_or(json!({}));
                }
                let b = &self.blocks[i];
                out.calls.push(ToolCall {
                    id: s(&b["id"]),
                    name: s(&b["name"]),
                    args: b["input"].clone(),
                });
            }
            "message_delta" => {
                if let Some(r) = v["delta"]["stop_reason"].as_str() {
                    out.stop = r.into();
                }
                if let Some(n) = v["usage"]["output_tokens"].as_i64() {
                    out.output_tokens = n;
                }
            }
            "message_stop" => self.ended = true,
            _ => {}
        }
        Ok(())
    }
    fn openai(&mut self, v: &Value, out: &mut Reply, on: OnDelta<'_>) -> R<()> {
        if !v["error"].is_null() {
            return Err(self.failed(v));
        }
        if let Some(n) = v["usage"]["completion_tokens"].as_i64() {
            out.output_tokens = n;
            out.input_tokens = v["usage"]["prompt_tokens"].as_i64().unwrap_or(0);
        }
        let c = &v["choices"][0];
        let d = &c["delta"];
        for key in ["reasoning_content", "reasoning"] {
            if let Some(t) = d[key].as_str().filter(|t| !t.is_empty()) {
                out.thinking.push_str(t);
                on(Delta::Think(t));
                break;
            }
        }
        for key in ["content", "refusal"] {
            if let Some(t) = d[key].as_str().filter(|t| !t.is_empty()) {
                out.text.push_str(t);
                on(Delta::Text(t));
            }
        }
        for t in d["tool_calls"].as_array().into_iter().flatten() {
            // Without a number, a part with a name begins a new call.
            let next = self.calls.len() + t["function"]["name"].is_string() as usize;
            let i = t["index"]
                .as_u64()
                .unwrap_or(next.saturating_sub(1) as u64)
                .min(63) as usize;
            while self.calls.len() <= i {
                self.calls.push(Default::default());
                self.extra.push(Value::Null);
            }
            if !t["extra_content"].is_null() {
                self.extra[i] = t["extra_content"].clone();
            }
            let call = &mut self.calls[i];
            if let Some(id) = t["id"].as_str() {
                call.0 = id.into();
            }
            if let Some(n) = t["function"]["name"].as_str() {
                call.1.push_str(n);
            }
            if let Some(a) = t["function"]["arguments"].as_str() {
                call.2.push_str(a);
            }
        }
        if let Some(r) = c["finish_reason"].as_str() {
            out.stop = r.into();
            self.ended = true;
        }
        Ok(())
    }
    fn finish(self, out: &mut Reply) -> R<()> {
        if !self.ended {
            return Err(ApiError::new(
                502,
                format!(
                    "The connection to {} ended before the answer was complete.",
                    label(&self.p)
                ),
            ));
        }
        for (i, (id, name, args)) in self.calls.into_iter().enumerate() {
            if name.is_empty() {
                continue;
            }
            // A call with arguments that are not JSON is kept as text, so the tool can refuse it and the model can correct itself.
            let args = if args.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str(&args).unwrap_or_else(|_| json!({ "_unreadable": args }))
            };
            out.calls.push(ToolCall {
                id: if id.is_empty() {
                    format!("call_{}", i + 1)
                } else {
                    id
                },
                name,
                args,
            });
        }
        if self.p == "anthropic" {
            out.raw = Some(json!(self.blocks));
        }
        if self.p == "gemini" && self.extra.iter().any(|e| !e.is_null()) {
            out.raw = Some(json!(out.calls.iter().zip(&self.extra).map(|(c, e)| {
                let mut v = json!({ "id": c.id, "type": "function", "function": { "name": c.name, "arguments": c.args.to_string() } });
                if !e.is_null() { v["extra_content"] = e.clone(); }
                v
            }).collect::<Vec<_>>()));
        }
        if out.stop == "refusal" && out.text.is_empty() {
            return Err(ApiError::new(502, "Claude declined to answer this."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn model(thinks: &'static str, efforts: &[Effort], effort_by: By) -> Installed {
        Installed {
            name: "m".into(),
            capabilities: vec![],
            provider: None,
            efforts: efforts.to_vec(),
            effort: None,
            effort_by,
            output: 0,
            context: 0,
            thinks,
            size: 0,
        }
    }
    fn at(effort: Option<Effort>) -> Req {
        Req {
            messages: vec![Msg::user("go")],
            effort,
            ..Default::default()
        }
    }
    #[test]
    fn claude_gets_the_level_beside_the_form_of_the_answer() {
        let mut m = model("adaptive", &effort::ALL, By::Model);
        let mut r = at(Some(Effort::Max));
        r.schema = Some(json!({ "type": "object" }));
        let b = claude_body("x", &r, &m);
        assert_eq!(b["output_config"]["effort"], "max");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
        assert_eq!(
            (b["max_tokens"].clone(), b["thinking"]["type"].clone()),
            (json!(64_000), json!("adaptive"))
        );
        // Never more than the model can write.
        m.output = 8000;
        assert_eq!(claude_body("x", &r, &m)["max_tokens"], 8000);
        // Nobody chose: the model keeps its own default, and nothing is sent.
        let b = claude_body("x", &at(None), &m);
        assert!(b.get("output_config").is_none() && b.get("thinking").is_none());
    }
    #[test]
    fn an_older_claude_gets_a_number_of_tokens_to_think() {
        let m = model("budget", &effort::OWN, By::Thinking);
        let of = |e| claude_body("x", &at(Some(e)), &m);
        assert!(of(Effort::Low).get("thinking").is_none());
        assert_eq!(of(Effort::High)["thinking"]["budget_tokens"], 12_000);
        assert!(of(Effort::High).get("output_config").is_none());
        // The number has to be smaller than the whole answer.
        let mut r = at(Some(Effort::High));
        r.max_tokens = Some(300);
        assert!(claude_body("x", &r, &m).get("thinking").is_none());
    }
    #[test]
    fn a_local_model_gets_a_word_or_a_switch() {
        let words = model("words", &effort::OWN, By::Model);
        assert_eq!(
            ollama_body("x", &at(Some(Effort::Max)), &words)["think"],
            "high"
        );
        assert!(ollama_body("x", &at(None), &words).get("think").is_none());
        let switch = model("switch", &effort::OWN, By::Thinking);
        for (e, on) in [
            (Some(Effort::Low), false),
            (Some(Effort::Medium), false),
            (Some(Effort::High), true),
            (None, false),
        ] {
            assert_eq!(ollama_body("x", &at(e), &switch)["think"], on, "{e:?}");
        }
        // What an older app sends still works.
        let old = Req {
            think: true,
            ..at(None)
        };
        assert_eq!(ollama_body("x", &old, &switch)["think"], true);
        assert!(
            ollama_body(
                "x",
                &at(Some(Effort::High)),
                &model("", &effort::OWN, By::Guidance)
            )
            .get("think")
            .is_none()
        );
    }
    #[test]
    fn openai_gets_a_level_only_when_the_model_has_one() {
        let has = model("", &effort::OWN, By::Model);
        assert_eq!(
            openai_body("openai", "x", &at(Some(Effort::Xhigh)), &has)["reasoning_effort"],
            "high"
        );
        let none = model("", &effort::OWN, By::Guidance);
        assert!(
            openai_body("openai", "x", &at(Some(Effort::High)), &none)
                .get("reasoning_effort")
                .is_none()
        );
        assert!(
            !none.told(Some(Effort::High)).is_empty() && has.told(Some(Effort::High)).is_empty()
        );
        assert!(none.told(None).is_empty());
    }
    fn feed(p: &str, lines: &[&str]) -> R<Reply> {
        let (mut out, mut parse) = (Reply::default(), Parser::new(p));
        for l in lines {
            parse.line(l, &mut out, &mut |_| {})?;
        }
        parse.finish(&mut out)?;
        Ok(out)
    }
    #[test]
    fn claude_keeps_blocks_for_the_next_turn() {
        let r = feed("anthropic", &[
            r#"data: {"type":"message_start","message":{"usage":{"input_tokens":5}}}"#,
            r#"data: {"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}"#,
            r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hm"}}"#,
            r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"SIG"}}"#,
            r#"data: {"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"t1","name":"read_file","input":{}}}"#,
            r#"data: {"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"path\":"}}"#,
            r#"data: {"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"\"a.rs\"}"}}"#,
            r#"data: {"type":"content_block_stop","index":1}"#,
            r#"data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":9}}"#,
            r#"data: {"type":"message_stop"}"#,
        ]).unwrap();
        assert_eq!(
            r.calls,
            vec![ToolCall {
                id: "t1".into(),
                name: "read_file".into(),
                args: json!({ "path": "a.rs" })
            }]
        );
        let raw = r.raw.unwrap();
        assert_eq!(
            raw[0],
            json!({ "type": "thinking", "thinking": "hm", "signature": "SIG" })
        );
        assert_eq!(raw[1]["input"]["path"], "a.rs");
        // The next request sends the blocks back unchanged, and the result as a user turn.
        let req = Req {
            messages: vec![
                Msg::user("go"),
                Msg {
                    role: "assistant",
                    raw: Some(raw.clone()),
                    ..Default::default()
                },
                Msg {
                    role: "tool",
                    call_id: "t1".into(),
                    content: "text".into(),
                    ..Default::default()
                },
            ],
            think: true,
            ..Default::default()
        };
        let body = claude_body(
            "claude-opus-5-6",
            &req,
            &model("adaptive", &[], By::Guidance),
        );
        assert_eq!(body["messages"][1]["content"], raw);
        assert_eq!(body["messages"][2]["content"][0]["tool_use_id"], "t1");
        assert_eq!(body["thinking"]["type"], "adaptive");
        assert!(body.get("temperature").is_none());
    }
    #[test]
    fn openai_joins_the_parts_of_a_call() {
        let r = feed("openai", &[
            r#"data: {"choices":[{"delta":{"content":"Hi"}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"list_files","arguments":"{\"pa"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"th\":\".\"}"}}]},"finish_reason":"tool_calls"}]}"#,
            r#"data: {"choices":[],"usage":{"completion_tokens":7,"prompt_tokens":3}}"#, "data: [DONE]",
        ]).unwrap();
        assert_eq!((r.text.as_str(), r.output_tokens), ("Hi", 7));
        assert_eq!(r.calls[0].args, json!({ "path": "." }));
    }
    #[test]
    fn a_cut_answer_is_an_error() {
        assert!(
            feed(
                "ollama",
                &[r#"{"message":{"content":"half"},"done":false}"#]
            )
            .is_err()
        );
        assert!(
            feed(
                "anthropic",
                &[r#"data: {"type":"error","error":{"message":"overloaded"}}"#]
            )
            .unwrap_err()
            .msg
            .contains("overloaded")
        );
    }
    #[test]
    fn names_and_addresses() {
        assert_eq!(
            split("anthropic/claude-opus-5-6"),
            ("anthropic", "claude-opus-5-6")
        );
        assert_eq!(split("x/flux2-klein:4b").0, "ollama");
        assert!(check_base("http://127.0.0.1:1234/v1").is_ok());
        assert!(check_base("http://example.com/v1").is_err());
    }
    #[test]
    fn claude_ignores_huge_block_index() {
        let r = feed(
            "anthropic",
            &[
                r#"data: {"type":"content_block_start","index":99999999,"content_block":{"type":"text","text":""}}"#,
                r#"data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
                r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"ok"}}"#,
                r#"data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":1}}"#,
                r#"data: {"type":"message_stop"}"#,
            ],
        )
        .unwrap();
        assert_eq!(r.text, "ok");
    }
}
