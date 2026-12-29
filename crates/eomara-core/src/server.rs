//! The routes, and the checks that every request passes.
use crate::{
    agents, app::S, auth, buffer, carousel, chat, data, err::ApiError, github, host, import, jobs,
    knowledge, mail, mcp, mcp_auth, mcp_found, media, memory, missions, models, notes, passkeys,
    pdf, pilot, prefs, review, schedules, teams, updates, work,
};
use axum::{
    Router,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State},
    http::{HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, patch, post, put},
};

const FRAME_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'self'; sandbox allow-scripts";
const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:; worker-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

pub fn router(app: S) -> Router {
    let api = Router::new()
        .route("/auth/me", get(auth::me))
        .route("/auth/status", get(auth::status))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/login/code", post(auth::login_code))
        .route("/auth/lock", post(auth::lock))
        .route("/auth/unlock", post(auth::unlock))
        .route("/auth/pair", post(auth::pair_create))
        .route("/auth/pair/redeem", post(auth::pair_redeem))
        .route("/profile/email", put(auth::profile_set_email))
        .route(
            "/profiles",
            get(auth::profiles_list).post(auth::profile_create),
        )
        .route("/profiles/{id}/switch", post(auth::profile_switch))
        .route("/auth/login/passkey", post(passkeys::login))
        .route("/auth/login/passkey/options", post(passkeys::login_options))
        .route("/auth/register/passkey", post(passkeys::account))
        .route(
            "/auth/register/passkey/options",
            post(passkeys::account_options),
        )
        .route("/auth/reauth/passkey", post(passkeys::again))
        .route(
            "/auth/reauth/passkey/options",
            post(passkeys::again_options),
        )
        .route("/auth/passkeys", post(passkeys::create))
        .route("/auth/passkeys/options", post(passkeys::options))
        .route("/auth/passkeys/{id}", delete(passkeys::remove))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/logout-others", post(auth::logout_others))
        .route("/auth/sessions", get(auth::sessions))
        .route("/auth/sessions/{id}", delete(auth::session_end))
        .route("/auth/reauth", post(auth::reauth))
        .route("/auth/change-password", post(auth::change_password))
        .route(
            "/auth/forgot-password",
            get(auth::forgot_how).post(auth::forgot),
        )
        .route("/auth/reset-password", post(auth::reset))
        .route("/auth/mfa", get(auth::mfa))
        .route("/auth/mfa/totp/setup", post(auth::totp_setup))
        .route("/auth/mfa/totp/enable", post(auth::totp_enable))
        .route("/auth/mfa/totp", delete(auth::totp_off))
        .route("/auth/mfa/recovery-codes", post(auth::recovery))
        .route("/account", delete(data::account_delete))
        .route("/export", get(data::export))
        .route(
            "/conversations",
            get(data::convs)
                .post(data::conv_new)
                .delete(data::conv_clear),
        )
        .route(
            "/conversations/{id}",
            get(data::conv_get)
                .patch(data::conv_patch)
                .delete(data::conv_delete),
        )
        .route(
            "/conversations/{id}/share",
            get(data::share_get)
                .post(data::share_new)
                .delete(data::share_end),
        )
        .route("/shares", get(data::shares))
        .route("/shared/{token}", get(data::shared))
        .route("/shared/{token}/uploads/{id}", get(data::shared_upload))
        .route(
            "/branches/{id}/messages",
            get(chat::messages).post(chat::append),
        )
        .route("/branches/{id}/generations", post(chat::generate))
        .route("/branches/{id}/select", post(chat::select))
        .route("/branches/{id}/fork", post(chat::fork))
        .route("/messages/{id}", delete(chat::remove))
        .route("/messages/{id}/regenerate", post(chat::regenerate))
        .route("/messages/{id}/feedback", put(chat::feedback))
        .route("/generations/{id}/events", get(chat::events))
        .route("/generations/{id}/snapshot", get(chat::snapshot))
        .route("/generations/{id}/cancel", post(chat::cancel))
        .route("/chat/generations", post(chat::temporary))
        .route("/models", get(data::models))
        .route("/skills", get(data::skills))
        .route("/search", get(data::search))
        .route("/settings", get(data::settings).put(data::settings_put))
        .route("/providers", get(data::providers))
        .route("/providers/{name}", put(data::provider_put))
        .route("/projects", get(data::projects).post(data::project_new))
        .route(
            "/projects/{id}",
            get(data::project_get)
                .patch(data::project_patch)
                .delete(data::project_delete),
        )
        .route("/code/overview", get(data::code_overview))
        .route("/artifacts", get(data::artifacts))
        .route("/files", get(data::files).post(data::file_new))
        .route("/files/{id}", get(data::file_get).delete(data::file_delete))
        .route("/uploads", post(data::upload))
        .route("/uploads/{id}", get(data::upload_get))
        .route(
            "/notifications",
            get(data::notes)
                .post(data::note_new)
                .delete(data::notes_clear),
        )
        .route("/notifications/read-all", post(data::notes_read))
        .route("/notifications/{id}/read", patch(data::note_read))
        .route("/notifications/{id}", delete(data::note_delete))
        .route("/logs", get(data::logs))
        .route("/usage", get(data::usage))
        .route("/usage/report", get(prefs::report))
        .route("/health", get(data::health))
        .route("/observability", get(data::health))
        .route(
            "/connectors/catalog",
            get(|_: auth::User| async {
                axum::Json(serde_json::json!({ "connectors": *crate::catalog::CONNECTORS }))
            }),
        )
        .route("/plugins", get(mcp::list).post(mcp::create))
        .route("/plugins/{id}", patch(mcp::patch).delete(mcp::delete))
        .route("/plugins/{id}/test", post(mcp::test))
        .route("/plugins/{id}/tools", put(mcp::permit))
        .route("/plugins/{id}/prompt", post(mcp::prompt))
        .route("/plugins/found", get(mcp_found::found))
        .route(
            "/plugins/{id}/sign-in",
            post(mcp_auth::start).delete(mcp_auth::forget),
        )
        .route("/plugins/sign-in/complete", post(mcp_auth::complete))
        .route("/agents", get(agents::roles))
        .route("/agent/runs", get(agents::list).post(agents::start))
        .route("/agent/runs/{id}", get(agents::get))
        .route("/agent/runs/{id}/cancel", post(agents::cancel))
        .route("/agent/runs/{id}/approvals/{step}", post(agents::approve))
        .route("/agent/runs/{id}/say", post(agents::say))
        .route("/workspace", get(agents::workspace))
        .route("/workspace/browse", get(agents::browse))
        .route("/workspace/folders", post(agents::folder_new))
        .route(
            "/workspace/folders/{id}",
            patch(agents::folder_patch).delete(agents::folder_delete),
        )
        .route(
            "/workspace/folders/{id}/notes",
            get(notes::list).post(notes::create),
        )
        .route(
            "/workspace/notes/{id}",
            patch(notes::change).delete(notes::remove),
        )
        .route("/github", get(github::status).delete(github::disconnect))
        .route("/github/connect", post(github::connect))
        .route("/github/repos", get(github::repos).post(github::add))
        .route("/github/pulls", get(github::pulls))
        .route("/checkpoints", get(agents::checkpoints))
        .route("/checkpoints/{id}/undo", post(agents::undo))
        .route("/agent/runs/{id}/bring", post(work::bring))
        .route("/agent/runs/{id}/worktree", delete(work::discard))
        .route("/changes", get(work::changes))
        .route("/changes/stage", post(work::stage))
        .route("/changes/commit", post(work::commit))
        .route("/workspace/files", get(work::files))
        .route("/workspace/file", get(host::file).put(host::save))
        .route("/host", get(host::info))
        .route("/host/extension", post(host::install_extension))
        .route(
            "/host/desktop",
            get(prefs::desktop_get).put(prefs::desktop_put),
        )
        .route("/host/cli", post(host::install_cli))
        .route("/host/permission", post(host::permission))
        .route("/updates", get(updates::state))
        .route("/updates/check", post(updates::check))
        .route("/updates/install", post(updates::install))
        .route("/host/pick-folder", post(host::pick))
        .route("/host/command", post(host::command))
        .route("/models/local", get(models::local))
        .route("/models/pulls", post(models::pull))
        .route("/models/pulls/stop", post(models::stop))
        .route("/models/switch", put(models::switch))
        .route("/models/free", post(models::free))
        .route(
            "/memories",
            get(memory::list).post(memory::add).delete(memory::clear),
        )
        .route("/memories/import", post(memory::import))
        .route(
            "/memories/{id}",
            patch(memory::change).delete(memory::remove),
        )
        .route("/knowledge", get(knowledge::list).post(knowledge::create))
        .route(
            "/knowledge/{id}",
            get(knowledge::get)
                .patch(knowledge::change)
                .delete(knowledge::remove),
        )
        .route("/knowledge/{id}/sources", post(knowledge::add))
        .route(
            "/knowledge/{id}/sources/{source}",
            delete(knowledge::take_out),
        )
        .route("/knowledge/{id}/update", post(knowledge::update))
        .route("/knowledge/{id}/search", post(knowledge::find))
        .route(
            "/pilot",
            get(pilot::state).put(pilot::settings).delete(pilot::off),
        )
        .route("/pilot/tasks", post(pilot::start))
        .route("/pilot/tasks/{id}/words", post(pilot::words))
        .route("/pilot/picture", get(pilot::picture))
        .route("/documents/pdf", post(pdf::make))
        .route("/messages/{id}/diagram", put(chat::redraw))
        .route("/models/local/{*name}", delete(models::delete))
        .route("/schedules", get(schedules::list).post(schedules::save))
        .route(
            "/schedules/{id}",
            patch(schedules::patch).delete(schedules::delete),
        )
        .route("/schedules/{id}/run", post(schedules::now_))
        .route("/teams", get(teams::list).post(teams::create))
        .route("/teams/kinds", get(teams::kinds))
        .route("/teams/ready", get(teams::ready::ready))
        .route("/teams/passes", get(teams::report::passes))
        .route("/teams/{id}/reviews", post(teams::report::start))
        .route("/teams/{id}/reviews/{batch}", get(teams::report::get))
        .route("/teams/{id}/reviews/{batch}/diff", get(teams::report::diff))
        .route(
            "/teams/{id}/reviews/{batch}/stop",
            post(teams::report::stop),
        )
        .route(
            "/teams/{id}/reviews/{batch}/passes/{pass}/retry",
            post(teams::report::retry),
        )
        .route(
            "/teams/{id}/reviews/{batch}/findings/{finding}/task",
            post(teams::report::task),
        )
        .route("/teams/setup", post(teams::ready::setup))
        .route("/teams/{id}/plan", post(teams::plan_again))
        .route("/needs-you", get(teams::needs_you))
        .route(
            "/teams/{id}",
            get(teams::get).patch(teams::change).delete(teams::remove),
        )
        .route("/teams/{id}/start", post(teams::start))
        .route("/teams/{id}/pause", post(teams::pause))
        .route("/teams/{id}/stop", post(teams::stop))
        .route("/teams/{id}/next", post(teams::next_round))
        .route("/teams/{id}/changes", get(teams::changes))
        .route("/teams/{id}/take", post(teams::take))
        .route("/teams/{id}/copies", delete(teams::clean))
        .route(
            "/teams/{id}/branch",
            get(teams::ending::look).post(teams::ending::make),
        )
        .route("/teams/{id}/cards", post(teams::card_new))
        .route("/teams/{id}/cards/{card}", patch(teams::card_change))
        .route("/teams/{id}/cards/{card}/{what}", post(teams::card_do))
        .route("/missions", get(missions::list).post(missions::create))
        .route(
            "/missions/{id}",
            get(missions::get)
                .patch(missions::patch)
                .delete(missions::remove),
        )
        .route("/missions/{id}/start", post(missions::start))
        .route("/missions/{id}/pause", post(missions::pause))
        .route("/missions/{id}/stop", post(missions::stop))
        .route("/missions/{id}/nodes/{n}/again", post(missions::node_again))
        .route("/missions/{id}/nodes/{n}/leave", post(missions::node_leave))
        .route(
            "/mission-triggers",
            get(missions::triggers::list).post(missions::triggers::create),
        )
        .route(
            "/mission-triggers/{id}",
            patch(missions::triggers::patch).delete(missions::triggers::delete),
        )
        .route("/reviews", get(review::list).post(review::start))
        .route("/reviews/{id}", get(review::get).delete(review::delete))
        .route("/reviews/{id}/cancel", post(review::cancel))
        .route("/reviews/{id}/sarif", get(review::sarif))
        .route("/reviews/{id}/post", post(review::post))
        .route("/reviews/{id}/findings/{fid}/apply", post(review::apply))
        .route(
            "/reviews/{id}/findings/{fid}/dismiss",
            post(review::dismiss),
        )
        .route("/images/generations", post(media::images))
        .route("/images/import", post(data::image_import))
        .route("/images/remix", post(media::remix))
        .route("/gifs/generations", post(media::gifs))
        .route("/videos/generations", post(media::videos))
        .route("/videos/compose", post(media::compose_video))
        .route("/voice/transcriptions", post(media::transcribe))
        .route("/jobs", get(jobs::state))
        .route("/jobs/settings", put(jobs::settings))
        .route("/jobs/runs", post(jobs::run_now))
        .route("/jobs/runs/{id}", get(jobs::run))
        .route("/jobs/runs/{id}/report", get(jobs::report))
        .route("/jobs/listings/{id}", patch(jobs::listing))
        .route("/jobs/score", post(jobs::score_one))
        .route("/jobs/import", post(jobs::import))
        .route("/jobs/cv", put(jobs::cv))
        .route(
            "/jobs/reed-key",
            put(jobs::key_put).delete(jobs::key_delete),
        )
        .route("/inbox", get(mail::list))
        .route("/inbox/test", post(mail::test))
        .route("/inbox/{id}", get(mail::read).delete(mail::remove))
        .route("/buffer", delete(buffer::disconnect))
        .route("/buffer/connect", post(buffer::connect))
        .route("/buffer/complete", post(buffer::complete))
        .route("/buffer/channels", get(buffer::channels))
        .route("/buffer/posts", post(buffer::post))
        .route("/carousel", post(carousel::draft))
        .route("/studio/template", post(carousel::template))
        .route(
            "/studio/templates",
            get(carousel::templates_list).post(carousel::template_create),
        )
        .route(
            "/studio/templates/{id}",
            get(carousel::template_get)
                .patch(carousel::template_patch)
                .delete(carousel::template_remove),
        )
        .route(
            "/studio/templates/{id}/refine",
            post(carousel::template_refine),
        )
        .route(
            "/studio/carousels",
            get(carousel::list).post(carousel::create),
        )
        .route(
            "/studio/carousels/{id}",
            get(carousel::get)
                .patch(carousel::patch)
                .delete(carousel::remove),
        )
        .route(
            "/studio/brand-kits",
            get(carousel::kits_list).post(carousel::kit_create),
        )
        .route(
            "/studio/brand-kits/{id}",
            patch(carousel::kit_patch).delete(carousel::kit_remove),
        )
        .route("/import/first-app", post(crate::import_first::chats))
        .route(
            "/import/chats",
            post(import::chats).layer(DefaultBodyLimit::max(256 << 20)),
        )
        .fallback(|| async { ApiError::new(404, "There is no such address in this API.") });
    Router::new()
        .nest("/api", api)
        .route("/livez", get(data::livez))
        .route("/readyz", get(data::readyz))
        .route("/healthz", get(data::livez))
        .route(
            "/robots.txt",
            get(|| async { "User-agent: *\nDisallow: /\n" }),
        )
        .route("/", get(|| async { Redirect::to("/app/") }))
        // addresses of the earlier app
        .route(
            "/carousel",
            get(|| async { Redirect::to("/app/carousel/index.html") }),
        )
        .route(
            "/c/{id}",
            get(|Path(id): Path<String>| async move {
                match uuid::Uuid::parse_str(&id) {
                    Ok(id) => Redirect::to(&format!("/app/c/{id}")),
                    Err(_) => Redirect::to("/app/"),
                }
            }),
        )
        .fallback(page)
        .layer(DefaultBodyLimit::max(32 << 20))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app)
}

