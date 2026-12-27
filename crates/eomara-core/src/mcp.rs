//! Tools of other programs, through the Model Context Protocol. A server is off until the owner switches it on, and its tools ask
//! before each use. The owner can allow or block single tools. What was allowed holds for the tool as the owner saw it: when its
//! description or its arguments change, or when a tool is new, it asks again.
use crate::{
    app::S,
    auth::User,
    data::named,
    db::{new_id, now},
    err::{ApiError, R, bad, gone},
    guard::{clip, wrap_untrusted},
    http::Body,
    keys::sha,
    llm::{ToolDef, s},
    mcp_client::{Client, RunContext},
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, GetPromptRequestParams, ReadResourceRequestParams},
    service::RunningService,
    transport::{
        StreamableHttpClientTransport, TokioChildProcess,
        streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde_json::{Value, json};
use std::{collections::HashMap, process::Stdio, sync::Arc, time::Duration};

pub struct Tool {
    pub def: ToolDef,
    pub server: usize,
    pub name: String,
    pub read_only: bool,
    /// Not a tool of the server, but the way to read what it offers.
    pub reads: bool,
    digest: String,
}
pub struct Server {
    pub id: String,
    pub name: String,
    client: RunningService<RoleClient, Client>,
}
#[derive(Default)]
pub struct Hub {
    pub servers: Vec<Server>,
    pub tools: Vec<Tool>,
    pub failed: Vec<String>,
    /// Servers with more tools than an agent gets.
    pub cut: Vec<String>,
    ctx: Option<Arc<RunContext>>,
}
/// An agent gets at most this many tools of one server, because each of them takes room in the context of the model.
const MOST: usize = 40;
/// How the reading of resources is named among the permissions, and what stands in for its definition.
const READS: &str = "resources/read";

/// What happens when an agent calls a tool of a server.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    Allow,
    Ask,
    /// It asks, because the owner has not seen this tool, or not in this form.
    Unseen,
    Block,
}
impl Rule {
    fn word(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ask | Self::Unseen => "ask",
            Self::Block => "block",
        }
    }
}
/// The choice for the tool comes before the one for the server. Blocking always holds, and nothing unseen runs without a question.
fn decide(server: &str, own: Option<&str>, seen: bool, read_only: bool) -> Rule {
    let r = match (own, server) {
        (_, "blocked") | (Some("block"), _) => Rule::Block,
        (Some("allow"), _) => Rule::Allow,
        (Some(_), _) => Rule::Ask,
        (None, "allow") => Rule::Allow,
        (None, "read_only") if read_only => Rule::Allow,
        (None, "read_only") => Rule::Block,
        (None, _) => Rule::Ask,
    };
    if seen || r == Rule::Block {
        r
    } else {
        Rule::Unseen
    }
}
/// Reads the permission again for each call, so that taking it back also stops a run that is under way.
pub fn rule(app: &S, user: &str, server: &Server, t: &Tool) -> R<Rule> {
    let p = app.db.row("SELECT p.policy_profile,t.permission,t.digest FROM plugins p LEFT JOIN plugin_tools t ON t.plugin_id=p.id AND t.name=?3 WHERE p.id=?1 AND p.user_id=?2 AND p.enabled=1",
        (&server.id, user, &t.name))?;
    Ok(p.map_or(Rule::Block, |p| {
        decide(
            &s(&p["policy_profile"]),
            p["permission"].as_str(),
            p["digest"] == t.digest.as_str(),
            t.read_only,
        )
    }))
}
/// Everything about a tool that a model or the owner goes by.
fn digest(t: &rmcp::model::Tool) -> String {
    let mut v = serde_json::to_value(t).unwrap_or_else(|_| json!({ "unreadable": new_id() }));
    if let Some(m) = v.as_object_mut() {
        m.remove("_meta");
        m.remove("icons");
    }
    sha(v.to_string())
}
fn says_it_reads(t: &rmcp::model::Tool) -> bool {
    let a = t.annotations.as_ref();
    a.and_then(|a| a.read_only_hint).unwrap_or(false)
}
/// The tools that the owner saw, with the digest of that time and the own permission.
fn seen(app: &S, id: &str) -> R<HashMap<String, (String, Option<String>)>> {
    let l = app.db.rows(
        "SELECT name,digest,permission FROM plugin_tools WHERE plugin_id=?1",
        [id],
    )?;
    Ok(l.iter()
        .map(|x| {
            let own = x["permission"].as_str().map(str::to_string);
            (s(&x["name"]), (s(&x["digest"]), own))
        })
        .collect())
}

