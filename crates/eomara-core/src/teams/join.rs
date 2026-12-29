//! The copies of a team, and how work gets from one to the next. States of the project are trees of git: they are made
//! without a commit, are on no branch, and leave the index of the person alone.
use crate::{
    app::S,
    err::{ApiError, R, bad},
    tools::{self, is_secret},
    work,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

/// Large projects take their time.
const LONG: Duration = Duration::from_secs(300);
async fn git(root: &Path, args: &[&str]) -> R<String> {
    tools::git_with(root, args, &[], LONG).await
}
async fn git_index(root: &Path, index: &Path, args: &[&str]) -> R<String> {
    tools::git_env(root, args, &[], &[("GIT_INDEX_FILE", index)], LONG).await
}
/// Names of files, as git gives them with `-z`.
fn names(out: &str) -> R<Vec<String>> {
    let l: Vec<String> = out
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    match l.iter().find(|p| p.contains('\u{fffd}')) {
        Some(p) => Err(bad(format!(
            "The name of the file “{p}” is not written in UTF-8. Rename it first."
        ))),
        None => Ok(l),
    }
}
/// A file that goes away with this value.
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn scratch(app: &S, end: &str) -> R<Scratch> {
    let home = work::copies(&app.cfg.data);
    std::fs::create_dir_all(&home)?;
    crate::keys::only_owner(&home)?;
    Ok(Scratch(home.join(format!("{}.{end}", crate::db::new_id()))))
}
/// An index of our own that begins like the one of a checkout, so that git need not read every file again.
async fn own_index(app: &S, root: &Path) -> R<Scratch> {
    let mine = scratch(app, "index")?;
    let theirs = git(root, &["rev-parse", "--git-path", "index"]).await?;
    let theirs = root.join(theirs.trim_end_matches(['\n', '\r']));
    if theirs.exists() {
        std::fs::copy(&theirs, &mine.0)?;
    }
    Ok(mine)
}
/// The state of a checkout as it is now, with new files, and with files that may hold secrets as they were in `before`.
async fn state_of(app: &S, root: &Path, before: &str) -> R<String> {
    let index = own_index(app, root).await?;
    git_index(root, &index.0, &["add", "--all", "--", "."]).await?;
    let diff = [
        "diff",
        "--cached",
        "--name-only",
        "--no-renames",
        "-z",
        before,
    ];
    let secret: Vec<String> = names(&git_index(root, &index.0, &diff).await?)?
        .into_iter()
        .filter(|p| is_secret(Path::new(p)))
        .collect();
    for some in secret.chunks(200) {
        let mut a = vec!["--literal-pathspecs", "reset", "-q", before, "--"];
        a.extend(some.iter().map(String::as_str));
        git_index(root, &index.0, &a).await?;
    }
    Ok(git_index(root, &index.0, &["write-tree"])
        .await?
        .trim()
        .into())
}
/// Committed files that may hold secrets. Every copy that git makes would have them.
pub async fn secrets(root: &Path) -> R<Vec<String>> {
    let l = names(&git(root, &["ls-tree", "-r", "--name-only", "-z", "HEAD"]).await?)?;
    Ok(l.into_iter().filter(|p| is_secret(Path::new(p))).collect())
}
pub struct Start {
    /// The commit that the project is at.
    pub base: String,
    pub tree: String,
}
/// The state that a team starts from. `unsaved`: with changes that are not committed. `secrets`: committed files with secrets
/// stay in the copies. Without it they are in no copy, and no patch deletes them, because no state knows them.
pub async fn snapshot(app: &S, root: &Path, unsaved: bool, keep: bool) -> R<Start> {
    let base = git(root, &["rev-parse", "HEAD"]).await?.trim().to_string();
    let mut tree = if unsaved {
        state_of(app, root, &base).await?
    } else {
        let t = format!("{base}^{{tree}}");
        git(root, &["rev-parse", &t]).await?.trim().to_string()
    };
    let out = if keep { vec![] } else { secrets(root).await? };
    if !out.is_empty() {
        let index = scratch(app, "index")?;
        git_index(root, &index.0, &["read-tree", &tree]).await?;
        for some in out.chunks(200) {
            let mut a = vec!["update-index", "--force-remove", "--"];
            a.extend(some.iter().map(String::as_str));
            git_index(root, &index.0, &a).await?;
        }
        tree = git_index(root, &index.0, &["write-tree"])
            .await?
            .trim()
            .into();
    }
    Ok(Start { base, tree })
}

fn name_of(team: &str, name: &str) -> String {
    format!("refs/eomara/{team}/{name}")
}
/// Gives a state a name, because git deletes what has none.
pub async fn keep(root: &Path, team: &str, name: &str, tree: &str) -> R<()> {
    git(root, &["update-ref", &name_of(team, name), tree]).await?;
    Ok(())
}
/// Removes one private state ref.
pub async fn drop_ref(root: &Path, team: &str, name: &str) -> R<()> {
    git(root, &["update-ref", "-d", &name_of(team, name)]).await?;
    Ok(())
}
/// Takes all names of a team away.
pub async fn forget(root: &Path, team: &str) -> R<()> {
    let of = format!("refs/eomara/{team}/");
    let l = git(root, &["for-each-ref", "--format=%(refname)", &of]).await?;
    for name in l.lines().filter(|n| n.starts_with(&of)) {
        git(root, &["update-ref", "-d", name]).await?;
    }
    Ok(())
}
pub async fn exists(root: &Path, tree: &str) -> bool {
    git(root, &["cat-file", "-e", tree]).await.is_ok()
}

/// Makes a copy of the project in a certain state. It is on no branch.
pub async fn copy(app: &S, repo: &Path, name: &str, base: &str, tree: &str) -> R<PathBuf> {
    let home = work::copies(&app.cfg.data);
    std::fs::create_dir_all(&home)?;
    crate::keys::only_owner(&home)?;
    let at = home.join(name);
    if at.exists() {
        // Left by an engine that was ended while it made this very copy.
        work::remove(app, repo, &tools::real(&at)?, "").await?;
    }
    let to = at.display().to_string();
    let _ = git(repo, &["worktree", "prune"]).await;
    git(
        repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            "--no-checkout",
            &to,
            base,
        ],
    )
    .await?;
    let at = tools::real(&at)?;
    reset(&at, tree).await?;
    Ok(at)
}
/// Puts a copy into a state, whatever was in it. Files that git ignores stay, such as installed packages.
pub async fn reset(copy: &Path, tree: &str) -> R<()> {
    git(copy, &["read-tree", "--reset", "-u", tree]).await?;
    git(copy, &["clean", "-fdq"]).await?;
    Ok(())
}
/// The state that a task has made of its copy.
pub async fn capture(app: &S, copy: &Path, start: &str) -> R<String> {
    state_of(app, copy, start).await
}
/// Current fingerprint of the destination folder relative to `from`, for stale Take detection.
pub async fn folder_digest(app: &S, folder: &Path, from: &str) -> R<String> {
    state_of(app, folder, from).await
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Changed {
    pub path: String,
    /// new, changed or deleted
    pub state: String,
    /// Lines. A binary file has none.
    pub added: Option<u64>,
    pub removed: Option<u64>,
}
/// What is different between two states, by git and not by what an agent says.
pub async fn changed(root: &Path, from: &str, to: &str) -> R<Vec<Changed>> {
    if from == to {
        return Ok(vec![]);
    }
    let diff = |form: &'static str| {
        let a = [
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            form,
            "-z",
            from,
            to,
        ];
        async move { git(root, &a).await }
    };
    let (states, lines) = tokio::try_join!(diff("--name-status"), diff("--numstat"))?;
    let states = names(&states)?;
    let lines: std::collections::HashMap<&str, (Option<u64>, Option<u64>)> = lines
        .split('\0')
        .filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            let (a, r, path) = (p.next()?, p.next()?, p.next()?);
            Some((path, (a.parse().ok(), r.parse().ok())))
        })
        .collect();
    Ok(states
        .as_chunks::<2>()
        .0
        .iter()
        .map(|x| {
            let (added, removed) = lines.get(x[1].as_str()).copied().unwrap_or_default();
            Changed {
                path: x[1].clone(),
                state: match x[0].as_str() {
                    "A" => "new",
                    "D" => "deleted",
                    _ => "changed",
                }
                .into(),
                added,
                removed,
            }
        })
        .collect())
}
/// The change as text for people and models, without files that may hold secrets.
pub async fn diff(root: &Path, from: &str, to: &str, path: Option<&str>) -> R<String> {
    let mut a = vec![
        "--literal-pathspecs",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        from,
        to,
    ];
    if let Some(p) = path {
        a.extend(["--", p]);
    }
    Ok(tools::filter_diff_secrets(&git(root, &a).await?))
}
/// The state with the committed files that may hold secrets as they are in `base`. No state of a team has them, so a commit
/// of such a state alone would delete them.
pub async fn with_secrets(app: &S, root: &Path, tree: &str, base: &str) -> R<String> {
    let l = names(&git(root, &["ls-tree", "-r", "-z", base]).await?)?;
    let there: BTreeSet<String> =
        names(&git(root, &["ls-tree", "-r", "--name-only", "-z", tree]).await?)?
            .into_iter()
            .collect();
    let back: Vec<String> = l
        .iter()
        .filter_map(|x| {
            let (what, path) = x.split_once('\t')?;
            let mut w = what.split(' ');
            let (mode, _, id) = (w.next()?, w.next()?, w.next()?);
            (is_secret(Path::new(path)) && !there.contains(path))
                .then(|| format!("{mode},{id},{path}"))
        })
        .collect();
    if back.is_empty() {
        return Ok(tree.into());
    }
    let index = scratch(app, "index")?;
    git_index(root, &index.0, &["read-tree", tree]).await?;
    for some in back.chunks(200) {
        let mut a = vec!["update-index", "--add"];
        for x in some {
            a.extend(["--cacheinfo", x]);
        }
        git_index(root, &index.0, &a).await?;
    }
    Ok(git_index(root, &index.0, &["write-tree"])
        .await?
        .trim()
        .into())
}
/// One file in a state. A state that does not have it gives an empty text.
pub async fn text(root: &Path, tree: &str, path: &str, there: bool) -> R<String> {
    if !there {
        return Ok(String::new());
    }
    git(root, &["cat-file", "blob", &format!("{tree}:{path}")]).await
}
/// The bytes go straight into a file: text of a project is not always UTF-8.
async fn patch(app: &S, root: &Path, from: &str, to: &str) -> R<Scratch> {
    let file = scratch(app, "patch")?;
    let out = format!("--output={}", file.0.display());
    git(
        root,
        &[
            "diff",
            "--binary",
            "--full-index",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            &out,
            from,
            to,
        ],
    )
    .await?;
    Ok(file)
}

