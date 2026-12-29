//! `eomara`: the command line. It talks to the running engine, so it sees the same folders, models and history as the web app.
mod board;
mod design;
mod doctor;
mod knowledge;
mod listen;
mod mcp_serve;
mod pilot;
mod plan;
mod serve;
mod team;
mod tui;
use clap::{Parser, Subcommand, ValueEnum};
use eomara_core::app::Config;
use reqwest::Method;
use serde_json::{Value, json};
use std::{
    io::{IsTerminal, Read, Write},
    path::PathBuf,
    time::Duration,
};

#[derive(Parser)]
#[command(
    name = "eomara",
    version,
    about = "Eomara AI: a private AI agent for this computer"
)]
struct Cli {
    /// Use a specific local email profile (or set EOMARA_EMAIL)
    #[arg(long = "email", id = "profile_email", global = true)]
    email: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// Show or manage local email profiles on this computer
    Profile {
        #[command(subcommand)]
        cmd: Option<ProfileCmd>,
    },
    /// Generate a one-time 8-character code to sign in from a phone or tablet
    Pair,
    /// Set up the `eomara` CLI on your PATH, check the engine, and optionally authorize a project folder
    Setup {
        /// Authorize a project folder for agents (e.g. `.`)
        #[arg(long)]
        folder: Option<PathBuf>,
        /// Allow agents to propose/apply changes in the authorized folder
        #[arg(long)]
        write: bool,
    },
    /// Start the engine and the web app
    Serve,
    /// Show whether the engine and the models are ready
    Status,
    /// Look at every part of the app, and say what to do about a problem. It changes nothing
    Doctor,
    /// List the models that can be used, or switch one off without deleting it
    Models {
        #[command(subcommand)]
        cmd: Option<ModelCmd>,
    },
    /// Write an architecture document: high-level and low-level design, sequence diagrams, data, APIs and phases
    Design {
        /// What the system is for
        goal: String,
        /// Where to save it. A name that ends with .pdf becomes a PDF, anything else Markdown
        #[arg(long)]
        save: Option<PathBuf>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, value_enum)]
        effort: Option<Level>,
    },
    /// Show how much work the model puts into an answer, or set it for the app, the editor and this command
    Effort {
        #[arg(value_enum)]
        level: Option<Level>,
        /// Let each model work as it does by itself
        #[arg(long, conflicts_with = "level")]
        reset: bool,
    },
    /// What you used: replies, tokens and agent tasks, counted on this computer
    Usage {
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=365))]
        days: u32,
    },
    /// Look whether there is a newer version. It installs nothing: the desktop app has a button for that
    Update,
    /// What the app remembers about you
    Memory {
        #[command(subcommand)]
        cmd: Option<MemoryCmd>,
    },
    /// List the agents that `ask` can start
    Agents,
    /// Give an agent a goal in a folder. It asks you before it changes anything
    Ask {
        goal: String,
        #[arg(long, default_value = ".")]
        folder: PathBuf,
        #[arg(long, default_value = "explorer")]
        agent: String,
        #[arg(long)]
        model: Option<String>,
        /// A file of the folder that the agent should read first. It can be given several times
        #[arg(long)]
        file: Vec<String>,
        /// `ask` before each change, accept `edits`, only `plan`, or run autonomously (`auto` / `turbo`)
        #[arg(long, value_enum, default_value = "ask")]
        mode: Mode,
        /// How much work the model puts into it: more takes longer, and gives the agent more steps
        #[arg(long, value_enum)]
        effort: Option<Level>,
        /// For a large task: one agent plans, this one works, and another checks the changes
        #[arg(long)]
        workflow: bool,
        /// Work in a separate git copy, so that the folder stays as it is until you take the changes in the app
        #[arg(long)]
        copy: bool,
        /// Go on from an earlier task: the id that `ask` showed for it
        #[arg(long)]
        after: Option<String>,
        /// Begin with the result of a finished task, also in another folder: the id that `ask` showed for it
        #[arg(long, value_name = "ID", conflicts_with_all = ["after", "from_review"])]
        from_task: Option<String>,
        /// Begin with the open findings of a review: the id that `review` showed for it
        #[arg(long, value_name = "ID", conflicts_with = "after")]
        from_review: Option<String>,
        /// A collection of your documents that the agent may search
        #[arg(long)]
        knowledge: Option<String>,
        /// Stop when the task has used this many tokens, 5000 or more
        #[arg(long, value_name = "NUMBER")]
        max_tokens: Option<u32>,
    },
    /// Several agents work on one goal, each in a copy of the project. You get one result, and your folder stays as it is until you take it
    Team(team::TeamArgs),
    /// Multi-step Plans across Knowledge, coding agents, and code review
    #[command(subcommand)]
    Plan(plan::PlanCmd),
    /// Collections of your documents, and answers from them with sources
    #[command(subcommand)]
    Knowledge(knowledge::KnowledgeCmd),
    /// Say what to do, and it operates the apps of this computer. It is off until you switch it on
    #[command(subcommand)]
    Pilot(pilot::PilotCmd),
    /// Download a model with Ollama, such as qwen3.5:9b
    Pull { model: String },
    /// Review the changes of a git folder
    Review {
        #[arg(long, default_value = ".")]
        folder: PathBuf,
        /// Only what is staged
        #[arg(long, conflicts_with = "base")]
        staged: bool,
        /// Compare this branch with another one, such as main
        #[arg(long)]
        base: Option<String>,
        #[arg(long)]
        model: Option<String>,
        /// For cloud models. A local model reviews in a fixed way
        #[arg(long, value_enum)]
        effort: Option<Level>,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
        /// End with status 1 when there is a critical or high finding
        #[arg(long)]
        strict: bool,
        /// Work without the running engine: nothing is stored, and cloud keys come from the environment
        #[arg(long)]
        standalone: bool,
    },
    /// Chat and let agents work, in the terminal
    Chat {
        #[arg(long)]
        folder: Option<PathBuf>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, value_enum)]
        effort: Option<Level>,
    },
    /// Keep the key that protects your stored keys in the macOS keychain, or in a file again
    Keychain { place: Place },
    /// Folders that agents may use
    #[command(subcommand)]
    Folder(FolderCmd),
    /// Tool servers (Model Context Protocol)
    #[command(subcommand)]
    Mcp(McpCmd),
    /// Offer search, reading and code review of one folder to another app, as an MCP server on standard input and output
    McpServe {
        #[arg(long, default_value = ".")]
        folder: PathBuf,
        /// Offer only the search in this collection of documents, and no folder. This suits a RAG agent, such as one made with LangGraph
        #[arg(long, conflicts_with = "folder")]
        knowledge: Option<String>,
    },
    /// Take back the last change of an agent, or a named one
    Undo {
        id: Option<String>,
        #[arg(long)]
        list: bool,
    },
    /// Store a key for `anthropic`, `openai` or `gemini`. The key is read from the input, not from the command
    Key {
        provider: String,
        #[arg(long)]
        base_url: Option<String>,
    },
    /// Make a code for a forgotten password
    ResetCode { email: String },
    /// Bring chats over from the file that "Export all chats" of the earlier app wrote
    Import { file: PathBuf },
    /// Bring chats over from the database of the first EminentAiAgent, `eminentai.db`. It is only read, and without --apply nothing is stored
    ImportFirst {
        database: PathBuf,
        /// The folder with its pictures, `Generated_images`
        #[arg(long)]
        images: Option<PathBuf>,
        #[arg(long)]
        apply: bool,
    },
    /// Write all your data to a file
    Export { file: PathBuf },
}
#[derive(ValueEnum, Clone, Copy, PartialEq)]
enum Place {
    On,
    Off,
}
/// How much work a model puts into an answer. A model without the level uses the nearest lower one.
#[derive(ValueEnum, Clone, Copy, PartialEq, Debug)]
enum Level {
    Low,
    Medium,
    High,
    #[value(alias = "xhigh")]
    Extra,
    Max,
}
impl Level {
    fn name(self) -> &'static str {
        match self {
            Level::Low => "low",
            Level::Medium => "medium",
            Level::High => "high",
            Level::Extra => "xhigh",
            Level::Max => "max",
        }
    }
}
/// The level as people call it.
fn called(level: &str) -> &str {
    if level == "xhigh" { "extra" } else { level }
}
/// Adds the level to a request. Without one, the engine uses the setting of the account.
fn with_effort(mut body: Value, level: Option<Level>) -> Value {
    if let Some(l) = level {
        body["effort"] = json!(l.name());
    }
    body
}
#[derive(ValueEnum, Clone, Copy, PartialEq)]
enum Mode {
    Ask,
    Edits,
    Plan,
    Auto,
    Turbo,
}
impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Ask => "ask",
            Mode::Edits => "edits",
            Mode::Plan => "plan",
            Mode::Auto => "auto",
            Mode::Turbo => "turbo",
        }
    }
}
#[derive(ValueEnum, Clone, Copy, PartialEq)]
enum Format {
    Text,
    Json,
    Sarif,
}
#[derive(Subcommand)]
enum ModelCmd {
    /// Use a model again
    On { name: String },
    /// Keep a model on the disk, but use it nowhere
    Off { name: String },
    /// Take the models out of the memory of this computer now
    Free,
}
#[derive(Subcommand)]
enum MemoryCmd {
    List,
    Add {
        text: String,
    },
    /// Take over a list that another assistant wrote: one entry for each line of a text file
    Import {
        file: PathBuf,
    },
    /// Forget one entry, by the id that `list` shows
    Remove {
        id: String,
    },
    /// Forget everything
    Clear {
        /// Do not ask first
        #[arg(long)]
        yes: bool,
    },
}
#[derive(Subcommand)]
enum FolderCmd {
    List,
    Add {
        path: PathBuf,
        /// Agents may propose changes
        #[arg(long)]
        write: bool,
        /// Cloud models (Claude, OpenAI, Gemini) may read it
        #[arg(long)]
        cloud: bool,
        /// The permission ends after so many hours, at most 720. Without it, a new folder stays open until you remove it
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..=720))]
        hours: Option<i64>,
    },
    Remove {
        path: PathBuf,
    },
}
#[derive(Subcommand)]
enum McpCmd {
    List,
    /// Add a server: a command, or an address that starts with http
    Add {
        name: String,
        #[arg(trailing_var_arg = true, required = true, allow_hyphen_values = true)]
        target: Vec<String>,
    },
    Test {
        name: String,
    },
    On {
        name: String,
    },
    Off {
        name: String,
    },
    Remove {
        name: String,
    },
}