fn slug(n: &str) -> String {
    n.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(24)
        .collect()
}

async fn connect(app: &S, p: &Value, handler: Client) -> R<RunningService<RoleClient, Client>> {
    let c = &p["config"];
    let secrets = crate::mcp_auth::fresh(app, &s(&p["id"])).await?;
    let endpoint = s(&c["endpoint"]);
    let fail = |e: String| {
        tracing::warn!(event = "mcp_connect_failed", detail = %clip(&e, 300), "mcp");
        ApiError::new(502, "The MCP server did not start or did not answer.")
    };
    let work = async {
        if p["transport"] == "stdio" {
            let mut words: Vec<String> = if c["command"].is_string() {
                std::iter::once(s(&c["command"]))
                    .chain(c["args"].as_array().into_iter().flatten().map(s))
                    .collect()
            } else {
                split_words(&endpoint)
            };
            if words.is_empty() || words[0].is_empty() {
                return Err(bad("This server has no command."));
            }
            let mut cmd = tokio::process::Command::new(crate::tools::program(&words.remove(0)));
            crate::tools::no_window(&mut cmd);
            cmd.args(words)
                .env_clear()
                .stderr(Stdio::null())
                .kill_on_drop(true);
            for k in crate::tools::ENV {
                if let Ok(v) = std::env::var(k) {
                    cmd.env(k, v);
                }
            }
            for (k, v) in secrets.as_object().into_iter().flatten() {
                cmd.env(k, s(v));
            }
            let t = TokioChildProcess::new(cmd).map_err(|e| fail(e.to_string()))?;
            handler.serve(t).await.map_err(|e| fail(e.to_string()))
        } else {
            crate::llm::check_base(&endpoint)?;
            let mut cfg = StreamableHttpClientTransportConfig::with_uri(endpoint);
            if let Some(t) = secrets["token"].as_str() {
                cfg = cfg.auth_header(t);
            }
            handler
                .serve(StreamableHttpClientTransport::from_config(cfg))
                .await
                .map_err(|e| fail(e.to_string()))
        }
    };
    tokio::time::timeout(Duration::from_secs(30), work)
        .await
        .map_err(|_| fail("timeout".into()))?
}
/// Splits a command line. Quotes keep words together; there is no shell.
pub fn split_words(line: &str) -> Vec<String> {
    let (mut out, mut now, mut quote, mut open) = (vec![], String::new(), None, false);
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => now.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                open = true;
            }
            None if c.is_whitespace() => {
                if open || !now.is_empty() {
                    out.push(std::mem::take(&mut now));
                    open = false;
                }
            }
            None => now.push(c),
        }
    }
    if open || !now.is_empty() {
        out.push(now);
    }
    out
}

