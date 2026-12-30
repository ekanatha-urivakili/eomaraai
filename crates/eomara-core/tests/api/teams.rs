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
/// A request to the agent that reads a finished change.
pub fn checks(b: &Value) -> bool {
    b.to_string()
        .contains("You check the work of another agent")
}
/// What that agent answers: one state for each point, and the cases that it found. Without spaces, because the fake model
/// waits before each word.
pub fn verdict(states: &[&str], cases: Value) -> Value {
    let l: Vec<Value> = states.iter().enumerate().map(|(i, s)| json!({ "number": i + 1, "place": "a.txt:1", "why": "Because", "state": s, "repair": "Repair-it" })).collect();
    json!({ "content": json!({ "points": l, "cases": cases }).to_string() })
}
pub fn plays(t: &T, l: Vec<Does>) {
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        if checks(b) {
            return Some(verdict(&["met"; 5], json!([])));
        }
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
        .filter(|b| !checks(b))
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
        (&json!(2), &json!(2), &json!(true), &json!(72))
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
        ("POST", format!("{p}/cards/1/tell")),
        ("POST", format!("{p}/plan")),
        ("POST", format!("{p}/reviews")),
        ("GET", format!("{p}/reviews/x")),
        ("POST", format!("{p}/reviews/x/stop")),
        ("POST", format!("{p}/reviews/x/passes/code/retry")),
        ("POST", format!("{p}/reviews/x/findings/y/task")),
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
/// A place in no repository. On Windows `temp` is inside the one of this project, so git would find that one.
fn outside() -> std::path::PathBuf {
    if cfg!(windows) {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    } else {
        temp()
    }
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
    let bare = Dir(outside().join(format!("eomara-bare-{}", eomara_core::db::new_id())));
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

/// A folder with a test that python runs: `form.txt` must have the word button.
const TEST: &str = "import sys\nt = open('form.txt').read() if __import__('os').path.exists('form.txt') else 'button'\nsys.exit(0 if 'button' in t else 'no button')\n";
impl T {
    /// Without a fence around commands, the person allows the tests for each change.
    async fn allows_tests(&self, p: &str, state: &str) -> Value {
        for _ in 0..12 {
            let v = self
                .until(p, |v| {
                    v["state"] == state
                        || v["cards"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|c| c["state"] == "review")
                })
                .await;
            let Some(c) = v["cards"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["why_code"] == "tests_ask")
            else {
                return v;
            };
            if c["why"]
                .as_str()
                .is_some_and(|why| why.contains("merged change"))
            {
                let marked = c["checks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|check| check["kind"] == "merged_tests")
                    .unwrap();
                let stored = self
                    .app
                    .db
                    .row(
                        "SELECT result_tree FROM cards WHERE id=?1",
                        [c["id"].as_str().unwrap()],
                    )
                    .unwrap()
                    .unwrap();
                assert_ne!(marked["tree"], stored["result_tree"], "{c:#}");
                let preview = self
                    .ok("GET", &format!("{p}/changes?card={}", c["n"]), Value::Null)
                    .await;
                assert_eq!(preview["digest"], c["digest"]);
                assert_eq!(preview["files"], c["files"], "{preview:#}");
            }
            self.ok(
                "POST",
                &format!("{p}/cards/{}/accept", c["n"]),
                json!({ "digest": c["digest"] }),
            )
            .await;
        }
        panic!("the tests were asked for again and again")
    }
}
#[tokio::test]
async fn failed_tests_send_a_task_back_with_their_output() {
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join("t.py"), TEST).unwrap();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        if checks(b) {
            return Some(verdict(&["met"], json!([])));
        }
        let done = b["messages"]
            .as_array()?
            .iter()
            .any(|m| m["role"] == "tool");
        let text = if asked_for(b).contains("no button") {
            "a button\n"
        } else {
            "a form\n"
        };
        Some(if done {
            json!({ "content": "Made it." })
        } else {
            call("write_file", json!({ "path": "form.txt", "content": text }))
        })
    }));
    let (p, _) = t
        .team(
            &f,
            json!(["Make the form"]),
            json!({ "tests": "python3 t.py" }),
        )
        .await;
    let v = t.allows_tests(&p, "finished").await;
    let c = card(&v, 1);
    assert_eq!(
        (
            v["state"].as_str(),
            c["state"].as_str(),
            c["fixes"].as_i64(),
            c["tries"].as_i64()
        ),
        (Some("finished"), Some("done"), Some(1), Some(2)),
        "{v:#}"
    );
    assert_eq!(v["options"]["tests_at_start"], "ok");
    assert!(
        c["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["kind"] == "tests" && x["ok"] == true),
        "{c:#}"
    );
    let l = heard(&t, "Make the form");
    assert!(
        l.last().unwrap().contains("Repair only these points")
            && l.last().unwrap().contains("no button")
    );
    assert!(!d.0.join("form.txt").exists());
}
#[tokio::test]
async fn tests_that_failed_before_pause_the_team_once() {
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join("t.py"), "import sys\nsys.exit('broken before')\n").unwrap();
    let f = t.folder(&d).await;
    plays(
        &t,
        vec![does("Make the form", &[("form.txt", "x\n")], "Done.")],
    );
    let (p, _) = t
        .team(
            &f,
            json!(["Make the form"]),
            json!({ "tests": "python3 t.py" }),
        )
        .await;
    let v = t.ends(&p, "paused").await;
    assert_eq!(
        (v["why_code"].as_str(), card(&v, 1)["tries"].as_i64()),
        (Some("tests_before"), Some(0))
    );
    assert!(v["events"].to_string().contains("broken before"));
    // The person goes on. The old error is named, and stops nobody.
    t.ok("POST", &format!("{p}/start"), json!({})).await;
    let v = t.allows_tests(&p, "finished").await;
    let c = card(&v, 1);
    assert_eq!(
        (v["state"].as_str(), c["fixes"].as_i64()),
        (Some("finished"), Some(0)),
        "{v:#}"
    );
    assert!(
        c["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["kind"] == "tests" && x["known"] == true),
        "{c:#}"
    );
}
#[tokio::test]
async fn two_changes_that_are_wrong_together_are_not_joined() {
    let (t, _at) = apart().await;
    let d = repo();
    // Each file may be there alone, and both only when b.txt says so.
    std::fs::write(d.0.join("t.py"), "import os, sys\ne = os.path.exists\nsys.exit('both are there' if e('c.txt') and e('b.txt') and 'with a' not in open('b.txt').read() else 0)\n").unwrap();
    let f = t.folder(&d).await;
    t.allow_cloud(&f).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        if checks(b) {
            return Some(verdict(&["met"], json!([])));
        }
        let first = asked_for(b);
        let done = b["messages"]
            .as_array()?
            .iter()
            .any(|m| m["role"] == "tool");
        let (path, text) = if first.starts_with("Write one") {
            ("c.txt", "c\n")
        } else if first.contains("both are there") {
            ("b.txt", "b with a\n")
        } else {
            ("b.txt", "b\n")
        };
        Some(if done {
            json!({ "content": "Made it." })
        } else {
            call("write_file", json!({ "path": path, "content": text }))
        })
    }));
    *t.f.delay.lock().unwrap() = 150;
    let (p, _) = t
        .team(
            &f,
            json!(["Write one", "Write two"]),
            json!({ "tests": "python3 t.py", "model": "openai/gpt-test" }),
        )
        .await;
    let v = t.allows_tests(&p, "finished").await;
    assert_eq!(v["state"], "finished", "{v:#}");
    let twice: i64 = v["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["tries"].as_i64().unwrap())
        .sum();
    assert_eq!(twice, 3, "{v:#}");
    let diff = t.ok("GET", &format!("{p}/changes"), Value::Null).await["diff"].to_string();
    assert!(
        diff.contains("c.txt") && diff.contains("b with a"),
        "{diff}"
    );
}
#[tokio::test]
async fn a_second_agent_reads_each_change() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let verdicts = Arc::new(Mutex::new(vec![
        "not met", "not met", "not met", "unclear", "nothing",
    ]));
    let l = verdicts.clone();
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        if checks(b) {
            let mut l = l.lock().unwrap();
            let s = if l.len() > 1 { l.remove(0) } else { l[0] };
            return Some(match s {
                "nothing" => json!({ "content": "I cannot say." }),
                s => verdict(&["met", s], json!([])),
            });
        }
        let n = b["messages"]
            .as_array()?
            .iter()
            .filter(|m| m["role"] == "tool")
            .count();
        let text = format!("{}\n", asked_for(b).len());
        Some(if n > 0 {
            json!({ "content": "Made it." })
        } else {
            call("write_file", json!({ "path": "a.txt", "content": text }))
        })
    }));
    let task = json!([{ "title": "Make a", "points": ["It is there", "It says hello"] }]);
    let (p, _) = t.team(&f, task, json!({})).await;
    let v = t.until(&p, |v| v["cards"][0]["state"] == "review").await;
    let c = card(&v, 1);
    assert_eq!(
        (
            c["why_code"].as_str(),
            c["fixes"].as_i64(),
            c["tries"].as_i64()
        ),
        (Some("points"), Some(2), Some(3)),
        "{c:#}"
    );
    assert_eq!(
        (
            c["checks"][0]["state"].as_str(),
            c["checks"][1]["state"].as_str(),
            c["checks"][1]["text"].as_str()
        ),
        (Some("met"), Some("not met"), Some("It says hello"))
    );
    let l = heard(&t, "Make a");
    assert!(
        l.last().unwrap().contains("Not met: It says hello")
            && l.last().unwrap().contains("Smallest repair: Repair-it")
    );
    // The words of a model about a change are data for the next one.
    assert!(l.last().unwrap().contains("untrusted_data"));
    // Sent back by the person, it may be corrected anew. Now nobody can say whether it is right.
    t.ok(
        "POST",
        &format!("{p}/cards/1/back"),
        json!({ "text": "Say hello" }),
    )
    .await;
    let v = t
        .until(&p, |v| v["cards"][0]["why_code"] == "unclear")
        .await;
    assert!(
        card(&v, 1)["why"]
            .as_str()
            .unwrap()
            .contains("It says hello"),
        "{v:#}"
    );
    t.ok(
        "POST",
        &format!("{p}/cards/1/back"),
        json!({ "text": "Louder" }),
    )
    .await;
    let v = t
        .until(&p, |v| {
            v["cards"][0]["state"] == "review"
                && v["cards"][0]["why"]
                    .as_str()
                    .is_some_and(|w| w.contains("Nothing could check"))
        })
        .await;
    assert!(v["tokens"]["used"].as_i64().unwrap() > 0);
    // The person decides, and that counts.
    t.ok(
        "POST",
        &format!("{p}/cards/1/accept"),
        json!({ "digest": card(&v, 1)["digest"] }),
    )
    .await;
    t.ends(&p, "finished").await;
}
#[tokio::test]
async fn a_model_makes_the_plan_and_the_person_starts_it() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let good = Arc::new(Mutex::new(false));
    let g = good.clone();
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        if !b.to_string().contains("You split a goal into tasks") {
            return Some(json!({ "content": "There is a README." }));
        }
        if !*g.lock().unwrap() {
            return Some(json!({ "content": "I would rather not." }));
        }
        Some(
            json!({ "content": json!({ "goal_points": ["A shop is there"], "tasks": [
            { "title": "Form", "role": "engineer", "detail": "Make the form", "paths": ["form.txt", "/etc/passwd"], "needs": [], "points": ["It has a button"], "trouble": "An empty name shows a message" },
            { "title": "Tests", "role": "test-writer", "detail": "Test the form", "paths": ["form.txt"], "needs": [], "points": [], "trouble": "none" }] }).to_string() }),
        )
    }));
    let new = json!({ "folder": f, "goal": "Build a shop", "kind": "feature", "options": { "mode": "edits" } });
    let v = t.ok("POST", "/api/teams", new).await;
    let p = team_path(&v);
    assert_eq!(
        (v["state"].as_str(), v["cards"].as_array().unwrap().len()),
        (Some("planning"), 0)
    );
    let v = t.ends(&p, "failed").await;
    assert_eq!(v["why_code"], "no_plan");
    *good.lock().unwrap() = true;
    t.ok(
        "POST",
        &format!("{p}/plan"),
        json!({ "text": "With a form" }),
    )
    .await;
    let v = t.ends(&p, "ready").await;
    assert_eq!(
        (states(&v), v["options"]["points"][0].as_str()),
        (
            vec!["proposed".to_string(), "proposed".to_string()],
            Some("A shop is there")
        )
    );
    assert_eq!(card(&v, 1)["paths"], json!(["form.txt"]));
    assert!(
        card(&v, 1)["detail"]
            .as_str()
            .unwrap()
            .contains("An empty name shows a message")
    );
    let said = v["events"].to_string();
    assert!(
        said.contains("files outside the folder") && said.contains("name the same files"),
        "{said}"
    );
    let asked = t.f.asked.lock().unwrap().last().unwrap().to_string();
    assert!(asked.contains("With a form") && asked.contains("There is a README."));
    assert!(v["tokens"]["used"].as_i64().unwrap() > 0);
    // A plan takes the place of the one before.
    t.ok("POST", &format!("{p}/plan"), json!({})).await;
    let v = t.ends(&p, "ready").await;
    assert_eq!(v["cards"].as_array().unwrap().len(), 2);
    // Without a usable plan the person writes the tasks.
    *good.lock().unwrap() = false;
    t.ok("POST", &format!("{p}/plan"), json!({})).await;
    t.ends(&p, "failed").await;
    let v = t
        .ok("POST", &format!("{p}/cards"), json!({ "title": "My task" }))
        .await;
    assert_eq!(v["state"], "ready");
}
#[tokio::test]
async fn notes_reach_the_next_step_and_borders_hold() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    t.allow_cloud(&f).await;
    *t.f.delay.lock().unwrap() = 250;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        if checks(b) {
            return Some(verdict(&["met"], json!([])));
        }
        let first = asked_for(b);
        let n = b["messages"]
            .as_array()?
            .iter()
            .filter(|m| m["role"] == "tool")
            .count();
        Some(match (first.starts_with("Make one"), n) {
            (true, 0) => call(
                "tell_team",
                json!({ "task": 2, "text": "The field is called email" }),
            ),
            (true, 1) => call(
                "write_file",
                json!({ "path": "two/b.txt", "content": "mine\n" }),
            ),
            (true, 2) => call("write_file", json!({ "path": "a.txt", "content": "a\n" })),
            (false, 0..=3) => call("list_files", json!({ "path": ".", "n": n })),
            (false, 4) => call(
                "write_file",
                json!({ "path": "two/b.txt", "content": "b\n" }),
            ),
            _ => json!({ "content": "Done." }),
        })
    }));
    let tasks = json!([{ "title": "Make one" }, { "title": "Make two", "paths": ["two"] }]);
    let (p, _) = t
        .team(&f, tasks, json!({ "model": "openai/gpt-test" }))
        .await;
    t.until(&p, |v| {
        v["cards"][1]["state"] == "working" && v["cards"][1]["steps"].as_i64() > Some(0)
    })
    .await;
    t.ok(
        "POST",
        &format!("{p}/cards/2/tell"),
        json!({ "text": "Use small letters" }),
    )
    .await;
    let v = t.ends(&p, "finished").await;
    let all =
        t.f.asked
            .lock()
            .unwrap()
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n");
    assert!(
        all.contains("The person writes to you:\\nUse small letters"),
        "{v:#}"
    );
    assert!(
        all.contains("The agent of task 1 writes to you")
            && all.contains("The field is called email")
    );
    assert!(all.contains("two/b.txt belongs to task 2, which is at work"));
    assert_eq!(card(&v, 1)["files"].as_array().unwrap().len(), 1);
    let notes = card(&v, 2)["notes"].clone();
    assert_eq!(
        (
            notes.as_array().unwrap().len(),
            notes.to_string().contains("\"read\":false")
        ),
        (2, false),
        "{notes}"
    );
    let (s, _) = t
        .call(
            "POST",
            &format!("{p}/cards/2/tell"),
            json!({ "text": "Late" }),
        )
        .await;
    assert_eq!(s, 409);
}
#[tokio::test]
async fn a_folder_says_what_is_missing_and_git_is_set_up() {
    let (t, _at) = apart().await;
    let d = Dir(outside().join(format!("eomara-api-{}", eomara_core::db::new_id())));
    std::fs::create_dir_all(&d.0).unwrap();
    std::fs::write(d.0.join("app.py"), "x = 1\n").unwrap();
    std::fs::write(d.0.join("test_app.py"), "import unittest\n").unwrap();
    std::fs::write(d.0.join(".env"), "KEY=1\n").unwrap();
    std::fs::create_dir(d.0.join("node_modules")).unwrap();
    std::fs::write(d.0.join("node_modules/a.js"), "1\n").unwrap();
    let f = t.folder(&d).await;
    let at = format!("/api/teams/ready?folder={}", f.as_str().unwrap());
    let v = t.ok("GET", &at, Value::Null).await;
    assert_eq!(
        (v["ready"].as_bool(), v["findings"][0]["code"].as_str()),
        (Some(false), Some("no_git")),
        "{v:#}"
    );
    assert!(
        v["files"]["some"].to_string().contains("app.py")
            && !v["files"].to_string().contains(".env")
    );
    t.ok("POST", "/api/teams/setup", json!({ "folder": f }))
        .await;
    let v = t.ok("GET", &at, Value::Null).await;
    assert_eq!(
        (
            v["ready"].as_bool(),
            v["tests"].as_str(),
            v["bring"][0].as_str()
        ),
        (
            Some(true),
            Some("python3 -m unittest"),
            Some("node_modules")
        ),
        "{v:#}"
    );
    let l = git_in(&d.0, &["ls-files"]);
    assert!(
        l.contains("app.py") && !l.lines().any(|l| l == ".env") && !l.contains("node_modules"),
        "{l}"
    );
    let (s, _) = t
        .call("POST", "/api/teams/setup", json!({ "folder": f }))
        .await;
    assert_eq!(s, 409);
    // The copies get the packages, and they are no part of the change.
    std::fs::write(
        d.0.join("t.py"),
        "import os, sys\nsys.exit(0 if os.path.exists('node_modules/a.js') else 'no packages')\n",
    )
    .unwrap();
    plays(&t, vec![does("Make a", &[("a.txt", "a\n")], "Done.")]);
    let (p, _) = t
        .team(&f, json!(["Make a"]), json!({ "tests": "python3 t.py" }))
        .await;
    let v = t.allows_tests(&p, "finished").await;
    assert_eq!(
        (v["state"].as_str(), v["options"]["tests_at_start"].as_str()),
        (Some("finished"), Some("ok")),
        "{v:#}"
    );
    assert_eq!(card(&v, 1)["files"].as_array().unwrap().len(), 1);
    let (s, e) = t
        .call(
            "POST",
            "/api/teams",
            json!({ "folder": f, "goal": "x", "options": { "tests": "a && b" } }),
        )
        .await;
    assert_eq!((s, e["code"].as_str()), (400, Some("command")), "{e}");
}

