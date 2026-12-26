//! After a round: a branch with one commit for each task, and what held the team up.
use super::{Card, J, Team, cards, digest_now, join, shown, team_of, tell, touched};
use crate::{
    app::S,
    auth::User,
    err::{ApiError, R, bad},
    http::Body,
    tools, work,
};
use axum::{
    Json,
    extract::{Path as Part, State},
};
use serde_json::{Value, json};
use std::path::Path;

/// One commit that would be made: its words, the state, and how many files it changes.
struct Step {
    n: Option<usize>,
    message: String,
    tree: String,
    files: usize,
}
struct Plan {
    base: String,
    steps: Vec<Step>,
}
/// The commits from the start of the team to its result. Each has the state right after its task was put together with the rest.
async fn steps(app: &S, t: &Team, root: &Path) -> R<Plan> {
    let (Some(base), Some(start), Some(end)) = (&t.base, &t.start_tree, &t.team_tree) else {
        return Err(bad("There is no result yet.").code("nothing"));
    };
    // After the result was taken, a new round begins with the folder. What came before is there already.
    let fresh = app.db.int(
        "SELECT COALESCE(MAX(id),0) FROM team_events WHERE team_id=?1 AND kind='fresh'",
        [&t.id],
    )?;
    let order = app.db.rows(
        "SELECT card_id AS id, MAX(id) AS at FROM team_events WHERE team_id=?1 AND kind='done' AND id>?2 GROUP BY card_id ORDER BY at",
        (&t.id, fresh),
    )?;
    let all = cards(app, &t.id)?;
    let mut out = vec![];
    let mut before = git(root, &["rev-parse", &format!("{base}^{{tree}}")]).await?;
    let first = join::with_secrets(app, root, start, base).await?;
    if first != before {
        out.push(Step {
            n: None,
            message: "Changes from before".into(),
            files: join::changed(root, &before, &first).await?.len(),
            tree: first.clone(),
        });
        before = first;
    }
    let done: Vec<&Card> = order
        .iter()
        .filter_map(|o| all.iter().find(|c| o["id"] == c.id.as_str()))
        .filter(|c| c.state == "done")
        .collect();
    for c in done {
        let Some(tree) = &c.joined_tree else { continue };
        if !join::exists(root, tree).await {
            // It goes into the commit of the task after it, so nothing is lost.
            continue;
        }
        let tree = join::with_secrets(app, root, tree, base).await?;
        if tree == before {
            continue;
        }
        out.push(Step {
            n: Some(c.n),
            message: c.title.clone(),
            files: join::changed(root, &before, &tree).await?.len(),
            tree: tree.clone(),
        });
        before = tree;
    }
    // The last commit is the result that the person saw, whatever happened on the way.
    let end = join::with_secrets(app, root, end, base).await?;
    if end != before {
        out.push(Step {
            n: None,
            message: super::plan::title_of(&t.goal),
            files: join::changed(root, &before, &end).await?.len(),
            tree: end,
        });
    }
    if out
        .iter()
        .all(|s| s.n.is_none() && s.message == "Changes from before")
    {
        return Err(
            bad("The team changed no file, so there is nothing for a branch.").code("nothing"),
        );
    }
    Ok(Plan {
        base: base.clone(),
        steps: out,
    })
}
async fn git(root: &Path, a: &[&str]) -> R<String> {
    Ok(tools::git(root, a).await?.trim().to_string())
}
/// A name for a branch from the words of the team, that no branch has.
async fn free_name(root: &Path, t: &Team) -> String {
    let mut slug = String::new();
    for c in t.name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= 40 {
            // No half word at the end.
            if let Some((words, _)) = slug.rsplit_once('-') {
                slug.truncate(words.len());
            }
            break;
        }
    }
    let slug = match slug.trim_end_matches('-') {
        "" => "team",
        s => s,
    };
    let name = format!("eomara/{slug}");
    for i in 1..100 {
        let n = if i == 1 {
            name.clone()
        } else {
            format!("{name}-{i}")
        };
        if !taken(root, &n).await {
            return n;
        }
    }
    format!("{name}-{}", &t.id[t.id.len().saturating_sub(8)..])
}
async fn taken(root: &Path, name: &str) -> bool {
    let full = format!("refs/heads/{name}");
    git(root, &["rev-parse", "--verify", "--quiet", &full])
        .await
        .is_ok()
}
fn ended(t: &Team) -> R<()> {
    if t.open() || !["finished", "taken", "stopped"].contains(&t.state.as_str()) {
        return Err(ApiError::new(
            409,
            "The team still works. A branch can be made when the round has ended.",
        )
        .code("working"));
    }
    Ok(())
}
/// What would be made. Nothing is written into the branches.
pub async fn look(State(app): State<S>, u: User, Part(id): Part<String>) -> J {
    let t = team_of(&app, &u.id, &id)?;
    ended(&t)?;
    let root = tools::folder(&app, &u.id, &t.folder)?.root;
    let p = steps(&app, &t, &root).await?;
    let [name, email] = work::identity(&root).await?;
    let word = |x: &str| x.split_once('=').map_or("", |x| x.1).to_string();
    Ok(Json(json!({
        "name": free_name(&root, &t).await, "author": format!("{} <{}>", word(&name), word(&email)), "digest": digest_now(&t),
        "commits": p.steps.iter().map(|s| json!({ "n": s.n, "message": s.message, "files": s.files })).collect::<Vec<_>>(),
    })))
}
/// Makes the branch with the words that the person confirmed. The folder, its branch and its index stay as they are.
pub async fn make(State(app): State<S>, u: User, Part(id): Part<String>, b: Body) -> J {
    let t = team_of(&app, &u.id, &id)?;
    ended(&t)?;
    let f = tools::folder(&app, &u.id, &t.folder)?;
    if !f.writable {
        return Err(
            bad("This folder is read only. Allow changes on the Folders page.").code("read_only"),
        );
    }
    if t.team_tree.is_none() || b.0["digest"] != digest_now(&t) {
        return Err(ApiError::new(
            409,
            "The result has changed since you looked at it. Look at it again.",
        )
        .code("stale_change"));
    }
    let live = app.teams.of(&id);
    let _one = live.join.lock().await;
    let root = &f.root;
    let name = b.str("name").trim().to_string();
    let good = !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('-')
        && git(root, &["check-ref-format", &format!("refs/heads/{name}")])
            .await
            .is_ok();
    if !good {
        return Err(bad("Git does not allow this name for a branch."));
    }
    if taken(root, &name).await {
        return Err(ApiError::new(409, "There is a branch with this name already.").code("exists"));
    }
    let p = steps(&app, &t, root).await?;
    let words: Vec<String> = match b.0["messages"].as_array() {
        Some(l) => l
            .iter()
            .map(|m| m.as_str().unwrap_or("").trim().to_string())
            .collect(),
        None => p.steps.iter().map(|s| s.message.clone()).collect(),
    };
    if words.len() != p.steps.len() || words.iter().any(|m| m.is_empty() || m.len() > 5000) {
        return Err(bad("Write a message for each commit."));
    }
    let [who, email] = work::identity(root).await?;
    let mut at = p.base.clone();
    for (s, m) in p.steps.iter().zip(&words) {
        at = git(
            root,
            &[
                "-c",
                &who,
                "-c",
                &email,
                "commit-tree",
                "--no-gpg-sign",
                &s.tree,
                "-p",
                &at,
                "-m",
                m,
            ],
        )
        .await?;
    }
    // The empty value says: only if there is still no such branch.
    git(
        root,
        &["update-ref", &format!("refs/heads/{name}"), &at, ""],
    )
    .await?;
    let n = p.steps.len();
    let text = format!(
        "You made the branch {name} with {n} commit{}",
        if n == 1 { "" } else { "s" }
    );
    tell(&app, &id, None, "branch", &text);
    app.audit(&u.id, "team.branch", Some(&t.kind), None, Some(&id));
    touched(&app, &id)?;
    let Json(mut v) = shown(&app, &u, &id)?;
    v["branch"] = json!({ "name": name, "commits": n });
    Ok(Json(v))
}

