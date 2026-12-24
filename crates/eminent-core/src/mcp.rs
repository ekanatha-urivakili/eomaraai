//! Tools of other programs, through the Model Context Protocol. A server is off until the owner switches it on, and its tools ask
//! before each use. Only a tool that calls itself read-only may run without asking, when the owner chose that for the server.
use crate::{
    app::S,
    auth::User,
    data::named,
    db::{new_id, now},
    err::{ApiError, R, bad, gone},
    guard::clip,
    http::Body,
    llm::{ToolDef, s},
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
use std::{process::Stdio, time::Duration};

pub struct Tool {
    pub def: ToolDef,
    pub server: usize,
    pub name: String,
    pub read_only: bool,
    /// Not a tool of the server, but the way to read what it offers.
    pub reads: bool,
}
pub struct Server {
    pub name: String,
    pub policy: String,
    client: RunningService<RoleClient, ()>,
}
#[derive(Default)]
pub struct Hub {
    pub servers: Vec<Server>,
    pub tools: Vec<Tool>,
    pub failed: Vec<String>,
}

fn slug(n: &str) -> String {
    n.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(24)
        .collect()
}

async fn connect(app: &S, p: &Value) -> R<RunningService<RoleClient, ()>> {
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
            ().serve(t).await.map_err(|e| fail(e.to_string()))
        } else {
            crate::llm::check_base(&endpoint)?;
            let mut cfg = StreamableHttpClientTransportConfig::with_uri(endpoint);
            if let Some(t) = secrets["token"].as_str() {
                cfg = cfg.auth_header(t);
            }
            ().serve(StreamableHttpClientTransport::from_config(cfg))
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
    pub async fn open(app: &S, user: &str) -> Self {
        let list = app.db.rows("SELECT id,name,transport,config AS \"config!j\",policy_profile FROM plugins WHERE user_id=?1 AND enabled=1 AND policy_profile<>'blocked' AND transport<>'builtin' ORDER BY name", [user]).unwrap_or_default();
        let mut hub = Self::default();
        for p in list {
            let name = s(&p["name"]);
            let Ok(client) = connect(app, &p).await else {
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
            for t in tools.into_iter().take(40) {
                let read_only = t
                    .annotations
                    .as_ref()
                    .and_then(|a| a.read_only_hint)
                    .unwrap_or(false);
                let full: String = format!("mcp__{}__{}", slug(&name), t.name)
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
                let description = clip(t.description.as_deref().unwrap_or(""), 600);
                hub.tools.push(Tool {
                    def: ToolDef {
                        name: full,
                        description,
                        schema: Value::Object((*t.input_schema).clone()),
                    },
                    server: at,
                    name: t.name.to_string(),
                    read_only,
                    reads: false,
                });
            }
            let (list, _) = offers(&client).await;
            if !list.is_empty() {
                let mut about =
                    format!("Read one of the resources of the server {name}, by its address:");
                for x in list.iter().take(60) {
                    about += &format!("\n{} {}", s(&x["uri"]), clip(&s(&x["name"]), 80));
                }
                hub.tools.push(Tool {
                    def: ToolDef {
                        // The part in front cannot be the name of a tool of the server, because of the two underscores.
                        name: format!("mcp_resource__{}_{at}", slug(&name)),
                        description: clip(&about, 3000),
                        schema: json!({ "type": "object", "properties": { "uri": { "type": "string", "description": "The address. Fill in what stands in { }" } }, "required": ["uri"], "additionalProperties": false }),
                    },
                    server: at,
                    name: "resources".into(),
                    read_only: true, // reading is all that this request can do
                    reads: true,
                });
            }
            hub.servers.push(Server {
                name,
                policy: s(&p["policy_profile"]),
                client,
            });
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
        let r = tokio::time::timeout(
            Duration::from_secs(120),
            self.servers[t.server].client.call_tool(p),
        )
        .await
        .map_err(|_| bad("The tool did not answer in two minutes."))?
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

/// The resources (with templates) and the prompts of a server. One that has none, or does not answer, gives empty lists.
async fn offers(client: &RunningService<RoleClient, ()>) -> (Vec<Value>, Vec<Value>) {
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
        && !["read_only", "ask", "blocked"].contains(&b.str("policy_profile").as_str())
    {
        return Err(bad("The policy must be read_only, ask or blocked."));
    }
    if b.has("config") && (!b.0["config"].is_object() || b.0["config"].to_string().len() > 8 << 10)
    {
        return Err(bad(
            "The configuration must be a JSON object of at most 8 KB.",
        ));
    }
    Ok(())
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
    u.recent(&app)?; // a local server is a program that runs as the owner
    check(&b)?;
    let name = named(&b.str("name"), 80, "The name")?;
    let transport = b.str("transport");
    if !["stdio", "streamable_http"].contains(&transport.as_str()) {
        return Err(bad("The kind must be stdio or streamable_http."));
    }
    let config = if b.0["config"].is_object() {
        b.0["config"].clone()
    } else {
        json!({})
    };
    if transport == "streamable_http" {
        crate::llm::check_base(&s(&config["endpoint"]))?;
    } else if s(&config["command"]).is_empty() && split_words(&s(&config["endpoint"])).is_empty() {
        return Err(bad("Enter the command that starts the server."));
    }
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
    check(&b)?;
    if b.has("config") || b.has("secrets") {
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
        if old["transport"] == "streamable_http" {
            crate::llm::check_base(&s(&b.0["config"]["endpoint"]))?;
        }
        // A secret was given for the old address or program. It does not follow to a new one.
        app.db.exec(
            "UPDATE plugins SET config=?2, secret_box=NULL WHERE id=?1",
            (&id, b.0["config"].to_string()),
        )?;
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
    if plugin(&app, &u.id, &id)?["transport"] == "builtin" {
        return Err(bad("Buffer stays in the list. Disconnect it instead."));
    }
    app.db.exec("DELETE FROM plugins WHERE id=?1", [id])?;
    Ok(Json(json!({ "ok": true })))
}
/// Connects once and lists the tools, so the owner sees what a server offers before it is switched on.
pub async fn test(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.admin()?;
    if plugin(&app, &u.id, &id)?["transport"] == "builtin" {
        return Err(bad("Buffer is no tool server for agents."));
    }
    let client = reach(&app, &id).await?;
    let tools = tokio::time::timeout(Duration::from_secs(20), client.list_all_tools())
        .await
        .map_err(|_| bad("The server did not list its tools."))?
        .map_err(|_| bad("The server did not list its tools."))?;
    let list: Vec<Value> = tools.iter().map(|t| json!({ "name": t.name, "description": clip(t.description.as_deref().unwrap_or(""), 300), "read_only": t.annotations.as_ref().and_then(|a| a.read_only_hint).unwrap_or(false) })).collect();
    let (resources, prompts) = offers(&client).await;
    let _ = tokio::time::timeout(Duration::from_secs(3), client.cancel()).await;
    Ok(Json(
        json!({ "tools": list, "resources": resources, "prompts": prompts }),
    ))
}
async fn reach(app: &S, id: &str) -> R<RunningService<RoleClient, ()>> {
    let p = app
        .db
        .row(
            "SELECT id,name,transport,config AS \"config!j\" FROM plugins WHERE id=?1",
            [id],
        )?
        .unwrap_or_default();
    connect(app, &p).await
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
    #[test]
    fn a_command_is_split_without_a_shell() {
        assert_eq!(
            super::split_words("npx -y 'a b' \"\" x;ls"),
            ["npx", "-y", "a b", "", "x;ls"]
        );
    }
}
