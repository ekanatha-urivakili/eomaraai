//! Posts pictures to social channels through Buffer. The person picks the channel, the words and the pictures, and presses
//! the button. No model and no agent can reach this.
//!
//! Buffer offers an MCP server. The person signs in there (OAuth with PKCE), and this app keeps the grant encrypted.
use crate::{
    app::S,
    auth::User,
    db::{new_id, now},
    err::{ApiError, R, bad, internal},
    guard::clip,
    http::Body,
    keys::{same, token},
    llm::s,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD as B64URL};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const VERSION: &str = "2025-06-18";
const SCOPES: &str = "offline_access account:read posts:read posts:write assets:read assets:write";
const MOST_PICTURES: usize = 10;

struct SignIn {
    state: String,
    verifier: String,
    client: String,
    redirect: String,
    until: Instant,
}
/// Sign-ins that are under way, one for each person. After a restart they press Connect again.
#[derive(Default)]
pub struct Buffer {
    pending: Mutex<HashMap<String, SignIn>>,
    /// Buffer replaces the refresh token each time, so two refreshes must not overlap.
    refresh: tokio::sync::Mutex<()>,
}
struct Places {
    auth: String,
    api: String,
    upload: String,
}
/// The addresses of Buffer. `EMINENT_BUFFER_URL` puts a stand-in on this computer in their place, for tests.
fn places(app: &S) -> Places {
    match &app.cfg.buffer {
        Some(b) => Places {
            auth: b.clone(),
            api: format!("{b}/mcp"),
            upload: b.clone(),
        },
        None => Places {
            auth: "https://auth.buffer.com".into(),
            api: "https://mcp.buffer.com/mcp".into(),
            upload: "https://uploads.buffer.com".into(),
        },
    }
}
fn http() -> R<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(internal)
}
fn down(step: &str) -> ApiError {
    tracing::warn!(event = "buffer_request_failed", step, "buffer");
    ApiError::new(502, "Buffer could not be reached. Try again.")
}
fn not_connected() -> ApiError {
    ApiError::new(
        409,
        "Buffer is not connected. Open Tool servers and press Connect.",
    )
    .code("not_connected")
}
fn is_revoked(e: &ApiError) -> bool {
    e.code == Some("not_connected")
}