/// A time in words, for a list that nobody needs to the second.
fn long(seconds: i64) -> String {
    let some = |n: i64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match seconds {
        ..60 => some(seconds.max(1), "second"),
        60..5400 => some((seconds + 30) / 60, "minute"),
        _ => some((seconds + 1800) / 3600, "hour"),
    }
}
/// What held a round up, in short sentences: waiting for the person, corrections, conflicts. Empty when nothing did.
pub fn held(app: &S, t: &Team, all: &[Card]) -> R<Vec<String>> {
    let events = app.db.rows(
        "SELECT card_id,kind,time FROM team_events WHERE team_id=?1 AND id>COALESCE((SELECT MAX(id) FROM team_events WHERE team_id=?1 AND kind IN ('round','fresh')),0) ORDER BY id",
        [&t.id],
    )?;
    let at =
        |e: &Value| chrono::DateTime::parse_from_rfc3339(e["time"].as_str().unwrap_or("")).ok();
    // From the moment that something waits until the next thing happens to it. Two that wait at once count once.
    let mut waits: Vec<(i64, i64)> = vec![];
    for (i, e) in events.iter().enumerate() {
        if !matches!(e["kind"].as_str(), Some("review" | "stuck" | "pause")) {
            continue;
        }
        let next = events[i + 1..]
            .iter()
            .find(|n| n["card_id"] == e["card_id"] || e["kind"] == "pause");
        if let (Some(a), Some(b)) = (at(e), next.and_then(at)) {
            waits.push((a.timestamp(), b.timestamp()));
        }
    }
    waits.sort_unstable();
    let (mut waited, mut until) = (0, i64::MIN);
    for (a, b) in waits {
        waited += (b - a.max(until)).max(0);
        until = until.max(b);
    }
    let of: Vec<&Card> = all.iter().filter(|c| c.round == Some(t.round)).collect();
    let asked = app.db.int(
        "SELECT COUNT(*) FROM run_steps s JOIN runs r ON r.id=s.run_id JOIN cards c ON c.id=r.card_id WHERE c.team_id=?1 AND c.round=?2 AND s.decision IN ('approved','rejected')",
        (&t.id, t.round),
    )?;
    let fixes = of.iter().filter(|c| c.fixes > 0).count();
    let again = of.iter().filter(|c| c.conflicts > 0).count();
    let tasks = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 task {one}")
        } else {
            format!("{n} tasks {many}")
        }
    };
    let mut out = vec![];
    if waited >= 30 {
        out.push(format!("The team waited {} for you", long(waited)));
    }
    if asked > 0 {
        out.push(format!(
            "Agents asked you {asked} time{}",
            if asked == 1 { "" } else { "s" }
        ));
    }
    if fixes > 0 {
        out.push(format!(
            "{} after a check",
            tasks(fixes, "was corrected", "were corrected")
        ));
    }
    if again > 0 {
        out.push(format!(
            "{} because of the work of another one",
            tasks(again, "was done again", "were done again")
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn times_are_said_roughly() {
        assert_eq!(
            [0, 59, 60, 100, 3000, 5400, 90_000].map(super::long),
            [
                "1 second",
                "59 seconds",
                "1 minute",
                "2 minutes",
                "50 minutes",
                "2 hours",
                "25 hours"
            ]
        );
    }
}