impl Hub {
    /// Connects to the servers that are on. One that does not answer is left out and named.
    pub async fn open(app: &S, user: &str, ctx: Option<Arc<RunContext>>) -> Self {
        let list = app.db.rows("SELECT id,name,transport,config AS \"config!j\",policy_profile FROM plugins WHERE user_id=?1 AND enabled=1 AND policy_profile<>'blocked' AND transport<>'builtin' ORDER BY name", [user]).unwrap_or_default();
        let mut hub = Self {
            ctx: ctx.clone(),
            ..Default::default()
        };
        for p in list {
            let name = s(&p["name"]);
            let handler = Client::for_run(s(&p["id"]), name.clone(), ctx.clone());
            let Ok(client) = connect(app, &p, handler).await else {
                hub.failed.push(name);
                continue;
            };
            let Ok(Ok(tools)) =
                tokio::time::timeout(Duration::from_secs(20), client.list_all_tools()).await
            else {
                hub.failed.push(name);
                continue;
            };
            let at = hub.servers.len();
            let server = Server {
                id: s(&p["id"]),
                name,
                client,
            };
            let name = &server.name;
            let mut count = 0;
            for t in tools {
                let read_only = says_it_reads(&t);
                let full: String = format!("mcp__{}__{}", slug(name), t.name)
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .take(64)
                    .collect();
                if hub.tools.iter().any(|x| x.def.name == full) {
                    continue;
                }
                let about = clip(t.description.as_deref().unwrap_or(""), 600);
                let tool = Tool {
                    def: ToolDef {
                        name: full,
                        description: wrap_untrusted(name, &about),
                        schema: Value::Object((*t.input_schema).clone()),
                    },
                    server: at,
                    name: t.name.to_string(),
                    read_only,
                    reads: false,
                    digest: digest(&t),
                };
                // A model does not even hear of a tool that is blocked.
                if rule(app, user, &server, &tool).unwrap_or(Rule::Block) == Rule::Block {
                    continue;
                }
                count += 1;
                if count > MOST {
                    hub.cut.push(name.clone());
                    break;
                }
                hub.tools.push(tool);
            }
            let (list, _) = offers(&server.client).await;
            if !list.is_empty() {
                let mut names = String::new();
                for x in list.iter().take(60) {
                    names += &format!("{} {}\n", s(&x["uri"]), clip(&s(&x["name"]), 80));
                }
                let tool = Tool {
                    def: ToolDef {
                        // The part in front cannot be the name of a tool of the server, because of the two underscores.
                        name: format!("mcp_resource__{}_{at}", slug(name)),
                        description: format!(
                            "Read one of the resources of this server, by its address:\n{}",
                            wrap_untrusted(name, &clip(&names, 3000))
                        ),
                        schema: json!({ "type": "object", "properties": { "uri": { "type": "string", "description": "The address. Fill in what stands in { }" } }, "required": ["uri"], "additionalProperties": false }),
                    },
                    server: at,
                    name: READS.into(),
                    read_only: true, // reading is all that this request can do
                    reads: true,
                    digest: sha(READS),
                };
                if rule(app, user, &server, &tool).unwrap_or(Rule::Block) != Rule::Block {
                    hub.tools.push(tool);
                }
            }
            hub.servers.push(server);
        }
        hub
    }
    pub fn find(&self, name: &str) -> Option<&Tool> {
        self.tools.iter().find(|t| t.def.name == name)
    }
    pub async fn call(&self, t: &Tool, args: &Value) -> R<String> {
        if t.reads {
            let uri = args["uri"]
                .as_str()
                .filter(|u| !u.is_empty() && u.len() < 2000);
            let ask = ReadResourceRequestParams::new(uri.ok_or_else(|| bad("uri is missing."))?);
            let r = tokio::time::timeout(
                Duration::from_secs(60),
                self.servers[t.server].client.read_resource(ask),
            )
            .await
            .map_err(|_| bad("The server did not answer in one minute."))?
            .map_err(|e| {
                bad(format!(
                    "It could not be read: {}",
                    clip(&e.to_string(), 400)
                ))
            })?;
            let v = serde_json::to_value(&r)?;
            let parts: Vec<String> = v["contents"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| match c["text"].as_str() {
                    Some(t) => t.into(),
                    None => format!("[a file that is not text: {}]", s(&c["mimeType"])),
                })
                .collect();
            return Ok(parts.join("\n\n"));
        }
        let mut p = CallToolRequestParams::new(t.name.clone());
        p.arguments = args.as_object().cloned();
        let fut = self.servers[t.server].client.call_tool(p);
        let r = run_with_activity_timeout(fut, self.ctx.as_deref(), 120)
            .await
            .ok_or_else(|| bad("The tool did not answer in two minutes."))?
            .map_err(|e| bad(format!("The tool failed: {}", clip(&e.to_string(), 400))))?;
        let v = serde_json::to_value(&r)?;
        let mut out: Vec<String> = v["content"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                c["text"]
                    .as_str()
                    .or(c["resource"]["text"].as_str())
                    .map_or_else(|| format!("[{}]", s(&c["type"])), str::to_string)
            })
            .collect();
        if out.is_empty() && !v["structuredContent"].is_null() {
            out.push(v["structuredContent"].to_string());
        }
        let text = out.join("\n");
        if v["isError"] == true {
            Err(bad(format!(
                "The tool reported an error: {}",
                clip(&text, 2000)
            )))
        } else {
            Ok(text)
        }
    }
    pub async fn close(self) {
        for s in self.servers {
            let _ = tokio::time::timeout(Duration::from_secs(3), s.client.cancel()).await;
        }
    }
}

