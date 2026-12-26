//! What an agent can do in a folder. Every path is checked against the real folder, links included, and files with secrets stay closed.
use crate::{
    app::S,
    db::{new_id, now},
    err::{R, bad, gone},
    guard::clip,
    keys::sha,
    llm::{ToolDef, s},
    meaning::Near,
    prompt,
    symbols::{self, Index},
};
use ignore::WalkBuilder;
use serde_json::{Value, json};
use std::{
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::AsyncReadExt;

#[derive(Clone)]
pub struct Folder {
    pub id: String,
    pub root: PathBuf,
    pub writable: bool,
    pub cloud: bool,
    /// The worktree of a task, which it uses in place of the folder.
    pub tree: Option<PathBuf>,
    /// The repository on GitHub that belongs to the folder, as `owner/name`.
    pub repo: Option<String>,
    /// The seconds until the permission ends, if it ends.
    pub left: Option<i64>,
}
/// Reads the permission of a folder again, for the same place.
pub fn again(app: &S, user: &str, f: &Folder) -> R<Folder> {
    let mut now = folder(app, user, &f.id)?;
    if let Some(t) = &f.tree {
        now.root = real(t).map_err(|_| bad("The copy of this task does not exist any more."))?;
        now.tree = f.tree.clone();
    }
    Ok(now)
}
/// A path with its links followed. Windows adds a prefix to such paths that most programs do not understand, so it goes away.
pub fn real(p: impl AsRef<Path>) -> std::io::Result<PathBuf> {
    let r = std::fs::canonicalize(p)?;
    #[cfg(windows)]
    if let Some(t) = r.to_str().and_then(|t| t.strip_prefix(r"\\?\"))
        && t.as_bytes().get(1) == Some(&b':')
    {
        return Ok(t.into());
    }
    Ok(r)
}
/// What a program started here may know of the environment. Keys of this app are never among it.
pub const ENV: &[&str] = if cfg!(windows) {
    &[
        "PATH",
        "PATHEXT",
        "SystemRoot",
        "SystemDrive",
        "ComSpec",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "HOMEDRIVE",
        "HOMEPATH",
        "APPDATA",
        "LOCALAPPDATA",
        "ProgramData",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "NUMBER_OF_PROCESSORS",
        "PROCESSOR_ARCHITECTURE",
        "USERNAME",
    ]
} else {
    &["PATH", "HOME", "LANG", "TMPDIR", "USER"]
};
/// Whether commands run behind a fence that keeps them in the folder. Only macOS has one here.
pub fn sandboxed() -> bool {
    Path::new("/usr/bin/sandbox-exec").exists()
}
/// Keeps Windows from opening a console window for each program.
pub fn no_window(_c: &mut tokio::process::Command) {
    #[cfg(windows)]
    _c.creation_flags(0x0800_0000);
}
/// On Windows, programs such as npm are scripts with an ending that has to be named.
pub fn program(name: &str) -> PathBuf {
    if cfg!(windows)
        && !name.contains(['/', '\\', ':'])
        && Path::new(name).extension().is_none()
        && let Some(path) = std::env::var_os("PATH")
    {
        for d in std::env::split_paths(&path).filter(|d| d.is_absolute()) {
            for e in ["exe", "cmd", "bat"] {
                let p = d.join(format!("{name}.{e}"));
                if p.is_file() {
                    return p;
                }
            }
        }
    }
    name.into()
}
pub fn folder(app: &S, user: &str, id_or_path: &str) -> R<Folder> {
    let f = app.db.row("SELECT id,path,name,access,cloud_allowed AS \"cloud!b\",repo,expires_at FROM folders WHERE user_id=?1 AND (id=?2 OR path=?2)", (user, id_or_path))?.ok_or_else(|| gone("folder"))?;
    // Agents, reviews, the terminal and planned tasks all come through here, so this is where a permission ends.
    if crate::access::over(&f["expires_at"]) {
        return Err(crate::access::ended(&format!(
            "the folder {}",
            s(&f["name"])
        )));
    }
    let root = real(s(&f["path"])).map_err(|_| bad("This folder does not exist any more."))?;
    // A folder that was moved and replaced by a link is not the folder that the person allowed.
    if root != Path::new(&s(&f["path"])) {
        return Err(bad("This folder was moved. Add it again."));
    }
    Ok(Folder {
        id: s(&f["id"]),
        root,
        writable: f["access"] == "write",
        cloud: f["cloud"] == true,
        tree: None,
        repo: f["repo"].as_str().map(str::to_string),
        left: crate::access::left(&f["expires_at"]),
    })
}

pub fn is_secret(path: &Path) -> bool {
    path.components().any(|c| {
        let n = c.as_os_str().to_string_lossy().to_lowercase();
        if [".env.example", ".env.sample", ".env.template"].contains(&n.as_str()) {
            return false;
        }
        n == ".env"
            || n.starts_with(".env.")
            || n.starts_with("id_rsa")
            || n.starts_with("id_ed25519")
            || n.starts_with("id_ecdsa")
            || [
                ".ssh",
                ".aws",
                ".gnupg",
                ".netrc",
                ".npmrc",
                ".pypirc",
                ".git-credentials",
                "credentials.json",
                "credentials",
                "secrets.json",
                "secrets.yaml",
                "secrets.yml",
                "keys.env",
                "secret.key",
                "cli.token",
            ]
            .contains(&n.as_str())
            || [".pem", ".key", ".p12", ".pfx", ".keystore", ".jks", ".kdbx"]
                .iter()
                .any(|e| n.ends_with(e))
    })
}
/// Turns a path that a model named into a real one inside the folder, or refuses it.
pub fn resolve(root: &Path, rel: &str) -> R<PathBuf> {
    let rel = rel.trim();
    let given = Path::new(if rel.is_empty() { "." } else { rel });
    let given = given.strip_prefix(root).unwrap_or(given);
    // Small models often write the name of the folder first, as in `shop/src/a.rs` for the folder `shop`.
    let given = match (root.file_name(), given.components().next()) {
        (Some(name), Some(first))
            if first.as_os_str() == name && std::fs::symlink_metadata(root.join(name)).is_err() =>
        {
            given.strip_prefix(name).unwrap_or(given)
        }
        _ => given,
    };
    if given.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(bad("The path must be inside the folder."));
    }
    // Windows drops a dot or space at the end of a name and reads a colon as another stream of the same file.
    #[cfg(windows)]
    if given.components().any(|c| {
        let n = c.as_os_str().to_string_lossy();
        matches!(c, Component::Normal(_)) && (n.contains(':') || n.ends_with(['.', ' ']))
    }) {
        return Err(bad("The path is not valid."));
    }
    let full: PathBuf = root.join(given).components().collect();
    let (mut there, mut rest) = (full.clone(), vec![]);
    let real = loop {
        // the deepest part that exists, with its links followed
        match real(&there) {
            Ok(p) => break p,
            Err(_) => {
                if std::fs::symlink_metadata(&there).is_ok() {
                    return Err(bad("The path is a broken link."));
                }
                rest.push(
                    there
                        .file_name()
                        .ok_or_else(|| bad("The path is not valid."))?
                        .to_os_string(),
                );
                there.pop();
            }
        }
    };
    let real = rest.into_iter().rev().fold(real, |p, n| p.join(n));
    if !real.starts_with(root) {
        return Err(bad("The path must be inside the folder."));
    }
    let inside = real.strip_prefix(root).unwrap_or(&real);
    if is_secret(inside) || is_secret(given) {
        return Err(bad("This file may hold secrets, so agents cannot use it."));
    }
    if inside
        .components()
        .chain(given.components())
        .any(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case(".git"))
    {
        return Err(bad("The inside of .git is closed. Use the git tools."));
    }
    Ok(real)
}
pub(crate) fn show(root: &Path, p: &Path) -> String {
    let t = p.strip_prefix(root).unwrap_or(p).display().to_string();
    if cfg!(windows) {
        t.replace('\\', "/")
    } else {
        t
    }
}
pub(crate) fn walk(root: &Path, at: &Path) -> impl Iterator<Item = PathBuf> {
    let root = root.to_path_buf();
    WalkBuilder::new(at)
        .hidden(false)
        .require_git(false)
        .follow_links(false)
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.eq_ignore_ascii_case(".git")
                && !["node_modules", "target", "dist", ".venv", "__pycache__"]
                    .contains(&name.as_ref())
        })
        .build()
        .flatten()
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .map(|e| e.into_path())
        .filter(move |p| !is_secret(p.strip_prefix(&root).unwrap_or(p)))
}
/// The paths of all files, at most so many.
pub fn names(root: &Path, most: usize) -> Vec<String> {
    walk(root, root)
        .take(most)
        .map(|p| show(root, &p))
        .collect()
}
/// Whether a file can start a program later, so that a change to it is always shown first.
pub fn starts_programs(rel: &str) -> bool {
    let low = rel.replace('\\', "/").to_lowercase();
    let name = low.rsplit('/').next().unwrap_or("");
    low.split('/').any(|p| p.starts_with('.') && p.len() > 1)
        || [
            "makefile",
            "justfile",
            "dockerfile",
            "package.json",
            "build.rs",
            "setup.py",
            "conftest.py",
            "gemfile",
            "rakefile",
        ]
        .contains(&name)
        || [
            ".sh",
            ".bash",
            ".zsh",
            ".ps1",
            ".bat",
            ".cmd",
            ".command",
            ".gradle",
            ".config.js",
            ".config.ts",
            ".config.mjs",
        ]
        .iter()
        .any(|e| name.ends_with(e))
}
/// The text files under a path, without the ones with secrets.
pub fn texts(root: &Path, at: &Path) -> impl Iterator<Item = (String, String)> {
    let r = root.to_path_buf();
    walk(root, at).filter_map(move |p| Some((show(&r, &p), text_file(&p)?)))
}
pub fn text_file(p: &Path) -> Option<String> {
    if std::fs::metadata(p).ok()?.len() > 1_000_000 {
        return None;
    }
    let d = std::fs::read(p).ok()?;
    if d.contains(&0) {
        None
    } else {
        String::from_utf8(d).ok()
    }
}