// ---- the connection ----
/// Buffer has a row in the list of tool servers, for its switch and its policy. Agents never see it.
pub fn ensure(app: &S, user: &str) -> R<()> {
    if app.db.int(
        "SELECT COUNT(*) FROM plugins WHERE user_id=?1 AND transport='builtin'",
        [user],
    )? == 0
    {
        app.db.exec("INSERT OR IGNORE INTO plugins(id,user_id,name,transport,config,enabled,policy_profile,created_at) VALUES(?1,?2,'Buffer','builtin',?3,1,'ask',?4)",
            (new_id(), user, json!({ "slug": "buffer", "description": "Posts pictures to your social channels" }).to_string(), now()))?;
    }
    Ok(())
}
fn keep(app: &S, user: &str, grant: Option<&Value>) -> R<()> {
    let boxed = grant.map(|g| app.seal.seal(&g.to_string())).transpose()?;
    app.db.exec(
        "UPDATE plugins SET secret_box=?2 WHERE user_id=?1 AND transport='builtin'",
        (user, boxed),
    )?;
    Ok(())
}
async fn oauth(
    app: &S,
    path: &str,
    make: impl FnOnce(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
) -> R<Value> {
    let r = make(http()?.post(format!("{}{path}", places(app).auth)))
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|_| down(path))?;
    let ok = r.status().is_success();
    let v: Value = r.json().await.map_err(|_| down(path))?;
    if ok {
        return Ok(v);
    }
    if v["error"] == "invalid_grant" || v["error"] == "invalid_client" {
        return Err(not_connected());
    }
    Err(down(path))
}
async fn grant(app: &S, client: &str, old: Option<&str>, form: &[(&str, &str)]) -> R<Value> {
    let api = places(app).api;
    let mut all = form.to_vec();
    all.extend([("client_id", client), ("resource", &api)]);
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(all)
        .finish();
    let v = oauth(app, "/token", |r| {
        r.header("content-type", "application/x-www-form-urlencoded")
            .body(body)
    })
    .await?;
    let access = v["access_token"].as_str().unwrap_or_default();
    if access.is_empty() || !s(&v["token_type"]).eq_ignore_ascii_case("bearer") {
        return Err(down("token"));
    }
    let until = v["expires_in"]
        .as_i64()
        .filter(|n| *n > 0)
        .map(|n| chrono::Utc::now().timestamp() + n);
    Ok(
        json!({ "client": client, "access": access, "refresh": v["refresh_token"].as_str().or(old), "until": until }),
    )
}
pub async fn connect(State(app): State<S>, u: User, h: HeaderMap) -> R<Json<Value>> {
    ensure(&app, &u.id)?;
    // The browser must come back to the address that it uses now. The guard of the server has checked this origin.
    let origin = h
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| format!("http://localhost:{}", app.cfg.port));
    let redirect = format!("{}/app/connect/buffer", origin.trim_end_matches('/'));
    let v = oauth(&app, "/reg", |r| {
        r.json(&json!({ "client_name": "EminentAI", "redirect_uris": [redirect], "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"], "scope": SCOPES }))
    })
    .await?;
    let client = s(&v["client_id"]);
    if client.is_empty() {
        return Err(down("register"));
    }
    let (state, verifier) = (token(), token());
    let p = places(&app);
    let url = url::Url::parse_with_params(
        &format!("{}/auth", p.auth),
        [
            ("response_type", "code"),
            ("client_id", &client),
            ("redirect_uri", &redirect),
            ("state", &state),
            (
                "code_challenge",
                &B64URL.encode(Sha256::digest(verifier.as_bytes())),
            ),
            ("code_challenge_method", "S256"),
            ("scope", SCOPES),
            ("resource", &p.api),
            ("prompt", "consent"),
        ],
    )
    .map_err(internal)?;
    let mut all = app.buffer.pending.lock().unwrap();
    all.retain(|_, x| x.until > Instant::now());
    all.insert(
        u.id,
        SignIn {
            state,
            verifier,
            client,
            redirect,
            until: Instant::now() + Duration::from_secs(600),
        },
    );
    Ok(Json(json!({ "url": url.as_str() })))
}
/// Ends the sign-in. The page sends the code itself, because the session cookie does not come along from another website.
/// The state must be the one of this person, so that nobody can be made to connect the account of someone else.
pub async fn complete(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let found = {
        let mut all = app.buffer.pending.lock().unwrap();
        let good = all.get(&u.id).is_some_and(|x| {
            x.until > Instant::now() && !b.str("code").is_empty() && same(&x.state, &b.str("state"))
        });
        if good { all.remove(&u.id) } else { None }
    };
    let x = found.ok_or_else(|| {
        bad("This sign-in has expired or was started somewhere else. Press Connect again.")
    })?;
    let g = grant(
        &app,
        &x.client,
        None,
        &[
            ("grant_type", "authorization_code"),
            ("code", &b.str("code")),
            ("code_verifier", &x.verifier),
            ("redirect_uri", &x.redirect),
        ],
    )
    .await?;
    ensure(&app, &u.id)?;
    keep(&app, &u.id, Some(&g))?;
    app.audit(&u.id, "connector.connect", None, None, Some("Buffer"));
    Ok(Json(json!({ "connected": true })))
}
pub async fn disconnect(State(app): State<S>, u: User) -> R<Json<Value>> {
    keep(&app, &u.id, None)?;
    app.audit(&u.id, "connector.disconnect", None, None, Some("Buffer"));
    Ok(Json(json!({ "connected": false })))
}
/// A valid access token. `write` asks for the right to post, which the switch and the policy can take away.
async fn access(app: &S, user: &str, write: bool) -> R<String> {
    let _one = app.buffer.refresh.lock().await;
    let row = app.db.row("SELECT enabled AS \"enabled!b\",policy_profile,secret_box FROM plugins WHERE user_id=?1 AND transport='builtin'", [user])?.unwrap_or_default();
    let boxed = row["secret_box"].as_str().ok_or_else(not_connected)?;
    if row["enabled"] != true
        || row["policy_profile"] == "blocked"
        || (write && row["policy_profile"] != "ask")
    {
        return Err(ApiError::new(
            403,
            "Buffer is switched off, or its policy is not “Ask”. Change that under Tool servers.",
        ));
    }
    let g: Value = serde_json::from_str(&app.seal.unseal(boxed)?)?;
    if g["until"]
        .as_i64()
        .is_none_or(|t| t > chrono::Utc::now().timestamp() + 60)
    {
        return Ok(s(&g["access"]));
    }
    let (app, user) = (app.clone(), user.to_string());
    // The old refresh token is used up once this succeeds, so the new one is stored even if the browser leaves meanwhile.
    tokio::spawn(async move {
        let old = g["refresh"].as_str().ok_or_else(not_connected)?;
        let g = grant(
            &app,
            &s(&g["client"]),
            Some(old),
            &[("grant_type", "refresh_token"), ("refresh_token", old)],
        )
        .await
        .inspect_err(|e| forget(&app, &user, e))?;
        keep(&app, &user, Some(&g))?;
        Ok(s(&g["access"]))
    })
    .await?
}
/// Drops a grant that Buffer no longer accepts, so that the page offers Connect again.
fn forget(app: &S, user: &str, e: &ApiError) {
    if is_revoked(e) {
        let _ = keep(app, user, None);
    }
}

