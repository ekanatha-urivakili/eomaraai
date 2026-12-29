//! What a person does with the changes in a folder: look at them, stage and commit them, and bring the work of an agent
//! from its own git worktree into the folder. Only the person can start these. The commits of agents are in `repo.rs`.
use crate::{
    app::S,
    auth::User,
    err::{ApiError, R, bad, gone},
    guard::clip,
    http::Body,
    llm::s,
    tools::{self, Folder, git},
};
use axum::{
    Json,
    extract::{Path as Part, Query, State},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

type Q = Query<HashMap<String, String>>;
/// Files that may hold secrets stay out of every list, commit and patch.
const NOT: [&str; 4] = [
    ":(exclude,glob)**/.env*",
    ":(exclude,glob)**/*.pem",
    ":(exclude,glob)**/*.key",
    ":(exclude,glob)**/.npmrc",
];

/// Worktrees are beside the data folder, because the sandbox closes the data folder itself.
pub fn copies(data: &Path) -> PathBuf {
    let mut d = data.to_path_buf().into_os_string();
    d.push("-worktrees");
    PathBuf::from(d)
}
fn place(app: &S, run: &str) -> PathBuf {
    copies(&app.cfg.data).join(run)
}
/// Takes a copy away: its folder, its branch, and what the repository knows of it. The repository may be gone.
pub(crate) async fn remove(app: &S, repo: &Path, tree: &Path, branch: &str) -> R<()> {
    // Only what this app has made. A path in the database is no reason to delete anything else.
    let home = copies(&app.cfg.data);
    let home = tools::real(&home).unwrap_or(home);
    if tree.parent() != Some(home.as_path()) || tree.file_name().is_none() {
        return Err(bad("This is no copy that the app has made."));
    }
    if tree.exists() {
        let to = tree.display().to_string();
        let done = match repo.exists() {
            true => git(repo, &["worktree", "remove", "--force", &to]).await,
            false => Err(bad("The repository is gone.")),
        };
        if let Err(e) = done
            && let Err(io) = std::fs::remove_dir_all(tree)
        {
            tracing::warn!(event = "copy_stays", error = %e, io = %io, "a copy could not be removed");
            return Err(bad(
                "The copy could not be removed. A program may still have one of its files open.",
            ));
        }
    }
    if repo.exists() {
        let _ = git(repo, &["worktree", "prune"]).await;
        if !branch.is_empty() {
            let _ = git(repo, &["branch", "-D", branch]).await;
        }
    }
    Ok(())
}
/// The copies of a person go with the account. With `folder`, those of one folder go, but one with work that was not taken
/// stays, because this work is in no other place. Returns how many stay.
pub(crate) async fn remove_all(app: &S, user: &str, folder: Option<&str>) -> R<usize> {
    let l = app.db.rows(
        "SELECT worktree,MAX(folder) AS folder,MAX(branch) AS branch,MAX(base) AS base,MAX(brought_at) AS brought_at,SUM(state NOT IN ('done','halted')) AS open FROM runs WHERE user_id=?1 AND worktree IS NOT NULL AND card_id IS NULL AND node_id IS NULL AND (?2 IS NULL OR folder=?2) GROUP BY worktree",
        (user, folder),
    )?;
    let mut kept = 0;
    for r in l {
        let (tree, repo) = (s(&r["worktree"]), PathBuf::from(s(&r["folder"])));
        let at = Path::new(&tree);
        let keep = folder.is_some()
            && at.exists()
            && (r["open"].as_i64() != Some(0)
                || r["brought_at"].is_null() && changed(at, &s(&r["base"])).await != Some(0));
        if keep || remove(app, &repo, at, &s(&r["branch"])).await.is_err() {
            kept += 1;
            continue;
        }
        app.db.exec(
            "UPDATE runs SET worktree=NULL, branch=NULL WHERE worktree=?1 AND user_id=?2",
            (&tree, user),
        )?;
    }
    Ok(kept)
}
/// How many files differ from the commit that a copy started from. Nothing when git does not say.
async fn changed(tree: &Path, base: &str) -> Option<usize> {
    let base = if base.is_empty() { "HEAD" } else { base };
    let known = git(tree, &["diff", "--name-only", "-z", base]).await.ok()?;
    let new = git(tree, &["ls-files", "--others", "--exclude-standard", "-z"])
        .await
        .ok()?;
    let mut l: Vec<&str> = known.split('\0').chain(new.split('\0')).collect();
    l.retain(|p| !p.is_empty());
    l.sort_unstable();
    l.dedup();
    Some(l.len())
}

/// A copy, or the patch of one, that nothing in the database names any more.
pub struct Left {
    pub path: PathBuf,
    pub bytes: u64,
    pub age: std::time::Duration,
}
/// The copies that were left over, such as after the app was ended while it made one. Reads only.
pub fn left_over(data: &Path) -> Vec<Left> {
    let Ok(dir) = std::fs::read_dir(copies(data)) else {
        return vec![];
    };
    // Without the list of what is in use, nothing can be called left over.
    let Ok(used) = crate::db::copies_in_use(&data.join("eomara.db")) else {
        return vec![];
    };
    let mut out = vec![];
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(m) = e.metadata() else { continue };
        let age = m
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .unwrap_or_default();
        let known = used
            .iter()
            .any(|u| Path::new(u).file_name().is_some_and(|n| n == e.file_name()));
        if known
            || age.as_secs() < 3600
            || !(m.is_dir() || name.ends_with(".patch") || name.ends_with(".index"))
        {
            continue;
        }
        out.push(Left {
            bytes: size(&e.path()),
            path: e.path(),
            age,
        });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}
fn size(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else {
        return 0;
    };
    if !m.is_dir() {
        return m.len();
    }
    let l = std::fs::read_dir(p).into_iter().flatten().flatten();
    l.map(|e| size(&e.path())).sum()
}
/// A second checkout of the folder on a branch of its own. Returns the path, the branch and the commit it starts from.
pub async fn separate(app: &S, user: &str, f: &Folder, run: &str) -> R<(PathBuf, String, String)> {
    let top = git(&f.root, &["rev-parse", "--show-toplevel"])
        .await
        .map_err(|_| {
            bad("A task of its own copy needs a git repository. Run git init and commit once.")
        })?;
    if tools::real(Path::new(top.trim()))? != f.root {
        return Err(bad(
            "Allow the top folder of the repository to work in a copy of its own.",
        ));
    }
    let base = git(&f.root, &["rev-parse", "HEAD"])
        .await
        .map_err(|_| bad("The repository has no commit yet. Commit once first."))?
        .trim()
        .to_string();
    let at = place(app, run);
    if let Some(d) = at.parent() {
        std::fs::create_dir_all(d)?;
        crate::keys::only_owner(d)?;
    }
    let branch = format!(
        "{}/{}",
        crate::prefs::branch_prefix(app, user),
        &run[run.len().saturating_sub(8)..]
    );
    let to = at.display().to_string();
    git(
        &f.root,
        &["worktree", "add", "--quiet", "-b", &branch, &to, &base],
    )
    .await?;
    Ok((tools::real(&at)?, branch, base))
}
/// The folder of a request, or the worktree of a run in it. The permission is read again each time.
fn at(app: &S, user: &str, folder: &str, run: &str) -> R<(Folder, Value)> {
    if run.is_empty() {
        return Ok((tools::folder(app, user, folder)?, Value::Null));
    }
    crate::agents::not_of_a_team(app, user, run)?;
    let r = app
        .db
        .row(
            "SELECT folder,worktree,branch,base,brought_at FROM runs WHERE id=?1 AND user_id=?2",
            (run, user),
        )?
        .ok_or_else(|| gone("run"))?;
    let mut f = tools::folder(app, user, &s(&r["folder"]))?;
    f.tree = r["worktree"].as_str().map(PathBuf::from);
    Ok((tools::again(app, user, &f)?, r))
}
fn can_write(f: &Folder) -> R<()> {
    if f.writable {
        return Ok(());
    }
    Err(bad("This folder is read only. Allow changes on the Folders page.").code("read_only"))
}

struct Changed {
    path: String,
    state: &'static str,
    staged: bool,
}
fn parse(status: &str) -> Vec<Changed> {
    let mut out = vec![];
    let mut parts = status.split('\0').filter(|p| p.len() > 3);
    while let Some(p) = parts.next() {
        let (code, path) = p.split_at(3);
        let (x, y) = (code.as_bytes()[0], code.as_bytes()[1]);
        if x == b'R' || x == b'C' {
            parts.next(); // the old name follows
        }
        if tools::is_secret(Path::new(path)) {
            continue;
        }
        let state = match (x, y) {
            (b'?', _) => "new",
            (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => "conflict",
            (b'A', _) => "new",
            (b'D', _) | (_, b'D') => "deleted",
            (b'R', _) => "renamed",
            _ => "changed",
        };
        out.push(Changed {
            path: path.into(),
            state,
            staged: x != b' ' && x != b'?' && y == b' ',
        });
    }
    out
}
async fn status(root: &Path) -> R<Vec<Changed>> {
    Ok(parse(
        &git(
            root,
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        )
        .await?,
    ))
}
pub async fn changes(State(app): State<S>, u: User, q: Q) -> R<Json<Value>> {
    let get = |k: &str| q.get(k).map_or("", String::as_str);
    let (f, r) = at(&app, &u.id, get("folder"), get("run"))?;
    let branch = git(&f.root, &["branch", "--show-current"]).await?;
    let list = status(&f.root).await?;
    let from = r["base"].as_str().unwrap_or("HEAD");
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", from, "--", "."];
    args.extend(NOT);
    // A repository without a commit has nothing to compare with.
    let mut diff = tools::filter_diff_secrets(&git(&f.root, &args).await.unwrap_or_default());
    for c in list
        .iter()
        .filter(|c| c.state == "new" && !c.staged)
        .take(50)
    {
        if let Ok(p) = tools::resolve(&f.root, &c.path)
            && let Some(t) = tools::text_file(&p)
        {
            diff.push_str(&format!("diff --git a/{0} b/{0}\nnew file\n", c.path));
            diff.push_str(&tools::diff(None, &t, &c.path));
        }
        if diff.len() > 400_000 {
            break;
        }
    }
    let cut = diff.len() > 400_000;
    Ok(Json(json!({
        "branch": branch.trim(), "diff": clip(&diff, 400_000), "truncated": cut, "writable": f.writable,
        "files": list.iter().take(1000).map(|c| json!({ "path": c.path, "state": c.state, "staged": c.staged })).collect::<Vec<_>>(),
    })))
}
pub async fn stage(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let (f, _) = at(&app, &u.id, &b.str("folder"), &b.str("run"))?;
    can_write(&f)?;
    let paths = b.list("paths");
    if paths.is_empty() || paths.len() > 1000 {
        return Err(bad("Choose 1 to 1000 files."));
    }
    for p in &paths {
        tools::resolve(&f.root, p)?;
    }
    // Names are taken as they are, so a file cannot be called like a pattern.
    let mut args = vec!["--literal-pathspecs"];
    if b.0["staged"] == false {
        args.extend(["restore", "--staged", "--"]);
    } else {
        args.extend(["add", "--all", "--"]);
    }
    args.extend(paths.iter().map(String::as_str));
    git(&f.root, &args).await?;
    Ok(Json(json!({ "ok": true })))
}
/// The name and address for commits come from the person's own git settings, which the other git calls do not read.
pub async fn identity(root: &Path) -> R<[String; 2]> {
    let mut out = vec![];
    for k in ["user.name", "user.email"] {
        let o = tokio::process::Command::new("git")
            .args(["config", "--get", k])
            .current_dir(root)
            .stdin(std::process::Stdio::null())
            .output()
            .await?;
        out.push(String::from_utf8_lossy(&o.stdout).trim().to_string());
    }
    match <[String; 2]>::try_from(out) {
        Ok([n, e]) if !n.is_empty() && !e.is_empty() => {
            Ok([format!("user.name={n}"), format!("user.email={e}")])
        }
        _ => Err(bad(
            "Git does not know your name yet. Run: git config --global user.name \"Your name\", and the same for user.email.",
        )),
    }
}
pub async fn commit(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let (f, _) = at(&app, &u.id, &b.str("folder"), &b.str("run"))?;
    can_write(&f)?;
    let message = b.str("message").trim().to_string();
    if message.is_empty() || message.len() > 5000 {
        return Err(bad("Write a commit message."));
    }
    let staged = git(&f.root, &["diff", "--cached", "--name-only", "-z"]).await?;
    let names: Vec<&str> = staged.split('\0').filter(|x| !x.is_empty()).collect();
    if names.is_empty() {
        return Err(bad("Nothing is staged. Choose files first."));
    }
    if let Some(p) = names.iter().find(|p| tools::is_secret(Path::new(p))) {
        return Err(bad(format!(
            "{p} may hold secrets. Take it out of the commit first."
        )));
    }
    let [name, email] = identity(&f.root).await?;
    git(
        &f.root,
        &[
            "-c",
            &name,
            "-c",
            &email,
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "-m",
            &message,
        ],
    )
    .await?;
    let id = git(&f.root, &["rev-parse", "--short", "HEAD"]).await?;
    app.audit(&u.id, "git.commit", None, None, Some(id.trim()));
    Ok(Json(json!({ "commit": id.trim(), "files": names.len() })))
}
/// Puts all changes of a worktree into the folder, without a commit, so that the person looks at them there.
pub async fn bring(State(app): State<S>, u: User, Part(id): Part<String>) -> R<Json<Value>> {
    let (tree, r) = at(&app, &u.id, "", &id)?;
    if r["worktree"].is_null() {
        return Err(bad("This task worked in the folder itself."));
    }
    if app.runs.running(&id) {
        return Err(ApiError::new(
            409,
            "The agent is still working. Wait, or stop it first.",
        ));
    }
    let main = tools::folder(&app, &u.id, &s(&r["folder"]))?;
    can_write(&main)?;
    let mut add = vec!["add", "--all", "--", "."];
    add.extend(NOT);
    git(&tree.root, &add).await?;
    let base = s(&r["base"]);
    let mut args = vec![
        "diff",
        "--cached",
        "--binary",
        "--no-ext-diff",
        "--no-textconv",
        &base,
        "--",
        ".",
    ];
    args.extend(NOT);
    let patch = git(&tree.root, &args).await?;
    if patch.is_empty() {
        return Err(bad("The agent changed nothing."));
    }
    let file = place(&app, &format!("{id}.patch"));
    std::fs::write(&file, &patch)?;
    let name = file.display().to_string();
    // First a try, so that a patch that does not fit leaves nothing half done.
    let done = match git(&main.root, &["apply", "--check", &name]).await {
        Ok(_) => git(&main.root, &["apply", &name]).await,
        Err(_) => Err(ApiError::new(
            409,
            "The folder was changed in the same places. Commit or undo your own changes there, then try again.",
        )),
    };
    let _ = std::fs::remove_file(&file);
    done?;
    app.db.exec(
        "UPDATE runs SET brought_at=?2 WHERE id=?1",
        (&id, crate::db::now()),
    )?;
    app.audit(&u.id, "worktree.bring", None, None, Some(&id));
    Ok(Json(crate::agents::view(&app, &u.id, &id)?))
}
pub async fn discard(State(app): State<S>, u: User, Part(id): Part<String>) -> R<Json<Value>> {
    let r = crate::agents::view(&app, &u.id, &id)?;
    crate::agents::not_of_a_team(&app, &u.id, &id)?;
    let Some(tree) = r["worktree"].as_str() else {
        return Err(bad("This task has no copy of its own."));
    };
    if app.runs.running(&id) {
        return Err(ApiError::new(
            409,
            "The agent is still working. Wait, or stop it first.",
        ));
    }
    let used = app.db.int(
        "SELECT COUNT(*) FROM runs WHERE worktree=?1 AND state NOT IN ('done','halted')",
        [tree],
    )?;
    if used > 0 {
        return Err(ApiError::new(409, "Another task still works in this copy."));
    }
    // This works without the permission for the folder too. Otherwise a copy could not be deleted after that was taken away.
    let repo = PathBuf::from(s(&r["folder"]));
    remove(&app, &repo, Path::new(tree), &s(&r["branch"])).await?;
    app.db.exec(
        "UPDATE runs SET worktree=NULL, branch=NULL WHERE worktree=?1",
        [tree],
    )?;
    app.audit(&u.id, "worktree.discard", None, None, Some(&id));
    Ok(Json(crate::agents::view(&app, &u.id, &id)?))
}

/// Names of files that fit what was typed after an @.
pub async fn files(State(app): State<S>, u: User, q: Q) -> R<Json<Value>> {
    let f = tools::folder(&app, &u.id, q.get("folder").map_or("", String::as_str))?;
    let want = q.get("q").map_or(String::new(), |x| x.to_lowercase());
    let mut l = tokio::task::spawn_blocking(move || tools::names(&f.root, 20_000)).await?;
    l.retain(|p| p.to_lowercase().contains(&want));
    let file = |p: &str| p.rsplit('/').next().unwrap_or(p).to_lowercase();
    l.sort_by_key(|p| (!file(p).starts_with(&want), p.len(), p.clone()));
    l.truncate(30);
    Ok(Json(json!({ "files": l })))
}
/// The files that a goal names with an @, such as `@src/main.rs`.
pub fn mentioned(goal: &str, f: &Folder) -> String {
    let (mut out, mut seen) = (String::new(), vec![]);
    for w in goal.split_whitespace().filter_map(|w| w.strip_prefix('@')) {
        let w = w.trim_end_matches([',', '.', ';', ':', ')', '?', '!']);
        if seen.len() == 10 || seen.contains(&w) {
            continue;
        }
        if let Ok(p) = tools::resolve(&f.root, w)
            && let Some(t) = tools::text_file(&p)
        {
            seen.push(w);
            out.push_str(&crate::guard::wrap_untrusted(w, &clip(&t, 16_000)));
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_status_of_git_is_read() {
        let l = parse(
            " M a.rs\0M  b.rs\0MM c.rs\0?? new file.txt\0R  to.rs\0from.rs\0 D d.rs\0UU e.rs\0?? .env\0",
        );
        let got: Vec<_> = l
            .iter()
            .map(|c| (c.path.as_str(), c.state, c.staged))
            .collect();
        assert_eq!(
            got,
            [
                ("a.rs", "changed", false),
                ("b.rs", "changed", true),
                ("c.rs", "changed", false),
                ("new file.txt", "new", false),
                ("to.rs", "renamed", true),
                ("d.rs", "deleted", false),
                ("e.rs", "conflict", false)
            ]
        );
    }
}