#[derive(Debug, PartialEq)]
pub enum Joined {
    /// The new state. The team copy is in it, but nobody knows it yet.
    Yes(String),
    Conflict(Vec<String>),
}
/// Puts the change of a task into the team copy, which begins at `head`. With `whole`, a file that both changed is taken as the
/// task has it. A check by `git apply --3way --check` says yes to conflicts, so only doing it tells.
pub async fn join(
    app: &S,
    team: &Path,
    head: &str,
    (from, to): (&str, &str),
    whole: bool,
) -> R<Joined> {
    reset(team, head).await?;
    if from == head {
        reset(team, to).await?;
        return Ok(Joined::Yes(to.into()));
    }
    let file = patch(app, team, from, to).await?;
    let name = file.0.display().to_string();
    let done = git(
        team,
        &["apply", "--3way", "--index", "--whitespace=nowarn", &name],
    )
    .await;
    let open = names(
        &git(
            team,
            &[
                "diff",
                "--name-only",
                "--diff-filter=U",
                "--no-renames",
                "-z",
            ],
        )
        .await?,
    )?;
    if open.is_empty() && done.is_ok() {
        let tree = git(team, &["write-tree"]).await?;
        return Ok(Joined::Yes(tree.trim().into()));
    }
    let files = if open.is_empty() {
        // It could not even be tried. Those that both changed are the reason.
        let (a, b) = tokio::try_join!(changed(team, from, head), changed(team, from, to))?;
        let a: BTreeSet<_> = a.into_iter().map(|c| c.path).collect();
        b.into_iter()
            .map(|c| c.path)
            .filter(|p| a.contains(p))
            .collect()
    } else {
        open
    };
    if !whole {
        reset(team, head).await?;
        return Ok(Joined::Conflict(files));
    }
    let tree = take_whole(app, team, head, (from, to), &files).await?;
    reset(team, &tree).await?;
    Ok(Joined::Yes(tree))
}
/// The state at `head` with the change of a task, where files that both changed are as the task has them.
async fn take_whole(
    app: &S,
    team: &Path,
    head: &str,
    (from, to): (&str, &str),
    conflicts: &[String],
) -> R<String> {
    // Only what does not collide is merged. The rest is copied from the state of the task.
    reset(team, head).await?;
    let all = changed(team, from, to).await?;
    let index = scratch(app, "index")?;
    git_index(team, &index.0, &["read-tree", head]).await?;
    let both: BTreeSet<_> = changed(team, from, head)
        .await?
        .into_iter()
        .map(|c| c.path)
        .collect();
    for c in all.iter() {
        if both.contains(&c.path) && !conflicts.contains(&c.path) {
            continue; // merged below
        }
        put(team, &index.0, to, &c.path).await?;
    }
    let first = git_index(team, &index.0, &["write-tree"])
        .await?
        .trim()
        .to_string();
    let rest: Vec<&str> = all
        .iter()
        .map(|c| c.path.as_str())
        .filter(|p| both.contains(*p) && !conflicts.iter().any(|c| c == p))
        .collect();
    if rest.is_empty() {
        return Ok(first);
    }
    reset(team, &first).await?;
    let file = scratch(app, "patch")?;
    let out = format!("--output={}", file.0.display());
    let mut a = vec![
        "--literal-pathspecs",
        "diff",
        "--binary",
        "--full-index",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        &out,
        from,
        to,
        "--",
    ];
    a.extend(rest);
    git(team, &a).await?;
    let name = file.0.display().to_string();
    git(
        team,
        &["apply", "--3way", "--index", "--whitespace=nowarn", &name],
    )
    .await?;
    Ok(git(team, &["write-tree"]).await?.trim().into())
}
/// Sets one file of an index to what it is in a state, or takes it out when it is not there.
async fn put(root: &Path, index: &Path, tree: &str, path: &str) -> R<()> {
    let a = ["--literal-pathspecs", "ls-tree", "-z", tree, "--", path];
    let line = git(root, &a).await?;
    let Some((about, _)) = line.trim_end_matches('\0').split_once('\t') else {
        git_index(root, index, &["update-index", "--force-remove", "--", path]).await?;
        return Ok(());
    };
    let mut p = about.split(' ');
    let (mode, id) = (p.next().unwrap_or(""), p.nth(1).unwrap_or(""));
    let about = format!("{mode},{id},{path}");
    git_index(
        root,
        index,
        &["update-index", "--add", "--cacheinfo", &about],
    )
    .await?;
    Ok(())
}