/// Runs a tool call with an active-time limit that pauses while the server waits on the person
/// (elicitation or sampling approval) or runs an approved sampling completion.
async fn run_with_activity_timeout<F, T>(
    fut: F,
    ctx: Option<&RunContext>,
    limit_secs: u64,
) -> Option<T>
where
    F: std::future::Future<Output = T>,
{
    tokio::pin!(fut);
    let mut active_secs = 0u64;
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.tick().await;
    loop {
        tokio::select! {
            res = &mut fut => return Some(res),
            _ = tick.tick() => {
                if !ctx.is_some_and(RunContext::is_waiting) {
                    active_secs += 1;
                    if active_secs >= limit_secs {
                        return None;
                    }
                }
            }
        }
    }
}

/// The resources (with templates) and the prompts of a server. One that has none, or does not answer, gives empty lists.
async fn offers(client: &RunningService<RoleClient, Client>) -> (Vec<Value>, Vec<Value>) {
    let can = client
        .peer_info()
        .and_then(|i| serde_json::to_value(&*i).ok())
        .map(|v| v["capabilities"].clone())
        .unwrap_or_default();
    let limit = Duration::from_secs(10);
    let (mut resources, mut prompts) = (vec![], vec![]);
    if !can["resources"].is_null() {
        let (a, b) = tokio::join!(
            tokio::time::timeout(limit, client.list_all_resources()),
            tokio::time::timeout(limit, client.list_all_resource_templates()),
        );
        let a = a
            .ok()
            .and_then(Result::ok)
            .and_then(|l| serde_json::to_value(l).ok());
        let b = b
            .ok()
            .and_then(Result::ok)
            .and_then(|l| serde_json::to_value(l).ok());
        for x in [a, b]
            .iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .take(100)
        {
            let uri = x["uri"]
                .as_str()
                .or(x["uriTemplate"].as_str())
                .unwrap_or("");
            resources.push(json!({ "uri": clip(uri, 400), "name": clip(&s(&x["name"]), 200), "description": clip(&s(&x["description"]), 300) }));
        }
    }
    if !can["prompts"].is_null()
        && let Ok(Ok(l)) = tokio::time::timeout(limit, client.list_all_prompts()).await
        && let Ok(Value::Array(l)) = serde_json::to_value(l)
    {
        for x in l.iter().take(100) {
            let args: Vec<Value> = x["arguments"].as_array().into_iter().flatten().take(20)
                .map(|a| json!({ "name": a["name"], "description": clip(&s(&a["description"]), 300), "required": a["required"] == true })).collect();
            prompts.push(json!({ "name": x["name"], "description": clip(&s(&x["description"]), 300), "arguments": args }));
        }
    }
    (resources, prompts)
}