// ---- its MCP server ----
struct Session {
    http: reqwest::Client,
    url: String,
    token: String,
    id: Option<String>,
}
impl Session {
    async fn open(app: &S, token: String) -> R<Self> {
        let mut x = Self {
            http: http()?,
            url: places(app).api,
            token,
            id: None,
        };
        x.send(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": VERSION, "capabilities": {}, "clientInfo": { "name": "EminentAI", "version": env!("CARGO_PKG_VERSION") } } })).await?;
        x.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await?;
        Ok(x)
    }
    async fn send(&mut self, body: Value) -> R<Value> {
        let first = body["method"] == "initialize";
        let mut r = self
            .http
            .post(&self.url)
            .bearer_auth(&self.token)
            .header("accept", "application/json, text/event-stream")
            .json(&body);
        if !first {
            r = r.header("mcp-protocol-version", VERSION);
        }
        if let Some(id) = &self.id {
            r = r.header("mcp-session-id", id);
        }
        let r = r.send().await.map_err(|_| down("mcp"))?;
        match r.status().as_u16() {
            401 | 403 => return Err(not_connected()),
            429 => {
                return Err(ApiError::new(
                    429,
                    "The request limit of Buffer is reached. Try again later.",
                ));
            }
            200..=299 => {}
            _ => return Err(down("mcp")),
        }
        if first {
            self.id = r
                .headers()
                .get("mcp-session-id")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
        }
        if body["id"].is_null() {
            return Ok(Value::Null);
        }
        let text = r.text().await.map_err(|_| down("mcp"))?;
        // The answer is one JSON document, or an event stream that has it among other messages.
        std::iter::once(text.as_str())
            .chain(text.lines().filter_map(|l| l.strip_prefix("data:")))
            .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
            .find(|v| v["id"] == body["id"])
            .filter(|v| v["error"].is_null())
            .map(|mut v| v["result"].take())
            .ok_or_else(|| down("mcp"))
    }
    async fn call(&mut self, tool: &str, args: Value) -> R<Value> {
        let v = self.send(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": tool, "arguments": args } })).await?;
        let text = s(&v["content"][0]["text"]);
        if v["isError"] == true {
            let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
            return Err(ApiError::new(
                422,
                format!("Buffer refused: {}", clip(&words, 400)),
            ));
        }
        Ok(serde_json::from_str(&text).unwrap_or_else(|_| v["structuredContent"].clone()))
    }
    async fn channels(&mut self) -> R<Vec<Value>> {
        let account = self.call("get_account", json!({})).await?;
        let orgs = account["organizations"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut out = vec![];
        for o in &orgs {
            let list = self
                .call(
                    "list_channels",
                    json!({ "organizationId": o["organizationId"] }),
                )
                .await?;
            for c in list
                .as_array()
                .or(list["channels"].as_array())
                .into_iter()
                .flatten()
            {
                let mut name = Some(s(&c["displayName"]))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| s(&c["name"]));
                if orgs.len() > 1 {
                    name += &format!(" ({})", s(&o["name"]));
                }
                out.push(json!({ "id": c["id"], "name": name, "service": c["service"], "kind": c["type"], "organization": o["organizationId"],
                    "usable": c["isDisconnected"] != true && c["isLocked"] != true }));
            }
        }
        Ok(out)
    }
}
pub async fn channels(State(app): State<S>, u: User) -> R<Json<Value>> {
    let key = access(&app, &u.id, false).await?;
    let work = async { Session::open(&app, key).await?.channels().await };
    let list = work.await.inspect_err(|e| forget(&app, &u.id, e))?;
    Ok(Json(json!({ "channels": list })))
}

struct Picture {
    kind: String,
    bytes: Vec<u8>,
    alt: String,
}
/// What each network asks for besides the words and the pictures.
fn details(c: &Value, text: &str, draft: bool, ai: bool, pictures: usize) -> R<Value> {
    let mut a = json!({ "channelId": c["id"], "text": text, "schedulingType": "automatic", "mode": "addToQueue" });
    if draft {
        a["saveToDraft"] = json!(true);
    }
    let service = s(&c["service"]);
    let more = match service.as_str() {
        "instagram" => {
            json!({ "type": "post", "shouldShareToFeed": true, "isAiGenerated": ai })
        }
        "facebook" => json!({ "type": "post" }),
        "tiktok" | "twitter" => json!({ "isAiGenerated": ai }),
        "googlebusiness" => json!({ "type": "whats_new" }),
        "youtube" | "pinterest" => {
            return Err(ApiError::new(
                422,
                "Posts to this network need details that this app does not ask for. Create the post in Buffer.",
            ));
        }
        _ => Value::Null,
    };
    // Instagram lets only business accounts post by themselves, and Facebook no groups: Buffer reminds the person instead.
    if (service == "instagram" && c["kind"] == "profile")
        || (service == "facebook" && c["kind"] == "group")
    {
        a["schedulingType"] = json!("notification");
    }
    if ["instagram", "tiktok"].contains(&service.as_str()) && pictures == 0 {
        return Err(ApiError::new(
            422,
            "This network needs at least one picture.",
        ));
    }
    if !more.is_null() {
        let key = if service == "googlebusiness" {
            "google"
        } else {
            &service
        };
        a["metadata"] = json!({ key: more });
    }
    Ok(a)
}
async fn publish(
    app: &S,
    key: String,
    channel: &str,
    text: &str,
    draft: bool,
    ai: bool,
    pictures: Vec<Picture>,
) -> R<()> {
    let mut x = Session::open(app, key).await?;
    // Looked up again, so that a post can only go to an account that this grant really holds.
    let c = x
        .channels()
        .await?
        .into_iter()
        .find(|c| c["id"] == channel && c["usable"] == true)
        .ok_or_else(|| ApiError::new(422, "That channel is not connected in Buffer any more."))?;
    let mut args = details(&c, text, draft, ai, pictures.len())?;
    let (org, base) = (&c["organization"], places(app).upload);
    let (mut ids, mut assets) = (vec![], vec![]);
    for (i, p) in pictures.into_iter().enumerate() {
        let name = format!("picture-{}.{}", i + 1, p.kind.trim_start_matches("image/"));
        let slot = x
            .call(
                "upload_asset",
                json!({ "organizationId": org, "file": { "name": name, "size": p.bytes.len() } }),
            )
            .await?;
        let to = url::Url::parse(&s(&slot["upload"]["url"])).map_err(|_| down("upload address"))?;
        let id = s(&slot["id"]);
        if id.is_empty()
            || url::Url::parse(&base).is_ok_and(|b| b.origin() != to.origin())
            || !to.username().is_empty()
        {
            return Err(down("upload address"));
        }
        // The address holds its own secret, so the access token is not sent.
        let r = x
            .http
            .put(to)
            .header("content-type", &p.kind)
            .body(p.bytes)
            .send()
            .await
            .map_err(|_| down("upload"))?;
        if !r.status().is_success() {
            return Err(down("upload"));
        }
        assets.push(json!({ "image": { "id": id, "metadata": { "altText": p.alt } } }));
        ids.push(id);
    }
    if !ids.is_empty() {
        let mut tries = 0;
        loop {
            let v = x
                .call("list_assets", json!({ "organizationId": org, "ids": ids }))
                .await?;
            let list = v["assets"].as_array().cloned().unwrap_or_default();
            if list.iter().any(|a| a["status"] == "failed") {
                return Err(ApiError::new(422, "Buffer refused one of the pictures."));
            }
            if list.iter().filter(|a| a["status"] == "ready").count() == ids.len() {
                break;
            }
            tries += 1;
            if tries == 15 {
                return Err(ApiError::new(
                    422,
                    "Buffer is still processing the pictures. Try again in a minute.",
                ));
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        args["assets"] = json!(assets);
    }
    x.call("create_post", args).await?;
    Ok(())
}
/// Sends exactly what the person confirmed in the page.
pub async fn post(State(app): State<S>, u: User, b: Body) -> R<Response> {
    let (mode, channel, text) = (
        b.str("mode"),
        b.str("channel_id"),
        b.str("text").trim().to_string(),
    );
    let wanted = b.0["pictures"].as_array().cloned().unwrap_or_default();
    if !["draft", "queue"].contains(&mode.as_str()) {
        return Err(bad("The mode must be draft or queue."));
    }
    if channel.is_empty() {
        return Err(bad("Choose a channel."));
    }
    if text.is_empty() && wanted.is_empty() {
        return Err(bad("A post needs words or a picture."));
    }
    if text.chars().count() > 5000 || wanted.len() > MOST_PICTURES {
        return Err(bad(
            "A post can have up to 5,000 characters and 10 pictures.",
        ));
    }
    let mut pictures = vec![];
    for p in &wanted {
        let found = {
            let db = app.db.lock();
            db.query_row(
                "SELECT media_type,data FROM uploads WHERE id=?1 AND user_id=?2",
                (s(&p["id"]), &u.id),
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .ok()
        };
        let (kind, bytes) = found.ok_or_else(|| crate::err::gone("Picture"))?;
        if !["image/png", "image/jpeg", "image/webp", "image/gif"].contains(&kind.as_str()) {
            return Err(bad("Only pictures and GIFs can be posted from here."));
        }
        pictures.push(Picture {
            kind,
            bytes,
            alt: clip(s(&p["alt"]).trim(), 300),
        });
    }
    let key = access(&app, &u.id, true).await?;
    let done = publish(
        &app,
        key,
        &channel,
        &text,
        mode == "draft",
        b.0["ai_made"] == true,
        pictures,
    )
    .await;
    app.audit(
        &u.id,
        &format!("buffer.post.{mode}"),
        None,
        Some("confirmed"),
        Some(if done.is_ok() { "sent" } else { "failed" }),
    );
    done.inspect_err(|e| forget(&app, &u.id, e))?;
    Ok((StatusCode::CREATED, Json(json!({ "status": mode }))).into_response())
}