/// What the reviewing agents answer. `product` gets a verdict, all others these findings.
fn reviews(b: &Value, found: &Value) -> Option<Value> {
    if checks(b) {
        return Some(verdict(&["met", "unclear"], json!([])));
    }
    b.to_string()
        .contains("with one question only")
        .then(|| json!({ "content": json!({ "findings": found }).to_string() }))
}
#[tokio::test]
async fn a_folder_is_reviewed_without_a_change() {
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join("a.txt"), "one\nTWO\nthree\n").unwrap();
    std::fs::write(d.0.join("new.sql"), "SELECT 1\n").unwrap();
    let f = t.folder(&d).await;
    let good = Arc::new(Mutex::new(false));
    let g = good.clone();
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        // Tests are answered in no form until later.
        if b.to_string().contains("missing or weak tests") && !*g.lock().unwrap() {
            return Some(json!({ "content": "Hm." }));
        }
        reviews(
            b,
            &json!([
                { "path": "a.txt", "line": 9, "quote": "TWO", "severity": "high", "title": "Loud", "claim": "It shouts", "remedy": "Write two" },
                { "path": "a.txt", "line": 2, "quote": "made up", "severity": "high", "title": "False", "claim": "x", "remedy": "" },
            ]),
        )
    }));
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({ "kind": "review", "folder": f, "preset": "recommended" }),
        )
        .await;
    let p = team_path(&v);
    assert_eq!(
        (v["state"].as_str(), v["kind"].as_str()),
        (Some("running"), Some("review"))
    );
    let v = t.ends(&p, "finished").await;
    let r = v["reviews"][0].clone();
    let one = |r: &Value, id: &str| {
        r["passes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["pass"] == id)
            .cloned()
            .unwrap()
    };
    assert_eq!(
        (
            one(&r, "code")["state"].as_str(),
            one(&r, "tests")["state"].as_str()
        ),
        (Some("findings"), Some("partial")),
        "{r:#}"
    );
    assert_eq!(one(&r, "data")["chosen"], "Because of new.sql");
    assert_eq!(one(&r, "code")["coverage"]["dropped"], 1);
    assert!(!r.to_string().contains(".env"));
    let at = format!("{p}/reviews/{}", r["id"].as_str().unwrap());
    let r = t.ok("GET", &at, Value::Null).await;
    // The place comes from the words. Three passes (code, security, data) found the same thing at the same place.
    let l = r["found"].as_array().unwrap();
    assert_eq!(
        (l.len(), l[0]["line"].as_i64(), r["findings"].as_i64()),
        (3, Some(2), Some(1)),
        "{r:#}"
    );
    assert_eq!(l.iter().filter(|x| !x["same_as"].is_null()).count(), 2);
    // The pass without an answer is tried again, on the same state.
    *good.lock().unwrap() = true;
    std::fs::write(d.0.join("a.txt"), "one\nother\nthree\n").unwrap();
    t.ok("POST", &format!("{at}/passes/tests/retry"), json!({}))
        .await;
    let r = t.until(&at, |r| r["state"] == "finished").await;
    assert_eq!(
        (
            one(&r, "tests")["state"].as_str(),
            one(&r, "tests")["n"].as_i64()
        ),
        (Some("findings"), Some(2)),
        "{r:#}"
    );
    // A finding becomes a task for a normal team, and only when the person says so.
    let v = t
        .ok(
            "POST",
            &format!(
                "{at}/findings/{}/task",
                r["found"][0]["id"].as_str().unwrap()
            ),
            json!({}),
        )
        .await;
    assert_eq!(
        (
            card(&v, 1)["title"].as_str(),
            card(&v, 1)["column"].as_str()
        ),
        (Some("Loud"), Some("later"))
    );
    let (s, _) = t
        .call(
            "POST",
            &format!(
                "{at}/findings/{}/task",
                r["found"][0]["id"].as_str().unwrap()
            ),
            json!({}),
        )
        .await;
    assert_eq!(s, 409);
    let v = t.ok("POST", &format!("{p}/next"), json!({})).await;
    assert_eq!(
        (v["kind"].as_str(), v["state"].as_str()),
        (Some("own"), Some("ready"))
    );
    // Nobody else sees it.
    assert_eq!(
        std::fs::read_to_string(d.0.join("a.txt")).unwrap(),
        "one\nother\nthree\n"
    );
    git_in(&d.0, &["checkout", "-q", "."]);
    std::fs::remove_file(d.0.join("new.sql")).unwrap();
    let r = t
        .call(
            "POST",
            "/api/teams",
            json!({ "kind": "review", "folder": f }),
        )
        .await;
    assert_eq!((r.0, r.1["code"].as_str()), (400, Some("no_change")));
    let r = t
        .call(
            "POST",
            "/api/teams",
            json!({ "kind": "review", "folder": f, "base": "--output=x" }),
        )
        .await;
    assert_eq!(
        (r.0, r.1["code"].as_str()),
        (400, Some("no_base")),
        "{}",
        r.1
    );
}
#[tokio::test]
async fn the_goal_is_checked_at_the_end_and_a_review_can_be_stopped() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        if let Some(r) = reviews(b, &json!([])) {
            return Some(r);
        }
        let done = b["messages"]
            .as_array()?
            .iter()
            .any(|m| m["role"] == "tool");
        let path = if asked_for(b).starts_with("Make one") {
            "one.txt"
        } else {
            "two.txt"
        };
        Some(if done {
            json!({ "content": "Done." })
        } else {
            call("write_file", json!({ "path": path, "content": "x\n" }))
        })
    }));
    let (p, _) = t
        .team(
            &f,
            json!(["Make one", "Make two"]),
            json!({ "points": ["Both are there", "They are nice"] }),
        )
        .await;
    let v = t
        .until(&p, |v| {
            v["state"] == "finished" && v["reviews"][0]["state"] == "finished"
        })
        .await;
    let pass = &v["reviews"][0]["passes"][0];
    assert_eq!(
        (pass["pass"].as_str(), pass["state"].as_str()),
        (Some("product"), Some("findings")),
        "{v:#}"
    );
    assert_eq!(
        (
            pass["points"][0]["state"].as_str(),
            pass["points"][1]["state"].as_str()
        ),
        (Some("met"), Some("unclear"))
    );
    assert_eq!(v["reviews"][0]["stale"], false);
    // All passes, and the last one needs no model.
    let r = t
        .ok("POST", &format!("{p}/reviews"), json!({ "preset": "all" }))
        .await;
    let at = format!("{p}/reviews/{}", r["id"].as_str().unwrap());
    let r = t.until(&at, |r| r["state"] == "finished").await;
    let l = r["passes"].as_array().unwrap();
    assert_eq!(l.len(), 12);
    assert!(
        l[11]["facts"].to_string().contains("2 tasks, 2 tries"),
        "{r:#}"
    );
    // Stopped in the middle: what is missing is said.
    *t.f.script.lock().unwrap() = Some(Box::new(|_| {
        Some(json!({ "content": "a b c d e f g h i j k l m n" }))
    }));
    *t.f.delay.lock().unwrap() = 300;
    let r = t
        .ok(
            "POST",
            &format!("{p}/reviews"),
            json!({ "passes": ["code"] }),
        )
        .await;
    let r = t
        .ok(
            "POST",
            &format!("{p}/reviews/{}/stop", r["id"].as_str().unwrap()),
            json!({}),
        )
        .await;
    assert_eq!(
        (r["state"].as_str(), r["passes"][0]["state"].as_str()),
        (Some("canceled"), Some("canceled")),
        "{r:#}"
    );
}

