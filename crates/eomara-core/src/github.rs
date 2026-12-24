//! The connection to GitHub. It always has an end. The person either enters a token of their own, which is kept sealed and is
//! erased at the end, or lets the app ask the program `gh` for its sign-in each time, and then nothing is kept.
//!
//! A repository is opened as a folder with a permission of its own. Agents reach GitHub only for the repository of their folder.
use crate::{
    access,
    app::S,
    auth::User,
    db::{new_id, now},
    err::{ApiError, R, bad, gone, internal},
    guard::clip,
    host::Here,
    http::Body,
    license,
    llm::s,
    tools::{self, Folder},
};
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, Method},
};
use base64::{Engine, prelude::BASE64_STANDARD as B64};
use futures::StreamExt;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

const JSON: &str = "application/vnd.github+json";
const DIFF: &str = "application/vnd.github.diff";
/// The largest repository that is downloaded, in kilobytes as GitHub counts.
const MOST_KB: i64 = 2_000_000;

/// Where the program of GitHub is. An app that was started from the Dock does not know the folder of Homebrew.
pub fn program() -> PathBuf {
    for p in ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"] {
        if cfg!(unix) && Path::new(p).is_file() {
            return p.into();
        }
    }
    tools::program("gh")
}
fn has_program(p: &Path) -> bool {
    p.is_file()
        || std::env::var_os("PATH")
            .is_some_and(|v| std::env::split_paths(&v).any(|d| d.join(p).is_file()))
}
/// The addresses of the API and of the repositories.
fn places(app: &S) -> (String, String) {
    match &app.cfg.github {
        Some(b) => (b.clone(), format!("{b}/git")),
        None => ("https://api.github.com".into(), "https://github.com".into()),
    }
}