#[derive(Subcommand)]
enum ProfileCmd {
    /// Show the active local profile
    Show,
    /// Set or update the email address of the active local profile
    SetEmail { email: String },
    /// List all local email profiles on this computer
    List,
    /// Create a new passwordless local email profile
    New { email: String },
    /// Switch the active default local profile to this email
    Use { email: String },
}

struct Api {
    http: reqwest::Client,
    base: String,
    token: String,
    email: Option<String>,
}
type Res<T> = Result<T, String>;
impl Api {
    fn new(cfg: &Config, email: Option<String>) -> Res<Self> {
        let token = std::fs::read_to_string(cfg.data.join("cli.token"))
            .map_err(|_| "The engine was never started here. Run `eomara serve` first.")?;
        Ok(Self {
            http: reqwest::Client::builder()
                .no_proxy()
                .build()
                .map_err(|e| e.to_string())?,
            base: format!("http://127.0.0.1:{}", cfg.port),
            token: token.trim().into(),
            email: email.filter(|e| !e.trim().is_empty()),
        })
    }
    fn req(&self, m: Method, path: &str) -> reqwest::RequestBuilder {
        let mut r = self
            .http
            .request(m, format!("{}{path}", self.base))
            .bearer_auth(&self.token);
        if let Some(ref e) = self.email {
            r = r.header("x-eomara-email", e.trim());
        }
        r
    }
    async fn call(&self, m: Method, path: &str, body: Option<Value>) -> Res<Value> {
        let mut r = self.req(m, path);
        if let Some(b) = body {
            r = r.json(&b);
        }
        let r = r.send().await.map_err(
            |_| "The engine does not answer. Start it with `eomara serve` or ./start.sh.",
        )?;
        let ok = r.status().is_success();
        let v: Value = r.json().await.unwrap_or_default();
        if ok {
            Ok(v)
        } else {
            Err(v["error"]
                .as_str()
                .unwrap_or("The engine refused the request.")
                .into())
        }
    }
    async fn get(&self, p: &str) -> Res<Value> {
        self.call(Method::GET, p, None).await
    }
    async fn post(&self, p: &str, b: Value) -> Res<Value> {
        self.call(Method::POST, p, Some(b)).await
    }
    /// The folder as the engine knows it. It is not added silently: that is a decision about privacy.
    async fn folder(&self, p: &PathBuf) -> Res<Value> {
        let p = eomara_core::tools::real(p).map_err(|_| "There is no such folder.")?;
        let w = self.get("/api/workspace").await?;
        w["folders"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|f| {
                f["path"]
                    .as_str()
                    .is_some_and(|x| std::path::Path::new(x) == p)
            })
            .cloned()
            .ok_or_else(|| {
                format!(
                    "Agents may not use this folder yet. Allow it with: eomara folder add '{}'",
                    p.display()
                )
            })
    }
    async fn server(&self, name: &str) -> Res<String> {
        let v = self.get("/api/plugins").await?;
        v["plugins"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| {
                p["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .map(|p| t(&p["id"]).into())
            .ok_or_else(|| format!("There is no server named {name}."))
    }
}
/// Text for the terminal, without the control codes that could move the cursor or hide something.
fn safe(s: &str) -> String {
    s.chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect()
}
fn t(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn main() {
    let cli = Cli::parse();
    let cfg = Config::from_env();
    let email = cli.email.or_else(|| std::env::var("EOMARA_EMAIL").ok());
    let done = match cli.cmd {
        Cmd::Serve => serve::run(),
        cmd => {
            serve::load_keys(&cfg);
            let rt = tokio::runtime::Runtime::new().expect("runtime");
            let done = rt.block_on(run(cmd, cfg, email));
            // A question that waits for a key would otherwise hold the program after Ctrl-C.
            rt.shutdown_background();
            done
        }
    };
    if let Err(e) = done {
        eprintln!("{}", safe(&e));
        std::process::exit(1);
    }
}
async fn run(cmd: Cmd, cfg: Config, email: Option<String>) -> Res<()> {
    if let Cmd::Setup { folder, write } = cmd {
        return setup_cli(&cfg, folder, write).await;
    }
    if let Cmd::Doctor = cmd {
        return doctor::run(&Config::from_env()).await;
    }
    if let Cmd::ResetCode { email } = &cmd {
        let db = eomara_core::db::Db::open(&cfg.data.join("eomara.db")).map_err(|e| e.msg)?;
        println!(
            "Open this address within 30 minutes and choose a new password:\nhttp://localhost:{}/app/reset#{}",
            cfg.port,
            eomara_core::auth::reset_code(&db, email).map_err(|e| e.msg)?
        );
        return Ok(());
    }
    if let Cmd::Keychain { place } = cmd {
        let on = place == Place::On;
        eomara_core::keys::move_key(&cfg.data, on).map_err(|e| e.msg)?;
        println!(
            "The key is now {}.",
            if on {
                "in the keychain. macOS may ask once for each program of this app that uses it, and again after an update"
            } else {
                "in the file secret.key, which only you can read"
            }
        );
        return Ok(());
    }
    if let Cmd::Review {
        folder,
        staged,
        base,
        model,
        format,
        strict,
        effort,
        standalone: true,
    } = cmd
    {
        let cloud = model
            .as_deref()
            .is_some_and(|m| eomara_core::llm::split(m).0 != "ollama");
        let api = standalone(cfg, &folder, cloud).await?;
        return review(&api, folder, staged, base, model, effort, format, strict).await;
    }
    let api = Api::new(&cfg, email)?;
    let data = cfg.data.clone();
    match cmd {
        Cmd::Serve | Cmd::Setup { .. } | Cmd::ResetCode { .. } | Cmd::Keychain { .. } => {
            unreachable!()
        }
        Cmd::Profile { cmd } => profile(&api, cmd.unwrap_or(ProfileCmd::Show)).await?,
        Cmd::Pair => {
            let v = api.post("/api/auth/pair", json!({})).await?;
            println!(
                "Pairing code: {} (valid for {} seconds)\nOpen the app on your phone, tap \"Use pairing code\", and enter this code.",
                t(&v["code"]),
                v["expires_in"].as_i64().unwrap_or(300)
            );
        }
        Cmd::Chat {
            folder,
            model,
            effort,
        } => {
            // Without a folder of agents, the chat itself still works.
            let f = match &folder {
                Some(p) => Some(api.folder(p).await?),
                None => api.folder(&".".into()).await.ok(),
            };
            tui::run(api, f, model, effort.map(Level::name)).await?;
        }
        Cmd::Status => {
            let h = api.get("/api/health").await?;
            println!(
                "engine: {} (version {})\nollama: {}\nmodel: {}\nweb app: {}/app/",
                t(&h["status"]),
                t(&h["version"]),
                t(&h["ollama"]),
                t(&h["default_model"]),
                api.base.replace("127.0.0.1", "localhost")
            );
        }
        Cmd::Doctor => {}
        Cmd::Pull { model } => pull(&api, model.trim()).await?,
        Cmd::Agents => {
            let v = api.get("/api/agents").await?;
            for a in v["agents"].as_array().into_iter().flatten() {
                println!("{:<24} {}", t(&a["id"]), t(&a["description"]));
            }
        }
        Cmd::Models {
            cmd: Some(ModelCmd::Free),
        } => {
            api.post("/api/models/free", json!({})).await?;
            println!("The memory is free again.");
        }
        Cmd::Models {
            cmd: Some(ModelCmd::On { name }),
        } => switch(&api, &name, true).await?,
        Cmd::Models {
            cmd: Some(ModelCmd::Off { name }),
        } => switch(&api, &name, false).await?,
        Cmd::Design {
            goal,
            save,
            model,
            effort,
        } => design::run(&api, &goal, save, model, effort).await?,
        Cmd::Effort { level, reset } => effort(&api, level, reset).await?,
        Cmd::Update => println!(
            "{}",
            newer(&api.post("/api/updates/check", json!({})).await?)
        ),
        Cmd::Usage { days } => usage(&api, days).await?,
        Cmd::Memory { cmd } => memory(&api, cmd.unwrap_or(MemoryCmd::List)).await?,
        Cmd::Models { cmd: None } => {
            let m = api.get("/api/models").await?;
            for x in m["installed"].as_array().into_iter().flatten() {
                println!(
                    "{}{}  [{}]{}",
                    t(&x["name"]),
                    if x["name"] == m["default"] {
                        " (default)"
                    } else {
                        ""
                    },
                    x["capabilities"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(t)
                        .collect::<Vec<_>>()
                        .join(", "),
                    levels(x)
                );
            }
            // Which are off is for the one who manages the models. For others there is nothing to see here.
            let local = api.get("/api/models/local").await.unwrap_or_default();
            for x in local["installed"].as_array().into_iter().flatten() {
                if x["on"] == false {
                    println!("{}  [off]", t(&x["name"]));
                } else if x["loaded"] == true {
                    println!("{} is in memory now", t(&x["name"]));
                }
            }
        }
        Cmd::Ask {
            goal,
            folder,
            agent,
            model,
            file,
            mode,
            effort,
            workflow,
            copy,
            after,
            from_task,
            from_review,
            knowledge,
            max_tokens,
        } => {
            let goal = if file.is_empty() {
                goal
            } else {
                format!("{goal}\n\nRead these files first: {}", file.join(", "))
            };
            let f = api.folder(&folder).await?;
            let known = match knowledge {
                Some(k) => knowledge::named(&api, &k).await?["id"].clone(),
                None => Value::Null,
            };
            let mut body = json!({ "agent": agent, "goal": goal, "folder": f["id"], "model": model, "mode": mode.name(), "isolated": copy, "parent": after, "workflow": workflow, "knowledge_id": known,
                // Without a person at the terminal, a question would only wait.
                "questions": std::io::stdin().is_terminal() });
            if let Some((kind, id)) = from_task
                .map(|id| ("run", id))
                .or(from_review.map(|id| ("review", id)))
            {
                body["from"] = json!({ "kind": kind, "id": id });
            }
            // Left out, a task that goes on keeps the limit that it had.
            if let Some(n) = max_tokens {
                body["token_limit"] = json!(n);
            }
            ask(&api, with_effort(body, effort)).await?;
        }
        Cmd::Review {
            folder,
            staged,
            base,
            model,
            format,
            strict,
            effort,
            ..
        } => review(&api, folder, staged, base, model, effort, format, strict).await?,
        Cmd::Team(a) => team::run(&api, &data, a).await?,
        Cmd::Plan(cmd) => plan::run(&api, cmd).await?,
        Cmd::Knowledge(cmd) => knowledge::run(&api, cmd).await?,
        Cmd::Pilot(cmd) => pilot::run(&api, cmd).await?,
        Cmd::McpServe { folder, knowledge } => {
            mcp_serve::run(&api, &folder, knowledge.as_deref()).await?
        }
        Cmd::Folder(FolderCmd::List) => {
            for f in api.get("/api/workspace").await?["folders"]
                .as_array()
                .into_iter()
                .flatten()
            {
                println!(
                    "{}  [{}{}{}]",
                    t(&f["path"]),
                    t(&f["access"]),
                    match f["expires_at"].as_str() {
                        Some(_) if f["ended"] == true => ", ended".into(),
                        Some(end) => format!(", until {end}"),
                        None => String::new(),
                    },
                    if f["cloud_allowed"] == true {
                        ", cloud models allowed"
                    } else {
                        ""
                    }
                );
            }
        }
        Cmd::Folder(FolderCmd::Add {
            path,
            write,
            cloud,
            hours,
        }) => {
            let p = eomara_core::tools::real(path).map_err(|_| "There is no such folder.")?;
            let mut ask = json!({ "path": p, "access": if write { "write" } else { "read" }, "cloud_allowed": cloud });
            if let Some(h) = hours {
                ask["hours"] = json!(h);
            }
            let f = api.post("/api/workspace/folders", ask).await?;
            println!(
                "Agents may now {} {}.",
                if write {
                    "read, and propose changes in,"
                } else {
                    "read"
                },
                t(&f["folder"]["path"])
            );
        }
        Cmd::Folder(FolderCmd::Remove { path }) => {
            let f = api.folder(&path).await?;
            api.call(
                Method::DELETE,
                &format!("/api/workspace/folders/{}", t(&f["id"])),
                None,
            )
            .await?;
            println!("Removed. The files themselves are untouched.");
        }
        Cmd::Mcp(McpCmd::List) => {
            for p in api.get("/api/plugins").await?["plugins"]
                .as_array()
                .into_iter()
                .flatten()
            {
                println!(
                    "{}  [{}, {}, {}]",
                    t(&p["name"]),
                    t(&p["transport"]),
                    if p["enabled"] == true { "on" } else { "off" },
                    t(&p["policy_profile"])
                );
            }
        }
        Cmd::Mcp(McpCmd::Add { name, target }) => {
            let web = target[0].starts_with("http://") || target[0].starts_with("https://");
            let config = if web {
                json!({ "endpoint": target[0] })
            } else {
                json!({ "command": target[0], "args": target[1..], "endpoint": target.join(" ") })
            };
            api.post("/api/plugins", json!({ "name": name, "transport": if web { "streamable_http" } else { "stdio" }, "config": config })).await?;
            println!(
                "Added, and still off. Look at its tools with `eomara mcp test '{name}'`, then `eomara mcp on '{name}'`."
            );
        }
        Cmd::Mcp(McpCmd::Test { name }) => {
            let id = api.server(&name).await?;
            for x in api
                .post(&format!("/api/plugins/{id}/test"), json!({}))
                .await?["tools"]
                .as_array()
                .into_iter()
                .flatten()
            {
                println!(
                    "{}",
                    safe(&format!(
                        "{}{}\n  {}",
                        t(&x["name"]),
                        if x["read_only"] == true {
                            " (says it only reads)"
                        } else {
                            ""
                        },
                        t(&x["description"])
                    ))
                );
            }
        }
        Cmd::Mcp(McpCmd::On { name }) => {
            let id = api.server(&name).await?;
            api.call(
                Method::PATCH,
                &format!("/api/plugins/{id}"),
                Some(json!({ "enabled": true })),
            )
            .await?;
            println!("On.");
        }
        Cmd::Mcp(McpCmd::Off { name }) => {
            let id = api.server(&name).await?;
            api.call(
                Method::PATCH,
                &format!("/api/plugins/{id}"),
                Some(json!({ "enabled": false })),
            )
            .await?;
            println!("Off.");
        }
        Cmd::Mcp(McpCmd::Remove { name }) => {
            let id = api.server(&name).await?;
            api.call(Method::DELETE, &format!("/api/plugins/{id}"), None)
                .await?;
            println!("Removed.");
        }
        Cmd::Undo { id, list } => {
            let all = api.get("/api/checkpoints").await?["checkpoints"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if list {
                for c in &all {
                    println!(
                        "{}  {}  {}/{}{}",
                        t(&c["id"]),
                        t(&c["created_at"]),
                        t(&c["folder"]),
                        t(&c["path"]),
                        if c["undone_at"].is_null() {
                            ""
                        } else {
                            "  (taken back)"
                        }
                    );
                }
                return Ok(());
            }
            let id = id
                .or_else(|| {
                    all.iter()
                        .find(|c| c["undone_at"].is_null())
                        .map(|c| t(&c["id"]).to_string())
                })
                .ok_or("There is no change to take back.")?;
            println!(
                "Restored {}.",
                t(&api
                    .post(&format!("/api/checkpoints/{id}/undo"), json!({}))
                    .await?["path"])
            );
        }
        Cmd::Key { provider, base_url } => {
            if std::io::stdin().is_terminal() {
                eprintln!(
                    "Paste the key and press Return, then Ctrl-D. It will be visible while you type."
                );
            }
            let mut key = String::new();
            std::io::stdin()
                .read_to_string(&mut key)
                .map_err(|e| e.to_string())?;
            let r = api
                .call(
                    Method::PUT,
                    &format!("/api/providers/{provider}"),
                    Some(json!({ "key": key.trim(), "base_url": base_url })),
                )
                .await?;
            println!(
                "{}",
                if r["check"]["ok"] == true {
                    format!("Stored. {} models are available.", r["check"]["models"])
                } else if r["check"].is_null() {
                    "The key is removed.".into()
                } else {
                    format!("Stored, but the check failed: {}", t(&r["check"]["error"]))
                }
            );
        }
        Cmd::Import { file } => {
            let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
            let v = serde_json::from_str(&text).map_err(|_| "This is not a JSON file.")?;
            let r = api.post("/api/import/chats", v).await?;
            println!(
                "{} chats with {} messages were added. {} were here already, {} had no text.",
                r["imported"], r["messages"], r["already_there"], r["empty"]
            );
        }
        Cmd::ImportFirst {
            database,
            images,
            apply,
        } => {
            let full = |p: &PathBuf| {
                eomara_core::tools::real(p).map_err(|_| format!("There is no {}.", p.display()))
            };
            let images = images.as_ref().map(full).transpose()?;
            let r = api
                .post(
                    "/api/import/first-app",
                    json!({ "database": full(&database)?, "images": images, "apply": apply }),
                )
                .await?;
            for (k, name) in [
                ("chats", "Chats"),
                ("messages", "Messages"),
                ("pictures", "Pictures"),
                ("documents", "Documents"),
                ("already_there", "Chats that are here already"),
                ("empty", "Chats without messages, left out"),
                (
                    "skipped_messages",
                    "System, tool and empty messages, left out",
                ),
                ("missing_pictures", "Pictures that were not found"),
            ] {
                if r[k] != 0 || k == "chats" {
                    println!("{name}: {}", r[k]);
                }
            }
            for p in r["problems"].as_array().into_iter().flatten() {
                println!("Problem: {}", t(p));
            }
            if !apply {
                println!("Nothing was stored. To store it, run this again with --apply.");
            }
        }
        Cmd::Export { file } => {
            let v = api.get("/api/export").await?;
            std::fs::write(&file, format!("{v:#}")).map_err(|e| e.to_string())?;
            println!("Written to {}.", file.display());
        }
    }
    Ok(())
}
async fn profile(api: &Api, cmd: ProfileCmd) -> Res<()> {
    match cmd {
        ProfileCmd::Show => {
            let u = api.get("/api/auth/me").await?;
            let email = if u["email_set"] == false {
                "local (no email set)"
            } else {
                t(&u["email"])
            };
            println!(
                "email: {email}\nmode: {}\nadmin: {}",
                t(&u["auth_mode"]),
                u["is_admin"] == true
            );
        }
        ProfileCmd::SetEmail { email } => {
            let u = api
                .call(
                    Method::PUT,
                    "/api/profile/email",
                    Some(json!({ "email": email })),
                )
                .await?;
            println!("Active profile linked to {}", t(&u["email"]));
        }
        ProfileCmd::List => {
            let v = api.get("/api/profiles").await?;
            for p in v["profiles"].as_array().into_iter().flatten() {
                let mark = if p["active"] == true { "*" } else { " " };
                let label = if p["email_set"] == false {
                    "local (no email)"
                } else {
                    t(&p["email"])
                };
                println!("{mark} {:<32} [{}]", label, t(&p["auth_mode"]));
            }
        }
        ProfileCmd::New { email } => {
            let v = api.post("/api/profiles", json!({ "email": email })).await?;
            println!("Created local profile {}", t(&v["profile"]["email"]));
        }
        ProfileCmd::Use { email } => {
            let target = email.trim().to_lowercase();
            let v = api.get("/api/profiles").await?;
            let id = v["profiles"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| t(&p["email"]).eq_ignore_ascii_case(&target))
                .and_then(|p| p["id"].as_str())
                .ok_or_else(|| format!("No local profile found for {target}."))?
                .to_string();
            let u = api
                .post(&format!("/api/profiles/{id}/switch"), json!({}))
                .await?;
            println!("Switched active local profile to {}", t(&u["email"]));
        }
    }
    Ok(())
}

/// An engine inside this process, for one review. It keeps nothing, and needs no account and no running engine.
async fn standalone(cfg: Config, folder: &PathBuf, cloud: bool) -> Res<Api> {
    let app = eomara_core::app::App::in_memory(cfg).map_err(|e| e.msg)?;
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string())?;
    let api = Api {
        http: reqwest::Client::builder()
            .no_proxy()
            .build()
            .map_err(|e| e.to_string())?,
        base: format!("http://{}", l.local_addr().map_err(|e| e.to_string())?),
        token: app.cli_token.clone(),
        email: None,
    };
    tokio::spawn(async move { axum::serve(l, eomara_core::server::router(app)).await });
    let p = eomara_core::tools::real(folder).map_err(|_| "There is no such folder.")?;
    api.post(
        "/api/workspace/folders",
        json!({ "path": p, "access": "read", "cloud_allowed": cloud }),
    )
    .await?;
    Ok(api)
}
#[allow(clippy::too_many_arguments)]
async fn review(
    api: &Api,
    folder: PathBuf,
    staged: bool,
    base: Option<String>,
    model: Option<String>,
    effort: Option<Level>,
    format: Format,
    strict: bool,
) -> Res<()> {
    let f = api.folder(&folder).await?;
    let mode = if staged {
        "staged"
    } else if base.is_some() {
        "branch"
    } else {
        "working"
    };
    let r = api
        .post(
            "/api/reviews",
            with_effort(
                json!({ "folder_id": f["id"], "mode": mode, "base": base, "model": model }),
                effort,
            ),
        )
        .await?;
    let path = format!("/api/reviews/{}", t(&r["id"]));
    eprintln!(
        "Reviewing {} changed file(s) with {} …\n· review {}",
        r["files"],
        t(&r["model"]),
        t(&r["id"])
    );
    let r = loop {
        let r = api.get(&path).await?;
        if r["status"] != "running" {
            break r;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    if r["status"] == "failed" {
        return Err(t(&r["error"]).into());
    }
    match format {
        Format::Json => println!("{r:#}"),
        Format::Sarif => println!("{:#}", api.get(&format!("{path}/sarif")).await?),
        Format::Text => {
            for x in r["findings"].as_array().into_iter().flatten() {
                println!(
                    "{}",
                    safe(&format!(
                        "{}:{}  {} ({})\n  {}\n  {}\n",
                        t(&x["path"]),
                        x["line"],
                        t(&x["severity"]).to_uppercase(),
                        t(&x["category"]),
                        t(&x["title"]),
                        t(&x["body"]).replace('\n', "\n  ")
                    ))
                );
            }
            println!("{}", t(&r["summary"]));
        }
    }
    if strict
        && r["findings"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|x| ["critical", "high"].contains(&t(&x["severity"])))
    {
        std::process::exit(1);
    }
    Ok(())
}
async fn switch(api: &Api, name: &str, on: bool) -> Res<()> {
    let ask = json!({ "model": name, "on": on });
    api.call(Method::PUT, "/api/models/switch", Some(ask))
        .await?;
    if !on {
        println!("{} is off. It stays on the disk.", safe(name));
        return Ok(());
    }
    let local = api.get("/api/models/local").await?;
    let large = local["installed"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|m| m["name"] == name && m["fits"] == false);
    println!(
        "{} is on.{}",
        safe(name),
        if large {
            " It is larger than what this computer can hold well, so it may answer very slowly."
        } else {
            ""
        }
    );
    Ok(())
}
/// The levels of a model, for the list.
fn levels(m: &Value) -> String {
    let all: Vec<&str> = m["efforts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| called(t(e)))
        .collect();
    if all.is_empty() {
        String::new()
    } else {
        format!("  effort: {}", all.join(", "))
    }
}
async fn effort(api: &Api, level: Option<Level>, reset: bool) -> Res<()> {
    if level.is_some() || reset {
        let name = level.map_or("", Level::name);
        api.call(
            Method::PUT,
            "/api/settings",
            Some(json!({ "preferences": { "effort": name } })),
        )
        .await?;
    }
    let set = api.get("/api/settings").await?;
    let set = &set["settings"]["preferences"];
    println!(
        "Effort: {}",
        match t(&set["effort"]) {
            "" => "what each model does by itself",
            l => called(l),
        }
    );
    for (work, l) in set["work_efforts"].as_object().into_iter().flatten() {
        if !t(l).is_empty() {
            println!("  for {}: {}", safe(work), called(t(l)));
        }
    }
    Ok(())
}
/// What the search for a newer version found, in words.
fn newer(v: &Value) -> String {
    let (now, new) = (t(&v["current"]), t(&v["latest"]));
    if v["newer"] != true {
        return format!("Eomara AI {now} is the newest version.");
    }
    let how = if v["install"] == "yes" {
        "Install it in the app under Settings, Updates".to_string()
    } else {
        format!("Download it from {}", t(&v["page"]))
    };
    format!("Eomara AI {new} is available. You have {now}. {how}.")
}
async fn usage(api: &Api, days: u32) -> Res<()> {
    let r = api.get(&format!("/api/usage/report?days={days}")).await?;
    let sum = |list: &Value, key: &str| -> i64 {
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x[key].as_i64())
            .sum()
    };
    println!(
        "Last {days} days: {} messages, {} agent tasks",
        sum(&r["per_day"], "messages"),
        r["runs"]
    );
    for m in r["models"].as_array().into_iter().flatten() {
        println!(
            "  {}  {} replies, {} tokens",
            safe(t(&m["model"])),
            m["replies"],
            m["tokens"]
        );
    }
    Ok(())
}
/// The end of an id. The start of it is a time, which entries can share.
fn short(id: &str) -> &str {
    id.get(id.len().saturating_sub(8)..).unwrap_or(id)
}
async fn memory(api: &Api, cmd: MemoryCmd) -> Res<()> {
    let all = || async {
        let v = api.get("/api/memories").await?;
        Ok::<_, String>(v["memories"].as_array().cloned().unwrap_or_default())
    };
    match cmd {
        MemoryCmd::List => {
            let list = all().await?;
            for m in &list {
                let id = short(t(&m["id"]));
                let from = if m["learned"] == true {
                    "  (from a chat)"
                } else {
                    ""
                };
                println!("{id}  {}{from}", safe(t(&m["text"])));
            }
            if list.is_empty() {
                println!("Nothing yet. Add something with: eomara memory add \"...\"");
            }
        }
        MemoryCmd::Add { text } => {
            api.post("/api/memories", json!({ "text": text })).await?;
            println!("Saved.");
        }
        MemoryCmd::Import { file } => {
            let text = std::fs::read_to_string(&file)
                .map_err(|e| format!("Could not read {}: {e}", file.display()))?;
            let r = api
                .post("/api/memories/import", json!({ "text": text }))
                .await?;
            println!("{} added, {} known already.", r["added"], r["known"]);
            for x in r["skipped"].as_array().into_iter().flatten() {
                println!("Left out: {}", safe(t(&x["why"])));
            }
        }
        MemoryCmd::Remove { id } => {
            let list = all().await?;
            let mut found = list
                .iter()
                .filter(|m| t(&m["id"]) == id || short(t(&m["id"])) == id);
            let (Some(m), None) = (found.next(), found.next()) else {
                return Err("Give the id of one entry, as `eomara memory list` shows it.".into());
            };
            api.call(
                Method::DELETE,
                &format!("/api/memories/{}", t(&m["id"])),
                None,
            )
            .await?;
            println!("Forgotten: {}", safe(t(&m["text"])));
        }
        MemoryCmd::Clear { yes } => {
            let n = all().await?.len();
            if !yes {
                if !std::io::stdin().is_terminal() {
                    return Err("Add --yes to forget everything.".into());
                }
                eprint!("Forget all {n} entries for good? [y/N] ");
                let _ = std::io::stderr().flush();
                let mut l = String::new();
                std::io::stdin()
                    .read_line(&mut l)
                    .map_err(|e| e.to_string())?;
                if !matches!(l.trim().to_lowercase().as_str(), "y" | "yes") {
                    println!("Nothing was changed.");
                    return Ok(());
                }
            }
            let r = api.call(Method::DELETE, "/api/memories", None).await?;
            println!("{} entries are forgotten.", r["deleted"]);
        }
    }
    Ok(())
}
async fn pull(api: &Api, name: &str) -> Res<()> {
    api.post("/api/models/pulls", json!({ "model": name }))
        .await?;
    let gb = |v: &Value| v.as_f64().unwrap_or(0.0) / 1e9;
    let mut before = String::new();
    loop {
        let v = api.get("/api/models/local").await?;
        let p = v["pulls"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["name"] == name)
            .ok_or("The download is gone.")?;
        if p["ended"] == true {
            eprintln!();
            return match p["error"].as_str() {
                Some(e) => Err(e.into()),
                None => {
                    println!("{} is on this computer now.", safe(name));
                    Ok(())
                }
            };
        }
        let now = format!(
            "{} {:.1} of {:.1} GB",
            safe(t(&p["status"])),
            gb(&p["done"]),
            gb(&p["total"])
        );
        if now != before {
            eprint!("\r{now:<78}");
            before = now;
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}
/// Says it once when a planned and checked task goes on to its next part.
fn new_stage(run: &Value, before: &mut String) -> Option<&'static str> {
    let now = t(&run["stage"]);
    if run["workflow"] != true || now == before {
        return None;
    }
    *before = now.into();
    match now {
        "planning" => Some("== 1 of 3: plan"),
        "working" => Some("== 2 of 3: work"),
        "checking" => Some("== 3 of 3: check"),
        _ => None,
    }
}
/// Asks the person. Nobody at the terminal means no.
fn ask_yes(question: &str) -> Res<bool> {
    if !std::io::stdin().is_terminal() {
        eprintln!("Refused, because nobody can answer here.");
        return Ok(false);
    }
    let l = ask_line(&format!("{question} [y/N] "))?;
    Ok(matches!(l.to_lowercase().as_str(), "y" | "yes"))
}
fn ask_line(prompt: &str) -> Res<String> {
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let mut l = String::new();
    std::io::stdin()
        .read_line(&mut l)
        .map_err(|e| e.to_string())?;
    Ok(l.trim().into())
}
/// The answer to a question of an agent. The number of an option stands for its words.
fn chosen(line: &str, options: &[&str]) -> String {
    let n = line.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
    n.and_then(|n| options.get(n))
        .map_or(line, |o| *o)
        .to_string()
}
/// What the engine did, whatever the model says about it.
fn recorded(run: &Value) -> Option<String> {
    let l: Vec<&str> = run["record"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    (!l.is_empty()).then(|| format!("Recorded by the engine: {}.", l.join(". ")))
}
async fn ask(api: &Api, body: Value) -> Res<()> {
    let r = api.post("/api/agent/runs", body).await?;
    eprintln!("· task {}", t(&r["id"]));
    let path = format!("/api/agent/runs/{}", t(&r["id"]));
    let (mut shown, mut stage, mut waits) = (0, String::new(), false);
    loop {
        let r = api.get(&path).await?;
        if r["state"] == "waiting" && !waits {
            eprintln!("· Waits for its turn. Another task uses the local model.");
        }
        waits = r["state"] == "waiting";
        if let Some(s) = new_stage(&r, &mut stage) {
            eprintln!("{s}");
        }
        for x in r["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .skip(shown)
            .take_while(|x| x["decision"] != "pending")
        {
            shown += 1;
            eprintln!(
                "{}",
                safe(&format!(
                    "· {} {} [{}]",
                    t(&x["tool"]),
                    x["args"].to_string().chars().take(140).collect::<String>(),
                    t(&x["decision"])
                ))
            );
        }
        match t(&r["state"]) {
            state @ ("done" | "halted") => {
                if state == "done" {
                    println!("{}", safe(t(&r["final_answer"])));
                }
                if let Some(l) = recorded(&r) {
                    eprintln!("· {}", safe(&l));
                }
                for n in r["suggested_notes"].as_array().into_iter().flatten() {
                    eprintln!(
                        "· {}",
                        safe(&format!(
                            "Suggests a note for later tasks: {}. Keep it in the app under Space.",
                            t(&n["text"])
                        ))
                    );
                }
                return if state == "done" {
                    Ok(())
                } else {
                    Err(t(&r["halt_reason"]).into())
                };
            }
            "awaiting_approval" if r["pending_approval"]["question"].is_string() => {
                let p = &r["pending_approval"];
                eprintln!(
                    "\n{}",
                    safe(&format!("The agent asks: {}", t(&p["question"])))
                );
                let options: Vec<&str> = p["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(t)
                    .collect();
                for (i, o) in options.iter().enumerate() {
                    eprintln!("{}", safe(&format!("  {}. {o}", i + 1)));
                }
                let said = chosen(
                    &ask_line("Your answer (empty: the agent decides): ")?,
                    &options,
                );
                let body = json!({ "action_digest": p["action_digest"], "approved": !said.is_empty(), "text": said });
                // Words that look like a key are refused, and then the question is still open.
                if let Err(e) = api
                    .post(&format!("{path}/approvals/{}", t(&p["step_id"])), body)
                    .await
                {
                    eprintln!("{}", safe(&e));
                }
            }
            "awaiting_approval" => {
                let p = &r["pending_approval"];
                eprintln!(
                    "\n{}",
                    safe(&format!(
                        "The agent wants to use {}. {}\n{}",
                        t(&p["tool"]),
                        t(&p["reason"]),
                        p["diff"]
                            .as_str()
                            .map_or_else(|| format!("{:#}", p["args"]), str::to_string)
                    ))
                );
                let yes = ask_yes("Allow this once?")?;
                let why = if yes || !std::io::stdin().is_terminal() {
                    String::new()
                } else {
                    ask_line("What should it do instead? (optional) ")?
                };
                let body =
                    json!({ "action_digest": p["action_digest"], "approved": yes, "text": why });
                if let Err(e) = api
                    .post(&format!("{path}/approvals/{}", t(&p["step_id"])), body)
                    .await
                {
                    eprintln!("{}", safe(&e));
                }
            }
            _ => tokio::time::sleep(Duration::from_millis(400)).await,
        }
    }
}

async fn setup_cli(cfg: &Config, folder: Option<PathBuf>, write: bool) -> Res<()> {
    let exe =
        std::env::current_exe().map_err(|e| format!("Could not locate eomara binary: {e}"))?;
    let bin_dir = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(eomara_core::app::home)
            .join("EomaraAI")
            .join("bin")
    } else {
        eomara_core::app::home().join(".local").join("bin")
    };
    std::fs::create_dir_all(&bin_dir)
        .map_err(|e| format!("Could not create {}: {e}", bin_dir.display()))?;
    let target = bin_dir.join(if cfg!(windows) {
        "eomara.exe"
    } else {
        "eomara"
    });
    if target != exe {
        if target.exists() || target.symlink_metadata().is_ok() {
            let _ = std::fs::remove_file(&target);
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&exe, &target).map_err(|e| {
            format!(
                "Could not link {} -> {}: {e}",
                target.display(),
                exe.display()
            )
        })?;
        #[cfg(not(unix))]
        std::fs::copy(&exe, &target).map_err(|e| {
            format!(
                "Could not copy {} -> {}: {e}",
                exe.display(),
                target.display()
            )
        })?;
    }
    println!("Installed CLI at: {}", target.display());
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d == bin_dir))
        .unwrap_or(false);
    if !on_path {
        if cfg!(windows) {
            println!(
                "Add {} to your User PATH to run `eomara` from any terminal.",
                bin_dir.display()
            );
        } else {
            println!(
                "Add to your shell profile (~/.zshrc or ~/.bashrc):\n  export PATH=\"{}:$PATH\"",
                bin_dir.display()
            );
        }
    }
    match Api::new(cfg, None) {
        Ok(api) => match api.get("/api/health").await {
            Ok(h) => {
                println!(
                    "Engine: {} (default model: {})",
                    t(&h["status"]),
                    t(&h["default_model"])
                );
                if let Some(p) = folder {
                    let real =
                        eomara_core::tools::real(&p).map_err(|_| "There is no such folder.")?;
                    let res = api
                        .post(
                            "/api/workspace/folders",
                            json!({
                                "path": real,
                                "access": if write { "write" } else { "read" },
                                "cloud_allowed": false
                            }),
                        )
                        .await?;
                    println!(
                        "Authorized folder ({}): {}",
                        if write { "read/write" } else { "read-only" },
                        t(&res["folder"]["path"])
                    );
                }
            }
            Err(_) => {
                println!("Engine is not running yet. Start it with: eomara serve (or ./start.sh)")
            }
        },
        Err(_) => {
            println!("Engine has not been started yet. Start it with: eomara serve (or ./start.sh)")
        }
    }
    println!("\nQuick commands (same capabilities as the VS Code extension):");
    println!(
        "  eomara folder add . --write                     # allow agents to edit this project"
    );
    println!(
        "  eomara chat                                     # interactive TUI (/auto, /turbo, /attach, /review, /model)"
    );
    println!("  eomara ask --agent engineer --mode auto \"...\"   # autonomous coding agent");
    println!("  eomara ask --agent engineer --mode turbo \"...\"  # fast autonomous mode");
    println!("  eomara ask --agent engineer --effort high --workflow \"...\"  # plan, work, check");
    println!(
        "  eomara effort high                              # how much work goes into an answer"
    );
    println!(
        "  eomara design \"...\" --save design.md            # architecture document (.md or .pdf)"
    );
    println!("  eomara review                                   # AI code review on git diff");
    println!(
        "  eomara knowledge ask NAME \"...\"                # an answer from your documents, with sources"
    );
    println!(
        "  eomara pilot on --practice                      # try out how it operates apps for you"
    );
    println!("  eomara undo                                     # roll back the last agent edit");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_newer_version_is_told_with_the_way_to_it() {
        let mut v = json!({ "current": "1.1.0", "latest": "1.1.0", "newer": false });
        assert!(newer(&v).contains("newest"));
        v = json!({ "current": "1.1.0", "latest": "1.2.0", "newer": true, "install": "no", "page": "https://example.test/1.2.0" });
        assert!(newer(&v).contains("https://example.test/1.2.0"));
        v["install"] = json!("yes");
        assert!(newer(&v).contains("Settings, Updates"));
    }
    #[test]
    fn effort_is_read_and_sent_only_when_it_was_given() {
        let level = |a: &[&str]| match Cli::try_parse_from(a).map(|c| c.cmd) {
            Ok(Cmd::Ask {
                effort, workflow, ..
            }) => Some((effort, workflow)),
            _ => None,
        };
        let ask = ["eomara", "ask", "goal"];
        assert_eq!(level(&ask), Some((None, false)));
        for (word, name) in [("extra", "xhigh"), ("xhigh", "xhigh"), ("low", "low")] {
            let (l, w) = level(&[&ask[..], &["--effort", word, "--workflow"]].concat()).unwrap();
            assert_eq!((l.unwrap().name(), w), (name, true));
        }
        assert_eq!(level(&[&ask[..], &["--effort", "huge"]].concat()), None);
        assert_eq!(with_effort(json!({}), None), json!({}));
        assert_eq!(
            with_effort(json!({}), Some(Level::Extra)),
            json!({ "effort": "xhigh" })
        );
    }
    #[test]
    fn knowledge_and_pilot_are_understood() {
        let read = |a: &[&str]| {
            Cli::try_parse_from([&["eomara"], a].concat())
                .map(|c| c.cmd)
                .map_err(|_| ())
        };
        assert!(
            matches!(read(&["knowledge", "add", "K", "a.md", "b.md"]), Ok(Cmd::Knowledge(knowledge::KnowledgeCmd::Add { paths, .. })) if paths.len() == 2)
        );
        assert!(
            read(&["knowledge", "add", "K"]).is_err(),
            "nothing to add is a mistake"
        );
        assert!(matches!(
            read(&["pilot", "on", "--practice"]),
            Ok(Cmd::Pilot(pilot::PilotCmd::On {
                practice: true,
                auto: false
            }))
        ));
        assert!(matches!(
            read(&["pilot", "set", "opening", "ask"]),
            Ok(Cmd::Pilot(pilot::PilotCmd::Set { what: pilot::Setting::Opening, to })) if to == "ask"
        ));
        assert!(read(&["pilot", "set", "volume", "low"]).is_err());
        // Words without “do” must not start anything on the computer.
        assert!(read(&["pilot", "open Notes"]).is_err());
        // A collection is offered alone, never together with a folder.
        assert!(
            matches!(read(&["mcp-serve", "--knowledge", "K"]), Ok(Cmd::McpServe { knowledge: Some(k), .. }) if k == "K")
        );
        assert!(read(&["mcp-serve", "--knowledge", "K", "--folder", "."]).is_err());
    }
    #[test]
    fn every_level_of_the_command_is_one_of_the_engine() {
        for l in Level::value_variants() {
            assert_eq!(
                eomara_core::effort::Effort::read(l.name()).map(|e| e.name()),
                Some(l.name())
            );
        }
    }
    #[test]
    fn a_stage_is_said_once() {
        let mut before = String::new();
        let run = json!({ "workflow": true, "stage": "planning" });
        assert_eq!(chosen("2", &["a", "b"]), "b");
        assert_eq!(chosen("3", &["a", "b"]), "3");
        assert_eq!(chosen("0", &["a"]), "0");
        assert_eq!(chosen("use tabs", &["a"]), "use tabs");
        assert_eq!(recorded(&json!({ "record": [] })), None);
        assert_eq!(
            recorded(&json!({ "record": ["Changed a.txt", "You refused one action"] })).unwrap(),
            "Recorded by the engine: Changed a.txt. You refused one action."
        );
        assert!(new_stage(&run, &mut before).is_some_and(|s| s.contains("plan")));
        assert_eq!(new_stage(&run, &mut before), None);
        let plain = json!({ "workflow": false, "stage": "working" });
        assert_eq!(new_stage(&plain, &mut before), None);
    }
}