#[derive(Debug, PartialEq)]
pub enum Taken {
    Yes,
    /// It was in the folder already, because the engine was ended right after it.
    Before,
}
/// Puts the result into the folder of the person, without a commit. First a try, so that nothing is left half done.
pub async fn take(app: &S, folder: &Path, from: &str, to: &str) -> R<Taken> {
    let file = patch(app, folder, from, to).await?;
    let name = file.0.display().to_string();
    let apply = |more: &'static [&'static str]| {
        let mut a = vec!["apply", "--whitespace=nowarn"];
        a.extend(more);
        a.push(&name);
        async move { git(folder, &a).await }
    };
    if apply(&["--check"]).await.is_ok() {
        apply(&[]).await?;
        return Ok(Taken::Yes);
    }
    if apply(&["--check", "--reverse"]).await.is_ok() {
        return Ok(Taken::Before);
    }
    let here = state_of(app, folder, from).await?;
    let (mine, theirs) = tokio::try_join!(changed(folder, from, &here), changed(folder, from, to))?;
    let mine: BTreeSet<_> = mine.into_iter().map(|c| c.path).collect();
    let files: Vec<String> = theirs
        .into_iter()
        .map(|c| c.path)
        .filter(|p| mine.contains(p))
        .collect();
    Err(ApiError::new(
        409,
        format!(
            "Your folder was changed in the same places: {}. Commit or undo your changes there, then try again.",
            files.join(", ")
        ),
    )
    .code("folder_changed")
    .extra(serde_json::json!({ "files": files })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    struct Try {
        app: S,
        root: PathBuf,
        home: PathBuf,
    }
    impl Drop for Try {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.home);
        }
    }
    impl Try {
        async fn new() -> Self {
            let home = if cfg!(windows) {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp")
            } else {
                std::env::temp_dir()
            };
            let home = home.join(format!("eomara-join-{}", crate::db::new_id()));
            std::fs::create_dir_all(home.join("my shop")).unwrap();
            let home = tools::real(&home).unwrap();
            let mut cfg = crate::app::Config::from_env();
            cfg.data = home.join("data");
            let t = Self {
                app: App::in_memory(cfg).unwrap(),
                root: home.join("my shop"),
                home,
            };
            t.git(&["init", "-q"]).await;
            t.write("a.txt", "one\ntwo\nthree\nfour\nfive\nsix\nseven\n");
            t.write("schön und gut.txt", "x\n");
            t.write(".env", "SECRET=1\n");
            t.git(&["add", "-f", "--all"]).await;
            t.git(&[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.test",
                "commit",
                "-qm",
                "first",
            ])
            .await;
            t
        }
        async fn git(&self, a: &[&str]) -> String {
            git(&self.root, a).await.unwrap()
        }
        fn write(&self, p: &str, t: &str) {
            std::fs::write(self.root.join(p), t).unwrap();
        }
        /// A copy with some files changed, and the state that this makes.
        async fn task(&self, s: &Start, name: &str, files: &[(&str, Option<&[u8]>)]) -> String {
            let at = copy(&self.app, &self.root, name, &s.base, &s.tree)
                .await
                .unwrap();
            for (p, t) in files {
                match t {
                    Some(t) => std::fs::write(at.join(p), t).unwrap(),
                    None => std::fs::remove_file(at.join(p)).unwrap(),
                }
            }
            capture(&self.app, &at, &s.tree).await.unwrap()
        }
        async fn paths(&self, from: &str, to: &str) -> Vec<String> {
            let l = changed(&self.root, from, to).await.unwrap();
            l.into_iter().map(|c| c.path).collect()
        }
    }
    const A: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\n";
    #[tokio::test]
    async fn a_snapshot_has_unsaved_work_and_no_secrets() {
        let t = Try::new().await;
        t.write("a.txt", "mine\n");
        t.write("new file.txt", "new\n");
        t.write("id_rsa", "KEY");
        std::fs::remove_file(t.root.join("schön und gut.txt")).unwrap();
        let status = t.git(&["status", "--porcelain"]).await;
        let s = snapshot(&t.app, &t.root, true, false).await.unwrap();
        let head = format!("{}^{{tree}}", s.base);
        assert_eq!(
            t.paths(&head, &s.tree).await,
            [".env", "a.txt", "new file.txt", "schön und gut.txt"]
        );
        let without = snapshot(&t.app, &t.root, false, true).await.unwrap();
        assert!(t.paths(&head, &without.tree).await.is_empty());
        // Nothing in the folder or in its index has moved, and there is no new commit.
        assert_eq!(t.git(&["status", "--porcelain"]).await, status);
        assert_eq!(t.git(&["rev-list", "--all", "--count"]).await.trim(), "1");
        // The copy has no secrets, a new one is not taken over, and the project keeps its own.
        let to = t
            .task(
                &s,
                "one",
                &[("id_rsa", Some(b"KEY2")), ("b.txt", Some(b"b"))],
            )
            .await;
        assert!(!work::copies(&t.app.cfg.data).join("one/.env").exists());
        assert_eq!(t.paths(&s.tree, &to).await, ["b.txt"]);
        assert_eq!(
            take(&t.app, &t.root, &s.tree, &to).await.unwrap(),
            Taken::Yes
        );
        assert!(t.root.join(".env").exists() && t.root.join("b.txt").exists());
        assert_eq!(
            std::fs::read_to_string(t.root.join("id_rsa")).unwrap(),
            "KEY"
        );
        assert_eq!(
            take(&t.app, &t.root, &s.tree, &to).await.unwrap(),
            Taken::Before
        );
    }
    #[tokio::test]
    async fn changes_are_put_together_or_left_out_as_a_whole() {
        let t = Try::new().await;
        let s = snapshot(&t.app, &t.root, true, false).await.unwrap();
        let team = copy(&t.app, &t.root, "team", &s.base, &s.tree)
            .await
            .unwrap();
        let binary: &[u8] = &[0, 159, 146, 150, 0, 255];
        let latin: &[u8] = b"caf\xe9\n";
        let first = t
            .task(
                &s,
                "one",
                &[
                    ("a.txt", Some(A.replace("one", "1").as_bytes())),
                    ("p.bin", Some(binary)),
                    ("latin.txt", Some(latin)),
                ],
            )
            .await;
        let second = t
            .task(
                &s,
                "two",
                &[
                    ("a.txt", Some(A.replace("seven", "7").as_bytes())),
                    ("schön und gut.txt", None),
                ],
            )
            .await;
        let third = t
            .task(
                &s,
                "three",
                &[
                    ("a.txt", Some(A.replace("one", "eins").as_bytes())),
                    ("c.txt", Some(b"c")),
                ],
            )
            .await;
        let mut head = s.tree.clone();
        for to in [&first, &second] {
            let Joined::Yes(new) = join(&t.app, &team, &head, (&s.tree, to), false)
                .await
                .unwrap()
            else {
                panic!("it fits")
            };
            head = new;
        }
        let there = |p: &str| std::fs::read(team.join(p));
        assert_eq!(there("p.bin").unwrap(), binary);
        // Git for Windows writes other ends of lines. The byte that is no UTF-8 must stay.
        let mut one = there("latin.txt").unwrap();
        one.retain(|b| *b != b'\r');
        assert_eq!(one, latin);
        assert!(there("schön und gut.txt").is_err());
        let both = A.replace("one", "1").replace("seven", "7");
        let text = String::from_utf8(there("a.txt").unwrap()).unwrap();
        assert_eq!(text.replace("\r\n", "\n"), both);
        // The same line: nothing of it stays, also not the file that would have fitted.
        let r = join(&t.app, &team, &head, (&s.tree, &third), false)
            .await
            .unwrap();
        assert_eq!(r, Joined::Conflict(vec!["a.txt".into()]));
        assert!(there("c.txt").is_err());
        assert_eq!(capture(&t.app, &team, &head).await.unwrap(), head);
        // The person can say that the version of the task counts.
        let Joined::Yes(new) = join(&t.app, &team, &head, (&s.tree, &third), true)
            .await
            .unwrap()
        else {
            panic!("it was told to")
        };
        assert_eq!(t.paths(&head, &new).await, ["a.txt", "c.txt"]);
        let text = String::from_utf8(there("a.txt").unwrap()).unwrap();
        assert_eq!(text.replace("\r\n", "\n"), A.replace("one", "eins"));
        assert_eq!(t.git(&["rev-list", "--all", "--count"]).await.trim(), "1");
    }
    #[tokio::test]
    async fn states_live_through_git_gc() {
        let t = Try::new().await;
        let s = snapshot(&t.app, &t.root, true, false).await.unwrap();
        let to = t.task(&s, "one", &[("b.txt", Some(b"b"))]).await;
        keep(&t.root, "T", "card-1", &to).await.unwrap();
        work::remove(
            &t.app,
            &t.root,
            &tools::real(work::copies(&t.app.cfg.data).join("one")).unwrap(),
            "",
        )
        .await
        .unwrap();
        t.git(&["gc", "-q", "--prune=now"]).await;
        assert!(exists(&t.root, &to).await && !exists(&t.root, &s.tree).await);
        forget(&t.root, "T").await.unwrap();
        t.git(&["gc", "-q", "--prune=now"]).await;
        assert!(!exists(&t.root, &to).await);
    }
    #[tokio::test]
    async fn a_folder_with_other_changes_is_not_touched() {
        let t = Try::new().await;
        let s = snapshot(&t.app, &t.root, true, false).await.unwrap();
        let to = t
            .task(
                &s,
                "one",
                &[("a.txt", Some(b"new\n")), ("b.txt", Some(b"b"))],
            )
            .await;
        t.write("a.txt", "mine\n");
        let e = take(&t.app, &t.root, &s.tree, &to).await.unwrap_err();
        assert_eq!(
            (e.code, e.extra.unwrap()["files"].clone()),
            (Some("folder_changed"), serde_json::json!(["a.txt"]))
        );
        assert!(!t.root.join("b.txt").exists());
    }
}