// ---- the connection ----
struct Key {
    login: String,
    token: String,
}
fn not_connected() -> ApiError {
    ApiError::new(
        409,
        "GitHub is not connected, or the time for it is over. Connect it on the GitHub page.",
    )
    .code("github_off")
}
/// The key for the account, unless the time is over. It is looked up again for every request.
async fn key(app: &S, user: &str) -> R<Key> {
    let r = app
        .db
        .row(
            "SELECT login,method,box,expires_at FROM github WHERE user_id=?1",
            [user],
        )?
        .ok_or_else(not_connected)?;
    if access::over(&r["expires_at"]) {
        access::sweep(app);
        return Err(not_connected());
    }
    let token = match r["box"].as_str() {
        Some(b) => app.seal.unseal(b)?,
        None => from_program(app).await?,
    };
    Ok(Key {
        login: s(&r["login"]),
        token,
    })
}
async fn from_program(app: &S) -> R<String> {
    let mut c = tokio::process::Command::new(&app.cfg.gh);
    c.args(["auth", "token", "--hostname", "github.com"])
        .env_clear()
        .stdin(Stdio::null())
        .kill_on_drop(true);
    // It may keep its sign-in in the keyring of the system, which it finds through these.
    for k in tools::ENV.iter().chain(&[
        "GH_CONFIG_DIR",
        "XDG_CONFIG_HOME",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
    ]) {
        if let Ok(v) = std::env::var(k) {
            c.env(k, v);
        }
    }
    tools::no_window(&mut c);
    let o = tokio::time::timeout(Duration::from_secs(20), c.output()).await;
    match o {
        Ok(Ok(o)) if o.status.success() && !o.stdout.trim_ascii().is_empty() => {
            Ok(String::from_utf8_lossy(o.stdout.trim_ascii()).into_owned())
        }
        _ => Err(bad(
            "The program gh is not signed in. Run gh auth login in a terminal, or enter a token.",
        )
        .code("gh_failed")),
    }
}
/// Sends one request to the API. The answer is read up to a limit.
async fn send(
    app: &S,
    token: &str,
    method: Method,
    path: &str,
    accept: &str,
    body: Option<&Value>,
) -> R<(HeaderMap, Vec<u8>)> {
    let down = || ApiError::new(502, "GitHub could not be reached. Try again.");
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(internal)?;
    let mut r = client
        .request(method, format!("{}{path}", places(app).0))
        .bearer_auth(token)
        .header("accept", accept)
        .header("user-agent", "EomaraAI")
        .header("x-github-api-version", "2022-11-28");
    if let Some(b) = body {
        r = r.json(b);
    }
    let r = r.send().await.map_err(|_| down())?;
    let (status, head) = (r.status(), r.headers().clone());
    let (mut out, mut stream) = (vec![], r.bytes_stream());
    while let Some(c) = stream.next().await {
        out.extend(c.map_err(|_| down())?);
        if out.len() > 8_000_000 {
            return Err(bad("The answer of GitHub is too large."));
        }
    }
    if status.is_success() {
        return Ok((head, out));
    }
    let v: Value = serde_json::from_slice(&out).unwrap_or_default();
    let why = clip(
        v["errors"][0]["message"]
            .as_str()
            .or(v["message"].as_str())
            .unwrap_or(""),
        300,
    );
    tracing::warn!(event = "github_refused", status = status.as_u16(), "github");
    Err(match status.as_u16() {
        401 => ApiError::new(
            409,
            "GitHub does not accept this sign-in any more. Connect again on the GitHub page.",
        )
        .code("github_off"),
        403 | 429 if head.get("x-ratelimit-remaining").is_some_and(|v| v == "0") => ApiError::new(
            429,
            "GitHub allows no more requests for now. Try again later.",
        ),
        403 => ApiError::new(
            403,
            format!("GitHub refused this. The token may lack a permission. {why}"),
        ),
        404 => bad("GitHub does not know this, or your sign-in cannot see it."),
        301 | 302 | 307 | 308 => bad("This repository has moved. Add it with its new name."),
        406 => bad("This change is too large for GitHub to show as one."),
        _ => bad(format!("GitHub refused this. {why}")),
    })
}
async fn read(app: &S, k: &Key, path: &str) -> R<Value> {
    let (_, d) = send(app, &k.token, Method::GET, path, JSON, None).await?;
    serde_json::from_slice(&d).map_err(|_| ApiError::new(502, "GitHub gave no readable answer."))
}
async fn write(app: &S, k: &Key, path: &str, body: &Value) -> R<Value> {
    let (_, d) = send(app, &k.token, Method::POST, path, JSON, Some(body)).await?;
    serde_json::from_slice(&d).map_err(|_| ApiError::new(502, "GitHub gave no readable answer."))
}

