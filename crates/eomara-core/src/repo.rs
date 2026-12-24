//! What the GitHub Engineer can do besides changing files: commit, push, and open or read pull requests. Whatever leaves a trace
//! waits for the person, who sees the exact commit first. The main branch is closed to agents, and nothing is ever forced.
use crate::{
    app::S,
    err::{R, bad},
    github,
    guard::{clip, redact},
    llm::{ToolDef, s},
    tools::{self, Folder, def, git},
    work,
};
use serde_json::{Value, json};
use std::path::Path;

/// The tools that change something here or on GitHub.
pub fn acts(tool: &str) -> bool {
    matches!(tool, "git_commit" | "git_push" | "github_open_pr")
}
/// The tools that read from GitHub. They take a number at most, so they cannot carry anything out.
pub fn reads(tool: &str) -> bool {
    matches!(tool, "github_prs" | "github_pr")
}
pub fn defs() -> Vec<ToolDef> {
    let text = json!({ "type": "string" });
    vec![
        def(
            "git_commit",
            "Commit the named files. Give a branch to start a new one first, because the main branch is closed to you.",
            json!({ "message": text, "paths": { "type": "array", "items": text }, "branch": { "type": "string", "description": "Name of a new branch" } }),
            &["message", "paths"],
        ),
        def(
            "git_push",
            "Send the commits of the current branch to GitHub.",
            json!({}),
            &[],
        ),
        def(
            "github_open_pr",
            "Open a pull request on GitHub for the current branch. Push first.",
            json!({ "title": text, "body": text, "base": { "type": "string", "description": "The branch to merge into. Without it, the main branch" }, "draft": { "type": "boolean" } }),
            &["title", "body"],
        ),
        def(
            "github_prs",
            "List the open pull requests of this repository.",
            json!({}),
            &[],
        ),
        def(
            "github_pr",
            "Read one pull request: its text, its checks and its changes.",
            json!({ "number": { "type": "integer" } }),
            &["number"],
        ),
    ]
}

/// What the person is shown before they decide. After the answer it is made again, and has to be the same.
#[derive(PartialEq, Debug)]
pub struct Plan {
    /// The commit or the change, as text.
    pub shown: String,
    pub why: String,
    branch: String,
    fresh: bool,
    paths: Vec<String>,
    commit: String,
}
fn fine_branch(b: &str) -> bool {
    b.len() <= 100
        && b.starts_with(|c: char| c.is_ascii_alphanumeric())
        && b.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._/-".contains(&c))
        && !b.contains("..")
        && !b.contains("//")
        && !b.contains("/.")
        && !b.ends_with(['/', '.'])
        && !b.split('/').any(|p| p.ends_with(".lock"))
}
/// The branch that is checked out, when agents may write to it.
async fn open_branch(root: &Path) -> R<String> {
    let b = git(root, &["branch", "--show-current"]).await?;
    let b = b.trim();
    if b.is_empty() {
        return Err(bad("No branch is checked out. Commit with a new branch."));
    }
    closed(root, b).await?;
    Ok(b.to_string())
}
async fn closed(root: &Path, b: &str) -> R<()> {
    if b == github::main_branch(root).await || ["main", "master"].contains(&b) {
        return Err(bad(format!(
            "The branch {b} is closed to agents. Commit with a new branch, such as feat/short-name."
        )));
    }
    Ok(())
}
/// The kinds of keys in the new lines of a change.
fn keys_in(diff: &str) -> Vec<&'static str> {
    let new: String = diff
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .map(|l| format!("{}\n", &l[1..]))
        .collect();
    redact(&new)
        .1
        .into_iter()
        .filter(|k| k.contains("key") || k.contains("token") || k.contains("database"))
        .collect()
}
/// Files that name the packages of a project. New packages bring licences with them.
pub fn names_packages(path: &str) -> bool {
    let n = path.rsplit('/').next().unwrap_or("");
    [
        "package.json",
        "Cargo.toml",
        "go.mod",
        "pyproject.toml",
        "requirements.txt",
        "Gemfile",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "composer.json",
    ]
    .contains(&n)
}
/// A commit is always seen by the person first, also when a mode runs other commands by itself.
pub fn is_git(program: &str) -> bool {
    std::path::Path::new(program)
        .file_stem()
        .is_some_and(|n| n.eq_ignore_ascii_case("git") || n.eq_ignore_ascii_case("gh"))
}
pub const PACKAGES: &str = "It changes the file that names the packages of the project. Check the licence of each new one before you approve.";

