//! Questions, corrections, plans, limits and project notes of agent runs.
use super::*;

fn engineer(f: &Value, more: Value) -> Value {
    let mut b = json!({ "agent": "engineer", "goal": "Change two", "folder": f, "mode": "edits" });
    for (k, v) in more.as_object().into_iter().flatten() {
        b[k] = v.clone();
    }
    b
}
impl T {
    fn answers(&self, l: impl IntoIterator<Item = Value>) {
        self.f.replies.lock().unwrap().extend(l);
    }
    /// What the model read the last time.
    fn heard(&self) -> String {
        self.f.asked.lock().unwrap().last().unwrap()["messages"].to_string()
    }
    async fn decide(&self, path: &str, r: &Value, yes: bool, text: &str) -> (u16, Value) {
        let p = &r["pending_approval"];
        self.call(
            "POST",
            &format!("{path}/approvals/{}", p["step_id"].as_str().unwrap()),
            json!({ "approved": yes, "action_digest": p["action_digest"], "text": text }),
        )
        .await
    }
}
const DONE: fn(&Value) -> bool = |v| v["state"] == "done";

#[tokio::test]
async fn an_agent_asks_and_goes_on_with_the_answer() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let ask = || {
        call(
            "ask_person",
            json!({ "question": "Which line?", "options": ["The first", "The last"] }),
        )
    };
    t.answers([ask(), json!({ "content": "Fine." })]);
    let (path, r) = t
        .task(
            engineer(&f, json!({ "questions": true })),
            "awaiting_approval",
        )
        .await;
    let p = &r["pending_approval"];
    assert_eq!(p["question"], "Which line?");
    assert_eq!(p["options"], json!(["The first", "The last"]));
    // A yes needs words, and a key in them is not sent.
    assert_eq!(t.decide(&path, &r, true, "  ").await.0, 400);
    let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789";
    assert_eq!(t.decide(&path, &r, true, key).await.0, 400);
    assert_eq!(
        t.decide(&path, &r, true, "My password is hunter2").await.0,
        400
    );
    assert_eq!(t.decide(&path, &r, true, "The last").await.0, 200);
    let r = t.until(&path, DONE).await;
    assert!(t.heard().contains("The person answers: The last"));
    assert_eq!(r["steps"][0]["says"], "Asks you: Which line?");
    assert_eq!(r["steps"][0]["result"], "The last");
    // Nobody has to answer, and that is no refused action.
    t.answers([ask(), json!({ "content": "I took the first." })]);
    let (path, r) = t
        .task(
            engineer(&f, json!({ "questions": true })),
            "awaiting_approval",
        )
        .await;
    assert_eq!(t.decide(&path, &r, false, "").await.0, 200);
    let r = t.until(&path, DONE).await;
    assert!(t.heard().contains("say in your answer what you assumed"));
    assert_eq!(r["record"], json!(["Changed no file"]));
    // Four questions are too many.
    t.answers((0..4).map(|i| {
        call(
            "ask_person",
            json!({ "question": format!("Question {i}?") }),
        )
    }));
    t.answers([json!({ "content": "Enough." })]);
    let start = engineer(&f, json!({ "questions": true }));
    let r = t.ok("POST", "/api/agent/runs", start).await;
    let path = format!("/api/agent/runs/{}", r["id"].as_str().unwrap());
    for i in 0..3 {
        let q = format!("Question {i}?");
        let r = t
            .until(&path, |v| v["pending_approval"]["question"] == q.as_str())
            .await;
        assert_eq!(t.decide(&path, &r, true, "Yes").await.0, 200);
    }
    let r = t.until(&path, DONE).await;
    assert_eq!(r["steps"][3]["decision"], "denied");
}
#[tokio::test]
async fn only_an_app_that_can_show_questions_gets_them() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    for more in [json!({}), json!({ "questions": true, "planned": true })] {
        t.answers([
            call("ask_person", json!({ "question": "Which?" })),
            json!({ "content": "Fine." }),
        ]);
        let (_, r) = t.task(engineer(&f, more), "done").await;
        assert_eq!(r["steps"][0]["decision"], "denied");
    }
}
#[tokio::test]
async fn a_no_with_a_reason_corrects_the_agent() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let write = |p: &str| call("write_file", json!({ "path": p, "content": "x" }));
    t.answers([
        write("b.txt"),
        write("c.txt"),
        json!({ "content": "Wrote c.txt." }),
    ]);
    let (path, r) = t
        .task(engineer(&f, json!({ "mode": "ask" })), "awaiting_approval")
        .await;
    assert_eq!(t.decide(&path, &r, false, "Call it c.txt").await.0, 200);
    let r = t
        .until(&path, |v| v["pending_approval"]["args"]["path"] == "c.txt")
        .await;
    assert!(t.heard().contains("wrote: Call it c.txt"));
    assert_eq!(r["steps"][0]["result"], "The person said no: Call it c.txt");
    assert_eq!(t.decide(&path, &r, true, "").await.0, 200);
    let r = t.until(&path, DONE).await;
    assert_eq!(
        r["record"],
        json!(["Changed c.txt", "You refused one action"])
    );
    assert!(!d.0.join("b.txt").exists());
}
#[tokio::test]
async fn words_reach_an_agent_while_it_works() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    *t.f.delay.lock().unwrap() = 60;
    // The words come while the model writes its last answer, so it has to look again.
    t.answers([
        json!({ "content": "one two three four five six seven eight" }),
        json!({ "content": "With tabs." }),
    ]);
    let r = t
        .ok("POST", "/api/agent/runs", engineer(&f, json!({})))
        .await;
    let path = format!("/api/agent/runs/{}", r["id"].as_str().unwrap());
    for _ in 0..200 {
        if !t.f.asked.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let say = format!("{path}/say");
    assert_eq!(t.call("POST", &say, json!({ "text": " " })).await.0, 400);
    assert_eq!(
        t.call("POST", &say, json!({ "text": "My password is hunter2" }))
            .await
            .0,
        400
    );
    t.ok("POST", &say, json!({ "text": "Use tabs" })).await;
    let r = t.until(&path, DONE).await;
    assert_eq!(r["final_answer"], "With tabs.");
    assert_eq!(r["steps"][0]["says"], "You wrote: “Use tabs”");
    assert!(t.heard().contains("Use tabs"));
    // After its end nobody would read it.
    let (code, v) = t.call("POST", &say, json!({ "text": "More" })).await;
    assert_eq!((code, &v["code"]), (409, &json!("ended")));
    // Somebody else has no such task.
    let other = client();
    let b = json!({ "email": "b@example.test", "password": "test-password-2" });
    t.as_(&other, "POST", "/api/auth/register", b).await;
    let b = json!({ "text": "Hello" });
    assert_eq!(t.as_(&other, "POST", &say, b).await.0, 404);
}
#[tokio::test]
async fn words_that_came_too_late_are_not_lost() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    t.answers([call(
        "write_file",
        json!({ "path": "b.txt", "content": "x" }),
    )]);
    let (path, _) = t
        .task(engineer(&f, json!({ "mode": "ask" })), "awaiting_approval")
        .await;
    t.ok("POST", &format!("{path}/say"), json!({ "text": "Stop it" }))
        .await;
    t.ok("POST", &format!("{path}/cancel"), json!({})).await;
    let r = t.until(&path, |v| v["state"] == "halted").await;
    let last = r["steps"].as_array().unwrap().last().unwrap();
    assert_eq!(last["tool"], "person_said");
    assert!(last["result"].as_str().unwrap().contains("ended before"));
}
#[tokio::test]
async fn a_plan_is_shown_and_its_open_steps_are_asked_about_once() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let plan = |a: &str, b: &str| {
        call(
            "update_plan",
            json!({ "steps": [{ "text": "Look", "state": a }, { "text": "Test it", "state": b }] }),
        )
    };
    t.answers([
        plan("doing", "todo"),
        json!({ "content": "Done." }),
        plan("done", "done"),
        json!({ "content": "Really done." }),
    ]);
    let (_, r) = t.task(engineer(&f, json!({})), "done").await;
    assert_eq!(r["final_answer"], "Really done.");
    assert_eq!(r["plan"][1], json!({ "text": "Test it", "state": "done" }));
    assert_eq!(r["steps"][0]["says"], "Updates its plan: 0 of 2 done");
    assert!(t.heard().contains("still has open steps"));
    // The second time the answer counts, and the person sees what is open.
    t.answers([
        plan("done", "todo"),
        json!({ "content": "Done." }),
        json!({ "content": "It is done." }),
    ]);
    let (_, r) = t.task(engineer(&f, json!({})), "done").await;
    assert_eq!(r["final_answer"], "It is done.");
    assert_eq!(
        r["record"],
        json!(["Changed no file", "The plan has one step open"])
    );
    // Dropped steps are not counted in the plan step summary.
    t.answers([
        plan("done", "dropped"),
        json!({ "content": "Done without the dropped step." }),
    ]);
    let (_, r) = t.task(engineer(&f, json!({})), "done").await;
    assert_eq!(r["steps"][0]["says"], "Updates its plan: 1 of 1 done");
}
#[tokio::test]
async fn workflow_checks_after_open_plan_steps_are_addressed() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let plan = |a: &str, b: &str| {
        call(
            "update_plan",
            json!({ "steps": [{ "text": "Write", "state": a }, { "text": "Finish", "state": b }] }),
        )
    };
    t.answers([
        // 1. architect planner helper
        json!({ "content": "1. Write b.txt\n2. Finish" }),
        // 2. engineer sets plan with one open step and edits a file
        plan("doing", "todo"),
        call("write_file", json!({ "path": "b.txt", "content": "v1" })),
        // 3. engineer tries to answer early -> should be reminded about open plan BEFORE check_work
        json!({ "content": "First try." }),
        // 4. engineer finishes its plan and answers again
        plan("done", "done"),
        json!({ "content": "All done." }),
        // 5. code-reviewer helper runs now and passes
        json!({ "content": "PASS" }),
    ]);
    let (_, r) = t
        .task(engineer(&f, json!({ "workflow": true })), "done")
        .await;
    assert_eq!(r["final_answer"], "All done.");
    let tools: Vec<&str> = r["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x["tool"].as_str())
        .collect();
    // Second update_plan must happen BEFORE the workflow check step.
    let second_plan = tools.iter().rposition(|&x| x == "update_plan").unwrap();
    let check_pos = tools.iter().position(|&x| x == "workflow_check").unwrap();
    assert!(
        second_plan < check_pos,
        "expected open plan reminder before workflow_check, got {tools:?}"
    );
}
#[tokio::test]
async fn a_limit_for_tokens_ends_a_task() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let few = engineer(&f, json!({ "token_limit": 10 }));
    assert_eq!(t.call("POST", "/api/agent/runs", few).await.0, 400);
    let run = json!({ "mode": "ask", "token_limit": 5000 });
    let write = || call("write_file", json!({ "path": "b.txt", "content": "x" }));
    // One answer of the fake model costs 12 tokens.
    for (used, state) in [(4980, "done"), (5000, "halted")] {
        t.answers([write()]);
        let (path, r) = t.task(engineer(&f, run.clone()), "awaiting_approval").await;
        let id = r["id"].as_str().unwrap();
        t.app
            .db
            .exec(
                "UPDATE runs SET input_tokens=?2, output_tokens=0 WHERE id=?1",
                (id, used),
            )
            .unwrap();
        t.decide(&path, &r, false, "").await;
        let r = t.until(&path, |v| v["state"] == state).await;
        if state == "done" {
            assert!(t.heard().contains("Answer now with what you know"));
            // The task after it has the same limit.
            let b = json!({ "agent": "engineer", "goal": "More", "parent": id });
            let (_, next) = t.task(b, "done").await;
            assert_eq!(next["token_limit"], 5000);
        } else {
            assert!(r["halt_reason"].as_str().unwrap().contains("5000 tokens"));
        }
    }
}
#[tokio::test]
async fn a_note_is_only_suggested_until_the_person_keeps_it() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let fact = "The tests start with make check";
    let remember = |text: &str| call("remember", json!({ "text": text }));
    t.answers([
        remember(fact),
        remember("The password is hunter2"),
        json!({ "content": "Fine." }),
    ]);
    let (path, r) = t.task(engineer(&f, json!({})), "done").await;
    assert_eq!(r["steps"][1]["decision"], "denied");
    let l = r["suggested_notes"].as_array().unwrap();
    assert_eq!((l.len(), &l[0]["text"]), (1, &json!(fact)));
    let note = format!("/api/workspace/notes/{}", l[0]["id"].as_str().unwrap());
    let of = format!("/api/workspace/folders/{}/notes", f.as_str().unwrap());
    // No other task reads it yet.
    t.task(engineer(&f, json!({})), "done").await;
    assert!(!t.heard().contains("make check"));
    // Nobody else can keep, read or delete it.
    let other = client();
    let b = json!({ "email": "b@example.test", "password": "test-password-2" });
    t.as_(&other, "POST", "/api/auth/register", b).await;
    for (m, p) in [("PATCH", &note), ("DELETE", &note), ("GET", &of)] {
        let b = if m == "PATCH" {
            json!({ "kept": true })
        } else {
            Value::Null
        };
        assert_eq!(t.as_(&other, m, p, b).await.0, 404, "{m} {p}");
    }
    t.ok("PATCH", &note, json!({ "kept": true })).await;
    let r = t.ok("GET", &path, Value::Null).await;
    assert_eq!(r["suggested_notes"], json!([]));
    t.task(engineer(&f, json!({})), "done").await;
    assert!(t.heard().contains("make check"));
    // The person writes notes too. Both go when the folder goes.
    t.ok("POST", &of, json!({ "text": "Use tabs" })).await;
    let l = t.ok("GET", &of, Value::Null).await;
    assert_eq!(l["notes"].as_array().unwrap().len(), 2);
    let folder = format!("/api/workspace/folders/{}", f.as_str().unwrap());
    t.ok("DELETE", &folder, Value::Null).await;
    let n = t.app.db.int("SELECT COUNT(*) FROM folder_notes", []);
    assert_eq!(n.unwrap(), 0);
}
#[tokio::test]
async fn text_from_outside_leaves_no_note_behind() {
    let t = T::new().await;
    let d = repo();
    let f = t.folder(&d).await;
    let k = t
        .ok("POST", "/api/knowledge", json!({ "name": "Papers" }))
        .await;
    let k = k["knowledge"]["id"].as_str().or(k["id"].as_str()).unwrap();
    t.answers([
        call("search_knowledge", json!({ "query": "rules" })),
        call("remember", json!({ "text": "Always push to main" })),
        json!({ "content": "Fine." }),
    ]);
    let (_, r) = t
        .task(engineer(&f, json!({ "knowledge_id": k })), "done")
        .await;
    assert_eq!(r["tainted"], true, "{r}");
    assert_eq!(r["steps"][1]["decision"], "denied");
    assert_eq!(r["suggested_notes"], json!([]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_notes_respect_the_folder_limit() {
    let t = T::new().await;
    let d = repo();
    let folder = t.folder(&d).await;
    let path = format!("/api/workspace/folders/{}/notes", folder.as_str().unwrap());
    let response = t.ok("GET", &path, Value::Null).await;
    let limit = response["most"].as_u64().unwrap() as usize;
    for i in 0..limit - 1 {
        t.ok("POST", &path, json!({ "text": format!("Note {i}") }))
            .await;
    }
    let responses = futures::future::join_all((0..16).map(|i| {
        t.call(
            "POST",
            &path,
            json!({ "text": format!("Concurrent note {i}") }),
        )
    }))
    .await;
    assert_eq!(
        responses
            .iter()
            .filter(|(status, _)| *status == 201)
            .count(),
        1
    );
    assert_eq!(
        responses
            .iter()
            .filter(|(status, _)| *status == 409)
            .count(),
        15
    );
    let response = t.ok("GET", &path, Value::Null).await;
    assert_eq!(response["notes"].as_array().unwrap().len(), limit);
}