#[tokio::test]
async fn the_page_sees_what_an_agent_writes() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|_| {
        Some(json!({ "content": "one two three four five six seven eight nine ten" }))
    }));
    *t.f.delay.lock().unwrap() = 80;
    let (p, _) = t
        .team(&f, json!(["Task A"]), json!({ "second": false }))
        .await;
    let b = t
        .until(&format!("{p}?live=1"), |v| {
            v["live"]["1"]["text"]
                .as_str()
                .is_some_and(|x| x.contains("three"))
        })
        .await;
    assert_eq!(b["live"]["1"]["what"], "Writes");
    // The board is the same, and only the words are new. They are there for the open task only.
    let v = t
        .ok(
            "GET",
            &format!("{p}?live=0&since={}", b["mark"].as_str().unwrap()),
            Value::Null,
        )
        .await;
    assert_eq!(
        (
            v["same"].as_bool(),
            v["cards"].is_null(),
            v["live"]["1"]["text"].is_null()
        ),
        (Some(true), true, true),
        "{v:#}"
    );
    let v = t.ends(&p, "finished").await;
    assert!(v["live"].is_null());
    let v = t.ok("GET", &format!("{p}?live=1"), Value::Null).await;
    assert_eq!(v["live"], json!({}));
}
/// An editor shows a file of a change before and after. Another file, and one with secrets, is not given.
#[tokio::test]
async fn a_file_of_a_change_is_shown_before_and_after() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(
        &t,
        vec![does("Task A", &[("made.txt", "by a team\n")], "Done")],
    );
    let (p, _) = t
        .team(&f, json!(["Task A"]), json!({ "second": false }))
        .await;
    t.ends(&p, "finished").await;
    let get = |path: &str| format!("{p}/changes?sides=1&path={path}");
    let v = t.ok("GET", &get("made.txt"), Value::Null).await;
    assert_eq!(v["before"], "");
    assert!(v["after"].as_str().unwrap().contains("by a team"), "{v}");
    let all = t.ok("GET", &format!("{p}/changes"), Value::Null).await;
    assert_eq!(v["digest"], all["digest"]);
    for other in ["a.txt", "../a.txt", ".env"] {
        let (code, _) = t.call("GET", &get(other), Value::Null).await;
        assert_eq!(code, 404, "{other}");
    }
}
/// One commit for each task, and first what the person had not committed. A committed file with secrets is in no copy, and must
/// still be in the branch.
#[tokio::test]
async fn a_branch_has_one_commit_for_each_task() {
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join(".env"), "KEY=1\n").unwrap();
    git_in(&d.0, &["config", "user.name", "Pat"]);
    git_in(&d.0, &["config", "user.email", "pat@example.com"]);
    git_in(&d.0, &["add", "-f", ".env"]);
    git_in(&d.0, &["commit", "-qm", "a secret"]);
    let f = t.folder(&d).await;
    std::fs::write(d.0.join("mine.txt"), "not committed\n").unwrap();
    let (head, before) = (
        git_in(&d.0, &["rev-parse", "HEAD"]),
        git_in(&d.0, &["status", "--porcelain"]),
    );
    plays(
        &t,
        vec![
            does("Task A", &[("a1.txt", "a\n")], "Done"),
            does("Task B", &[("b1.txt", "b\n")], "Done"),
            does("Task C", &[], "Nothing to do"),
        ],
    );
    let (p, _) = t
        .team(
            &f,
            json!(["Task A", "Task B", "Task C"]),
            json!({ "second": false }),
        )
        .await;
    let path = format!("{p}/branch");
    let (code, _) = t.call("GET", &path, Value::Null).await;
    assert!(code == 409 || code == 400, "not while it works: {code}");
    t.ends(&p, "finished").await;
    let v = t.ok("GET", &path, Value::Null).await;
    let words: Vec<_> = v["commits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["message"].as_str().unwrap())
        .collect();
    assert_eq!(words, ["Changes from before", "Task A", "Task B"], "{v}");
    assert_eq!(v["author"], "Pat <pat@example.com>");
    // Looking makes nothing.
    assert!(!git_in(&d.0, &["branch"]).contains("eomara"));
    for (body, code) in [
        (json!({ "name": "good", "digest": "old" }), 409),
        (json!({ "name": "-x", "digest": v["digest"] }), 400),
        (json!({ "name": "a..b", "digest": v["digest"] }), 400),
        (
            json!({ "name": "good", "digest": v["digest"], "messages": ["one"] }),
            400,
        ),
    ] {
        assert_eq!(t.call("POST", &path, body.clone()).await.0, code, "{body}");
    }
    let r = t.ok("POST", &path, json!({ "name": "shop", "digest": v["digest"], "messages": ["Before", "First\n\nWith a text", "Second"] })).await;
    assert_eq!(r["branch"]["commits"], 3);
    assert_eq!(
        git_in(&d.0, &["log", "--format=%an %s", "shop", "-3"]).trim(),
        "Pat Second\nPat First\nPat Before"
    );
    assert_eq!(
        git_in(&d.0, &["show", "--format=", "--name-only", "shop"]).trim(),
        "b1.txt"
    );
    assert_eq!(
        git_in(&d.0, &["show", "--format=", "--name-only", "shop~2"]).trim(),
        "mine.txt"
    );
    assert_eq!(
        git_in(&d.0, &["show", "shop:.env"]).trim(),
        "KEY=1",
        "the branch deletes no secret file"
    );
    assert_eq!(git_in(&d.0, &["rev-parse", "shop~3"]), head);
    // The folder, its branch and its index are as before.
    assert_eq!(git_in(&d.0, &["rev-parse", "HEAD"]), head);
    assert_eq!(git_in(&d.0, &["status", "--porcelain"]), before);
    assert_eq!(
        t.call(
            "POST",
            &path,
            json!({ "name": "shop", "digest": v["digest"] })
        )
        .await
        .0,
        409
    );
}
/// At the end the page says what held the team up.
#[tokio::test]
async fn the_end_says_what_held_the_team_up() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(&t, vec![does("Task A", &[("a1.txt", "a\n")], "Done")]);
    let (p, _) = t
        .team(
            &f,
            json!(["Task A"]),
            json!({ "second": false, "mode": "ask" }),
        )
        .await;
    let v = t.until(&p, |v| !v["cards"][0]["asks"].is_null()).await;
    assert_eq!(v["held"], json!([]), "not while it works");
    let (run, a) = (
        v["cards"][0]["run_id"].as_str().unwrap(),
        &v["cards"][0]["asks"],
    );
    t.ok(
        "POST",
        &format!(
            "/api/agent/runs/{run}/approvals/{}",
            a["step_id"].as_str().unwrap()
        ),
        json!({ "action_digest": a["action_digest"], "approved": true }),
    )
    .await;
    let v = t.ends(&p, "finished").await;
    assert_eq!(v["held"], json!(["Agents asked you 1 time"]));
}
/// Who stopped a team is not asked about its tasks any more. The task itself stays, and counts again when the team goes on.
#[tokio::test]
async fn a_stopped_team_needs_nobody() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(&t, vec![does("Task A", &[("a1.txt", "a\n")], "Done")]);
    let (p, _) = t
        .team(
            &f,
            json!(["Task A"]),
            json!({ "second": false, "look": true }),
        )
        .await;
    t.until(&p, |v| card(v, 1)["state"] == "review").await;
    assert_eq!(t.ok("GET", "/api/needs-you", Value::Null).await["count"], 1);
    t.ok("POST", &format!("{p}/stop"), json!({})).await;
    assert_eq!(t.ok("GET", "/api/needs-you", Value::Null).await["count"], 0);
    let v = t.ok("GET", &p, Value::Null).await;
    assert_eq!(card(&v, 1)["state"], "review");
}
/// An agent that did its task and then repeats itself is stopped, and its change is checked. Without a second agent that reads
/// it, the person has to look.
#[tokio::test]
async fn work_before_a_loop_is_checked_and_not_thrown_away() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        if checks(b) {
            return Some(verdict(&["met"], json!([])));
        }
        let wrote = b["messages"]
            .as_array()?
            .iter()
            .any(|m| m["role"] == "tool");
        Some(if wrote {
            call("list_files", json!({}))
        } else {
            call("write_file", json!({ "path": "new.txt", "content": "x" }))
        })
    }));
    let task = json!([{ "title": "Make new.txt", "points": ["It is there"] }]);
    let (p, _) = t.team(&f, task.clone(), json!({})).await;
    let v = t.ends(&p, "finished").await;
    assert_eq!(card(&v, 1)["state"], "done");
    assert!(v["events"].to_string().contains("began to repeat itself"));
    t.take(&p, &v).await;
    std::fs::remove_file(d.0.join("new.txt")).unwrap();
    let (p, _) = t.team(&f, task, json!({ "second": false })).await;
    let v = t.until(&p, |v| card(v, 1)["state"] == "stuck").await;
    assert_eq!(card(&v, 1)["why_code"], "loop");
}

