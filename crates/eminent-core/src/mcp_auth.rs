//! Sign-in for tool servers on the web (OAuth 2.1 with PKCE, as the Model Context Protocol describes it).
//!
//! The server names the place where the person signs in. A server is not trusted, so the addresses it names must be on the
//! public internet, unless the server itself runs on this computer.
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
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use url::Url;

struct SignIn {
    plugin: String,
    endpoint: String,
    state: String,
    verifier: String,
    client: String,
    redirect: String,
    issuer: String,
    token_url: String,
    until: Instant,
}
/// Sign-ins that are under way, one for each person.
#[derive(Default)]
pub struct SignIns {
    pending: Mutex<HashMap<String, SignIn>>,
    /// A refresh token often works once, so two refreshes must not overlap.
    refresh: tokio::sync::Mutex<()>,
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
    issuer: String,
    scope: String,
}
async fn discover(endpoint: &str) -> R<Found> {
    let (http, u) = client(endpoint, endpoint).await?;
    let r = http
        .post(u.clone())
        .header("accept", "application/json, text/event-stream")
        .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "EminentAI", "version": env!("CARGO_PKG_VERSION") } } }))
        .send()
        .await
        .map_err(|_| down("server"))?;
    if r.status().is_success() {
        return Err(bad("This server needs no sign-in."));
    }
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
            meta,
            scope,
        });
    }
    Err(bad(
        "This server does not say where to sign in. If it gave you an access token, add the server again with that.",
    ))
}
fn server(app: &S, user: &str, id: &str) -> R<(String, String)> {
    let p = app
        .db
        .row(
            "SELECT name,config AS \"config!j\" FROM plugins WHERE id=?1 AND user_id=?2 AND transport='streamable_http'",
            (id, user),
        )?
        .ok_or_else(|| gone("server"))?;
    Ok((s(&p["name"]), s(&p["config"]["endpoint"])))
}
pub async fn start(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    h: HeaderMap,
) -> R<Json<Value>> {
    u.admin()?;
    let (_, endpoint) = server(&app, &u.id, &id)?;
    let found = discover(&endpoint).await?;
    let origin = h
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| format!("http://localhost:{}", app.cfg.port));
    let redirect = format!("{}/app/connect/server", origin.trim_end_matches('/'));
    let place = |k: &str| s(&found.meta[k]);
    if place("registration_endpoint").is_empty() {
        return Err(bad(
            "This server does not let new apps sign in by themselves. Create an access token there, and add the server again with it.",
        ));
    }
    let (http, at) = client(&endpoint, &place("registration_endpoint")).await?;
    let r = http
        .post(at)
        .json(&json!({ "client_name": "EminentAI", "redirect_uris": [redirect], "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"], "scope": found.scope }))
        .send()
        .await
        .map_err(|_| down("register"))?;
    if !r.status().is_success() {
        return Err(down("register"));
    }
    let id_there = s(&json_of(r, "register").await?["client_id"]);
    let (page, token_url) = (place("authorization_endpoint"), place("token_endpoint"));
    check_base(&page)?; // the browser goes there, so it must be a web address
    check_base(&token_url)?;
    if id_there.is_empty() {
        return Err(down("register"));
    }
    let (state, verifier) = (token(), token());
    let mut url = Url::parse(&page).map_err(|_| down("address"))?;
    let ep_url = Url::parse(&endpoint).map_err(|_| down("address"))?;
    if !local(&ep_url) && (url.scheme() != "https" || local(&url)) {
        return Err(down("address"));
    }
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &id_there)
        .append_pair("redirect_uri", &redirect)
        .append_pair("state", &state)
        .append_pair(
            "code_challenge",
            &B64URL.encode(Sha256::digest(verifier.as_bytes())),
        )
        .append_pair("code_challenge_method", "S256")
        .append_pair("resource", &endpoint);
    if !found.scope.is_empty() {
        url.query_pairs_mut().append_pair("scope", &found.scope);
    }
    let mut all = app.sign_ins.pending.lock().unwrap();
    all.retain(|_, x| x.until > Instant::now());
    all.insert(
        u.id,
        SignIn {
            plugin: id,
            endpoint,
            state,
            verifier,
            client: id_there,
            redirect,
            issuer: found.issuer,
            token_url,
            until: Instant::now() + Duration::from_secs(600),
        },
    );
    Ok(Json(json!({ "url": url.as_str() })))
}
async fn grant(
    endpoint: &str,
    token_url: &str,
    id: &str,
    old: Option<&str>,
    form: &[(&str, &str)],
) -> R<Value> {
    let mut all = form.to_vec();
    all.extend([("client_id", id), ("resource", endpoint)]);
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(all)
        .finish();
    let (http, at) = client(endpoint, token_url).await?;
    let r = http
        .post(at)
        .header("accept", "application/json")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|_| down("token"))?;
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
        json!({ "token": access, "oauth": { "client": id, "token_url": token_url, "endpoint": endpoint, "refresh": v["refresh_token"].as_str().or(old), "until": until } }),
    )
}
/// Keeps the grant, unless the address of the server was changed in the meantime.
fn keep(app: &S, id: &str, endpoint: &str, g: &Value) -> R<()> {
    let n = app.db.exec(
        "UPDATE plugins SET secret_box=?3, config=json_set(config,'$.oauth',json('true')) WHERE id=?1 AND json_extract(config,'$.endpoint')=?2",
        (id, endpoint, app.seal.seal(&g.to_string())?),
    )?;
    if n == 0 { Err(again()) } else { Ok(()) }
}
/// Ends the sign-in. The page sends the code itself, as for Buffer.
pub async fn complete(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.admin()?;
    let found = {
        let mut all = app.sign_ins.pending.lock().unwrap();
        let good = all.get(&u.id).is_some_and(|x| {
            x.until > Instant::now()
                && !b.str("code").is_empty()
                && same(&x.state, &b.str("state"))
                && (b.str("iss").is_empty() || b.str("iss") == x.issuer)
        });
        if good { all.remove(&u.id) } else { None }
    };
    let x = found.ok_or_else(|| {
        bad("This sign-in has expired or was started somewhere else. Press Sign in again.")
    })?;
    let (name, _) = server(&app, &u.id, &x.plugin)?;
    let g = grant(
        &x.endpoint,
        &x.token_url,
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
    keep(&app, &x.plugin, &x.endpoint, &g)?;
    app.audit(&u.id, "connector.connect", None, None, Some(&name));
    Ok(Json(json!({ "connected": true, "name": name })))
}
/// Forgets the access to a server.
pub async fn forget(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    u.admin()?;
    let (name, _) = server(&app, &u.id, &id)?;
    app.db.exec(
        "UPDATE plugins SET secret_box=NULL, config=json_remove(config,'$.oauth') WHERE id=?1",
        [&id],
    )?;
    app.audit(&u.id, "connector.disconnect", None, None, Some(&name));
    Ok(Json(json!({ "connected": false })))
}
/// The secrets of a server, with an access token that is still valid.
pub async fn fresh(app: &S, id: &str) -> R<Value> {
    let load = || -> R<Value> {
        let b = app
            .db
            .text("SELECT secret_box FROM plugins WHERE id=?1", [id])?;
        Ok(b.and_then(|b| app.seal.unseal(&b).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(json!({})))
    };
    let old = |v: &Value| {
        v["oauth"]["until"]
            .as_i64()
            .is_some_and(|t| t < chrono::Utc::now().timestamp() + 60)
    };
    let v = load()?;
    if !old(&v) {
        return Ok(v);
    }
    let _one = app.sign_ins.refresh.lock().await;
    let v = load()?;
    if !old(&v) {
        return Ok(v);
    }
    let (app, id) = (app.clone(), id.to_string());
    // The old refresh token may be used up once this succeeds, so the new one is stored in any case.
    tokio::spawn(async move {
        let o = &v["oauth"];
        let r = o["refresh"].as_str().ok_or_else(again)?;
        let endpoint = s(&o["endpoint"]);
        let g = grant(
            &endpoint,
            &s(&o["token_url"]),
            &s(&o["client"]),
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