pub fn host_only(h: &str) -> &str {
    if h.starts_with('[') {
        h.split_once(']').map_or(h, |x| x.0).trim_start_matches('[')
    } else {
        h.rsplit_once(':').map_or(h, |x| x.0)
    }
}
/// A page of another website can send requests to this computer. The name in `Host` and the origin tell them apart.
async fn guard(State(app): State<S>, req: Request, next: Next) -> Response {
    if let Err(e) = check(&app, &req) {
        return e.into_response();
    }
    let api = req.uri().path().starts_with("/api");
    let frame = req.uri().path().starts_with("/app/diagrams/");
    let https = req
        .headers()
        .get(header::ORIGIN)
        .is_some_and(|o| o.as_bytes().starts_with(b"https://"))
        || req
            .extensions()
            .get::<axum::extract::ConnectInfo<crate::lan::Peer>>()
            .is_some();
    let from = guessing(&req).then(|| caller(&app, &req)).flatten();
    if let Some(f) = &from
        && let Err(e) = app.limits.check_at(f)
    {
        return e.into_response();
    }
    // Everyone who reaches the app can make an account, but nobody hundreds of them.
    let new = from
        .as_ref()
        .filter(|_| {
            ["/api/auth/register", "/api/auth/register/passkey"].contains(&req.uri().path())
        })
        .map(|f| format!("new {f}"));
    if let Some(n) = &new
        && let Err(e) = app.limits.check(n)
    {
        return e.into_response();
    }
    let mut r = next.run(req).await;
    if let Some(f) = &from
        && r.status().is_client_error()
    {
        app.limits.failed(f);
    }
    if let Some(n) = &new
        && r.status().is_success()
    {
        app.limits.failed(n);
    }
    let h = r.headers_mut();
    if https {
        let cookies: Vec<HeaderValue> = h
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|c| {
                if c.as_bytes()
                    .windows(8)
                    .any(|w| w.eq_ignore_ascii_case(b"; secure"))
                {
                    c.clone()
                } else {
                    HeaderValue::from_bytes(&[c.as_bytes(), b"; Secure"].concat())
                        .unwrap_or_else(|_| c.clone())
                }
            })
            .collect();
        if !cookies.is_empty() {
            h.remove(header::SET_COOKIE);
            for c in cookies {
                h.append(header::SET_COOKIE, c);
            }
        }
    }
    for (k, v) in [
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "no-referrer"),
        ("cross-origin-opener-policy", "same-origin"),
        ("cross-origin-resource-policy", "same-origin"),
        (
            "content-security-policy",
            if api {
                "default-src 'none'; sandbox; frame-ancestors 'none'"
            } else {
                CSP
            },
        ),
        (
            "permissions-policy",
            "camera=(), geolocation=(), microphone=(self)",
        ),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    if frame {
        // the page that draws diagrams runs in a frame of this app that has no origin, no session and no network
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(FRAME_CSP),
        );
        h.insert(
            "cross-origin-resource-policy",
            HeaderValue::from_static("cross-origin"),
        );
        h.remove("x-frame-options");
    }
    if api && !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    r
}
/// The requests with which someone could guess a password or a code, and those that make an account.
fn guessing(req: &Request) -> bool {
    req.method() == Method::POST
        && ["login", "register", "forgot", "reset", "pair"]
            .iter()
            .any(|p| {
                req.uri()
                    .path()
                    .strip_prefix("/api/auth/")
                    .is_some_and(|x| x.starts_with(p))
            })
}
/// Who asks, when it is not this computer. The limits count per address, so one stranger cannot use up the tries of all.
fn caller(app: &S, req: &Request) -> Option<String> {
    if let Some(ConnectInfo(p)) = req.extensions().get::<ConnectInfo<crate::lan::Peer>>() {
        return Some(format!("at {}", p.0.ip()));
    }
    let host = host_of(req);
    let name = host_only(&host);
    if app.cfg.tunnel.as_deref() == Some(name) {
        // Cloudflare writes this header itself. It is trusted only for the name of the tunnel.
        let ip = req
            .headers()
            .get("cf-connecting-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<std::net::IpAddr>().ok());
        return Some(ip.map_or("at the tunnel".into(), |ip| format!("at {ip}")));
    }
    (!from_here(req.headers())).then(|| "at a proxy".into())
}
/// Whether the page was opened with an address of this very computer.
pub fn from_here(h: &axum::http::HeaderMap) -> bool {
    h.get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|h| is_local(host_only(&h.to_lowercase())))
        && !PROXY.iter().any(|k| h.contains_key(*k))
}
/// What a program in between adds. Such a request can come from anywhere, whatever its address says.
const PROXY: [&str; 7] = [
    "cf-connecting-ip",
    "forwarded",
    "via",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-proto",
    "x-real-ip",
];
pub fn is_local(name: &str) -> bool {
    ["localhost", "127.0.0.1", "::1"].contains(&name)
}
fn host_of(req: &Request) -> String {
    req.headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::to_lowercase)
        .or_else(|| req.uri().authority().map(|a| a.to_string()))
        .unwrap_or_default()
}
fn check(app: &S, req: &Request) -> Result<(), ApiError> {
    let get = |n: header::HeaderName| {
        req.headers()
            .get(n)
            .and_then(|v| v.to_str().ok())
            .map(str::to_lowercase)
    };
    let host = host_of(req);
    let name = host_only(&host).to_string();
    if !(is_local(&name) || app.cfg.knows(&name)) {
        return Err(ApiError::new(
            421,
            "This address is not allowed. Add it to EOMARA_HOSTS.",
        ));
    }
    if ![Method::GET, Method::HEAD, Method::OPTIONS].contains(req.method()) {
        let over_https = req
            .extensions()
            .get::<ConnectInfo<crate::lan::Peer>>()
            .is_some()
            || get(header::HeaderName::from_static("x-forwarded-proto")).as_deref()
                == Some("https");
        if let Some(o) = get(header::ORIGIN) {
            let valid = o.split_once("://").is_some_and(|(scheme, rest)| {
                rest == host.as_str() && (scheme == "https" || (scheme == "http" && !over_https))
            });
            if !valid {
                return Err(ApiError::new(
                    403,
                    "Requests from another website are refused.",
                ));
            }
        }
        if get(header::HeaderName::from_static("sec-fetch-site"))
            .is_some_and(|v| v != "same-origin" && v != "none")
        {
            return Err(ApiError::new(
                403,
                "Requests from another website are refused.",
            ));
        }
    }
    Ok(())
}