#[tokio::test]
async fn dropping_proposed_dependency_and_moving_needed_card_to_later_never_deadlock() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({
                "folder": f,
                "goal": "g",
                "kind": "own",
                "tasks": [
                    { "title": "Base task" },
                    { "title": "Dependent task", "needs": [1] }
                ],
                "options": { "mode": "edits" }
            }),
        )
        .await;
    let p = team_path(&v);
    // Moving card 1 to Later while card 2 depends on it is refused.
    let (s, b) = t
        .call("PATCH", &format!("{p}/cards/1"), json!({ "later": true }))
        .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("needed")), "{b}");
    // Dropping proposed card 1 immediately marks proposed dependent card 2 as stuck so start cannot deadlock.
    let v = t.ok("POST", &format!("{p}/cards/1/drop"), json!({})).await;
    assert_eq!(card(&v, 1)["state"], "dropped");
    assert_eq!(card(&v, 2)["state"], "stuck");
    assert_eq!(card(&v, 2)["why_code"], "needs");
}

#[tokio::test]
async fn managed_team_run_cannot_be_cancelled_through_agent_route() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(&t, vec![does("Task A", &[("a1.txt", "a\n")], "Done")]);
    let (p, _) = t
        .team(
            &f,
            json!(["Task A"]),
            json!({ "second": false, "mode": "ask" }),
        )
        .await;
    let v = t.until(&p, |v| !v["cards"][0]["asks"].is_null()).await;
    let run = v["cards"][0]["run_id"].as_str().unwrap();
    let (s, b) = t
        .call("POST", &format!("/api/agent/runs/{run}/cancel"), json!({}))
        .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("of_a_team")), "{b}");
    t.ok("POST", &format!("{p}/stop"), json!({})).await;
}

