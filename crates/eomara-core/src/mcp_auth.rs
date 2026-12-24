//! Sign-in for tool servers on the web (OAuth 2.1 with PKCE, as the Model Context Protocol describes it).
//!
//! The server names the place where the person signs in. A server is not trusted, so the addresses it names must be on the
//! public internet, unless the server itself runs on this computer.
//!
//! Most servers let this app register itself. For the others the owner registers an app there, and enters its client ID and secret.
use crate::{
    app::S,
    auth::User,
    err::{ApiError, R, bad, gone, internal},
    fetch,
    http::Body,
    keys::{same, token},
    llm::{check_base, s},
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, header},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD as B64URL};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use url::Url;

/// How this app is known at a sign-in service.
#[derive(Clone)]
struct Known {
    id: String,
    secret: Option<String>,
    /// none, client_secret_post or client_secret_basic
    method: String,
}
impl Known {
    /// Takes the first way that the service offers. One that says nothing gets the plain way of apps without a secret.
    fn method(meta: &Value, secret: bool) -> &'static str {
        let l = meta["token_endpoint_auth_methods_supported"].as_array();
        let can = |m: &str| l.is_some_and(|l| l.iter().any(|x| x == m));
        if !secret && (l.is_none() || can("none")) {
            "none"
        } else if can("client_secret_basic") && !can("client_secret_post") {
            "client_secret_basic"
        } else {
            "client_secret_post"
        }
    }
}
struct SignIn {
    user: String,
    plugin: String,
    endpoint: String,
    resource: String,
    state: String,
    verifier: String,
    client: Known,
    redirect: String,
    issuer: String,
    token_url: String,
    until: Instant,
}
/// So many sign-ins of one person can wait. One more takes the place of the oldest.
const MOST_WAITING: usize = 10;
/// Sign-ins that are under way, the oldest first. A person can have several, for example in two tabs.
#[derive(Default)]
pub struct SignIns {
    pending: Mutex<Vec<SignIn>>,
    /// A refresh token often works once, so two refreshes must not overlap.
    refresh: tokio::sync::Mutex<()>,
}
impl SignIns {
    fn add(&self, new: SignIn) {
        let mut all = self.pending.lock().unwrap();
        all.retain(|x| x.until > Instant::now());
        if all.iter().filter(|x| x.user == new.user).count() >= MOST_WAITING
            && let Some(oldest) = all.iter().position(|x| x.user == new.user)
        {
            all.remove(oldest);
        }
        all.push(new);
    }
    /// Takes out the sign-in of this person with this state, so that it works once. One that does not fit stays.
    fn take(&self, user: &str, state: &str, iss: &str) -> Option<SignIn> {
        let mut all = self.pending.lock().unwrap();
        let at = all.iter().position(|x| {
            x.user == user
                && x.until > Instant::now()
                && same(&x.state, state)
                && (iss.is_empty() || iss == x.issuer)
        })?;
        Some(all.remove(at))
    }
}
fn down(step: &str) -> ApiError {
    tracing::warn!(event = "mcp_sign_in_failed", step, "mcp");
    ApiError::new(
        502,
        "The sign-in service of this server did not answer as expected.",
    )
}
fn again() -> ApiError {
    ApiError::new(409, "Sign in to this server again, under Tool servers.").code("sign_in")
}
fn local(u: &Url) -> bool {
    matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}