// ---- the tools a role has ----
/// Whether agents of this kind may change files.
pub fn writes(kind: &str) -> bool {
    matches!(kind, "write" | "repo")
}
pub fn def(name: &str, description: &str, props: Value, required: &[&str]) -> ToolDef {
    ToolDef {
        name: name.into(),
        description: description.into(),
        schema: json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false }),
    }
}
pub fn defs(kind: &str) -> Vec<ToolDef> {
    let path = json!({ "type": "string", "description": "Path inside the folder" });
    let mut out = vec![
        def(
            "list_files",
            "List the files under a path.",
            json!({ "path": path }),
            &[],
        ),
        def(
            "read_file",
            "Read a text file with line numbers. Give a range for a long file.",
            json!({ "path": path, "start_line": { "type": "integer" }, "end_line": { "type": "integer" } }),
            &["path"],
        ),
        def(
            "search_text",
            "Find lines that match a regular expression.",
            json!({ "pattern": { "type": "string" }, "path": path }),
            &["pattern"],
        ),
        def(
            "search_codebase",
            "Find the parts of the code that fit a question or some keywords best.",
            json!({ "query": { "type": "string" } }),
            &["query"],
        ),
        def(
            "repo_map",
            "Show the functions, types and methods of the code under a path, with their lines.",
            json!({ "path": path }),
            &[],
        ),
        def(
            "find_symbol",
            "Show where a function, type or method is defined, and where it is used.",
            json!({ "name": { "type": "string", "description": "The exact name" } }),
            &["name"],
        ),
        def(
            "git_status",
            "Show the branch, the changed files and the last commits.",
            json!({}),
            &[],
        ),
        def(
            "git_diff",
            "Show the changes that are not committed.",
            json!({ "path": path, "staged": { "type": "boolean" } }),
            &[],
        ),
    ];
    if writes(kind) {
        out.extend([
        def("edit_file", "Replace one exact piece of text in a file. old_text must occur exactly once.", json!({ "path": path, "old_text": { "type": "string" }, "new_text": { "type": "string" } }), &["path", "old_text", "new_text"]),
        def("write_file", "Create a file, or replace all of it.", json!({ "path": path, "content": { "type": "string" } }), &["path", "content"]),
        def("run_command", "Run one program in the folder, such as a test. There is no shell, and no network unless network is true.", json!({ "program": { "type": "string" }, "args": { "type": "array", "items": { "type": "string" } }, "timeout_seconds": { "type": "integer" }, "network": { "type": "boolean" } }), &["program", "args"]),
    ]);
    }
    if writes(kind) {
        out.push(def(
            "working_style",
            "Show how this project is worked on: the form of commits and branches, the notes for contributors, and the unit, integration and end-to-end tests with the commands that run them.",
            json!({}),
            &[],
        ));
    }
    if kind == "repo" {
        out.extend(crate::repo::defs());
    }
    if kind == "web" {
        out.push(def(
            "web_fetch",
            "Read one public web page as text.",
            json!({ "url": { "type": "string" } }),
            &["url"],
        ));
    }
    out
}
/// Whether a tool changes something or reaches out, so that the person decides each time.
pub fn asks(tool: &str) -> Option<&'static str> {
    Some(match tool {
        "edit_file" | "write_file" => "It changes a file.",
        "run_command" => "It runs a program on this computer.",
        "web_fetch" => "It opens an address on the internet, and the address is sent there.",
        "git_commit" => "It makes a commit.",
        "git_push" => "It sends commits to GitHub.",
        "github_open_pr" => "It opens a pull request, which others can see.",
        _ => return None,
    })
}

