//! Places, turns, tokens and copies of agent runs.
use super::*;
use eomara_core::work;

/// A model of the fake OpenAI, which runs beside the local one.
pub async fn with_cloud(t: &T) {
    t.ok(
        "PUT",
        "/api/providers/openai",
        json!({ "key": "test-key-openai-0002", "base_url": format!("{}/v1", t.model_url) }),
    )
    .await;
}
fn look(f: &Value) -> Value {
    json!({ "agent": "explorer", "goal": "Look", "folder": f })
}
#[tokio::test]
async fn two_starts_at_once_take_one_place() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.delay.lock().unwrap() = 400;
    let all =
        futures::future::join_all((0..8).map(|_| t.call("POST", "/api/agent/runs", look(&f))))
            .await;
    let of = |s: u16| all.iter().filter(|r| r.0 == s).count();
    assert_eq!((of(202), of(429)), (4, 4), "{all:?}");
    // A start that fails gives its place back.
    for r in all.iter().filter(|r| r.0 == 202) {
        let path = format!("/api/agent/runs/{}/cancel", r.1["id"].as_str().unwrap());
        t.ok("POST", &path, json!({})).await;
    }
    for _ in 0..5 {
        let bad = json!({ "agent": "engineer", "goal": "x", "folder": "nowhere" });
        assert_eq!(t.call("POST", "/api/agent/runs", bad).await.0, 404);
    }
    *t.f.delay.lock().unwrap() = 0;
    t.task(look(&f), "done").await;
}
#[tokio::test]
async fn local_tasks_take_turns_and_hold_up_nobody_else() {
    let t = T::new().await;
    with_cloud(&t).await;
    let d = repo();
    let f = t.folder(&d).await;
    // The first task asks for something, and has the turn until then.
    *t.f.delay.lock().unwrap() = 150;
    t.f.replies.lock().unwrap().extend([
        json!({ "content": "one two three four five", "tool_calls": call("list_files", json!({}))["tool_calls"] }),
        json!({ "content": "", "tool_calls": call("write_file", json!({ "path": "b.txt", "content": "x" }))["tool_calls"] }),
    ]);
    let engineer = json!({ "agent": "engineer", "goal": "First", "folder": f });
    let a = t.ok("POST", "/api/agent/runs", engineer).await;
    let a = format!("/api/agent/runs/{}", a["id"].as_str().unwrap());
    t.until(&a, |v| v["state"] == "thinking").await;
    let b = t.ok("POST", "/api/agent/runs", look(&f)).await;
    let b = format!("/api/agent/runs/{}", b["id"].as_str().unwrap());
    let v = t.until(&b, |v| v["state"] == "waiting").await;
    assert_eq!(v["steps"].as_array().unwrap().len(), 0);
    // A cloud model needs no turn.
    let mut cloud = look(&f);
    cloud["model"] = json!("openai/gpt-test");
    t.ok(
        "PATCH",
        &format!("/api/workspace/folders/{}", f.as_str().unwrap()),
        json!({ "cloud_allowed": true }),
    )
    .await;
    t.task(cloud, "done").await;
    assert_eq!(t.ok("GET", &b, Value::Null).await["state"], "waiting");
    // While the first one waits for the person, the second one works.
    t.until(&a, |v| v["state"] == "awaiting_approval").await;
    t.until(&b, |v| v["state"] == "done").await;
    // After the answer, the first one gets its turn back.
    let v = t.ok("GET", &a, Value::Null).await;
    let p = &v["pending_approval"];
    let yes = json!({ "approved": true, "action_digest": p["action_digest"] });
    let step = format!("{a}/approvals/{}", p["step_id"].as_str().unwrap());
    t.ok("POST", &step, yes).await;
    t.until(&a, |v| v["state"] == "done").await;
    assert!(d.0.join("b.txt").exists());
}
#[tokio::test]
async fn a_chat_gets_in_between_two_steps_of_a_task() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.delay.lock().unwrap() = 40;
    let goal = |b: &Value| b.to_string().contains("Look around");
    *t.f.script.lock().unwrap() = Some(Box::new(move |b| {
        let n = b["messages"].as_array().unwrap().len();
        goal(b).then(|| {
            json!({ "content": "a b c d e", "tool_calls": call("read_file", json!({ "path": "a.txt", "start_line": n }))["tool_calls"] })
        })
    }));
    let r = json!({ "agent": "explorer", "goal": "Look around", "folder": f });
    let r = t.ok("POST", "/api/agent/runs", r).await;
    let path = format!("/api/agent/runs/{}", r["id"].as_str().unwrap());
    t.until(&path, |v| v["steps"].as_array().unwrap().len() == 1)
        .await;
    let c = t.chat().await;
    let (_, e) = t.say(&c, "Hi", json!({})).await;
    assert!(e.contains("event: done"), "{e}");
    let v = t.ok("GET", &path, Value::Null).await;
    assert!(v["state"] != "done" && v["state"] != "halted", "{v}");
    t.ok("POST", &format!("{path}/cancel"), json!({})).await;
}
#[tokio::test]
async fn the_tokens_of_a_task_are_counted() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    t.f.replies.lock().unwrap().push_back(call(
        "ask_agents",
        json!({ "tasks": [{ "agent": "explorer", "task": "What is here?" }] }),
    ));
    // Two answers of the task, and one of the agent that it asked.
    let (_, r) = t.task(look(&f), "done").await;
    assert_eq!(
        (&r["input_tokens"], &r["output_tokens"]),
        (&json!(21), &json!(15))
    );
    let u = t.ok("GET", "/api/usage/report", Value::Null).await;
    assert_eq!(
        u["agents"],
        json!([{ "model": "test:1b", "runs": 1, "read": 21, "written": 15 }])
    );
    let u = t.ok("GET", "/api/usage", Value::Null).await;
    assert_eq!(u["usage"]["agent_tokens_read"], 21);
}