/// A client that may talk to this address, which came from the server.
async fn client(endpoint: &str, to: &str) -> R<(reqwest::Client, Url)> {
    check_base(to)?;
    let (e, u) = (
        Url::parse(endpoint).map_err(internal)?,
        Url::parse(to).map_err(internal)?,
    );
    let mut b = reqwest::Client::builder();
    if e.origin() != u.origin() && !(local(&e) && local(&u)) {
        let (host, found) = fetch::find(&u).await?;
        b = b.resolve_to_addrs(&host, &found).no_proxy();
    }
    let http = b
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(internal)?;
    Ok((http, u))
}
async fn json_of(r: reqwest::Response, step: &str) -> R<Value> {
    use futures::StreamExt;
    let (mut all, mut body) = (vec![], r.bytes_stream());
    while let Some(c) = body.next().await {
        all.extend(c.map_err(|_| down(step))?);
        if all.len() > 256 << 10 {
            return Err(down(step));
        }
    }
    serde_json::from_slice(&all).map_err(|_| down(step))
}
async fn read(endpoint: &str, at: &str) -> R<Value> {
    let (http, u) = client(endpoint, at).await?;
    let r = http
        .get(u)
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|_| down("metadata"))?;
    if !r.status().is_success() {
        return Err(down("metadata"));
    }
    json_of(r, "metadata").await
}
/// The value of `name="…"` in a WWW-Authenticate header.
fn hint(h: &str, name: &str) -> Option<String> {
    let at = h.find(&format!("{name}=\""))? + name.len() + 2;
    Some(h[at..].split('"').next()?.to_string())
}
fn well_known(base: &str, name: &str, before: bool) -> R<String> {
    let mut u = Url::parse(base).map_err(|_| down("address"))?;
    let path = u.path().trim_end_matches('/').to_string();
    u.set_query(None);
    u.set_path(&if before {
        format!("/.well-known/{name}{path}")
    } else {
        format!("{path}/.well-known/{name}")
    });
    Ok(u.to_string())
}
struct Found {
    meta: Value,
    /// How the server calls itself. A token is asked for this name.
    resource: String,
    issuer: String,
    scope: String,
}
async fn discover(endpoint: &str) -> R<Found> {
    let (http, u) = client(endpoint, endpoint).await?;
    let r = http
        .post(u.clone())
        .header("accept", "application/json, text/event-stream")
        .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "Eomara AI", "version": env!("CARGO_PKG_VERSION") } } }))
        .send()
        .await
        .map_err(|_| down("server"))?;
    let open = r.status().is_success();
    let says = r
        .headers()
        .get("www-authenticate")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut places: Vec<String> = hint(&says, "resource_metadata").into_iter().collect();
    places.push(well_known(endpoint, "oauth-protected-resource", true)?);
    places.push(
        u.join("/.well-known/oauth-protected-resource")
            .map_err(internal)?
            .to_string(),
    );
    let mut resource = Value::Null;
    for p in places {
        if let Ok(v) = read(endpoint, &p).await {
            // It must speak for this very server, so that a token for one place is never sent to another.
            let mine = Url::parse(&s(&v["resource"])).is_ok_and(|x| {
                x.origin() == u.origin() && u.path().starts_with(x.path().trim_end_matches('/'))
            });
            if mine {
                resource = v;
                break;
            }
        }
    }
    // Some, like those of Google, answer the first question without a sign-in and want one for the tools.
    if open && resource.is_null() {
        return Err(bad("This server needs no sign-in."));
    }
    // Servers from before mid 2025 sign in at their own address.
    let issuer = resource["authorization_servers"][0]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| u.origin().ascii_serialization());
    let scope = hint(&says, "scope").unwrap_or_else(|| {
        let l: Vec<&str> = resource["scopes_supported"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        l.join(" ")
    });
    for (name, before) in [
        ("oauth-authorization-server", true),
        ("openid-configuration", true),
        ("openid-configuration", false),
    ] {
        let Ok(meta) = read(endpoint, &well_known(&issuer, name, before)?).await else {
            continue;
        };
        if s(&meta["issuer"]).trim_end_matches('/') != issuer.trim_end_matches('/') {
            continue;
        }
        if !meta["code_challenge_methods_supported"]
            .as_array()
            .is_some_and(|l| l.iter().any(|m| m == "S256"))
        {
            return Err(bad(
                "The sign-in of this server is not safe enough (it has no PKCE).",
            ));
        }
        return Ok(Found {
            issuer: s(&meta["issuer"]),
            resource: resource["resource"].as_str().unwrap_or(endpoint).into(),
            meta,
            scope,
        });
    }
    Err(bad(
        "This server does not say where to sign in. If it gave you an access token, add the server again with that.",
    ))
}
fn server(app: &S, user: &str, id: &str) -> R<(String, Value)> {
    let p = app
        .db
        .row(
            "SELECT name,config AS \"config!j\" FROM plugins WHERE id=?1 AND user_id=?2 AND transport='streamable_http'",
            (id, user),
        )?
        .ok_or_else(|| gone("server"))?;
    Ok((s(&p["name"]), p["config"].clone()))
}
/// Makes this app known at the sign-in service.
async fn register(endpoint: &str, found: &Found, redirect: &str) -> R<Known> {
    let method = Known::method(&found.meta, false);
    let here = Url::parse(redirect).is_ok_and(|u| local(&u));
    let (http, at) = client(endpoint, &s(&found.meta["registration_endpoint"])).await?;
    let r = http
        .post(at)
        .json(&json!({ "client_name": "Eomara AI", "redirect_uris": [redirect], "token_endpoint_auth_method": method,
            "application_type": if here { "native" } else { "web" },
            "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"], "scope": found.scope }))
        .send()
        .await
        .map_err(|_| down("register"))?;
    if !r.status().is_success() {
        tracing::warn!(
            event = "mcp_sign_in_failed",
            step = "register",
            status = r.status().as_u16(),
            "mcp"
        );
        return Err(ApiError::new(
            502,
            "This server did not accept Eomara AI as a new app. It may only take apps that it knows. If it lets you register an app of your own, enter its client ID under Edit.",
        ));
    }
    let v = json_of(r, "register").await?;
    let id = s(&v["client_id"]);
    if id.is_empty() {
        return Err(down("register"));
    }
    let method = v["token_endpoint_auth_method"].as_str().unwrap_or(method);
    let secret = v["client_secret"]
        .as_str()
        .filter(|x| !x.is_empty() && method != "none");
    Ok(Known {
        id,
        method: if secret.is_some() { method } else { "none" }.into(),
        secret: secret.map(str::to_string),
    })
}
pub async fn start(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    h: HeaderMap,
) -> R<Json<Value>> {
    u.admin()?;
    let (_, config) = server(&app, &u.id, &id)?;
    let endpoint = s(&config["endpoint"]);
    let mut found = discover(&endpoint).await?;
    // The owner or the catalog can ask for less than everything that the server knows.
    if let Some(x) = config["scope"].as_str().filter(|x| !x.trim().is_empty()) {
        found.scope = x.trim().into();
    }
    let origin = h
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| format!("http://localhost:{}", app.cfg.port));
    let redirect = format!("{}/app/connect/server", origin.trim_end_matches('/'));
    let place = |k: &str| s(&found.meta[k]);
    let own = s(&config["client_id"]);
    let known = if !own.trim().is_empty() {
        let secret = stored(&app, &id)?["client_secret"]
            .as_str()
            .map(str::to_string);
        Known {
            id: own.trim().into(),
            method: Known::method(&found.meta, secret.is_some()).into(),
            secret,
        }
    } else if place("registration_endpoint").is_empty() {
        return Err(bad(
            "This server does not let new apps register themselves. Register an app there, then press Edit here and enter its client ID and secret. An access token works too, if the server gives you one.",
        ));
    } else {
        register(&endpoint, &found, &redirect).await?
    };
    let (page, token_url) = (place("authorization_endpoint"), place("token_endpoint"));
    check_base(&page)?; // the browser goes there, so it must be a web address
    check_base(&token_url)?;
    let (state, verifier) = (token(), token());
    let mut url = Url::parse(&page).map_err(|_| down("address"))?;
    let ep_url = Url::parse(&endpoint).map_err(|_| down("address"))?;
    if !local(&ep_url) && (url.scheme() != "https" || local(&url)) {
        return Err(down("address"));
    }
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &known.id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("state", &state)
        .append_pair(
            "code_challenge",
            &B64URL.encode(Sha256::digest(verifier.as_bytes())),
        )
        .append_pair("code_challenge_method", "S256")
        .append_pair("resource", &found.resource);
    if !found.scope.is_empty() {
        url.query_pairs_mut().append_pair("scope", &found.scope);
    }
    if found.issuer.trim_end_matches('/') == "https://accounts.google.com" {
        // Google gives lasting access only when it is asked in its own way.
        url.query_pairs_mut()
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
    }
    app.sign_ins.add(SignIn {
        user: u.id,
        plugin: id,
        endpoint,
        resource: found.resource,
        state,
        verifier,
        client: known,
        redirect,
        issuer: found.issuer,
        token_url,
        until: Instant::now() + Duration::from_secs(600),
    });
    Ok(Json(json!({ "url": url.as_str() })))
}
async fn grant(
    endpoint: &str,
    resource: &str,
    token_url: &str,
    known: &Known,
    old: Option<&str>,
    form: &[(&str, &str)],
) -> R<Value> {
    let mut all = form.to_vec();
    all.push(("resource", resource));
    let secret = known.secret.as_deref().unwrap_or("");
    let basic = known.method == "client_secret_basic" && !secret.is_empty();
    if !basic {
        all.push(("client_id", &known.id));
        if !secret.is_empty() {
            all.push(("client_secret", secret));
        }
    }
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(all)
        .finish();
    let (http, at) = client(endpoint, token_url).await?;
    let mut ask = http
        .post(at)
        .header("accept", "application/json")
        .header("content-type", "application/x-www-form-urlencoded");
    if basic {
        let part = |x: &str| url::form_urlencoded::byte_serialize(x.as_bytes()).collect::<String>();
        ask = ask.basic_auth(part(&known.id), Some(part(secret)));
    }
    let r = ask.body(body).send().await.map_err(|_| down("token"))?;
    let refused = r.status().is_client_error();
    let v = json_of(r, "token").await?;
    if refused && (v["error"] == "invalid_grant" || v["error"] == "invalid_client") {
        return Err(again());
    }
    let access = s(&v["access_token"]);
    if access.is_empty() || !s(&v["token_type"]).eq_ignore_ascii_case("bearer") {
        return Err(down("token"));
    }
    let until = v["expires_in"]
        .as_i64()
        .filter(|n| *n > 0)
        .map(|n| chrono::Utc::now().timestamp() + n);
    Ok(
        json!({ "token": access, "oauth": { "client": known.id, "client_secret": known.secret, "method": known.method, "token_url": token_url, "endpoint": endpoint, "resource": resource, "refresh": v["refresh_token"].as_str().or(old), "until": until } }),
    )
}
/// The secrets of a server as they are stored.
fn stored(app: &S, id: &str) -> R<Value> {
    let b = app
        .db
        .text("SELECT secret_box FROM plugins WHERE id=?1", [id])?;
    Ok(b.and_then(|b| app.seal.unseal(&b).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(json!({})))
}
/// Keeps the grant, unless the address of the server was changed in the meantime. The secret of an app that the owner registered stays.
fn keep(app: &S, id: &str, endpoint: &str, g: &Value) -> R<()> {
    let (mut g, old) = (g.clone(), stored(app, id)?);
    if old["client_secret"].is_string() {
        g["client_secret"] = old["client_secret"].clone();
    }
    let n = app.db.exec(
        "UPDATE plugins SET secret_box=?3, config=json_set(config,'$.oauth',json('true')) WHERE id=?1 AND json_extract(config,'$.endpoint')=?2",
        (id, endpoint, app.seal.seal(&g.to_string())?),
    )?;
    if n == 0 { Err(again()) } else { Ok(()) }
}
/// Ends the sign-in. The page sends the code itself, as for Buffer.
pub async fn complete(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.admin()?;
    let code = b.str("code");
    let found = if code.is_empty() {
        None
    } else {
        app.sign_ins.take(&u.id, &b.str("state"), &b.str("iss"))
    };
    let x = found.ok_or_else(|| {
        bad("This sign-in has expired or was started somewhere else. Press Sign in again.")
    })?;
    let (name, _) = server(&app, &u.id, &x.plugin)?;
    let g = grant(
        &x.endpoint,
        &x.resource,
        &x.token_url,
        &x.client,
        None,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", &x.verifier),
            ("redirect_uri", &x.redirect),
        ],
    )
    .await?;
    keep(&app, &x.plugin, &x.endpoint, &g)?;
    app.audit(&u.id, "connector.connect", None, None, Some(&name));
    Ok(Json(
        json!({ "connected": true, "name": name, "id": x.plugin }),
    ))
}
/// Forgets the access to a server.
pub async fn forget(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.admin()?;
    let (name, _) = server(&app, &u.id, &id)?;
    let left = match stored(&app, &id)?["client_secret"].as_str() {
        Some(x) => Some(app.seal.seal(&json!({ "client_secret": x }).to_string())?),
        None => None,
    };
    app.db.exec(
        "UPDATE plugins SET secret_box=?2, config=json_remove(config,'$.oauth') WHERE id=?1",
        (&id, left),
    )?;
    app.audit(&u.id, "connector.disconnect", None, None, Some(&name));
    Ok(Json(json!({ "connected": false })))
}
/// The secrets of a server, with an access token that is still valid.
pub async fn fresh(app: &S, id: &str) -> R<Value> {
    let old = |v: &Value| {
        v["oauth"]["until"]
            .as_i64()
            .is_some_and(|t| t < chrono::Utc::now().timestamp() + 60)
    };
    let v = stored(app, id)?;
    if !old(&v) {
        return Ok(v);
    }
    let _one = app.sign_ins.refresh.lock().await;
    let v = stored(app, id)?;
    if !old(&v) {
        return Ok(v);
    }
    let (app, id) = (app.clone(), id.to_string());
    // The old refresh token may be used up once this succeeds, so the new one is stored in any case.
    tokio::spawn(async move {
        let o = &v["oauth"];
        let r = o["refresh"].as_str().ok_or_else(again)?;
        let endpoint = s(&o["endpoint"]);
        let known = Known {
            id: s(&o["client"]),
            secret: o["client_secret"].as_str().map(str::to_string),
            method: s(&o["method"]),
        };
        let g = grant(
            &endpoint,
            o["resource"].as_str().unwrap_or(&endpoint),
            &s(&o["token_url"]),
            &known,
            Some(r),
            &[("grant_type", "refresh_token"), ("refresh_token", r)],
        )
        .await?;
        keep(&app, &id, &endpoint, &g)?;
        Ok(g)
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_of_the_sign_in() {
        let h = r#"Bearer realm="x", resource_metadata="https://a.example/m", scope="read write""#;
        assert_eq!(hint(h, "resource_metadata").unwrap(), "https://a.example/m");
        assert_eq!(hint(h, "scope").unwrap(), "read write");
        assert_eq!(hint("Bearer", "scope"), None);
        let w = |b, p| well_known(b, "openid-configuration", p).unwrap();
        assert_eq!(
            w("https://a.example/t1", true),
            "https://a.example/.well-known/openid-configuration/t1"
        );
        assert_eq!(
            w("https://a.example/t1/", false),
            "https://a.example/t1/.well-known/openid-configuration"
        );
        assert_eq!(
            w("https://a.example", true),
            "https://a.example/.well-known/openid-configuration"
        );
    }
    #[test]
    fn the_way_to_prove_who_we_are_follows_the_service() {
        let m = |l: Value, secret| {
            Known::method(
                &json!({ "token_endpoint_auth_methods_supported": l }),
                secret,
            )
        };
        assert_eq!(m(Value::Null, false), "none");
        assert_eq!(m(json!(["client_secret_basic", "none"]), false), "none");
        assert_eq!(
            m(json!(["client_secret_basic", "client_secret_post"]), false),
            "client_secret_post"
        );
        assert_eq!(
            m(json!(["client_secret_basic", "none"]), true),
            "client_secret_basic"
        );
        assert_eq!(m(Value::Null, true), "client_secret_post");
    }
    #[test]
    fn a_waiting_sign_in_is_for_one_person_one_service_and_a_short_time() {
        let all = SignIns::default();
        let add = |user: &str, state: &str, secs| {
            all.add(SignIn {
                user: user.into(),
                plugin: String::new(),
                endpoint: String::new(),
                resource: String::new(),
                state: state.into(),
                verifier: String::new(),
                client: Known {
                    id: String::new(),
                    secret: None,
                    method: "none".into(),
                },
                redirect: String::new(),
                issuer: "https://a.example".into(),
                token_url: String::new(),
                until: Instant::now() + Duration::from_secs(secs),
            })
        };
        add("a", "late", 0);
        assert!(all.take("a", "late", "").is_none());
        add("a", "s1", 600);
        assert!(all.take("b", "s1", "").is_none());
        assert!(all.take("a", "s2", "").is_none());
        assert!(all.take("a", "s1", "https://evil.example").is_none());
        // None of these used it up.
        assert!(all.take("a", "s1", "https://a.example").is_some());
        assert!(all.take("a", "s1", "").is_none());
        // Many sign-ins of one person push out only their own.
        add("b", "other", 600);
        for i in 0..=MOST_WAITING {
            add("a", &format!("n{i}"), 600);
        }
        assert_eq!(all.pending.lock().unwrap().len(), MOST_WAITING + 1);
        assert!(all.take("a", "n0", "").is_none());
        assert!(all.take("a", "n1", "").is_some());
        assert!(all.take("b", "other", "").is_some());
    }
    #[tokio::test]
    async fn a_server_cannot_send_us_into_this_machine() {
        assert!(
            client("https://mcp.example.com/mcp", "http://127.0.0.1:11434/")
                .await
                .is_err()
        );
        assert!(
            client("https://mcp.example.com/mcp", "https://localhost/")
                .await
                .is_err()
        );
        assert!(
            client("https://mcp.example.com/mcp", "javascript:alert(1)")
                .await
                .is_err()
        );
        assert!(
            client("http://localhost:1/mcp", "http://127.0.0.1:2/token")
                .await
                .is_ok()
        );
    }
}