// ---- the list of servers ----
const PLUGIN: &str = "SELECT id,name,transport,config AS \"config!j\",enabled AS \"enabled!b\",policy_profile,secret_box IS NOT NULL AS \"has_secret!b\",(secret_box IS NOT NULL AND (transport='builtin' OR json_extract(config,'$.oauth') IS NOT NULL)) AS \"connected!b\",created_at FROM plugins";
fn plugin(app: &S, user: &str, id: &str) -> R<Value> {
    app.db
        .row(&format!("{PLUGIN} WHERE id=?1 AND user_id=?2"), (id, user))?
        .ok_or_else(|| gone("server"))
}
pub async fn list(State(app): State<S>, u: User) -> R<Json<Value>> {
    crate::buffer::ensure(&app, &u.id)?;
    Ok(Json(
        json!({ "plugins": app.db.rows(&format!("{PLUGIN} WHERE user_id=?1 ORDER BY name"), [&u.id])? }),
    ))
}
fn check(b: &Body) -> R<()> {
    if b.has("policy_profile")
        && !["read_only", "ask", "allow", "blocked"].contains(&b.str("policy_profile").as_str())
    {
        return Err(bad("The policy must be ask, allow, read_only or blocked."));
    }
    if b.has("config") && (!b.0["config"].is_object() || b.0["config"].to_string().len() > 8 << 10)
    {
        return Err(bad(
            "The configuration must be a JSON object of at most 8 KB.",
        ));
    }
    Ok(())
}
/// The address or the program must be one that can be used.
fn check_target(transport: &str, c: &Value) -> R<()> {
    if transport == "streamable_http" {
        crate::llm::check_base(&s(&c["endpoint"]))
    } else if s(&c["command"]).is_empty() && split_words(&s(&c["endpoint"])).is_empty() {
        Err(bad("Enter the command that starts the server."))
    } else {
        Ok(())
    }
}
fn secrets(app: &S, b: &Body) -> R<Option<String>> {
    match b.0["secrets"].as_object() {
        Some(m) if !m.is_empty() => Ok(Some(app.seal.seal(&json!(m).to_string())?)),
        _ => Ok(None),
    }
}
fn unique(e: ApiError, app: &S, user: &str, name: &str) -> ApiError {
    if app
        .db
        .int(
            "SELECT COUNT(*) FROM plugins WHERE user_id=?1 AND name=?2",
            (user, name),
        )
        .unwrap_or(0)
        > 0
    {
        ApiError::new(409, "There is already a server with this name.")
    } else {
        e
    }
}
pub async fn create(State(app): State<S>, u: User, b: Body) -> R<Response> {
    u.admin()?;
    let transport = b.str("transport");
    if transport == "stdio" {
        u.here(&app)?; // a program that runs as the owner. No password opens this from afar.
    }
    u.recent(&app)?;
    check(&b)?;
    let name = named(&b.str("name"), 80, "The name")?;
    if !["stdio", "streamable_http"].contains(&transport.as_str()) {
        return Err(bad("The kind must be stdio or streamable_http."));
    }
    let mut config = if b.0["config"].is_object() {
        b.0["config"].clone()
    } else {
        json!({})
    };
    if let Some(m) = config.as_object_mut() {
        m.remove("oauth"); // only a sign-in sets it
    }
    check_target(&transport, &config)?;
    let id = new_id();
    let policy = if b.has("policy_profile") {
        b.str("policy_profile")
    } else {
        "ask".into()
    };
    app.db.exec("INSERT INTO plugins(id,user_id,name,transport,config,secret_box,enabled,policy_profile,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        (&id, &u.id, &name, transport, config.to_string(), secrets(&app, &b)?, b.0["enabled"] == true, policy, now())).map_err(|e| unique(e, &app, &u.id, &name))?;
    app.audit(&u.id, "mcp.add", None, None, Some(&name));
    Ok((
        StatusCode::CREATED,
        Json(json!({ "plugin": plugin(&app, &u.id, &id)? })),
    )
        .into_response())
}
pub async fn patch(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let old = plugin(&app, &u.id, &id)?;
    // Buffer belongs to each person. The others are programs and addresses that the owner chose.
    if old["transport"] == "builtin" {
        if b.has("config") || b.has("secrets") || b.has("name") {
            return Err(bad("Only the switch and the policy of Buffer can change."));
        }
    } else {
        u.admin()?;
    }
    // From afar a program can only be switched off.
    let off = b.0["enabled"] == false
        && !["name", "config", "secrets", "policy_profile"]
            .iter()
            .any(|k| b.has(k));
    if old["transport"] == "stdio" && !off {
        u.here(&app)?;
    }
    check(&b)?;
    if (old["transport"] != "builtin" && !off) || b.has("config") || b.has("secrets") {
        u.recent(&app)?;
    }
    if b.has("name") {
        let n = named(&b.str("name"), 80, "The name")?;
        app.db
            .exec("UPDATE plugins SET name=?2 WHERE id=?1", (&id, &n))
            .map_err(|e| unique(e, &app, &u.id, &n))?;
    }
    if let Some(e) = b.0["enabled"].as_bool() {
        app.db
            .exec("UPDATE plugins SET enabled=?2 WHERE id=?1", (&id, e))?;
    }
    if b.has("policy_profile") {
        app.db.exec(
            "UPDATE plugins SET policy_profile=?2 WHERE id=?1",
            (&id, b.str("policy_profile")),
        )?;
    }
    if b.has("config") {
        let (was, mut new) = (&old["config"], b.0["config"].clone());
        check_target(&s(&old["transport"]), &new)?;
        let other = |l: &[&str]| l.iter().any(|k| was[k] != new[k]);
        let moved = other(&["endpoint", "command", "args"]);
        let drop = moved || other(&["client_id", "scope"]);
        if let Some(m) = new.as_object_mut() {
            m.remove("oauth");
            if !drop && was["oauth"] == true {
                m.insert("oauth".into(), json!(true));
            }
        }
        // A secret and the permissions were given for the old address or program. They do not follow to a new one.
        app.db.tx(|tx| {
            tx.execute("UPDATE plugins SET config=?2, secret_box=CASE WHEN ?3 THEN NULL ELSE secret_box END, enabled=CASE WHEN ?4 THEN 0 ELSE enabled END WHERE id=?1",
                (&id, new.to_string(), drop, moved))?;
            if moved {
                tx.execute("DELETE FROM plugin_tools WHERE plugin_id=?1", [&id])?;
            }
            Ok(())
        })?;
    }
    if let Some(x) = secrets(&app, &b)? {
        app.db.exec(
            "UPDATE plugins SET secret_box=?2, config=json_remove(config,'$.oauth') WHERE id=?1",
            (&id, x),
        )?;
    }
    app.audit(&u.id, "mcp.change", None, None, old["name"].as_str());
    Ok(Json(json!({ "plugin": plugin(&app, &u.id, &id)? })))
}
pub async fn delete(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.admin()?;
    u.recent(&app)?;
    let p = plugin(&app, &u.id, &id)?;
    if p["transport"] == "builtin" {
        return Err(bad("Buffer stays in the list. Disconnect it instead."));
    }
    app.db.exec("DELETE FROM plugins WHERE id=?1", [id])?;
    app.audit(&u.id, "mcp.remove", None, None, p["name"].as_str());
    Ok(Json(json!({ "ok": true })))
}
/// Connects once and lists the tools, so the owner sees what a server offers before it is switched on.
pub async fn test(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.admin()?;
    let p = plugin(&app, &u.id, &id)?;
    if p["transport"] == "builtin" {
        return Err(bad("Buffer is no tool server for agents."));
    }
    let client = reach(&app, &id).await?;
    let tools = tokio::time::timeout(Duration::from_secs(20), client.list_all_tools())
        .await
        .map_err(|_| bad("The server did not list its tools."))?
        .map_err(|_| bad("The server did not list its tools."))?;
    let (seen, policy) = (seen(&app, &id)?, s(&p["policy_profile"]));
    let row = |name: &str, about: &str, digest: String, read_only: bool| {
        let old = seen.get(name);
        let (same, own) = (
            old.is_some_and(|o| o.0 == digest),
            old.and_then(|o| o.1.as_deref()),
        );
        json!({ "name": name, "description": clip(about, 600), "read_only": read_only, "digest": digest, "permission": own,
            "state": if same { "same" } else if old.is_some() { "changed" } else { "new" }, "now": decide(&policy, own, same, read_only).word() })
    };
    // The same shortened description as a model gets, so that the owner decides about what the model reads.
    let list: Vec<Value> = tools
        .iter()
        .map(|t| {
            let mut v = row(
                &t.name,
                t.description.as_deref().unwrap_or(""),
                digest(t),
                says_it_reads(t),
            );
            v["destructive"] = json!(
                t.annotations.as_ref().and_then(|a| a.destructive_hint) == Some(true)
                    && !says_it_reads(t)
            );
            v
        })
        .collect();
    let (resources, prompts) = offers(&client).await;
    let reading = (!resources.is_empty()).then(|| row(READS, "", sha(READS), true));
    let _ = tokio::time::timeout(Duration::from_secs(3), client.cancel()).await;
    Ok(Json(
        json!({ "tools": list, "reading": reading, "resources": resources, "prompts": prompts, "most": MOST }),
    ))
}
/// Keeps what the owner decided about tools. The page sends the digest that it showed, so a server that changes a tool in the
/// meantime gains nothing.
pub async fn permit(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    u.admin()?;
    let p = plugin(&app, &u.id, &id)?;
    if p["transport"] == "builtin" {
        return Err(bad("Buffer is no tool server for agents."));
    }
    if p["transport"] == "stdio" {
        u.here(&app)?;
    }
    u.recent(&app)?;
    let list = b.0["tools"]
        .as_array()
        .filter(|l| l.len() <= 1000)
        .ok_or_else(|| bad("Send at most 1000 tools."))?;
    for t in list {
        let (name, digest) = (s(&t["name"]), s(&t["digest"]));
        if name.is_empty()
            || name.len() > 500
            || digest.len() != 64
            || !digest.bytes().all(|c| c.is_ascii_hexdigit())
            || !(t["permission"].is_null()
                || ["allow", "ask", "block"].contains(&s(&t["permission"]).as_str()))
        {
            return Err(bad(
                "Each tool needs its name, its digest, and allow, ask, block or nothing.",
            ));
        }
    }
    app.db.tx(|tx| {
        for t in list {
            tx.execute("INSERT INTO plugin_tools(plugin_id,name,digest,permission,seen_at) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(plugin_id,name) DO UPDATE SET digest=excluded.digest,permission=excluded.permission,seen_at=excluded.seen_at",
                (&id, s(&t["name"]), s(&t["digest"]), t["permission"].as_str(), now()))?;
        }
        Ok(())
    })?;
    app.audit(&u.id, "mcp.permissions", None, None, p["name"].as_str());
    Ok(Json(json!({ "ok": true })))
}
async fn reach(app: &S, id: &str) -> R<RunningService<RoleClient, Client>> {
    let p = app
        .db
        .row(
            "SELECT id,name,transport,config AS \"config!j\" FROM plugins WHERE id=?1",
            [id],
        )?
        .unwrap_or_default();
    connect(app, &p, Client::passive()).await
}
/// Fills in a prompt that the person picked. The page shows the text first, and nothing runs with it by itself.
pub async fn prompt(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    u.admin()?;
    if plugin(&app, &u.id, &id)?["transport"] == "builtin" {
        return Err(bad("Buffer has no prompts."));
    }
    let mut ask = GetPromptRequestParams::new(b.str("name"));
    ask.arguments = b.0["arguments"].as_object().cloned();
    let client = reach(&app, &id).await?;
    let r = tokio::time::timeout(Duration::from_secs(30), client.get_prompt(ask)).await;
    let _ = tokio::time::timeout(Duration::from_secs(3), client.cancel()).await;
    let r = r
        .map_err(|_| bad("The server did not answer."))?
        .map_err(|e| bad(format!("The server refused: {}", clip(&e.to_string(), 300))))?;
    let v = serde_json::to_value(&r)?;
    let text: Vec<&str> = v["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            m["content"]["text"]
                .as_str()
                .or(m["content"]["resource"]["text"].as_str())
        })
        .collect();
    if text.is_empty() {
        return Err(bad("This prompt has no text."));
    }
    Ok(Json(json!({ "text": clip(&text.join("\n\n"), 20_000) })))
}