// ---- doing it ----
/// The new content of a file for edit_file and write_file, with the content before.
pub fn planned(root: &Path, tool: &str, a: &Value) -> R<(PathBuf, Option<Vec<u8>>, String)> {
    let p = resolve(
        root,
        a["path"].as_str().ok_or_else(|| bad("path is missing."))?,
    )?;
    if p == root || p.is_dir() {
        return Err(bad("This is a folder, not a file."));
    }
    let before = match std::fs::read(&p) {
        Ok(d) => Some(d),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let new = if tool == "write_file" {
        a["content"]
            .as_str()
            .ok_or_else(|| bad("content is missing."))?
            .to_string()
    } else {
        let old = before
            .clone()
            .and_then(|d| String::from_utf8(d).ok())
            .ok_or_else(|| bad("There is no such text file."))?;
        let (from, to) = (
            a["old_text"].as_str().unwrap_or(""),
            a["new_text"]
                .as_str()
                .ok_or_else(|| bad("new_text is missing."))?,
        );
        if from.is_empty() {
            return Err(bad("old_text is empty."));
        }
        match old.matches(from).count() {
            1 => old.replacen(from, to, 1),
            0 => {
                return Err(bad(
                    "old_text does not occur in the file. Read the file again and copy the text exactly.",
                ));
            }
            n => {
                return Err(bad(format!(
                    "old_text occurs {n} times. Include more of the text around it."
                )));
            }
        }
    };
    if new.len() > 2_000_000 {
        return Err(bad("The file would be too large."));
    }
    Ok((p, before, new))
}
pub fn diff(before: Option<&[u8]>, after: &str, name: &str) -> String {
    let old = before
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    similar::TextDiff::from_lines(old.as_str(), after)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{name}"), &format!("b/{name}"))
        .to_string()
}
/// Writes a file beside the old one and swaps them, after keeping the old content for an undo.
#[allow(clippy::too_many_arguments)]
pub fn write(
    app: &S,
    user: &str,
    run: Option<&str>,
    f: &Folder,
    p: &Path,
    before: Option<&[u8]>,
    new: &str,
    note: &str,
) -> R<String> {
    if !f.writable {
        return Err(bad("This folder is read only for agents."));
    }
    let id = new_id();
    app.db.exec("INSERT INTO checkpoints(id,user_id,run_id,folder_id,path,before,after_hash,note,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)", (&id, user, run, &f.id, show(&f.root, p), before, sha(new), note, now()))?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    if let Err(e) = swap(p, new.as_bytes()) {
        app.db.exec("DELETE FROM checkpoints WHERE id=?1", [&id])?;
        return Err(e);
    }
    Ok(id)
}
/// Writes a file inside a team worktree without recording a main-folder Undo checkpoint.
pub fn write_raw(f: &Folder, p: &Path, new: &str) -> R<()> {
    if !f.writable {
        return Err(bad("This folder is read only for agents."));
    }
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    swap(p, new.as_bytes())
}
fn swap(p: &Path, data: &[u8]) -> R<()> {
    let tmp = p.with_file_name(format!(
        ".{}.eomara-{}",
        p.file_name().unwrap_or_default().to_string_lossy(),
        &new_id()[24..]
    ));
    std::fs::write(&tmp, data)?;
    if let Ok(m) = std::fs::metadata(p) {
        let _ = std::fs::set_permissions(&tmp, m.permissions());
    }
    std::fs::rename(&tmp, p).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(())
}
/// Takes a change back, unless the file was changed again since.
pub fn undo(app: &S, user: &str, id: &str) -> R<String> {
    let c = app.db.row("SELECT folder_id,path,after_hash,undone_at,before IS NULL AS \"created!b\",(SELECT worktree FROM runs WHERE id=run_id) AS worktree FROM checkpoints WHERE id=?1 AND user_id=?2", (id, user))?.ok_or_else(|| gone("change"))?;
    if !c["undone_at"].is_null() {
        return Err(bad("This change was already taken back."));
    }
    let mut f = folder(app, user, &s(&c["folder_id"]))?;
    if let Some(t) = c["worktree"].as_str() {
        f.tree = Some(t.into());
        f = again(app, user, &f)?;
    }
    if !f.writable {
        return Err(bad("This folder is read only for agents."));
    }
    let p = resolve(&f.root, &s(&c["path"]))?;
    let now_there = std::fs::read(&p)
        .map_err(|_| crate::err::ApiError::new(409, "The file does not exist any more."))?;
    if sha(&now_there) != c["after_hash"].as_str().unwrap_or("") {
        return Err(crate::err::ApiError::new(
            409,
            "The file was changed after this. Undo the later change first, or restore it by hand.",
        ));
    }
    if c["created"] == true {
        std::fs::remove_file(&p)?;
    } else {
        let old: Vec<u8> =
            app.db
                .lock()
                .query_row("SELECT before FROM checkpoints WHERE id=?1", [id], |r| {
                    r.get(0)
                })?;
        swap(&p, &old)?;
    }
    app.db.exec(
        "UPDATE checkpoints SET undone_at=?2 WHERE id=?1",
        (id, now()),
    )?;
    app.audit(user, "change.undo", None, None, c["path"].as_str());
    Ok(s(&c["path"]))
}

/// Runs git without the parts of a repository's configuration that can start other programs.
pub async fn git(root: &Path, args: &[&str]) -> R<String> {
    git_with(root, args, &[], Duration::from_secs(30)).await
}
/// The same with settings for this one call. They go through the environment, so that a key in them is in no list of
/// programs and in no file.
pub async fn git_with(
    root: &Path,
    args: &[&str],
    settings: &[(String, String)],
    limit: Duration,
) -> R<String> {
    git_env(root, args, settings, &[], limit).await
}
/// The same with variables of git's own, such as another index.
pub async fn git_env(
    root: &Path,
    args: &[&str],
    settings: &[(String, String)],
    env: &[(&str, &Path)],
    limit: Duration,
) -> R<String> {
    let mut c = tokio::process::Command::new("git");
    c.args([
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.quotepath=false",
        "-c",
        "diff.external=",
        "--no-pager",
    ])
    .args(args)
    .current_dir(root)
    .env_clear()
    .env("PATH", std::env::var("PATH").unwrap_or_default())
    .env("GIT_CONFIG_NOSYSTEM", "1")
    .env("GIT_CONFIG_GLOBAL", "/dev/null")
    .env("GIT_OPTIONAL_LOCKS", "0")
    .env("GIT_TERMINAL_PROMPT", "0")
    .env("LC_ALL", "C")
    .stdin(Stdio::null())
    .kill_on_drop(true);
    for (k, v) in env {
        c.env(k, v);
    }
    #[allow(unused_mut)]
    let mut all = settings.to_vec();
    #[cfg(windows)]
    {
        // Git cannot start there without these, and line ends follow the person's own setting.
        for k in ["SystemRoot", "TEMP", "TMP"] {
            if let Ok(v) = std::env::var(k) {
                c.env(k, v);
            }
        }
        static ENDS: tokio::sync::OnceCell<String> = tokio::sync::OnceCell::const_new();
        let ends = ENDS
            .get_or_init(|| async {
                let mut g = tokio::process::Command::new("git");
                g.args(["config", "--get", "core.autocrlf"])
                    .stdin(Stdio::null());
                no_window(&mut g);
                let o = g
                    .output()
                    .await
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
                o.ok()
                    .filter(|o| ["true", "input"].contains(&o.as_str()))
                    .unwrap_or_else(|| "false".into())
            })
            .await;
        all.push(("core.autocrlf".into(), ends.clone()));
    }
    if !all.is_empty() {
        c.env("GIT_CONFIG_COUNT", all.len().to_string());
        for (i, (k, v)) in all.iter().enumerate() {
            c.env(format!("GIT_CONFIG_KEY_{i}"), k)
                .env(format!("GIT_CONFIG_VALUE_{i}"), v);
        }
    }
    no_window(&mut c);
    let o = tokio::time::timeout(limit, c.output())
        .await
        .map_err(|_| bad("git took too long."))??;
    if !o.status.success() {
        return Err(bad(format!(
            "git: {}",
            clip(String::from_utf8_lossy(&o.stderr).trim(), 300)
        )));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
fn profile(root: &Path, data: &Path, network: bool, engine: u16) -> String {
    let q = |p: &Path| {
        format!(
            "\"{}\"",
            p.display()
                .to_string()
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
        )
    };
    let home = crate::app::home();
    let tmp = real(std::env::temp_dir()).unwrap_or_else(|_| "/private/tmp".into());
    let mut out = format!(
        "(version 1)(allow default)(deny file-write*)(allow file-write* (subpath {}) (subpath {}) (subpath \"/private/tmp\") (subpath \"/dev\"))",
        q(root),
        q(&tmp)
    );
    for d in [".ssh", ".aws", ".gnupg", ".netrc", "Library/Keychains"] {
        out.push_str(&format!("(deny file-read* (subpath {}))", q(&home.join(d))));
    }
    out.push_str(&format!(
        "(deny file-read* (subpath {}))",
        q(&real(data).unwrap_or(data.into()))
    ));
    if !network {
        out.push_str("(deny network*)");
    } else {
        // A profile without a lock is open to every program of this computer. Through it, a command could give itself
        // more folders, or answer its own questions.
        out.push_str(&format!(
            "(deny network-outbound (remote ip \"localhost:{engine}\"))"
        ));
    }
    out
}
/// `engine` is the port of this app, which a command never reaches.
pub async fn run_command(root: &Path, data: &Path, engine: u16, a: &Value) -> R<String> {
    let program = a["program"]
        .as_str()
        .filter(|p| !p.trim().is_empty())
        .ok_or_else(|| bad("program is missing."))?;
    if program.starts_with('-') {
        return Err(bad("program cannot start with '-'."));
    }
    let args: Vec<String> = a["args"].as_array().into_iter().flatten().map(s).collect();
    let limit = a["timeout_seconds"].as_u64().unwrap_or(120).clamp(1, 600);
    let mut c = if sandboxed() {
        let mut c = tokio::process::Command::new("/usr/bin/sandbox-exec");
        c.arg("-p")
            .arg(profile(root, data, a["network"] == true, engine))
            .arg(program);
        c
    } else {
        tokio::process::Command::new(self::program(program))
    };
    c.args(&args)
        .current_dir(root)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    c.process_group(0);
    no_window(&mut c);
    for k in ENV {
        if let Ok(v) = std::env::var(k) {
            c.env(k, v);
        }
    }
    let mut child = c
        .spawn()
        .map_err(|_| bad(format!("{program} could not be started.")))?;
    let pid = child.id().unwrap_or(0) as i32;
    struct Group(i32);
    impl Drop for Group {
        fn drop(&mut self) {
            #[cfg(windows)]
            if self.0 > 1 {
                let _ = std::process::Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &self.0.to_string()])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
            #[cfg(unix)]
            if self.0 > 1 {
                unsafe {
                    libc::kill(-self.0, libc::SIGKILL);
                }
            }
        }
    } // the program and all that it started
    let group = Group(pid);
    let (mut so, mut se) = (
        child.stdout.take().expect("piped"),
        child.stderr.take().expect("piped"),
    );
    async fn read(r: &mut (impl AsyncReadExt + Unpin)) -> Vec<u8> {
        let (mut out, mut buf) = (vec![], vec![0u8; 8192]);
        while let Ok(n) = r.read(&mut buf).await {
            if n == 0 {
                break;
            }
            if out.len() < 400_000 {
                out.extend_from_slice(&buf[..n]);
            }
        }
        out
    }
    let all = async {
        let (o, e, st) = tokio::join!(read(&mut so), read(&mut se), child.wait());
        (o, e, st)
    };
    let done = tokio::time::timeout(Duration::from_secs(limit), all).await;
    drop(group);
    let (o, e, st) =
        done.map_err(|_| bad(format!("The program was stopped after {limit} seconds.")))?;
    let tail = |d: &[u8]| {
        let t = String::from_utf8_lossy(d).into_owned();
        if t.len() > 8000 {
            format!("[…]\n{}", &t[t.ceil_char_boundary(t.len() - 8000)..])
        } else {
            t
        }
    };
    Ok(format!(
        "exit code: {}\nstdout:\n{}\nstderr:\n{}",
        st?.code().map_or("killed".into(), |c| c.to_string()),
        tail(&o),
        tail(&e)
    ))
}

/// Models often repeat the program as its first argument, and then `npm npm test` fails for a reason that they do not see.
pub fn named_twice(a: &Value) -> Option<String> {
    let program = a["program"].as_str()?;
    let args = a["args"].as_array()?;
    (args.first()?.as_str()? == program).then(|| {
        format!(
            "The program is “{program}” already, so leave it out of args. Use args {}.",
            json!(args[1..])
        )
    })
}

/// Strips diff sections for files matched by `is_secret`.
pub fn filter_diff_secrets(diff: &str) -> String {
    let mut out = String::new();
    let mut keep = true;
    for line in diff.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let mut parts = rest.trim().splitn(2, " b/");
            let a = parts.next().unwrap_or("").trim_start_matches("a/");
            let b = parts.next().unwrap_or(a);
            keep = !is_secret(Path::new(a)) && !is_secret(Path::new(b));
        }
        if keep {
            out.push_str(line);
        }
    }
    out
}