async fn plan_commit(f: &Folder, a: &Value) -> R<Plan> {
    let message = s(&a["message"]);
    if message.trim().is_empty() || message.len() > 5000 {
        return Err(bad("Write a commit message."));
    }
    if let Some(wrong) = crate::style::message(&f.root, &message).await {
        return Err(bad(wrong));
    }
    let named: Vec<String> = a["paths"].as_array().into_iter().flatten().map(s).collect();
    if named.is_empty() || named.len() > 100 {
        return Err(bad("Name 1 to 100 files."));
    }
    let mut paths = vec![];
    for p in &named {
        let at = tools::resolve(&f.root, p)?;
        if at.is_dir() {
            return Err(bad(format!("{p} is a folder. Name the files.")));
        }
        let rel = at.strip_prefix(&f.root).unwrap_or(&at);
        let rel = rel.to_string_lossy().replace('\\', "/");
        if !paths.contains(&rel) {
            paths.push(rel);
        }
    }
    let wanted = s(&a["branch"]);
    let now = git(&f.root, &["branch", "--show-current"]).await?;
    let fresh = !wanted.is_empty() && wanted != now.trim();
    let branch = if fresh {
        if !fine_branch(&wanted) {
            return Err(bad("This is not a good name for a branch."));
        }
        closed(&f.root, &wanted).await?;
        let there = format!("refs/heads/{wanted}");
        if git(&f.root, &["rev-parse", "--verify", "-q", &there])
            .await
            .is_ok()
        {
            return Err(bad(format!(
                "The branch {wanted} exists already. Choose another name."
            )));
        }
        wanted
    } else {
        open_branch(&f.root).await?
    };
    let mut args = vec![
        "--literal-pathspecs",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "HEAD",
        "--",
    ];
    args.extend(paths.iter().map(String::as_str));
    let mut shown = git(&f.root, &args).await?;
    for p in &paths {
        // A file that git does not know yet is in no diff.
        let known = [
            "--literal-pathspecs",
            "ls-files",
            "--error-unmatch",
            "--",
            p,
        ];
        let at = f.root.join(p);
        if at.is_file() && git(&f.root, &known).await.is_err() {
            let t = tools::text_file(&at)
                .ok_or_else(|| bad(format!("{p} is not a text file. Leave it to the person.")))?;
            shown.push_str(&tools::diff(None, &t, p));
        }
    }
    if shown.trim().is_empty() {
        return Err(bad("These files have no changes."));
    }
    let mut why = format!(
        "It commits {} file{} to the {}branch {branch}.",
        paths.len(),
        if paths.len() == 1 { "" } else { "s" },
        if fresh { "new " } else { "" }
    );
    let keys = keys_in(&shown);
    if !keys.is_empty() {
        why.push_str(&format!(
            " Careful: the change seems to contain a {}.",
            keys.join(" and a ")
        ));
    }
    if paths.iter().any(|p| names_packages(p)) {
        why.push(' ');
        why.push_str(PACKAGES);
    }
    Ok(Plan {
        shown,
        why,
        branch,
        fresh,
        paths,
        commit: String::new(),
    })
}
async fn head(root: &Path) -> R<String> {
    Ok(git(root, &["rev-parse", "HEAD"]).await?.trim().to_string())
}
async fn plan_push(f: &Folder) -> R<Plan> {
    let repo = github::repo_of(f)?;
    let branch = open_branch(&f.root).await?;
    let commit = head(&f.root).await?;
    let there = format!("refs/remotes/origin/{branch}");
    let main = format!("refs/remotes/origin/{}", github::main_branch(&f.root).await);
    let mut from = None;
    for r in [there, main] {
        if git(&f.root, &["rev-parse", "--verify", "-q", &r])
            .await
            .is_ok()
        {
            from = Some(r);
            break;
        }
    }
    let range = from.map_or("HEAD".into(), |r| format!("{r}..HEAD"));
    let list = git(&f.root, &["log", "--format=%h %an: %s", "-50", &range]).await?;
    if list.trim().is_empty() {
        return Err(bad("There is no new commit to send."));
    }
    let what = git(
        &f.root,
        &["log", "--format=", "--stat", "--no-ext-diff", "-50", &range],
    )
    .await?;
    let n = list.lines().count();
    Ok(Plan {
        why: format!(
            "It sends {n} commit{} to the branch {branch} of {repo} on GitHub.",
            if n == 1 { "" } else { "s" }
        ),
        shown: format!("{list}\n{what}"),
        branch,
        commit,
        fresh: false,
        paths: vec![],
    })
}
async fn plan_request(f: &Folder, a: &Value) -> R<Plan> {
    let repo = github::repo_of(f)?;
    let title = s(&a["title"]);
    if title.trim().is_empty() || title.len() > 300 || s(&a["body"]).len() > 30_000 {
        return Err(bad("Give a title of up to 300 characters, and a text."));
    }
    let branch = open_branch(&f.root).await?;
    let commit = head(&f.root).await?;
    let there = format!("refs/remotes/origin/{branch}");
    let sent = git(&f.root, &["rev-parse", "--verify", "-q", &there]).await;
    if !sent.is_ok_and(|c| c.trim() == commit) {
        return Err(bad(
            "The last commit is not on GitHub yet. Use git_push first.",
        ));
    }
    let base = base_of(f, a).await?;
    Ok(Plan {
        why: format!(
            "It opens a pull request in {repo}, from {branch} into {base}. Everyone who can see the repository can read it."
        ),
        shown: String::new(),
        branch,
        commit,
        fresh: false,
        paths: vec![],
    })
}
async fn base_of(f: &Folder, a: &Value) -> R<String> {
    match a["base"].as_str().filter(|b| !b.is_empty()) {
        Some(b) if fine_branch(b) => Ok(b.into()),
        Some(_) => Err(bad("This is not a good name for a branch.")),
        None => Ok(github::main_branch(&f.root).await),
    }
}
pub async fn plan(f: &Folder, tool: &str, a: &Value) -> R<Plan> {
    if !f.writable {
        return Err(bad("This folder is read only for agents."));
    }
    match tool {
        "git_commit" => plan_commit(f, a).await,
        "git_push" => plan_push(f).await,
        _ => plan_request(f, a).await,
    }
}
/// Does what was approved, if it is still the same.
pub async fn carry_out(
    app: &S,
    user: &str,
    f: &Folder,
    tool: &str,
    a: &Value,
    seen: &Plan,
) -> R<String> {
    if plan(f, tool, a).await? != *seen {
        return Err(bad(
            "The files or the branch were changed in the meantime. Look at them again.",
        ));
    }
    match tool {
        "git_commit" => {
            let [name, email] = work::identity(&f.root).await?;
            if seen.fresh {
                git(&f.root, &["switch", "--quiet", "-c", &seen.branch]).await?;
            }
            let mut add = vec!["--literal-pathspecs", "add", "--all", "--"];
            add.extend(seen.paths.iter().map(String::as_str));
            git(&f.root, &add).await?;
            let message = s(&a["message"]);
            // Only the files that were shown. What the person has staged stays staged.
            let mut c = vec![
                "--literal-pathspecs",
                "-c",
                &name,
                "-c",
                &email,
                "commit",
                "--quiet",
                "--no-gpg-sign",
                "--only",
                "-m",
                &message,
                "--",
            ];
            c.extend(seen.paths.iter().map(String::as_str));
            git(&f.root, &c).await?;
            let id = head(&f.root).await?;
            app.audit(user, "git.commit", None, Some("agent"), Some(&id[..12]));
            Ok(format!(
                "Committed {} on the branch {}.",
                &id[..12],
                seen.branch
            ))
        }
        "git_push" => {
            github::push(app, user, f, &seen.commit, &seen.branch).await?;
            let to = format!("{} {}", github::repo_of(f)?, seen.branch);
            app.audit(user, "github.push", None, None, Some(&to));
            Ok(format!("Sent to GitHub: {to}."))
        }
        _ => {
            let repo = github::repo_of(f)?;
            let body = json!({ "title": a["title"], "body": a["body"], "head": seen.branch, "base": base_of(f, a).await?, "draft": a["draft"] == true });
            let (n, url) = github::open_request(app, user, repo, &body).await?;
            app.audit(user, "github.open_pr", None, None, Some(&url));
            app.notify(
                user,
                "agent",
                &format!("Pull request {n} is open"),
                &url,
                None,
            );
            Ok(format!("Opened pull request {n}: {url}"))
        }
    }
}
pub async fn look(app: &S, user: &str, f: &Folder, tool: &str, a: &Value) -> R<String> {
    let repo = github::repo_of(f)?;
    if tool == "github_prs" {
        let l = github::requests(app, user, repo).await?;
        if l.is_empty() {
            return Ok("There are no open pull requests.".into());
        }
        return Ok(l
            .iter()
            .map(|p| {
                format!(
                    "{}: {} (by {}, {} into {}{})",
                    p["number"],
                    s(&p["title"]),
                    s(&p["author"]),
                    s(&p["from"]),
                    s(&p["to"]),
                    if p["draft"] == true { ", draft" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let (p, diff) = github::request(app, user, repo, a["number"].as_i64().unwrap_or(0)).await?;
    let checks: Vec<String> = p["checks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| format!("- {}: {}", s(&c["name"]), s(&c["result"])))
        .collect();
    Ok(format!(
        "{}: {}\nBy {}, from {} into {}, {}\n\n{}\n\nChecks:\n{}\n\n{}",
        p["number"],
        s(&p["title"]),
        s(&p["author"]),
        s(&p["from"]),
        s(&p["to"]),
        s(&p["state"]),
        s(&p["text"]),
        if checks.is_empty() {
            "none".into()
        } else {
            checks.join("\n")
        },
        clip(&diff, 18_000)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_branches() {
        for b in ["feat/a", "fix/issue-12_b", "v1.2"] {
            assert!(fine_branch(b), "{b}");
        }
        for b in [
            "", "-f", "a..b", "a//b", "/a", "a/", "a b", "a:b", "+a", "a.lock", "a/.b", "a@{1}",
            "ä",
        ] {
            assert!(!fine_branch(b), "{b}");
        }
    }
    #[test]
    fn keys_in_new_lines_are_seen() {
        let key = format!("ghp_{}", "a1".repeat(18));
        assert_eq!(keys_in(&format!("+++ b/x\n+k = {key}\n")), ["GitHub token"]);
        assert!(keys_in(&format!("-k = {key}\n+mail ann@example.org\n")).is_empty());
    }
}