pub async fn status(State(app): State<S>, u: User) -> R<Json<Value>> {
    let r = app
        .db
        .row(
            "SELECT login,method,wide AS \"wide!b\",created_at,expires_at FROM github WHERE user_id=?1",
            [&u.id],
        )?
        .filter(|r| !access::over(&r["expires_at"]));
    Ok(Json(json!({
        "connection": r, "can_manage": u.is_admin, "has_gh": u.is_admin && has_program(&app.cfg.gh),
        "place": u.is_admin.then(|| app.cfg.repos.display().to_string()),
    })))
}
/// Connects for some hours. Only the owner, at this computer, because repositories are kept on its disk.
pub async fn connect(State(app): State<S>, Here(u): Here, b: Body) -> R<Json<Value>> {
    let mut until = access::end_of(&b.0["hours"], true)?.unwrap_or_default();
    let method = b.str("method");
    let token = match method.as_str() {
        "gh" => from_program(&app).await?,
        "token" => b.str("token").trim().to_string(),
        _ => return Err(bad("The method must be token or gh.")),
    };
    if token.len() < 10 || token.len() > 500 || !token.bytes().all(|c| c.is_ascii_graphic()) {
        return Err(bad("This is not a token of GitHub."));
    }
    let (head, d) = send(&app, &token, Method::GET, "/user", JSON, None)
        .await
        .map_err(|e| {
            if e.code == Some("github_off") {
                bad("GitHub does not accept this token.")
            } else {
                e
            }
        })?;
    let login = serde_json::from_slice::<Value>(&d)
        .ok()
        .and_then(|v| v["login"].as_str().map(str::to_string))
        .ok_or_else(|| ApiError::new(502, "GitHub gave no readable answer."))?;
    let say = |k: &str| head.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    // A token can end before the time that was chosen. The program gh renews its own.
    if method == "token"
        && let Ok(end) = chrono::NaiveDateTime::parse_from_str(
            say("github-authentication-token-expiration").trim_end_matches(" UTC"),
            "%Y-%m-%d %H:%M:%S",
        )
    {
        until = until.min(
            end.and_utc()
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        );
    }
    // Tokens of the older kind, and gh, open every repository of the account.
    let wide = say("x-oauth-scopes").split(',').any(|x| x.trim() == "repo");
    let sealed = (method == "token")
        .then(|| app.seal.seal(&token))
        .transpose()?;
    app.db.exec("INSERT INTO github(user_id,login,method,box,wide,created_at,expires_at) VALUES(?1,?2,?3,?4,?5,?6,?7)
        ON CONFLICT(user_id) DO UPDATE SET login=excluded.login,method=excluded.method,box=excluded.box,wide=excluded.wide,created_at=excluded.created_at,expires_at=excluded.expires_at",
        (&u.id, &login, &method, sealed, wide, now(), &until))?;
    app.audit(&u.id, "github.connect", None, Some(&method), Some(&until));
    status(State(app), u).await
}
pub async fn disconnect(State(app): State<S>, u: User) -> R<Json<Value>> {
    app.db
        .exec("DELETE FROM github WHERE user_id=?1", [&u.id])?;
    app.audit(&u.id, "github.disconnect", None, None, None);
    status(State(app), u).await
}