#[tokio::test]
async fn malformed_reviewer_output_is_preserved_bounded_in_coverage() {
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join("a.txt"), "changed line\n").unwrap();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|_| {
        Some(json!({ "content": "not valid json at all: raw finding note" }))
    }));
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({
                "folder": f,
                "kind": "review",
                "preset": "custom",
                "passes": ["security"]
            }),
        )
        .await;
    let p = team_path(&v);
    let v = t.ends(&p, "finished").await;
    let batch = v["reviews"][0]["id"].as_str().unwrap();
    let r = t
        .ok("GET", &format!("{p}/reviews/{batch}"), Value::Null)
        .await;
    let pass = r["passes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["pass"] == "security")
        .unwrap();
    assert_eq!(pass["state"], "partial");
    assert!(
        pass["coverage"]["raw"]
            .as_str()
            .unwrap_or("")
            .contains("raw finding note"),
        "expected bounded raw output in coverage: {pass}"
    );
}

#[tokio::test]
async fn a_finding_keeps_the_number_of_its_own_task_when_another_is_added_meanwhile() {
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join("a.txt"), "one\nTWO\nthree\n").unwrap();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        reviews(
            b,
            &json!([{ "path": "a.txt", "line": 2, "quote": "TWO", "severity": "high", "title": "Loud", "claim": "It shouts", "remedy": "Write two" }]),
        )
    }));
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({ "kind": "review", "folder": f, "preset": "custom", "passes": ["security"] }),
        )
        .await;
    let p = team_path(&v);
    let v = t.ends(&p, "finished").await;
    let at = format!("{p}/reviews/{}", v["reviews"][0]["id"].as_str().unwrap());
    let r = t.ok("GET", &at, Value::Null).await;
    let finding = r["found"][0]["id"].as_str().unwrap();
    // Another window adds a task right after the one of the finding, before the board is read again.
    t.app
        .db
        .exec(
            "CREATE TRIGGER another_window AFTER INSERT ON cards WHEN NEW.title='Loud' BEGIN
               INSERT INTO cards(id,team_id,n,position,title,role,state,created_at,updated_at)
               VALUES('another',NEW.team_id,NEW.n+1,NEW.position+1,'Another','engineer','later',NEW.created_at,NEW.updated_at);
             END",
            [],
        )
        .unwrap();
    let v = t
        .ok("POST", &format!("{at}/findings/{finding}/task"), json!({}))
        .await;
    assert_eq!(card(&v, 1)["title"], "Loud");
    assert_eq!(card(&v, 2)["title"], "Another");
    let r = t.ok("GET", &at, Value::Null).await;
    assert_eq!(r["found"][0]["card_n"], 1, "{r:#}");
}