/// Runs a tool that only reads.
pub async fn read_tool(f: &Folder, tool: &str, a: &Value) -> R<String> {
    let root = f.root.clone();
    let arg = |k: &str| a[k].as_str().unwrap_or("").to_string();
    match tool {
        "git_status" => {
            let (st, log) = (
                git(&root, &["status", "--short", "--branch"]).await?,
                git(&root, &["log", "--oneline", "-8"])
                    .await
                    .unwrap_or_default(),
            );
            Ok(format!("{st}\nLast commits:\n{log}"))
        }
        "working_style" => crate::style::of(&root).await,
        "git_diff" => {
            let p = if arg("path").is_empty() {
                root.clone()
            } else {
                resolve(&root, &arg("path"))?
            };
            let rel = show(&root, &p);
            let mut args = vec!["diff", "--no-ext-diff", "--no-textconv"];
            if a["staged"] == true {
                args.push("--cached");
            }
            args.extend([
                "--",
                if rel.is_empty() { "." } else { &rel },
                ":(exclude,glob)**/.env*",
                ":(exclude,glob)**/*.pem",
                ":(exclude,glob)**/*.key",
            ]);
            let d = git(&root, &args).await?;
            let d = filter_diff_secrets(&d);
            Ok(if d.is_empty() {
                "There are no changes.".into()
            } else {
                d
            })
        }
        _ => {
            let (tool, path, pattern, query) =
                (tool.to_string(), arg("path"), arg("pattern"), arg("query"));
            let (from, to) = (
                a["start_line"].as_u64().unwrap_or(1).max(1) as usize,
                a["end_line"].as_u64().unwrap_or(u64::MAX) as usize,
            );
            let name = arg("name");
            tokio::task::spawn_blocking(move || match tool.as_str() {
                "repo_map" => Ok(Index::read(&root, &resolve(&root, &path)?).map()),
                "find_symbol" if name.trim().is_empty() => Err(bad("name is missing.")),
                "find_symbol" => Ok(Index::read(&root, &root).find(name.trim())),
                "list_files" => {
                    let at = resolve(&root, &path)?;
                    let mut l: Vec<String> = walk(&root, &at)
                        .take(2001)
                        .map(|p| show(&root, &p))
                        .collect();
                    l.sort();
                    let n = l.len();
                    l.truncate(400);
                    if n > 400 {
                        l.push(format!(
                            "[… {} more files; name a path to see fewer]",
                            if n > 2000 {
                                "over 1600".into()
                            } else {
                                (n - 400).to_string()
                            }
                        ));
                    }
                    Ok(if l.is_empty() {
                        "There are no files.".into()
                    } else {
                        l.join("\n")
                    })
                }
                "read_file" => {
                    let p = resolve(&root, &path)?;
                    if !p.is_file() {
                        return Err(bad(format!("The file {path} does not exist.")));
                    }
                    let t = text_file(&p).ok_or_else(|| {
                        bad("This is not a text file, or it is larger than 1 MB.")
                    })?;
                    let total = t.lines().count();
                    let body: Vec<String> = t
                        .lines()
                        .enumerate()
                        .skip(from - 1)
                        .take(to.saturating_sub(from).saturating_add(1))
                        .map(|(i, l)| format!("{:>5}  {l}", i + 1))
                        .collect();
                    Ok(format!("{path}, {total} lines\n{}", body.join("\n")))
                }
                "search_text" => {
                    let re = regex::RegexBuilder::new(&pattern)
                        .size_limit(1 << 20)
                        .build()
                        .map_err(|_| bad("The pattern is not a valid regular expression."))?;
                    let at = resolve(&root, &path)?;
                    let mut out = vec![];
                    'files: for p in walk(&root, &at) {
                        let Some(t) = text_file(&p) else { continue };
                        for (i, l) in t.lines().enumerate() {
                            if re.is_match(l) {
                                out.push(format!(
                                    "{}:{}: {}",
                                    show(&root, &p),
                                    i + 1,
                                    l.trim().chars().take(200).collect::<String>()
                                ));
                                if out.len() == 100 {
                                    out.push("[… more matches; use a narrower pattern]".into());
                                    break 'files;
                                }
                            }
                        }
                    }
                    Ok(if out.is_empty() {
                        "Nothing matches.".into()
                    } else {
                        out.join("\n")
                    })
                }
                "search_codebase" => Ok(Code::read(&root).search(&query, 6, &Near::new())),
                _ => Err(bad(format!("There is no tool named {tool}."))),
            })
            .await?
        }
    }
}
/// The search of `search_codebase` by words and by meaning.
pub async fn search_code(app: &S, user: &str, f: &Folder, query: &str) -> R<String> {
    let root = f.root.clone();
    let code = tokio::task::spawn_blocking(move || Code::read(&root)).await?;
    // The best pieces by words go first, in case there is no time for all of them.
    let first: Vec<usize> = prompt::bm25(&code.docs, &split_names(query))
        .into_iter()
        .map(|x| x.0)
        .collect();
    let mut texts: Vec<String> = first.iter().map(|i| code.docs[*i].clone()).collect();
    let taken: std::collections::HashSet<usize> = first.into_iter().collect();
    texts.extend(
        (0..code.docs.len())
            .filter(|i| !taken.contains(i))
            .map(|i| code.docs[i].clone()),
    );
    let near = crate::meaning::near(app, user, &texts, query).await;
    Ok(code.search(query, 6, &near))
}
/// The files of a folder in pieces, cut where definitions begin. The name of the file counts too.
pub struct Code {
    docs: Vec<String>,
    at: Vec<(String, usize, String)>,
}
impl Code {
    pub fn read(root: &Path) -> Self {
        let (mut docs, mut at, mut size) = (vec![], vec![], 0);
        for (name, text) in texts(root, root) {
            for (line, part) in symbols::pieces(&name, &text) {
                docs.push(format!("{}\n{}", split_names(&name), split_names(&part)));
                at.push((name.clone(), line, part));
            }
            size += text.len();
            if size > 20_000_000 {
                break;
            }
        }
        Self { docs, at }
    }
    pub fn search(&self, query: &str, most: usize, near: &Near) -> String {
        let at = &self.at;
        let hits = crate::meaning::fuse(
            &self.docs,
            prompt::bm25(&self.docs, &split_names(query)),
            near,
        );
        if hits.is_empty() {
            return "Nothing matches.".into();
        }
        hits.into_iter()
            .take(most)
            .map(|i| format!("--- {}:{}\n{}", at[i].0, at[i].1, clip(&at[i].2, 1800)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
/// Adds the words inside names, so that "user" finds getUserName and user_name.
fn split_names(t: &str) -> String {
    let mut out = String::with_capacity(t.len() * 2);
    let mut last = ' ';
    for c in t.chars() {
        if c.is_uppercase() && last.is_lowercase() {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
        last = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("eomara-test-{}", new_id()));
        std::fs::create_dir_all(d.join("src")).unwrap();
        real(d).unwrap()
    }
    #[test]
    fn paths_stay_inside() {
        let d = dir();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc", d.join("out")).unwrap();
        #[cfg(windows)]
        for p in [
            "C:\\Windows\\win.ini",
            ".env.",
            ".env ",
            "a.txt:x",
            ".env::$DATA",
            "..\\x",
            "src\\..\\..\\x",
        ] {
            assert!(resolve(&d, p).is_err(), "{p}");
        }
        #[cfg(windows)]
        std::fs::create_dir_all(d.join("out")).unwrap();
        for p in [
            "../x",
            "/etc/passwd",
            #[cfg(unix)]
            "out/passwd",
            "src/../../x",
            ".env",
            "src/.env.local",
            "a/id_rsa",
            ".git/config",
            "k.pem",
        ] {
            assert!(resolve(&d, p).is_err(), "{p}");
        }
        for p in ["src", "src/new/file.rs", "./src/a.rs", ".env.example", ""] {
            assert!(resolve(&d, p).is_ok(), "{p}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn an_edit_needs_one_place() {
        let d = dir();
        std::fs::write(d.join("a.txt"), "one two one").unwrap();
        assert!(
            planned(
                &d,
                "edit_file",
                &json!({ "path": "a.txt", "old_text": "one", "new_text": "x" })
            )
            .is_err()
        );
        assert_eq!(
            planned(
                &d,
                "edit_file",
                &json!({ "path": "a.txt", "old_text": "two", "new_text": "2" })
            )
            .unwrap()
            .2,
            "one 2 one"
        );
        std::fs::remove_dir_all(d).unwrap();
    }
    #[tokio::test]
    async fn commands_are_bounded() {
        let d = dir();
        let run = |v: Value| {
            let d = d.clone();
            async move { run_command(&d, &d.join("none"), 9, &v).await }
        };
        assert!(
            run(if cfg!(windows) {
                json!({ "program": "cmd", "args": ["/C", "echo", "hi; ls"] })
            } else {
                json!({ "program": "/bin/echo", "args": ["hi; ls"] })
            })
            .await
            .unwrap()
            .contains("hi; ls")
        );
        assert!(
            run(if cfg!(windows) {
                json!({ "program": "ping", "args": ["-n", "6", "127.0.0.1"], "timeout_seconds": 1 })
            } else {
                json!({ "program": "/bin/sleep", "args": ["5"], "timeout_seconds": 1 })
            })
            .await
            .unwrap_err()
            .msg
            .contains("stopped")
        );
        assert!(
            !run(if cfg!(windows) {
                json!({ "program": "cmd", "args": ["/C", "set"] })
            } else {
                json!({ "program": "/usr/bin/env", "args": [] })
            })
            .await
            .unwrap()
            .contains("CARGO")
        );
        if Path::new("/usr/bin/sandbox-exec").exists() {
            let home = std::env::var("HOME").unwrap();
            let r = run(json!({ "program": "/usr/bin/touch", "args": [format!("{home}/eomara-should-not-exist")] })).await.unwrap();
            assert!(!r.contains("exit code: 0"), "{r}");
            // With the network a command reaches other ports of this computer, but never this app.
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            let dial = json!({ "program": "/usr/bin/nc", "args": ["-z", "127.0.0.1", port.to_string()], "network": true });
            for (engine, open) in [(port, false), (9, true)] {
                let r = run_command(&d, &d.join("none"), engine, &dial)
                    .await
                    .unwrap();
                assert_eq!(r.contains("exit code: 0"), open, "{r}");
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn code_is_found_by_the_words_in_names() {
        let d = dir();
        std::fs::write(d.join("src/a.rs"), "fn getUserName() {}\n").unwrap();
        std::fs::write(d.join("src/b.rs"), "fn paint() {}\n").unwrap();
        assert!(
            Code::read(&d)
                .search("user name", 1, &Near::new())
                .contains("a.rs")
        );
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn nested_and_uppercase_git_dirs_are_closed() {
        let d = dir();
        std::fs::create_dir_all(d.join("sub/.git/hooks")).unwrap();
        assert!(resolve(&d, "sub/.git/hooks/pre-commit").is_err());
        assert!(resolve(&d, ".GIT/config").is_err());
        assert!(resolve(&d, "sub/.Git/config").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn git_diff_strips_all_secret_files() {
        let diff = "diff --git a/src/app.rs b/src/app.rs\n+ok\ndiff --git a/secrets.json b/secrets.json\n+api_key=123\ndiff --git a/config/credentials.json b/config/credentials.json\n+secret\ndiff --git a/README.md b/README.md\n+hello\n";
        let clean = filter_diff_secrets(diff);
        assert!(clean.contains("src/app.rs") && clean.contains("README.md"));
        assert!(!clean.contains("secrets.json") && !clean.contains("api_key=123"));
        assert!(!clean.contains("credentials.json") && !clean.contains("+secret"));
    }
}