/// An engine with a data folder of its own, because copies lie beside it.
pub async fn apart() -> (T, Dir) {
    let at = temp().join(format!("eomara-copies-{}", eomara_core::db::new_id()));
    std::fs::create_dir_all(at.join("data")).unwrap();
    let data = at.join("data");
    (T::with(move |c| c.data = data).await, Dir(at))
}
fn writes(f: &Value) -> Value {
    json!({ "agent": "engineer", "goal": "g", "folder": f, "mode": "edits", "isolated": true })
}
async fn a_copy(t: &T, f: &Value, change: bool) -> (String, PathBuf) {
    if change {
        let new = json!({ "path": "new.txt", "content": "fresh\n" });
        t.f.replies
            .lock()
            .unwrap()
            .push_back(call("write_file", new));
    }
    let (path, r) = t.task(writes(f), "done").await;
    let at = PathBuf::from(r["worktree"].as_str().unwrap());
    assert!(at.exists());
    (path, at)
}
#[tokio::test]
async fn an_account_takes_its_copies_along() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let (_, tree) = a_copy(&t, &f, true).await;
    t.ok("DELETE", "/api/account", Value::Null).await;
    assert!(!tree.exists());
    assert!(!git_in(&d.0, &["branch"]).contains("eomara/"));
    assert!(!git_in(&d.0, &["worktree", "list"]).contains("-worktrees"));
}
#[tokio::test]
async fn a_folder_takes_only_copies_without_work_along() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let (_, empty) = a_copy(&t, &f, false).await;
    let (path, full) = a_copy(&t, &f, true).await;
    let gone = format!("/api/workspace/folders/{}", f.as_str().unwrap());
    let r = t.ok("DELETE", &gone, Value::Null).await;
    assert_eq!(r["copies_kept"], 1);
    assert!(!empty.exists() && full.join("new.txt").exists());
    // Without the permission it can still be deleted, by its owner.
    t.ok("DELETE", &format!("{path}/worktree"), Value::Null)
        .await;
    assert!(!full.exists());
    assert!(!git_in(&d.0, &["branch"]).contains("eomara/"));
}
#[tokio::test]
async fn a_copy_that_nothing_names_is_left_over() {
    let at = Dir(temp().join(format!("eomara-left-{}", eomara_core::db::new_id())));
    let data = at.0.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let copies = work::copies(&data);
    for n in ["known", "lost", "young"] {
        std::fs::create_dir_all(copies.join(n)).unwrap();
        std::fs::write(copies.join(n).join("a.txt"), "12345").unwrap();
    }
    // Without a database nothing is called left over.
    assert!(work::left_over(&data).is_empty());
    let db = eomara_core::db::Db::open(&data.join("eomara.db")).unwrap();
    db.exec(
        "INSERT INTO users(id,email,password_hash,created_at) VALUES('u','u@example.test','',?1)",
        ["now"],
    )
    .unwrap();
    db.exec("INSERT INTO runs(id,user_id,agent,model,goal,state,created_at,updated_at,worktree) VALUES('r','u','engineer','m','g','done','now','now',?1)", [copies.join("known").display().to_string()])
        .unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(7200);
    for n in ["known", "lost"] {
        let d = std::fs::File::open(copies.join(n)).and_then(|d| d.set_modified(old));
        if d.is_err() {
            return; // Windows opens no folder this way
        }
    }
    let l = work::left_over(&data);
    assert_eq!(
        l.len(),
        1,
        "{:?}",
        l.iter().map(|l| &l.path).collect::<Vec<_>>()
    );
    assert!(l[0].path.ends_with("lost") && l[0].bytes == 5 && l[0].age.as_secs() > 7000);
}

