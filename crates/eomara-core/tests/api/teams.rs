//! Teams of agents, through the API: from a list of tasks to the result in the folder.
use super::runs::{apart, with_cloud};
use super::*;

/// What the fake model does for a task: the files that it writes, and then its answer.
#[derive(Clone)]
pub struct Does {
    /// Words that only this task has.
    of: &'static str,
    writes: Vec<(&'static str, &'static str)>,
    says: &'static str,
}
pub fn does(of: &'static str, writes: &[(&'static str, &'static str)], says: &'static str) -> Does {
    Does {
        of,
        writes: writes.to_vec(),
        says,
    }
}
/// The first message with the task, without what the engine says about the other ones.
pub fn asked_for(b: &Value) -> String {
    b["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|m| m["role"] == "user")
        .and_then(|m| m["content"].as_str())
        .unwrap_or("")
        .to_string()
}
pub fn plays(t: &T, l: Vec<Does>) {
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        let first = asked_for(b);
        let task = first
            .split("You are one of several agents")
            .next()
            .unwrap_or("");
        let d = l.iter().find(|d| task.contains(d.of))?;
        let done = b["messages"]
            .as_array()?
            .iter()
            .filter(|m| m["role"] == "tool")
            .count();
        Some(match d.writes.get(done) {
            Some((p, text)) => {
                // The fake one waits before each word, so that a test can look in between.
                let c = call("write_file", json!({ "path": p, "content": text }));
                json!({ "content": "I write it", "tool_calls": c["tool_calls"] })
            }
            None => json!({ "content": d.says }),
        })
    }));
}
/// The requests of one task that the model got.
pub fn heard(t: &T, of: &str) -> Vec<String> {
    let l = t.f.asked.lock().unwrap();
    l.iter()
        .map(asked_for)
        .filter(|a| {
            a.split("You are one of several agents")
                .next()
                .unwrap_or("")
                .contains(of)
        })
        .collect()
}
pub fn team_path(v: &Value) -> String {
    format!("/api/teams/{}", v["id"].as_str().unwrap())
}
pub fn card(v: &Value, n: u64) -> Value {
    v["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["n"] == n)
        .unwrap()
        .clone()
}
fn states(v: &Value) -> Vec<String> {
    v["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["state"].as_str().unwrap().to_string())
        .collect()
}
impl T {
    pub async fn team(&self, f: &Value, tasks: Value, options: Value) -> (String, Value) {
        let mut o = json!({ "mode": "edits" });
        for (k, v) in options.as_object().unwrap() {
            o[k] = v.clone();
        }
        let v = self.ok("POST", "/api/teams", json!({ "folder": f, "goal": "Build a shop", "kind": "own", "tasks": tasks, "options": o, "start": true })).await;
        (team_path(&v), v)
    }
    pub async fn ends(&self, p: &str, state: &str) -> Value {
        self.until(p, |v| v["state"] == state).await
    }
    async fn allow_cloud(&self, f: &Value) {
        with_cloud(self).await;
        let p = format!("/api/workspace/folders/{}", f.as_str().unwrap());
        self.ok("PATCH", &p, json!({ "cloud_allowed": true })).await;
    }
    async fn take(&self, p: &str, v: &Value) -> Value {
        self.ok(
            "POST",
            &format!("{p}/take"),
            json!({ "digest": v["digest"] }),
        )
        .await
    }
}
fn trees(d: &Dir) -> usize {
    git_in(&d.0, &["worktree", "list"]).lines().count()
}

#[tokio::test]
async fn a_team_works_in_copies_and_the_person_takes_the_result() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    std::fs::write(d.0.join("mine.txt"), "not committed\n").unwrap();
    plays(
        &t,
        vec![
            does(
                "Make the form",
                &[("form.txt", "form\n")],
                "I made the form.",
            ),
            does("Test the form", &[("test.txt", "test\n")], "I tested it."),
        ],
    );
    let v = t.ok("POST", "/api/teams", json!({ "folder": f, "goal": "Make the form\nwith a button", "options": { "mode": "edits" } })).await;
    let p = team_path(&v);
    // Nothing begins before the person says so.
    assert_eq!(
        (
            v["state"].as_str(),
            v["kind"].as_str(),
            v["cards"].as_array().unwrap().len()
        ),
        (Some("ready"), Some("pair"), 2)
    );
    assert_eq!(
        (card(&v, 2)["needs"].clone(), card(&v, 2)["says"].clone()),
        (json!([1]), json!("After 1"))
    );
    assert_eq!(trees(&d), 1);
    let q = format!("{p}/cards/2");
    t.ok(
        "PATCH",
        &q,
        json!({ "title": "Test the form", "detail": "" }),
    )
    .await;
    t.ok("POST", &format!("{p}/start"), json!({})).await;
    let v = t.ends(&p, "finished").await;
    assert_eq!(states(&v), ["done", "done"]);
    assert_eq!(
        (&v["done"], &v["all"], &v["changed"], &v["tokens"]["used"]),
        (&json!(2), &json!(2), &json!(true), &json!(48))
    );
    assert_eq!(
        card(&v, 1)["files"],
        json!([{ "path": "form.txt", "state": "new", "added": 1, "removed": 0 }])
    );
    // The second task began with the work of the first one, and heard about it.
    let h = &heard(&t, "Test the form")[0];
    assert!(
        h.contains("Task 1, “Make the form”, is done")
            && h.contains("It changed: form.txt.")
            && h.contains("I made the form."),
        "{h}"
    );
    // Up to here the folder is as it was: no file, no commit, no branch, nothing staged.
    assert!(!d.0.join("form.txt").exists());
    assert_eq!(
        git_in(&d.0, &["status", "--porcelain"]).trim(),
        "?? .env
?? mine.txt"
    );
    assert_eq!(
        (
            git_in(&d.0, &["rev-list", "--all", "--count"]).trim(),
            trees(&d)
        ),
        ("1", 1)
    );
    let c = t.ok("GET", &format!("{p}/changes"), Value::Null).await;
    let names: Vec<&str> = c["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["form.txt", "test.txt"]);
    assert!(c["diff"].as_str().unwrap().contains("+form"));
    // Only what the person saw can be taken.
    let old = t
        .call("POST", &format!("{p}/take"), json!({ "digest": "x" }))
        .await;
    assert_eq!((old.0, old.1["code"].as_str()), (409, Some("stale_change")));
    let v = t.take(&p, &c).await;
    assert_eq!(
        (v["state"].as_str(), v["changed"].as_bool()),
        (Some("taken"), Some(false))
    );
    assert!(
        d.0.join("form.txt").exists()
            && d.0.join("test.txt").exists()
            && d.0.join("mine.txt").exists()
    );
    assert_eq!(git_in(&d.0, &["rev-list", "--all", "--count"]).trim(), "1");
    // Single tasks and their list know nothing of it, and the person was told once.
    assert_eq!(
        t.ok("GET", "/api/agent/runs", Value::Null).await["runs"],
        json!([])
    );
    let n = t.ok("GET", "/api/notifications", Value::Null).await;
    let l = n["notifications"].as_array().unwrap();
    assert_eq!(
        l.iter().filter(|n| n["resource_type"] == "team").count(),
        1,
        "{l:?}"
    );
    t.ok("DELETE", &p, Value::Null).await;
    assert_eq!(git_in(&d.0, &["for-each-ref", "refs/eomara"]).trim(), "");
    assert_eq!(t.call("GET", &p, Value::Null).await.0, 404);
}
#[tokio::test]
async fn cloud_tasks_work_side_by_side_and_local_ones_in_turn() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    t.allow_cloud(&f).await;
    *t.f.delay.lock().unwrap() = 250;
    plays(
        &t,
        vec![
            does("Task A", &[("a1.txt", "a")], "A"),
            does("Task B", &[("b1.txt", "b")], "B"),
            does("Task C", &[("c1.txt", "c")], "C"),
        ],
    );
    let (p, v) = t
        .team(
            &f,
            json!(["Task A", "Task B", "Task C"]),
            json!({ "model": "openai/gpt-test", "at_once": 2 }),
        )
        .await;
    assert_eq!(v["tokens"]["most"], 1_800_000);
    let v = t.until(&p, |v| v["places"]["used"] == 2).await;
    assert_eq!(
        (card(&v, 3)["state"].as_str(), &v["places"]["of"]),
        (Some("todo"), &json!(2))
    );
    let v = t.ends(&p, "finished").await;
    t.take(&p, &v).await;
    assert!(
        ["a1.txt", "b1.txt", "c1.txt"]
            .iter()
            .all(|x| d.0.join(x).exists())
    );
    // The local model has one place.
    let (p, _) = t.team(&f, json!(["Task A", "Task B"]), json!({})).await;
    let mut most = 0;
    loop {
        let v = t.ok("GET", &p, Value::Null).await;
        most = most.max(v["places"]["used"].as_i64().unwrap());
        if v["state"] == "finished" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(most, 1);
}
#[tokio::test]
async fn the_same_lines_are_done_again_and_then_the_person_decides() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    t.allow_cloud(&f).await;
    *t.f.delay.lock().unwrap() = 100;
    plays(
        &t,
        vec![
            does("Task A", &[("same.txt", "from A\n")], "A"),
            does("Task B", &[("same.txt", "from B\n")], "B"),
            does("Task C", &[("same.txt", "from C\n")], "C"),
        ],
    );
    let (p, _) = t
        .team(
            &f,
            json!(["Task A", "Task B"]),
            json!({ "model": "openai/gpt-test" }),
        )
        .await;
    let v = t.ends(&p, "finished").await;
    // The slower one did it again on the new state, and knew its earlier change.
    let again: Vec<String> = ["Task A", "Task B"]
        .iter()
        .flat_map(|x| heard(&t, x))
        .filter(|h| h.contains("another task changed the same lines"))
        .collect();
    assert!(!again.is_empty() && again[0].contains("+from"), "{v}");
    assert_eq!(
        v["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["tries"].as_i64().unwrap())
            .sum::<i64>(),
        3
    );
    // Twice in a row is for the person: one looks at each task, so both wait with their old start.
    let (p, _) = {
        t.ok("DELETE", &p, Value::Null).await;
        t.team(
            &f,
            json!(["Task A", "Task B"]),
            json!({ "model": "openai/gpt-test", "look": true }),
        )
        .await
    };
    let v = t.until(&p, |v| v["needs_you"] == 2).await;
    let id = p.rsplit('/').next().unwrap();
    t.app
        .db
        .exec("UPDATE cards SET conflicts=1 WHERE team_id=?1", [id])
        .unwrap();
    for n in [1, 2] {
        let c = card(&v, n);
        t.ok(
            "POST",
            &format!("{p}/cards/{n}/accept"),
            json!({ "digest": c["digest"] }),
        )
        .await;
        if n == 1 {
            t.until(&p, |v| card(v, 1)["state"] == "done").await;
        }
    }
    let v = t.until(&p, |v| card(v, 2)["state"] == "stuck").await;
    let c = card(&v, 2);
    assert_eq!(
        (c["why_code"].as_str(), c["says"].as_str()),
        (
            Some("conflict"),
            Some("Another task changed the same lines in same.txt.")
        )
    );
    t.ok(
        "POST",
        &format!("{p}/cards/2/accept"),
        json!({ "digest": c["digest"], "whole": true }),
    )
    .await;
    let v = t.ends(&p, "finished").await;
    t.take(&p, &v).await;
    assert_eq!(
        std::fs::read_to_string(d.0.join("same.txt"))
            .unwrap()
            .trim(),
        "from B"
    );
}
#[tokio::test]
async fn a_question_waits_a_day_and_gives_its_place_away() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(
        &t,
        vec![
            does("Task A", &[("package.json", "{}")], "A"),
            does("Task B", &[("b1.txt", "b")], "B"),
        ],
    );
    let (p, _) = t.team(&f, json!(["Task A", "Task B"]), json!({})).await;
    // The second one is done while the first one waits.
    let v = t
        .until(&p, |v| {
            card(v, 2)["state"] == "done" && card(v, 1)["column"] == "needs"
        })
        .await;
    let c = card(&v, 1);
    assert_eq!(
        (&c["says"], &v["needs_you"], &v["says"]),
        (
            &json!("Asks you: Writes package.json"),
            &json!(1),
            &json!("“Task A” needs you.")
        )
    );
    let end =
        chrono::DateTime::parse_from_rfc3339(c["asks"]["expires_at"].as_str().unwrap()).unwrap();
    assert!((end.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_hours() >= 23);
    let all = t.ok("GET", "/api/needs-you", Value::Null).await;
    assert_eq!(
        (
            &all["count"],
            &all["items"][0]["card"],
            &all["items"][0]["says"]
        ),
        (&json!(1), &json!(1), &json!("Writes package.json"))
    );
    let run = format!("/api/agent/runs/{}", c["run_id"].as_str().unwrap());
    // The single routes do not touch the work of a team.
    for (m, path, b) in [
        ("POST", format!("{run}/bring"), json!({})),
        ("DELETE", format!("{run}/worktree"), json!({})),
        (
            "POST",
            "/api/changes/stage".into(),
            json!({ "run": c["run_id"], "paths": ["a.txt"] }),
        ),
        (
            "POST",
            "/api/changes/commit".into(),
            json!({ "run": c["run_id"], "message": "x" }),
        ),
        (
            "POST",
            "/api/agent/runs".into(),
            json!({ "agent": "engineer", "goal": "x", "parent": c["run_id"] }),
        ),
    ] {
        let r = t.call(m, &path, b).await;
        assert_eq!(
            (r.0, r.1["code"].as_str()),
            (409, Some("of_a_team")),
            "{path}: {}",
            r.1
        );
    }
    let yes = json!({ "approved": true, "action_digest": c["asks"]["action_digest"] });
    t.ok(
        "POST",
        &format!("{run}/approvals/{}", c["asks"]["step_id"].as_str().unwrap()),
        yes,
    )
    .await;
    // A file that names packages is looked at once more before it joins.
    let v = t.until(&p, |v| card(v, 1)["state"] == "review").await;
    let c = card(&v, 1);
    assert_eq!(c["why_code"], "programs");
    let bad = t
        .call(
            "POST",
            &format!("{p}/cards/1/accept"),
            json!({ "digest": "other" }),
        )
        .await;
    assert_eq!((bad.0, bad.1["code"].as_str()), (409, Some("stale_change")));
    t.ok(
        "POST",
        &format!("{p}/cards/1/accept"),
        json!({ "digest": c["digest"] }),
    )
    .await;
    t.ends(&p, "finished").await;
}
#[tokio::test]
async fn pause_stop_and_a_restart_lose_nothing() {
    let (t, at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.delay.lock().unwrap() = 150;
    plays(
        &t,
        vec![
            does("Task A", &[("a1.txt", "a"), ("a2.txt", "a")], "A"),
            does("Task B", &[("b1.txt", "b")], "B"),
        ],
    );
    let (p, _) = t.team(&f, json!(["Task A", "Task B"]), json!({})).await;
    t.until(&p, |v| card(v, 1)["steps"] == 1).await;
    // Pause: the task at work goes to its end, and no other one begins.
    t.ok("POST", &format!("{p}/pause"), json!({})).await;
    let v = t.until(&p, |v| card(v, 1)["state"] == "checking").await;
    assert_eq!(
        (v["state"].as_str(), card(&v, 2)["state"].as_str()),
        (Some("paused"), Some("todo"))
    );
    t.ok("POST", &format!("{p}/start"), json!({})).await;
    t.until(&p, |v| {
        card(v, 2)["state"] == "working" && card(v, 2)["steps"] == 1
    })
    .await;
    *t.f.delay.lock().unwrap() = 400;
    // Stop: at once, and the copy keeps what was done.
    let v = t.ok("POST", &format!("{p}/stop"), json!({})).await;
    assert_eq!(
        (v["state"].as_str(), card(&v, 2)["state"].as_str()),
        (Some("stopped"), Some("todo"))
    );
    assert_eq!(trees(&d), 3);
    let one = json!({ "folder": f, "goal": "x", "options": { "mode": "edits" }, "start": true });
    t.ok("POST", &format!("{p}/start"), json!({})).await;
    let r = t.call("POST", "/api/teams", one).await;
    assert_eq!((r.0, r.1["code"].as_str()), (409, Some("team_there")));
    t.until(&p, |v| card(v, 2)["state"] == "working").await;
    // The engine ends. After its start the team waits, and goes on when the person says so.
    eomara_core::teams::after_a_restart(&t.app.db).unwrap();
    t.app.runs.cancel_all();
    let v = t.ok("GET", &p, Value::Null).await;
    assert_eq!(
        (
            v["state"].as_str(),
            v["why_code"].as_str(),
            card(&v, 2)["state"].as_str()
        ),
        (Some("paused"), Some("restart"), Some("todo"))
    );
    t.ok("POST", &format!("{p}/start"), json!({})).await;
    let v = t.ends(&p, "finished").await;
    assert!(
        heard(&t, "Task B")
            .last()
            .unwrap()
            .contains("Your changes are in the folder already: b1.txt (new)")
    );
    t.take(&p, &v).await;
    assert!(d.0.join("a2.txt").exists() && d.0.join("b1.txt").exists());
    assert_eq!(
        std::fs::read_dir(eomara_core::work::copies(&at.0.join("data")))
            .unwrap()
            .count(),
        0
    );
}
#[tokio::test]
async fn trouble_of_a_model_pauses_the_team_and_not_each_task() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    t.allow_cloud(&f).await;
    let status = std::sync::Arc::new(Mutex::new(401));
    let s = status.clone();
    *t.f.script.lock().unwrap() = Some(Box::new(move |_| match *s.lock().unwrap() {
        0 => Some(json!({ "content": "Done" })),
        n => Some(json!({ "status": n })),
    }));
    let (p, _) = t
        .team(
            &f,
            json!(["Task A", "Task B"]),
            json!({ "model": "openai/gpt-test" }),
        )
        .await;
    let v = t.ends(&p, "paused").await;
    assert_eq!(v["why_code"], "provider_key");
    let v = t.until(&p, |v| states(v) == ["todo", "todo"]).await;
    assert_eq!(v["needs_you"], 0);
    *status.lock().unwrap() = 0;
    t.ok("POST", &format!("{p}/start"), json!({})).await;
    t.ends(&p, "finished").await;
    // The limit for tokens stops the work, and more of them let it go on.
    let (p, _) = t
        .team(
            &f,
            json!(["Task A", "Task B"]),
            json!({ "model": "openai/gpt-test", "at_once": 1, "tokens": 10 }),
        )
        .await;
    let v = t.ends(&p, "paused").await;
    assert_eq!(
        (v["why_code"].as_str(), v["tokens"]["used"].as_i64()),
        (Some("tokens"), Some(12))
    );
    let r = t.call("POST", &format!("{p}/start"), json!({})).await;
    assert_eq!((r.0, r.1["code"].as_str()), (400, Some("tokens")));
    t.ok("PATCH", &p, json!({ "options": { "tokens": 1000 } }))
        .await;
    t.ok("POST", &format!("{p}/start"), json!({})).await;
    t.ends(&p, "finished").await;
}
#[tokio::test]
async fn a_stuck_task_has_a_way_on() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let looped = std::sync::Arc::new(Mutex::new(true));
    let l = looped.clone();
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        (asked_for(b).starts_with("Task A") && *l.lock().unwrap())
            .then(|| call("list_files", json!({})))
    }));
    let (p, _) = t
        .team(
            &f,
            json!(["Task A", "Task B (after 1)", "Task C (after 1)"]),
            json!({}),
        )
        .await;
    let v = t.until(&p, |v| card(v, 1)["state"] == "stuck").await;
    assert_eq!(
        (card(&v, 1)["why_code"].as_str(), v["state"].as_str()),
        (Some("loop"), Some("running"))
    );
    *looped.lock().unwrap() = false;
    t.ok(
        "POST",
        &format!("{p}/cards/1/retry"),
        json!({ "text": "Look at a.txt" }),
    )
    .await;
    t.until(&p, |v| card(v, 1)["state"] == "done").await;
    assert!(
        heard(&t, "Task A")
            .last()
            .unwrap()
            .contains("This has to be different now:\nLook at a.txt")
    );
    t.ends(&p, "finished").await;
    // Those that need a task that was left out ask, and can begin anyway.
    *looped.lock().unwrap() = true;
    let (p, _) = t
        .team(
            &f,
            json!(["Task A", "Task B (after 1)", "Task C (after 1)"]),
            json!({}),
        )
        .await;
    t.until(&p, |v| card(v, 1)["state"] == "stuck").await;
    let v = t.ok("POST", &format!("{p}/cards/1/drop"), json!({})).await;
    assert_eq!(
        (states(&v), card(&v, 2)["says"].as_str()),
        (
            vec!["dropped".to_string(), "stuck".into(), "stuck".into()],
            Some("It needs task 1, which was left out")
        )
    );
    t.ok("POST", &format!("{p}/cards/2/retry"), json!({})).await;
    t.ok("POST", &format!("{p}/cards/3/drop"), json!({})).await;
    let v = t.ends(&p, "finished").await;
    assert_eq!(states(&v), ["dropped", "done", "dropped"]);
}
#[tokio::test]
async fn tasks_can_be_changed_and_rounds_follow() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(
        &t,
        vec![
            does("Task A", &[("a1.txt", "a")], "A"),
            does("Task L", &[("l.txt", "l")], "L"),
            does("Task N", &[("n.txt", "n")], "N"),
        ],
    );
    let v = t.ok("POST", "/api/teams", json!({ "folder": f, "goal": "g", "kind": "own", "tasks": ["Task A", { "title": "Task L", "later": true }], "options": { "mode": "edits" } })).await;
    let p = team_path(&v);
    assert_eq!(
        (card(&v, 2)["column"].as_str(), v["all"].as_i64()),
        (Some("later"), Some(1))
    );
    // A change of an old board is refused, and so is a circle.
    let old = t
        .call(
            "PATCH",
            &format!("{p}/cards/1"),
            json!({ "title": "x", "rev": 99 }),
        )
        .await;
    assert_eq!((old.0, old.1["code"].as_str()), (409, Some("changed")));
    t.ok("PATCH", &format!("{p}/cards/2"), json!({ "needs": [1] }))
        .await;
    let r = t
        .call("PATCH", &format!("{p}/cards/1"), json!({ "needs": [2] }))
        .await;
    assert_eq!((r.0, r.1["code"].as_str()), (400, Some("circle")));
    t.ok("POST", &format!("{p}/start"), json!({ "rev": 2 }))
        .await;
    let v = t.ends(&p, "finished").await;
    assert_eq!(
        (card(&v, 1)["state"].as_str(), card(&v, 2)["state"].as_str()),
        (Some("done"), Some("later"))
    );
    // A client that has this board gets nothing new.
    let r = t
        .http
        .get(format!(
            "{}{p}?since={}",
            t.base,
            v["mark"].as_str().unwrap()
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status().as_u16(), 204);
    t.take(&p, &v).await;
    std::fs::write(d.0.join("mine.txt"), "in between").unwrap();
    let v = t
        .ok(
            "POST",
            &format!("{p}/next"),
            json!({ "tasks": ["Task N"], "start": true }),
        )
        .await;
    assert_eq!((v["round"].as_i64(), v["all"].as_i64()), (Some(2), Some(2)));
    let v = t.ends(&p, "finished").await;
    assert_eq!(v["rounds"].as_array().unwrap().len(), 2);
    let c = t.ok("GET", &format!("{p}/changes"), Value::Null).await;
    assert_eq!(c["files"].as_array().unwrap().len(), 2, "{c}");
    t.take(&p, &v).await;
    assert!(
        ["a1.txt", "l.txt", "n.txt", "mine.txt"]
            .iter()
            .all(|x| d.0.join(x).exists())
    );
}
#[tokio::test]
async fn a_team_belongs_to_one_person() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(&t, vec![]);
    let (p, _) = t.team(&f, json!(["Task A"]), json!({})).await;
    t.ends(&p, "finished").await;
    let other = client();
    t.as_(
        &other,
        "POST",
        "/api/auth/register",
        json!({ "email": "b@example.test", "password": "test-password-2" }),
    )
    .await;
    for (m, path) in [
        ("GET", p.clone()),
        ("PATCH", p.clone()),
        ("DELETE", p.clone()),
        ("GET", format!("{p}/changes")),
        ("DELETE", format!("{p}/copies")),
        ("POST", format!("{p}/start")),
        ("POST", format!("{p}/pause")),
        ("POST", format!("{p}/stop")),
        ("POST", format!("{p}/next")),
        ("POST", format!("{p}/take")),
        ("POST", format!("{p}/cards")),
        ("PATCH", format!("{p}/cards/1")),
        ("POST", format!("{p}/cards/1/accept")),
        ("POST", format!("{p}/cards/1/drop")),
    ] {
        let r = t.as_(&other, m, &path, json!({})).await;
        assert_eq!(r.0, 404, "{m} {path}: {}", r.1);
    }
    assert_eq!(
        t.as_(&other, "GET", "/api/teams", Value::Null).await.1["teams"],
        json!([])
    );
    assert_eq!(
        t.as_(&other, "GET", "/api/needs-you", Value::Null).await.1["count"],
        0
    );
    // What the person has can be taken along, and goes with the account.
    let e = t.ok("GET", "/api/export", Value::Null).await;
    assert_eq!(
        (
            e["teams"].as_array().unwrap().len(),
            e["team_tasks"].as_array().unwrap().len()
        ),
        (1, 1)
    );
    t.ok("DELETE", "/api/account", Value::Null).await;
    assert_eq!(git_in(&d.0, &["for-each-ref", "refs/eomara"]).trim(), "");
    assert_eq!(t.app.db.int("SELECT COUNT(*) FROM cards", []).unwrap(), 0);
}
#[tokio::test]
async fn folders_that_do_not_fit_are_refused_with_a_reason() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let make = |f: &Value, o: Value| json!({ "folder": f, "goal": "g", "options": o });
    let code = |r: (u16, Value)| (r.0, r.1["code"].as_str().unwrap_or("").to_string());
    with_cloud(&t).await;
    let r = t
        .call(
            "POST",
            "/api/teams",
            make(&f, json!({ "model": "openai/gpt-test" })),
        )
        .await;
    assert_eq!(code(r), (403, "cloud_locked".into()));
    let p = format!("/api/workspace/folders/{}", f.as_str().unwrap());
    t.ok("PATCH", &p, json!({ "access": "read" })).await;
    assert_eq!(
        code(t.call("POST", "/api/teams", make(&f, json!({}))).await),
        (400, "read_only".into())
    );
    let bare = Dir(temp().join(format!("eomara-bare-{}", eomara_core::db::new_id())));
    std::fs::create_dir_all(bare.0.join("in")).unwrap();
    let g = t.folder(&bare).await;
    assert_eq!(
        code(t.call("POST", "/api/teams", make(&g, json!({}))).await),
        (400, "no_git".into())
    );
    git_in(&bare.0, &["init", "-q"]);
    assert_eq!(
        code(t.call("POST", "/api/teams", make(&g, json!({}))).await),
        (400, "no_commit".into())
    );
    let inner = t
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": bare.0.join("in"), "access": "write" }),
        )
        .await["folder"]["id"]
        .clone();
    assert_eq!(
        code(t.call("POST", "/api/teams", make(&inner, json!({}))).await),
        (400, "not_top".into())
    );
    assert_eq!(
        t.ok("GET", "/api/teams", Value::Null).await["teams"],
        json!([])
    );
}