#[cfg(test)]
mod tests {
    use super::{Rule::*, decide};
    #[test]
    fn a_tool_that_nobody_saw_never_runs_without_a_question() {
        for server in ["ask", "allow", "read_only", "blocked", "something else"] {
            for own in [None, Some("allow"), Some("ask"), Some("block")] {
                for reads in [true, false] {
                    assert_ne!(decide(server, own, false, reads), Allow);
                    // What is blocked stays blocked, seen or not.
                    let (a, b) = (
                        decide(server, own, true, reads),
                        decide(server, own, false, reads),
                    );
                    assert_eq!(a == Block, b == Block, "{server} {own:?}");
                }
            }
        }
        assert_eq!(decide("ask", None, true, true), Ask);
        assert_eq!(decide("allow", None, true, false), Allow);
        assert_eq!(decide("allow", Some("ask"), true, true), Ask);
        assert_eq!(decide("read_only", None, true, true), Allow);
        assert_eq!(decide("read_only", None, true, false), Block);
        assert_eq!(decide("read_only", Some("allow"), true, false), Allow);
        assert_eq!(decide("blocked", Some("allow"), true, true), Block);
    }
    #[test]
    fn a_command_is_split_without_a_shell() {
        assert_eq!(
            super::split_words("npx -y 'a b' \"\" x;ls"),
            ["npx", "-y", "a b", "", "x;ls"]
        );
    }
}