#[tokio::test]
async fn reading_again_after_a_change_is_no_loop() {
    let (t, _at) = apart().await;
    let d = repo();
    let f = t.folder(&d).await;
    let read = || call("read_file", json!({ "path": "a.txt" }));
    let write = |x: &str| call("write_file", json!({ "path": "a.txt", "content": x }));
    let l = [
        read(),
        read(),
        write("1\n"),
        read(),
        read(),
        write("2\n"),
        read(),
        json!({ "content": "Done." }),
    ];
    t.f.replies.lock().unwrap().extend(l);
    let b = json!({ "agent": "engineer", "goal": "Try", "folder": f, "mode": "edits" });
    let id = t.ok("POST", "/api/agent/runs", b).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = t
        .until(&format!("/api/agent/runs/{id}"), |r| {
            ["done", "halted"].contains(&r["state"].as_str().unwrap())
        })
        .await;
    assert_eq!(
        (r["state"].as_str(), r["final_answer"].as_str()),
        (Some("done"), Some("Done.")),
        "{r:#}"
    );
    // The same question without anything in between still ends it.
    t.f.replies.lock().unwrap().extend([read(), read(), read()]);
    let b = json!({ "agent": "engineer", "goal": "Try", "folder": f, "mode": "edits" });
    let id = t.ok("POST", "/api/agent/runs", b).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = t
        .until(&format!("/api/agent/runs/{id}"), |r| r["state"] == "halted")
        .await;
    assert!(r["halt_reason"].as_str().unwrap().contains("three times"));
}
/// A local model gets no more of a folder either when its time is over, also when the agent only wants to answer.
#[tokio::test]
async fn an_agent_is_not_asked_again_after_its_folder_was_closed() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let new = json!({ "path": "new.txt", "content": "x" });
    t.replies([call("write_file", new), json!({ "content": "Done." })]);
    let b = json!({ "agent": "engineer", "goal": "g", "folder": f, "mode": "ask" });
    let (path, run) = t.task(b, "awaiting_approval").await;
    let asked = t.asked();
    t.app
        .db
        .exec("UPDATE folders SET expires_at='2020-01-01T00:00:00Z'", ())
        .unwrap();
    t.answer(&path, &run, false).await;
    let end = t
        .until(&path, |v| v["state"] == "halted" || v["state"] == "done")
        .await;
    assert_eq!((t.asked(), end["state"].as_str()), (asked, Some("halted")));
}