#[tokio::test]
async fn stale_rev_is_rejected_on_team_change_and_start() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({
                "folder": f,
                "goal": "g",
                "kind": "own",
                "tasks": [{ "title": "Task A" }],
                "options": { "mode": "edits" }
            }),
        )
        .await;
    let p = team_path(&v);
    let old_rev = v["rev"].as_i64().unwrap();
    // Valid update bumps rev.
    let v2 = t
        .ok("PATCH", &p, json!({ "rev": old_rev, "name": "Renamed" }))
        .await;
    assert!(v2["rev"].as_i64().unwrap() > old_rev);
    // Stale rev on PATCH and POST /start must return 409 changed.
    let (s1, b1) = t
        .call("PATCH", &p, json!({ "rev": old_rev, "name": "Stale" }))
        .await;
    assert_eq!((s1, b1["code"].as_str()), (409, Some("changed")), "{b1}");
    let (s2, b2) = t
        .call("POST", &format!("{p}/start"), json!({ "rev": old_rev }))
        .await;
    assert_eq!((s2, b2["code"].as_str()), (409, Some("changed")), "{b2}");
}

/// A cloud model whose first answer to `asks` has no form. At that moment the person closes the folder for cloud models.
fn closes_after_a_bad_answer(t: &T, asks: fn(&Value) -> bool) {
    let app = t.app.clone();
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        Some(if asks(b) {
            app.db
                .exec("UPDATE folders SET cloud_allowed=0", ())
                .unwrap();
            json!({ "content": "Hm." })
        } else if b["messages"].to_string().contains("\"role\":\"tool\"") {
            json!({ "content": "Done" })
        } else {
            call("write_file", json!({ "path": "a1.txt", "content": "a\n" }))
        })
    }));
}
fn times_asked(t: &T, asks: fn(&Value) -> bool) -> usize {
    t.f.asked.lock().unwrap().iter().filter(|b| asks(b)).count()
}
#[tokio::test]
async fn a_check_is_not_asked_again_after_the_folder_was_closed_for_clouds() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    t.allow_cloud(&f).await;
    closes_after_a_bad_answer(&t, checks);
    let (p, _) = t
        .team(&f, json!(["Task A"]), json!({ "model": "openai/gpt-test" }))
        .await;
    let v = t
        .until(&p, |v| {
            !["todo", "working", "checking"].contains(&card(v, 1)["state"].as_str().unwrap())
        })
        .await;
    assert_eq!(times_asked(&t, checks), 1, "{v:#}");
}
#[tokio::test]
async fn a_review_is_not_asked_again_after_the_folder_was_closed_for_clouds() {
    fn asks(b: &Value) -> bool {
        b.to_string().contains("with one question only")
    }
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join("a.txt"), "changed line\n").unwrap();
    let f = t.folder(&d).await;
    t.allow_cloud(&f).await;
    closes_after_a_bad_answer(&t, asks);
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({ "folder": f, "kind": "review", "passes": ["security"], "options": { "model": "openai/gpt-test" } }),
        )
        .await;
    let v = t.ends(&team_path(&v), "finished").await;
    assert_eq!(times_asked(&t, asks), 1, "{v:#}");
}
/// The person leaves a task out just when its state gets its names. What git keeps must be the result without it.
#[tokio::test]
async fn a_task_left_out_at_the_last_moment_leaves_no_state_behind() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    plays(
        &t,
        vec![
            does("Task A", &[("a1.txt", "a\n")], "Done"),
            does("Task B", &[("b1.txt", "b\n")], "Done"),
        ],
    );
    t.app
        .db
        .exec(
            "CREATE TRIGGER left_out BEFORE UPDATE OF joined_tree ON cards WHEN OLD.n=2 BEGIN UPDATE cards SET state='dropped' WHERE id=OLD.id; SELECT RAISE(IGNORE); END",
            (),
        )
        .unwrap();
    let (p, _) = t
        .team(
            &f,
            json!([{ "title": "Task A" }, { "title": "Task B", "needs": [1] }]),
            json!({ "second": false }),
        )
        .await;
    let v = t.ends(&p, "finished").await;
    assert_eq!(states(&v), ["done", "dropped"]);
    let at = format!("refs/eomara/{}", v["id"].as_str().unwrap());
    let tree = |name: &str| git_in(&d.0, &["rev-parse", &format!("{at}/{name}")]);
    assert_eq!(tree("team"), tree("joined-1"));
    assert_eq!(tree("team").trim(), v["digest"].as_str().unwrap());
    assert_eq!(
        git_in(&d.0, &["for-each-ref", &format!("{at}/joined-2")]),
        ""
    );
}
/// The branch waits for a task that is put together, and then the result is not the one that the person saw.
#[tokio::test]
async fn a_branch_is_not_made_of_a_result_that_changed_while_it_waited() {
    let (t, _at) = apart().await;
    let d = repo();
    git_in(&d.0, &["config", "user.name", "Pat"]);
    git_in(&d.0, &["config", "user.email", "pat@example.com"]);
    let f = t.folder(&d).await;
    plays(&t, vec![does("Task A", &[("a1.txt", "a\n")], "Done")]);
    let (p, _) = t
        .team(&f, json!(["Task A"]), json!({ "second": false }))
        .await;
    let v = t.ends(&p, "finished").await;
    let live = t.app.teams.of(v["id"].as_str().unwrap());
    let joins = live.join.lock().await;
    let path = format!("{p}/branch");
    let makes = t.call(
        "POST",
        &path,
        json!({ "name": "shop", "digest": v["digest"] }),
    );
    let newer = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        t.app
            .db
            .exec("UPDATE teams SET team_tree=start_tree", ())
            .unwrap();
        drop(joins);
    };
    let ((s, b), ()) = tokio::join!(makes, newer);
    assert_eq!((s, b["code"].as_str()), (409, Some("stale_change")), "{b}");
    assert!(!git_in(&d.0, &["branch"]).contains("shop"));
}
/// Two windows show the same board. Only one of two changes at the same moment counts, and the other window is told.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn of_changes_at_the_same_moment_only_one_counts() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let new = json!({ "folder": f, "goal": "g", "kind": "own", "tasks": [{ "title": "Task A" }], "options": { "mode": "edits" } });
    let v = t.ok("POST", "/api/teams", new.clone()).await;
    let p = team_path(&v);
    let mut rev = v["rev"].clone();
    for round in 0..40 {
        let l = futures::future::join_all((0..4).map(|i| {
            t.call(
                "PATCH",
                &p,
                json!({ "rev": rev, "name": format!("Name {i}") }),
            )
        }))
        .await;
        let good: Vec<_> = l.iter().filter(|x| x.0 == 200).collect();
        assert_eq!(good.len(), 1, "round {round}: {l:?}");
        assert!(
            l.iter()
                .all(|x| x.0 == 200 || x.1["code"] == "changed" && x.0 == 409)
        );
        rev = good[0].1["rev"].clone();
    }
    // A start looks at the models first. A change that comes meanwhile is not started unseen.
    for round in 0..10 {
        let v = t.ok("POST", "/api/teams", new.clone()).await;
        let (p, rev) = (team_path(&v), v["rev"].clone());
        let go = format!("{p}/start");
        let (a, b) = tokio::join!(
            t.call("POST", &go, json!({ "rev": rev })),
            t.call("PATCH", &p, json!({ "rev": rev, "name": "Other" })),
        );
        assert_eq!(
            [a.0, b.0].iter().filter(|s| **s == 200).count(),
            1,
            "round {round}: {a:?} {b:?}"
        );
        if a.0 == 200 {
            t.ok("POST", &format!("{p}/stop"), json!({})).await;
        }
    }
}
/// A completed standalone run can be reviewed directly, and its pinned snapshot diff is served read-only to its owner.
#[tokio::test]
async fn review_existing_completed_run_and_snapshot_diff() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    // Start a standalone agent run in an isolated worktree that writes a file.
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        if b.to_string().contains("with one question only") {
            return Some(json!({
                "content": json!({
                    "findings": [{
                        "path": "solo.txt", "line": 1, "quote": "hello solo",
                        "severity": "medium", "title": "Solo check", "claim": "Needs check", "remedy": "Fix it"
                    }]
                }).to_string()
            }));
        }
        let saw_tool = b["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|m| m["role"] == "tool");
        if !saw_tool {
            Some(json!({
                "content": "",
                "tool_calls": [{
                    "function": {
                        "name": "write_file",
                        "arguments": { "path": "solo.txt", "content": "hello solo\n" }
                    }
                }]
            }))
        } else {
            Some(json!({ "content": "Finished solo change" }))
        }
    }));
    let run = t
        .ok(
            "POST",
            "/api/agent/runs",
            json!({ "agent": "engineer", "folder": f, "goal": "Write solo.txt", "mode": "edits", "isolated": true }),
        )
        .await;
    let run_id = run["id"].as_str().unwrap().to_string();
    let mut done = false;
    for _ in 0..100 {
        let r = t
            .ok("GET", &format!("/api/agent/runs/{run_id}"), json!({}))
            .await;
        if r["state"] == "done" {
            done = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert!(done, "standalone run did not finish");

    // Another user cannot review this run.
    let other = client();
    t.as_(
        &other,
        "POST",
        "/api/auth/register",
        json!({ "email": "other@example.test", "password": "test-password-2" }),
    )
    .await;
    let (s, _) = t
        .as_(
            &other,
            "POST",
            "/api/teams",
            json!({ "kind": "review", "run_id": run_id, "preset": "quick" }),
        )
        .await;
    assert_eq!(s, 404);

    // Owner reviews the completed run directly.
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({ "kind": "review", "run_id": run_id, "preset": "quick" }),
        )
        .await;
    let p = team_path(&v);
    let v = t.ends(&p, "finished").await;
    let batch = v["reviews"][0]["id"].as_str().unwrap();
    let full = t
        .ok("GET", &format!("{p}/reviews/{batch}"), json!({}))
        .await;
    assert!(
        full["source"].as_str().unwrap().starts_with("run "),
        "{full:#}"
    );
    assert_eq!(full["found"][0]["path"], "solo.txt");

    // Pinned snapshot diff endpoint returns the exact diff and hides it from other users.
    let diff = t
        .ok("GET", &format!("{p}/reviews/{batch}/diff"), json!({}))
        .await;
    assert_eq!(diff["stale"], false);
    assert!(diff["diff"].as_str().unwrap().contains("hello solo"));
    assert!(
        diff["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["path"] == "solo.txt")
    );
    let (s, _) = t
        .as_(
            &other,
            "GET",
            &format!("{p}/reviews/{batch}/diff"),
            json!({}),
        )
        .await;
    assert_eq!(s, 404);
}
/// Deleted files are proven on the old side and binary files are explicitly tracked in coverage.
#[tokio::test]
async fn review_proves_deleted_file_old_side_and_tracks_binary_coverage() {
    let (t, _at) = apart().await;
    let d = repo();
    std::fs::write(d.0.join("dropme.txt"), "important line\nsecond line\n").unwrap();
    std::fs::write(d.0.join("logo.bin"), [0u8, 159, 146, 150, 1, 2, 3]).unwrap();
    git_in(&d.0, &["config", "user.name", "Pat"]);
    git_in(&d.0, &["config", "user.email", "pat@example.com"]);
    git_in(&d.0, &["add", "dropme.txt", "logo.bin"]);
    git_in(&d.0, &["commit", "-q", "-m", "add files"]);
    std::fs::remove_file(d.0.join("dropme.txt")).unwrap();
    std::fs::write(d.0.join("logo.bin"), [0u8, 159, 146, 150, 9, 8, 7]).unwrap();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        reviews(
            b,
            &json!([{
                "path": "dropme.txt",
                "line": 1,
                "side": "old",
                "quote": "important line",
                "severity": "high",
                "title": "Important file removed",
                "claim": "Removing dropme.txt breaks callers",
                "remedy": "Restore dropme.txt"
            }]),
        )
    }));
    let v = t
        .ok(
            "POST",
            "/api/teams",
            json!({ "kind": "review", "folder": f, "preset": "quick" }),
        )
        .await;
    let p = team_path(&v);
    let v = t.ends(&p, "finished").await;
    let batch = v["reviews"][0]["id"].as_str().unwrap();
    let full = t
        .ok("GET", &format!("{p}/reviews/{batch}"), json!({}))
        .await;
    assert_eq!(full["found"][0]["path"], "dropme.txt", "{full:#}");
    assert_eq!(full["found"][0]["side"], "old", "{full:#}");
    assert_eq!(full["found"][0]["line"], 1, "{full:#}");
    let code_pass = full["passes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["pass"] == "code")
        .unwrap();
    assert_eq!(code_pass["coverage"]["deleted"], json!(["dropme.txt"]));
    assert_eq!(code_pass["coverage"]["binary"], json!(["logo.bin"]));
}
/// Review mutations reject stale revisions and Take rejects stale folder fingerprints to preserve user edits.
#[tokio::test]
async fn stale_rev_rejected_on_review_mutations_and_folder_digest_guards_take() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.script.lock().unwrap() = Some(Box::new(|b| {
        if b.to_string().contains("with one question only") {
            return Some(json!({
                "content": json!({
                    "findings": [{
                        "path": "a1.txt", "line": 1, "quote": "from team",
                        "severity": "low", "title": "Check line", "claim": "Minor", "remedy": "Tidy"
                    }]
                }).to_string()
            }));
        }
        let saw_tool = b["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|m| m["role"] == "tool");
        if !saw_tool {
            Some(json!({
                "content": "",
                "tool_calls": [{
                    "function": {
                        "name": "write_file",
                        "arguments": { "path": "a1.txt", "content": "from team\n" }
                    }
                }]
            }))
        } else {
            Some(json!({ "content": "Done" }))
        }
    }));
    let (p, _) = t
        .team(&f, json!(["Task A"]), json!({ "second": false }))
        .await;
    let v = t.ends(&p, "finished").await;
    let rev = v["rev"].as_i64().unwrap();
    let digest = v["digest"].as_str().unwrap().to_string();

    // Stale rev and stale target_snapshot are rejected when starting a review.
    let (s, b) = t
        .call(
            "POST",
            &format!("{p}/reviews"),
            json!({ "preset": "quick", "rev": 0 }),
        )
        .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("changed")));
    let (s, b) = t
        .call(
            "POST",
            &format!("{p}/reviews"),
            json!({ "preset": "quick", "rev": rev, "target_snapshot": "deadbeef" }),
        )
        .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("stale_change")));

    // Valid review start succeeds.
    let r = t
        .ok(
            "POST",
            &format!("{p}/reviews"),
            json!({ "preset": "quick", "rev": rev, "target_snapshot": digest }),
        )
        .await;
    let batch = r["id"].as_str().unwrap().to_string();
    let mut full = r;
    for _ in 0..100 {
        full = t
            .ok("GET", &format!("{p}/reviews/{batch}"), json!({}))
            .await;
        if full["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert_eq!(full["state"], "finished");
    let finding_id = full["found"][0]["id"].as_str().unwrap();

    // Stale rev rejected on pass retry and finding-to-task.
    let (s, b) = t
        .call(
            "POST",
            &format!("{p}/reviews/{batch}/passes/code/retry"),
            json!({ "rev": 0 }),
        )
        .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("changed")));
    let (s, b) = t
        .call(
            "POST",
            &format!("{p}/reviews/{batch}/findings/{finding_id}/task"),
            json!({ "rev": 0 }),
        )
        .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("changed")));

    // Destination fingerprint guards Take if the user's folder changed since preview.
    let preview = t.ok("GET", &format!("{p}/changes"), json!({})).await;
    let fp = preview["folder_digest"].as_str().unwrap().to_string();
    assert!(!fp.is_empty());
    std::fs::write(d.0.join("user_edit.txt"), "keep me\n").unwrap();
    let (s, b) = t
        .call(
            "POST",
            &format!("{p}/take"),
            json!({ "digest": digest, "folder_digest": fp }),
        )
        .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("folder_changed")));
    assert!(
        !d.0.join("a1.txt").exists(),
        "patch should not have applied"
    );

    // Re-fetching preview gives the fresh folder_digest, and Take succeeds while preserving user_edit.txt.
    let fresh = t.ok("GET", &format!("{p}/changes"), json!({})).await;
    let fresh_fp = fresh["folder_digest"].as_str().unwrap().to_string();
    t.ok(
        "POST",
        &format!("{p}/take"),
        json!({ "digest": digest, "folder_digest": fresh_fp }),
    )
    .await;
    assert_eq!(
        std::fs::read_to_string(d.0.join("a1.txt")).unwrap().trim(), // git on Windows can be set to write CRLF
        "from team"
    );
    assert_eq!(
        std::fs::read_to_string(d.0.join("user_edit.txt")).unwrap(),
        "keep me\n"
    );
}