/// The web app. Its folder is `EOMARA_WEB`, or `web` beside the program, or the build folder of this repository.
fn web_dir(app: &S) -> Option<std::path::PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|e| Some(e.parent()?.join("web")));
    [
        app.cfg.web.clone(),
        beside,
        Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/ui/dist").into()),
    ]
    .into_iter()
    .flatten()
    .find(|d| d.join("index.html").is_file())
}
async fn page(State(app): State<S>, method: Method, uri: Uri) -> Response {
    if ![Method::GET, Method::HEAD].contains(&method) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let Some(rel) = uri.path().strip_prefix("/app") else {
        return ApiError::new(404, "Not found.").into_response();
    };
    let Some(dir) = web_dir(&app) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "The web app is not built yet. Run ./start.sh, or npm run build in packages/ui.",
        )
            .into_response();
    };
    let rel = rel.trim_start_matches('/');
    let safe = !rel
        .split('/')
        .any(|p| p == ".." || p.starts_with('.') || p.contains('\\') || p.contains('%'));
    let file = if safe && !rel.is_empty() && dir.join(rel).is_file() {
        rel
    } else if rel.contains('.') || rel.starts_with("assets/") {
        return StatusCode::NOT_FOUND.into_response();
    } else {
        "index.html"
    };
    let Ok(data) = tokio::fs::read(dir.join(file)).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let kind = match file.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "json" => "application/json",
        _ => "application/octet-stream",
    };
    let cache = if file.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (
        [(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, cache)],
        data,
    )
        .into_response()
}