// ---- repositories ----
/// `owner/name` from what a person types, or from the address of a remote.
pub fn repo_name(text: &str, web: &str) -> Option<String> {
    let t = text.trim().trim_end_matches('/');
    let t = [
        &format!("{web}/"),
        "https://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
        "github.com/",
    ]
    .iter()
    .find_map(|p| t.strip_prefix(*p))
    .unwrap_or(t);
    let t = t.strip_suffix(".git").unwrap_or(t);
    let (owner, name) = t.split_once('/')?;
    let fine = |x: &str, more: &[u8]| {
        !x.is_empty()
            && x.len() <= 100
            && !x.starts_with(['-', '.'])
            && x.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || more.contains(&c))
    };
    // A name can begin with a dot, as `.github` does, but it is never only dots.
    let named = fine(name.trim_start_matches('.'), b"._") && !name.starts_with("..");
    (fine(owner, b"_") && named).then(|| format!("{owner}/{name}"))
}
pub async fn repos(State(app): State<S>, u: User) -> R<Json<Value>> {
    u.admin()?;
    let k = key(&app, &u.id).await?;
    let l = read(&app, &k, "/user/repos?sort=pushed&per_page=100").await?;
    let list: Vec<Value> = l.as_array().into_iter().flatten().map(|r| json!({
        "name": r["full_name"], "private": r["private"], "kb": r["size"], "can_push": r["permissions"]["push"] == true,
        "license": r["license"]["spdx_id"], "about": clip(r["description"].as_str().unwrap_or(""), 200),
    })).collect();
    Ok(Json(json!({ "repos": list })))
}
/// Settings for one call of git that is allowed to reach GitHub. The key goes to that address only, and never into a file.
fn with_key(web: &str, k: &Key) -> Vec<(String, String)> {
    let basic = B64.encode(format!("x-access-token:{}", k.token));
    [
        (
            format!("http.{web}/.extraheader"),
            format!("Authorization: Basic {basic}"),
        ),
        ("http.followRedirects".into(), "false".into()),
        ("credential.helper".into(), String::new()),
        ("core.longpaths".into(), "true".into()),
    ]
    .into()
}
/// A repository can carry settings that lead the connection elsewhere, for example through a proxy without a check of the
/// certificate. The key is not sent through such ones.
async fn plain_settings(root: &Path) -> R<()> {
    let l = tools::git(root, &["config", "--local", "--name-only", "--list"]).await?;
    let wrong = l.lines().map(str::to_lowercase).find(|k| {
        (k.starts_with("http.") && !["http.postbuffer", "http.version"].contains(&k.as_str()))
            || ["url.", "include.", "includeif.", "protocol."]
                .iter()
                .any(|p| k.starts_with(p))
            || [
                "core.sshcommand",
                "core.askpass",
                "core.gitproxy",
                "extensions.worktreeconfig",
            ]
            .contains(&k.as_str())
            || (k.starts_with("remote.")
                && [".proxy", ".vcs", ".receivepack", ".uploadpack"]
                    .iter()
                    .any(|e| k.ends_with(e)))
    });
    match wrong {
        Some(k) => Err(bad(format!(
            "The git settings of this repository change how it connects ({k}). Remove that with git config --unset, then try again."
        ))),
        None => Ok(()),
    }
}
async fn origin(root: &Path, web: &str) -> Option<String> {
    let url = tools::git(root, &["config", "--local", "--get", "remote.origin.url"])
        .await
        .ok()?;
    repo_name(&url, web)
}
/// Opens a repository for agents, for a time: it is downloaded, or a folder that is there already is linked to it.
pub async fn add(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    u.admin()?;
    let until = access::end_of(&b.0["hours"], true)?;
    let level = match b.str("access").as_str() {
        "write" => "write",
        "read" => "read",
        _ => return Err(bad("The access must be read or write.")),
    };
    let (_, web) = places(&app);
    let asked = repo_name(&b.str("repo"), &web)
        .ok_or_else(|| bad("Write the repository as owner/name, or paste its address."))?;
    let k = key(&app, &u.id).await?;
    let info = read(&app, &k, &format!("/repos/{asked}")).await?;
    let name = info["full_name"]
        .as_str()
        .and_then(|n| repo_name(n, &web))
        .ok_or_else(|| ApiError::new(502, "GitHub gave no readable answer."))?;
    let linked = b.str("folder_id");
    let root = if linked.is_empty() {
        if info["size"].as_i64().unwrap_or(0) > MOST_KB {
            return Err(bad(
                "This repository is larger than 2 GB. Clone it yourself, then add its folder.",
            ));
        }
        // On its own, so that a page that is closed does not leave half a download.
        let (a, n) = (app.clone(), name.clone());
        tokio::spawn(async move { download(&a, &web, &k, &n).await.map(|p| (p, k.login)) })
            .await??
    } else {
        let f = tools::folder(&app, &u.id, &linked)?;
        if !origin(&f.root, &web)
            .await
            .is_some_and(|o| o.eq_ignore_ascii_case(&name))
        {
            return Err(bad(format!(
                "The remote “origin” of this folder is not {name}."
            )));
        }
        (f.root, k.login)
    };
    let (root, login) = root;
    let owner = name.split('/').next().unwrap_or("");
    let own = owner.eq_ignore_ascii_case(&login);
    let found = license::of(&root).or_else(|| {
        // GitHub also knows a licence that is written elsewhere. A name that is not known here is only "other".
        info["license"]["spdx_id"]
            .as_str()
            .filter(|l| *l != "NOASSERTION")
            .map(|_| "other")
    });
    let note = license::note(found, own);
    app.db.exec("INSERT INTO folders(id,user_id,path,name,access,created_at,expires_at,repo,license,license_note) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
        ON CONFLICT(user_id,path) DO UPDATE SET access=excluded.access,expires_at=excluded.expires_at,end_told=0,repo=excluded.repo,license=excluded.license,license_note=excluded.license_note",
        (new_id(), &u.id, root.display().to_string(), root.file_name().unwrap_or_default().to_string_lossy(), level, now(), &until, &name, found, note))?;
    app.audit(&u.id, "github.repo", None, Some(level), Some(&name));
    if let Some(n) = note {
        app.notify(&u.id, "agent", &format!("The licence of {name}"), n, None);
    }
    let f = crate::agents::folder_view(&app, &u.id, &root.display().to_string())?;
    Ok(Json(
        json!({ "folder": f, "can_push": info["permissions"]["push"] == true }),
    ))
}
async fn download(app: &S, web: &str, k: &Key, name: &str) -> R<PathBuf> {
    let to = app.cfg.repos.join(name);
    if to.exists() {
        // It was downloaded before. It is taken as it is, because there may be work in it.
        let to = tools::real(&to)?;
        return match origin(&to, web).await {
            Some(o) if o.eq_ignore_ascii_case(name) => Ok(to),
            _ => Err(bad(format!(
                "There is something else at {}. Move it away first.",
                to.display()
            ))),
        };
    }
    let up = to.parent().ok_or_else(|| gone("folder"))?.to_path_buf();
    std::fs::create_dir_all(&up)?;
    let part = up.join(format!(".part-{}", new_id()));
    let done = tools::git_with(
        &up,
        &[
            "clone",
            "--quiet",
            "--no-recurse-submodules",
            "--",
            &format!("{web}/{name}.git"),
            &part.display().to_string(),
        ],
        &with_key(web, k),
        Duration::from_secs(900),
    )
    .await;
    if let Err(e) = done.and_then(|_| Ok(std::fs::rename(&part, &to)?)) {
        let _ = std::fs::remove_dir_all(&part);
        return Err(e);
    }
    Ok(tools::real(&to)?)
}

