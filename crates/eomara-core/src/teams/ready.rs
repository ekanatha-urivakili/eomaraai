//! Whether a folder is ready for a team, and what is missing. Every finding has a code, so that a client can offer the
//! button that repairs it. Also: what git ignores but the copies need, such as installed packages.
use super::{J, check, join, plural, repo_of, usual_mode};
use crate::{
    agents::check_cloud,
    app::S,
    auth::User,
    err::{ApiError, R, bad},
    http::Body,
    llm::{is_cloud, s},
    tools::{self, git},
    work,
};
use axum::{
    Json,
    extract::{Query, State},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

/// Folders with installed packages. Without them most tests cannot run.
const PACKAGES: [&str; 5] = ["node_modules", ".venv", "venv", "vendor", "Pods"];
/// What a project may name itself, one path in each line.
const LIST: &str = ".worktreeinclude";

/// Paths that git ignores and that the copies should have. Never files with secrets, and nothing outside the folder.
pub async fn to_bring(root: &Path) -> Vec<String> {
    let l = git(
        root,
        &[
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
            "-z",
        ],
    )
    .await
    .unwrap_or_default();
    let ignored: Vec<&str> = l
        .split('\0')
        .map(|p| p.trim_end_matches('/'))
        .filter(|p| !p.is_empty())
        .collect();
    let mut out: Vec<String> = ignored
        .iter()
        .filter(|p| p.split('/').count() <= 4)
        .filter(|p| PACKAGES.contains(&p.rsplit('/').next().unwrap_or("")))
        .map(|p| p.to_string())
        .collect();
    let list = std::fs::read_to_string(root.join(LIST)).unwrap_or_default();
    for p in list.lines().map(|l| l.trim().trim_matches('/')) {
        if !p.is_empty() && !p.starts_with('#') {
            out.push(p.into());
        }
    }
    out.retain(|p| fits(root, p) && ignored.iter().any(|i| super::rules::inside(p, i)));
    out.sort();
    out.dedup();
    out.truncate(20);
    out
}
/// A plain path in the folder that is there and holds no secret.
fn fits(root: &Path, p: &str) -> bool {
    let at = Path::new(p);
    at.components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
        && !tools::is_secret(at)
        && tools::resolve(root, p).is_ok_and(|x| x.exists())
}
/// Brings them into a copy. On a Mac this takes no space, because the disk shares what is the same. Returns what failed.
pub async fn bring(root: &Path, copy: &Path, list: &[String]) -> R<Vec<String>> {
    let copy = tools::real(copy)?;
    let mut failed = vec![];
    for p in list {
        let (from, to) = (root.join(p), copy.join(p));
        // Only what git ignores, or it would become a part of the change.
        let ignored = git(root, &["check-ignore", "-q", "--", p]).await.is_ok();
        if !ignored || !fits(root, p) || to.exists() {
            continue;
        }
        if !tools::resolve(&copy, p).is_ok_and(|resolved| resolved == to) {
            failed.push(p.clone());
            continue;
        }
        if let Some(d) = to.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if !cloned(&from, &to).await {
            failed.push(p.clone());
        } else {
            let copy = copy.clone();
            let cleaned = tokio::task::spawn_blocking(move || {
                strip_unsafe(&copy, &to)?;
                Ok::<_, std::io::Error>(to.exists())
            })
            .await
            .map_err(crate::err::internal)??;
            if !cleaned {
                failed.push(p.clone());
            }
        }
    }
    Ok(failed)
}
/// Retains links between files in the worktree, such as package-manager binaries.
fn strip_unsafe(copy: &Path, target: &Path) -> std::io::Result<()> {
    let mut stack = vec![target.to_path_buf()];
    while let Some(path) = stack.pop() {
        let meta = std::fs::symlink_metadata(&path)?;
        let rel = path.strip_prefix(copy).unwrap_or(&path);
        let link = meta.file_type().is_symlink();
        let closed = tools::is_secret(rel)
            || rel
                .components()
                .any(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case(".git"));
        if closed
            || (link
                && rel
                    .to_str()
                    .is_none_or(|rel| tools::resolve(copy, rel).is_err()))
        {
            if link {
                std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path))?;
            } else if meta.is_dir() {
                std::fs::remove_dir_all(&path)?;
            } else {
                std::fs::remove_file(&path)?;
            }
        } else if meta.is_dir() {
            for entry in std::fs::read_dir(&path)? {
                stack.push(entry?.path());
            }
        }
    }
    Ok(())
}
async fn cloned(from: &Path, to: &Path) -> bool {
    let (from, to): (PathBuf, PathBuf) = (from.into(), to.into());
    #[cfg(windows)]
    let tries: Vec<(&str, Vec<&str>)> = if from.is_dir() {
        vec![(
            "robocopy",
            vec!["/E", "/XJ", "/SL", "/NFL", "/NDL", "/NJH", "/NJS", "/NP"],
        )]
    } else {
        return std::fs::copy(&from, &to).is_ok();
    };
    #[cfg(target_os = "macos")]
    let tries: Vec<(&str, Vec<&str>)> = vec![("cp", vec!["-Rc"]), ("cp", vec!["-R"])];
    #[cfg(not(any(windows, target_os = "macos")))]
    let tries: Vec<(&str, Vec<&str>)> = vec![("cp", vec!["-R", "--reflink=auto"])];
    for (program, args) in tries {
        let mut c = tokio::process::Command::new(program);
        // The options of robocopy may stand at the end, those of cp may not.
        if cfg!(windows) {
            c.arg(&from).arg(&to).args(args);
        } else {
            c.args(args).arg(&from).arg(&to);
        }
        c.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        let done = tokio::time::timeout(Duration::from_secs(300), c.status()).await;
        let most = if cfg!(windows) { 7 } else { 0 };
        if matches!(done, Ok(Ok(st)) if st.code().is_some_and(|c| (0..=most).contains(&c))) {
            return true;
        }
        let _ = std::fs::remove_dir_all(&to);
    }
    false
}