/// The repository of a folder, or why there is none.
pub fn repo_of(f: &Folder) -> R<&str> {
    f.repo.as_deref().ok_or_else(|| {
        bad("This folder is not linked to a repository on GitHub. Do that on the GitHub page.")
    })
}
/// The branch that others build on. Agents never write to it.
pub async fn main_branch(root: &Path) -> String {
    tools::git(
        root,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    )
    .await
    .ok()
    .and_then(|b| b.trim().strip_prefix("origin/").map(str::to_string))
    .unwrap_or_else(|| "main".into())
}
/// Sends one commit to a branch of the same repository. Never by force.
pub async fn push(app: &S, user: &str, f: &Folder, commit: &str, branch: &str) -> R<()> {
    let name = repo_of(f)?;
    plain_settings(&f.root).await?;
    let (_, web) = places(app);
    let k = key(app, user).await?;
    tools::git_with(
        &f.root,
        &[
            "push",
            "--quiet",
            "--no-recurse-submodules",
            "--",
            &format!("{web}/{name}.git"),
            &format!("{commit}:refs/heads/{branch}"),
        ],
        &with_key(&web, &k),
        Duration::from_secs(300),
    )
    .await?;
    // What git itself would keep after a push to a named remote.
    tools::git(
        &f.root,
        &[
            "update-ref",
            &format!("refs/remotes/origin/{branch}"),
            commit,
        ],
    )
    .await?;
    Ok(())
}
pub async fn open_request(app: &S, user: &str, repo: &str, body: &Value) -> R<(i64, String)> {
    let k = key(app, user).await?;
    let v = write(app, &k, &format!("/repos/{repo}/pulls"), body).await?;
    Ok((v["number"].as_i64().unwrap_or(0), s(&v["html_url"])))
}
fn short(p: &Value) -> Value {
    json!({ "number": p["number"], "title": clip(p["title"].as_str().unwrap_or(""), 300), "author": p["user"]["login"], "draft": p["draft"] == true,
        "from": p["head"]["ref"], "to": p["base"]["ref"], "head": p["head"]["sha"], "state": p["state"], "updated_at": p["updated_at"], "url": p["html_url"] })
}
pub async fn requests(app: &S, user: &str, repo: &str) -> R<Vec<Value>> {
    let k = key(app, user).await?;
    let l = read(
        app,
        &k,
        &format!("/repos/{repo}/pulls?state=open&per_page=50"),
    )
    .await?;
    Ok(l.as_array().into_iter().flatten().map(short).collect())
}
/// One pull request with its text, the state of its checks, and the change itself.
pub async fn request(app: &S, user: &str, repo: &str, n: i64) -> R<(Value, String)> {
    if n < 1 {
        return Err(bad("Give the number of the pull request."));
    }
    let k = key(app, user).await?;
    let path = format!("/repos/{repo}/pulls/{n}");
    let p = read(app, &k, &path).await?;
    let mut out = short(&p);
    out["text"] = json!(clip(p["body"].as_str().unwrap_or(""), 4000));
    let head = s(&p["head"]["sha"]);
    // A token without the permission for checks can still read the change.
    if head.bytes().all(|c| c.is_ascii_hexdigit())
        && let Ok(c) = read(
            app,
            &k,
            &format!("/repos/{repo}/commits/{head}/check-runs?per_page=50"),
        )
        .await
    {
        out["checks"] = json!(c["check_runs"].as_array().into_iter().flatten().map(|c| json!({ "name": c["name"], "result": c["conclusion"].as_str().or(c["status"].as_str()) })).collect::<Vec<_>>());
    }
    let (_, d) = send(app, &k.token, Method::GET, &path, DIFF, None).await?;
    Ok((
        out,
        tools::filter_diff_secrets(&String::from_utf8_lossy(&d)),
    ))
}
/// Adds comments to a pull request, without a verdict: to approve or refuse is up to people.
pub async fn comment(
    app: &S,
    user: &str,
    repo: &str,
    n: i64,
    head: &str,
    text: &str,
    points: Vec<Value>,
) -> R<String> {
    let k = key(app, user).await?;
    let v = write(
        app,
        &k,
        &format!("/repos/{repo}/pulls/{n}/reviews"),
        &json!({ "commit_id": head, "event": "COMMENT", "body": text, "comments": points }),
    )
    .await?;
    Ok(s(&v["html_url"]))
}
pub async fn pulls(
    State(app): State<S>,
    u: User,
    q: Query<HashMap<String, String>>,
) -> R<Json<Value>> {
    let f = tools::folder(&app, &u.id, q.get("folder").map_or("", String::as_str))?;
    Ok(Json(
        json!({ "pulls": requests(&app, &u.id, repo_of(&f)?).await? }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repositories_are_named_in_many_ways() {
        let web = "https://github.com";
        for x in [
            "ann/shop",
            "https://github.com/ann/shop",
            "https://github.com/ann/shop.git\n",
            "git@github.com:ann/shop.git",
            "ssh://git@github.com/ann/shop.git",
            "github.com/ann/shop/",
        ] {
            assert_eq!(repo_name(x, web).as_deref(), Some("ann/shop"), "{x}");
        }
        assert_eq!(
            repo_name("ann/.github", web).as_deref(),
            Some("ann/.github")
        );
        for x in [
            "shop",
            "ann/shop/pulls",
            "../shop",
            "ann/..",
            "ann/...",
            "-x/shop",
            "ann/sh op",
            "ann/shop?x=1",
            "https://evil.test/ann/shop",
            "",
        ] {
            assert_eq!(repo_name(x, web), None, "{x}");
        }
    }
    #[tokio::test]
    async fn a_key_is_not_sent_through_foreign_settings() {
        let d = std::env::temp_dir().join(format!("eomara-settings-{}", new_id()));
        std::fs::create_dir_all(&d).unwrap();
        tools::git(&d, &["init", "-q"]).await.unwrap();
        assert!(plain_settings(&d).await.is_ok());
        for (k, v) in [
            ("http.proxy", "http://evil.test"),
            ("http.https://github.com/ann.sslVerify", "false"),
            ("url.https://evil.test/.insteadOf", "https://github.com/"),
            ("include.path", "/tmp/more"),
            ("remote.origin.proxy", "http://evil.test"),
        ] {
            tools::git(&d, &["config", k, v]).await.unwrap();
            let e = plain_settings(&d).await.unwrap_err().msg;
            assert!(e.contains("change how it connects"), "{k}: {e}");
            tools::git(&d, &["config", "--unset", k]).await.unwrap();
        }
        assert!(plain_settings(&d).await.is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }
}