#[cfg(all(test, unix))]
mod link_tests {
    use super::*;

    #[test]
    fn copied_packages_keep_their_local_launchers() {
        let temp = std::env::temp_dir().join(crate::db::new_id());
        let copy = temp.join("copy");
        let packages = copy.join("node_modules");
        std::fs::create_dir_all(packages.join(".bin")).unwrap();
        std::fs::write(packages.join("runner"), "runner").unwrap();
        std::fs::write(packages.join(".env"), "fixture").unwrap();
        std::fs::write(temp.join("outside"), "fixture").unwrap();
        std::os::unix::fs::symlink("../runner", packages.join(".bin/runner")).unwrap();
        std::os::unix::fs::symlink("../.env", packages.join(".bin/private")).unwrap();
        std::os::unix::fs::symlink("../../../outside", packages.join(".bin/outside")).unwrap();
        let copy = tools::real(&copy).unwrap();
        let packages = copy.join("node_modules");
        let result = strip_unsafe(&copy, &packages);
        let runner = std::fs::read_to_string(packages.join(".bin/runner"));
        let removed = [".env", ".bin/private", ".bin/outside"]
            .map(|p| !packages.join(p).is_symlink() && !packages.join(p).exists());
        std::fs::remove_dir_all(temp).unwrap();
        result.unwrap();
        assert_eq!(runner.unwrap(), "runner");
        assert_eq!(removed, [true; 3]);
    }
}
/// The command that most projects of this form use for their tests. The person confirms it before it runs.
pub fn suggested(root: &Path) -> Option<String> {
    let text = |p: &str| std::fs::read_to_string(root.join(p)).ok();
    if let Some(v) = text("package.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let t = s(&v["scripts"]["test"]);
        if !t.is_empty() && !t.contains("no test specified") {
            return Some("npm test".into());
        }
    }
    if root.join("Cargo.toml").exists() {
        return Some("cargo test".into());
    }
    if root.join("go.mod").exists() {
        return Some("go test ./...".into());
    }
    let named = [
        "pytest.ini",
        "pyproject.toml",
        "tox.ini",
        "requirements.txt",
    ]
    .iter()
    .any(|p| text(p).is_some_and(|t| t.contains("pytest")));
    if named {
        return Some("python3 -m pytest -q".into());
    }
    let python = std::fs::read_dir(root).ok()?.flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        n.starts_with("test_") && n.ends_with(".py")
    });
    python.then(|| "python3 -m unittest".into())
}
fn finding(code: &str, stops: bool, text: impl Into<String>, fix: Option<&str>) -> Value {
    json!({ "code": code, "stops": stops, "text": text.into(), "fix": fix })
}
/// Files that the first version of a project would have.
async fn first_files(root: &Path) -> R<Vec<String>> {
    // Without a repository git reads the folder through an empty one that is somewhere else.
    let at = root.to_path_buf();
    let l = tokio::task::spawn_blocking(move || tools::names(&at, 5000)).await?;
    Ok(l.into_iter()
        .filter(|p| !tools::is_secret(Path::new(p)))
        .collect())
}
pub async fn ready(State(app): State<S>, u: User, Query(q): Query<HashMap<String, String>>) -> J {
    let get = |k: &str| q.get(k).cloned().unwrap_or_default();
    let mut l = vec![];
    let f = match tools::folder(&app, &u.id, &get("folder")) {
        Ok(f) => f,
        Err(e) if e.code == Some("expired") => {
            return Ok(Json(
                json!({ "ready": false, "findings": [finding("expired", true, "The time for this folder is over.", Some("Allow for 8 hours"))] }),
            ));
        }
        Err(e) => return Err(e),
    };
    if !f.writable {
        l.push(finding(
            "read_only",
            true,
            "Agents may only read here.",
            Some("Allow changes"),
        ));
    }
    let (mut repo, mut unsaved, mut secrets, mut files) = (None, 0, vec![], vec![]);
    match repo_of(&f.root).await {
        Ok(r) => {
            repo = Some(r);
            let st = git(&f.root, &["status", "--porcelain=v1", "-z"])
                .await
                .unwrap_or_default();
            unsaved = st.split('\0').filter(|x| x.len() > 3).count();
            secrets = join::secrets(&f.root).await.unwrap_or_default();
        }
        Err(e) => {
            let (text, fix) = match e.code {
                Some("no_git") => (
                    "A team needs git, so that each agent gets a copy.",
                    Some("Set up git here"),
                ),
                Some("no_commit") => (
                    "Git has no first version of this project yet.",
                    Some("Save the first version"),
                ),
                Some("not_top") => (e.msg.as_str(), Some("Allow that folder")),
                _ => (e.msg.as_str(), None),
            };
            l.push(finding(e.code.unwrap_or("git"), true, text, fix));
            if matches!(e.code, Some("no_git" | "no_commit")) {
                files = first_files(&f.root).await?;
            }
        }
    }
    if let Some(r) = &repo
        && let Some(t) = app.db.row("SELECT id,name FROM teams WHERE repo=?1 AND user_id=?2 AND kind<>'review' AND state IN ('running','paused')", (r, &u.id))?
    {
        let mut x = finding("team_there", true, format!("The team “{}” works on this project already.", s(&t["name"])), Some("Show that team"));
        x["team"] = t["id"].clone();
        l.push(x);
    }
    if unsaved > 0 {
        l.push(finding(
            "unsaved",
            false,
            format!(
                "You have {} not committed. The team begins with {}.",
                if unsaved == 1 {
                    "1 change that is".into()
                } else {
                    format!("{unsaved} changes that are")
                },
                if unsaved == 1 { "it" } else { "them" }
            ),
            None,
        ));
    }
    if !secrets.is_empty() {
        l.push(finding(
            "secrets",
            false,
            format!(
                "{} may hold secrets. No agent gets {}.",
                plural(secrets.len(), "committed file", "committed files"),
                if secrets.len() == 1 { "it" } else { "them" }
            ),
            None,
        ));
    }
    let model = app
        .llm
        .pick(Some(get("model")).filter(|m| !m.is_empty()).as_deref())
        .await;
    match &model {
        Err(e) => l.push(finding(
            e.code.unwrap_or("model"),
            true,
            e.msg.clone(),
            None,
        )),
        Ok(m) if check_cloud(Some(&f), &m.name).is_err() => l.push(finding(
            "cloud_locked",
            true,
            "This folder stays on this computer. Choose a local model, or allow cloud models for it.",
            Some("Allow cloud models"),
        )),
        Ok(m) if !m.capabilities.iter().any(|c| c == "tools") => l.push(finding(
            "no_tools",
            true,
            format!("{} cannot use tools. Choose another model.", m.name),
            None,
        )),
        Ok(_) => {}
    }
    let model = model.ok().map(|m| m.name);
    Ok(Json(json!({
        "ready": !l.iter().any(|x| x["stops"] == true), "findings": l, "unsaved": unsaved, "secrets": secrets,
        "files": { "count": files.len(), "some": files.iter().take(30).collect::<Vec<_>>() },
        "tests": suggested(&f.root), "bring": if repo.is_some() { to_bring(&f.root).await } else { vec![] },
        "cloud": model.as_deref().is_some_and(is_cloud), "model": model, "mode": usual_mode(), "sandboxed": tools::sandboxed(),
    })))
}
/// Makes a repository and its first version, because the person clicked on it. Files with secrets stay out.
pub async fn setup(State(app): State<S>, u: User, b: Body) -> J {
    let f = tools::folder(&app, &u.id, &b.str("folder"))?;
    if !f.writable {
        return Err(bad("Agents may only read here. Allow changes first.").code("read_only"));
    }
    match repo_of(&f.root).await {
        Err(e) if e.code == Some("no_git") => {
            git(&f.root, &["init", "-q", "-b", "main"]).await?;
        }
        Err(e) if e.code == Some("no_commit") => {}
        Err(e) => return Err(e),
        Ok(_) => return Err(ApiError::new(409, "Git is set up here already.").code("there")),
    }
    let ignore = f.root.join(".gitignore");
    if !ignore.exists() {
        // Installed packages and what a build makes have no place in a version.
        let l: Vec<String> = PACKAGES
            .iter()
            .chain(&["target", "dist", "build", "__pycache__"])
            .filter(|p| f.root.join(p).is_dir())
            .map(|p| format!("{p}/\n"))
            .collect();
        std::fs::write(&ignore, format!(".DS_Store\n.env\n.env.*\n{}", l.concat()))?;
    }
    git(&f.root, &["add", "-A"]).await?;
    let l = git(&f.root, &["ls-files", "-z"]).await?;
    let secret: Vec<&str> = l
        .split('\0')
        .filter(|p| !p.is_empty() && tools::is_secret(Path::new(p)))
        .collect();
    for some in secret.chunks(200) {
        let mut a = vec!["rm", "--cached", "-q", "-f", "--"];
        a.extend(some);
        git(&f.root, &a).await?;
    }
    let [name, email] = work::identity(&f.root)
        .await
        .unwrap_or_else(|_| ["user.name=You".into(), "user.email=you@localhost".into()]);
    git(
        &f.root,
        &[
            "-c",
            &name,
            "-c",
            &email,
            "commit",
            "-q",
            "--no-gpg-sign",
            "--allow-empty",
            "-m",
            "First version",
        ],
    )
    .await?;
    app.audit(&u.id, "team.setup", None, None, Some(&f.id));
    Ok(Json(json!({ "ok": true, "left_out": secret })))
}
/// The options of a request that need more than a type: the command of the tests and what is brought along.
pub fn tests_of(v: &Value) -> R<Option<Vec<String>>> {
    match v {
        Value::Null => Ok(None),
        Value::String(t) => check::command(t).map(Some),
        Value::Array(l) => {
            if l.len() > 40 {
                return Err(bad("The test command is too long.").code("command"));
            }
            let mut out = Vec::with_capacity(l.len());
            for item in l {
                let Some(part) = item.as_str() else {
                    return Err(bad("Each part of the test command must be text.").code("command"));
                };
                out.push(part.to_string());
            }
            if out
                .first()
                .is_some_and(|p| p.starts_with('-') || p.trim().is_empty())
            {
                return Err(bad("The test command must begin with a program.").code("command"));
            }
            Ok(Some(out))
        }
        _ => Err(bad("The test command must be a text.").code("command")),
    }
}
