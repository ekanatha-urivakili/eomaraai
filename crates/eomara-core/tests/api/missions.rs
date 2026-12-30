//! Multi-step Plans (Phase 2), crash-safe restart recovery (Phase 3), and event triggers (Phase 4).
//! Covers BR-9..BR-12, LR-12..LR-21, NF-8..NF-10, RR-7..RR-12, SR-11..SR-18, US-12..US-19.
use super::*;

#[tokio::test]
async fn restart_adopts_completed_children_and_keeps_unstarted_steps_pending() {
    let t = T::new().await;
    let d = repo();
    let folder = t.folder(&d).await;
    let plan = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Check restart checkpoints",
                "folder_id": folder,
                "steps": [
                    { "n": 1, "kind": "agent", "title": "Step before child launch" },
                    { "n": 2, "kind": "agent", "title": "Step linked by child" },
                    { "n": 3, "kind": "review", "title": "Review linked by child" },
                    { "n": 4, "kind": "agent", "title": "Pending step", "needs": [1, 2, 3] }
                ]
            }),
        )
        .await;
    let path = format!("/api/missions/{}", plan["mission"]["id"].as_str().unwrap());
    let id = plan["mission"]["id"].as_str().unwrap();
    let uid = plan["mission"]["user_id"].as_str().unwrap();
    let node = |i: usize| plan["nodes"][i]["id"].as_str().unwrap();
    let db = &t.app.db;
    let at = eomara_core::db::now();
    db.exec("UPDATE missions SET state='running' WHERE id=?1", [id])
        .unwrap();
    db.exec(
        "UPDATE mission_nodes SET state='working' WHERE mission_id=?1 AND n IN (1,2,3)",
        [id],
    )
    .unwrap();
    db.exec(
        "INSERT INTO runs(id,user_id,agent,model,goal,state,created_at,updated_at,node_id,final_answer,origin)
         VALUES('old-run',?1,'engineer','test:1b','Review','done',?2,?2,?3,'Recovered answer',?4)",
        (uid, &at, node(1), json!({"collections": ["upstream"]}).to_string()),
    ).unwrap();
    db.exec(
        "INSERT INTO reviews(id,user_id,folder_id,mode,model,status,created_at,node_id,summary)
         VALUES('old-review',?1,?2,'working','test:1b','done',?3,?4,'Recovered review')",
        (uid, folder.as_str().unwrap(), &at, node(2)),
    )
    .unwrap();

    eomara_core::missions::after_a_restart(db).unwrap();
    eomara_core::missions::after_a_restart(db).unwrap();
    let recovered = t.ok("GET", &path, Value::Null).await;
    assert_eq!(recovered["mission"]["why_code"], "restart");
    assert_eq!(recovered["nodes"][0]["state"], "stuck");
    assert_eq!(recovered["nodes"][1]["state"], "done");
    assert_eq!(
        recovered["nodes"][1]["sources"]["collections"],
        json!(["upstream"])
    );
    assert_eq!(recovered["nodes"][2]["state"], "done");
    assert_eq!(recovered["nodes"][2]["tainted"], true);
    assert_eq!(recovered["nodes"][3]["state"], "todo");
    assert!(t.f.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn github_trigger_starts_once_for_the_same_pull_request() {
    let (t, _hub, folder, _repos) = with_shop("read").await;
    let trigger = t.ok(
        "POST",
        "/api/mission-triggers",
        json!({
            "name": "Review new pull requests",
            "source": "github_pr",
            "options": { "folder_id": folder["id"] },
            "pause_seconds": 0,
            "plan": {
                "goal": "Summarize the event",
                "folder_id": folder["id"],
                "mode": "plan",
                "steps": [{ "n": 1, "kind": "agent", "role": "explorer", "title": "Inspect the event" }]
            }
        }),
    ).await;
    let at = chrono::Utc::now();
    eomara_core::missions::triggers::tick(&t.app, at).await;
    let list = t.ok("GET", "/api/mission-triggers", Value::Null).await;
    let fired = &list["triggers"][0];
    assert_eq!(fired["id"], trigger["id"]);
    assert_eq!(fired["last_mark"], "7");
    let path = format!(
        "/api/missions/{}",
        fired["last_mission_id"].as_str().unwrap()
    );
    let plan = t
        .until(&path, |v| v["mission"]["state"] == "finished")
        .await;
    assert_eq!(plan["nodes"][0]["tainted"], true);
    eomara_core::missions::triggers::tick(&t.app, at + chrono::Duration::minutes(1)).await;
    assert_eq!(
        t.app.db.int("SELECT COUNT(*) FROM missions", []).unwrap(),
        1
    );
}

#[tokio::test]
async fn parallel_plan_steps_share_the_remaining_token_budget() {
    let t = T::new().await;
    t.ok(
        "PUT",
        "/api/providers/openai",
        json!({ "key": "test-key-openai-0002", "base_url": format!("{}/v1", t.model_url) }),
    )
    .await;
    let d = repo();
    let folder = t.folder(&d).await;
    t.ok(
        "PATCH",
        &format!("/api/workspace/folders/{}", folder.as_str().unwrap()),
        json!({ "cloud_allowed": true }),
    )
    .await;
    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Evaluate two independent questions",
                "folder_id": folder,
                "model": "openai/gpt-test",
                "tokens_most": 12000,
                "steps": [
                    { "n": 1, "kind": "agent", "title": "Inspect plan" },
                    { "n": 2, "kind": "agent", "title": "Summarize project" }
                ]
            }),
        )
        .await;
    let id = created["mission"]["id"].as_str().unwrap();
    let path = format!("/api/missions/{id}");
    t.ok(
        "POST",
        &format!("{path}/start"),
        json!({ "rev": created["mission"]["rev"] }),
    )
    .await;
    let result = t
        .until(&path, |v| {
            matches!(v["mission"]["state"].as_str(), Some("paused" | "finished"))
        })
        .await;
    assert_eq!(result["mission"]["state"], "finished", "{result}");
    let limits = t.app.db.rows(
        "SELECT r.token_limit FROM runs r JOIN mission_nodes n ON n.id=r.node_id WHERE n.mission_id=?1 ORDER BY n.n",
        [id],
    ).unwrap();
    assert_eq!(limits, vec![json!({"token_limit": 6000}); 2]);
    let requests = t.f.asked.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for request in requests.iter() {
        let cap = request["max_completion_tokens"]
            .as_i64()
            .or(request["max_tokens"].as_i64());
        assert!(
            cap.is_some_and(|cap| (1..6000).contains(&cap)),
            "missing per-request output cap"
        );
        assert!(
            !request["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|tool| tool["function"]["name"] == "ask_agents")
        );
    }
}

#[tokio::test]
async fn plan_cloud_review_keeps_the_collection_lock() {
    let t = T::new().await;
    t.ok(
        "PUT",
        "/api/providers/openai",
        json!({ "key": "test-key-openai-0002", "base_url": format!("{}/v1", t.model_url) }),
    )
    .await;
    let d = repo();
    let folder = t.folder(&d).await;
    t.ok(
        "PATCH",
        &format!("/api/workspace/folders/{}", folder.as_str().unwrap()),
        json!({ "cloud_allowed": true }),
    )
    .await;
    let collection = t
        .ok(
            "POST",
            "/api/knowledge",
            json!({ "name": "Local notes", "cloud_allowed": false }),
        )
        .await["knowledge"]["id"]
        .clone();
    assert!(collection.is_string());
    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Review with local context",
                "folder_id": folder,
                "knowledge_id": collection,
                "steps": [
                    { "n": 1, "kind": "passages", "title": "Find local notes" },
                    { "n": 2, "kind": "review", "title": "Review", "model": "openai/gpt-test", "needs": [1] }
                ]
            }),
        )
        .await;
    let path = format!(
        "/api/missions/{}",
        created["mission"]["id"].as_str().unwrap()
    );
    t.ok(
        "POST",
        &format!("{path}/start"),
        json!({ "rev": created["mission"]["rev"] }),
    )
    .await;
    let result = t
        .until(&path, |v| {
            matches!(v["mission"]["state"].as_str(), Some("paused" | "finished"))
        })
        .await;
    assert_eq!(result["nodes"][0]["state"], "done", "{result}");
    assert_eq!(result["nodes"][1]["why_code"], "cloud_locked", "{result}");
    assert!(result["nodes"][1]["review_id"].is_null());
    assert!(t.f.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rejected_plan_edit_preserves_steps_and_revision() {
    let t = T::new().await;
    let (status, created) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "Original goal",
                "steps": [{ "n": 1, "kind": "agent", "title": "Original step" }]
            }),
        )
        .await;
    assert_eq!(status, 201, "{created}");
    let path = format!(
        "/api/missions/{}",
        created["mission"]["id"].as_str().unwrap()
    );
    let rev = &created["mission"]["rev"];
    let steps = json!([{ "n": 1, "kind": "agent", "title": "Replacement step" }]);

    let (status, _) = t
        .call(
            "PATCH",
            &path,
            json!({ "rev": rev, "goal": " ", "steps": steps }),
        )
        .await;
    assert_eq!(status, 400);
    let (status, current) = t.call("GET", &path, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(current["mark"], created["mark"]);
    assert_eq!(current["nodes"], created["nodes"]);

    let (status, edited) = t
        .call(
            "PATCH",
            &path,
            json!({ "rev": rev, "goal": "New goal", "steps": steps }),
        )
        .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["mission"]["rev"], 2);
    assert_eq!(edited["nodes"][0]["title"], "Replacement step");
    let (status, stale) = t
        .call("POST", &format!("{path}/start"), json!({ "rev": rev }))
        .await;
    assert_eq!(status, 409);
    assert_eq!(stale["code"], "stale_rev");
}

#[tokio::test]
async fn plan_pauses_when_its_folder_was_removed_before_start() {
    let t = T::new().await;
    let repo = repo();
    let folder = t.folder(&repo).await;
    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Check the project",
                "folder_id": folder,
                "steps": [{ "n": 1, "kind": "agent", "title": "Check the project" }]
            }),
        )
        .await;
    t.ok(
        "DELETE",
        &format!("/api/workspace/folders/{}", folder.as_str().unwrap()),
        Value::Null,
    )
    .await;

    let path = format!(
        "/api/missions/{}",
        created["mission"]["id"].as_str().unwrap()
    );
    t.ok(
        "POST",
        &format!("{path}/start"),
        json!({ "rev": created["mission"]["rev"] }),
    )
    .await;
    let paused = t.until(&path, |v| v["mission"]["state"] == "paused").await;
    assert_eq!(paused["nodes"][0]["state"], "stuck");
    assert!(!paused["nodes"][0]["why"].as_str().unwrap().is_empty());
    assert!(paused["nodes"][0]["run_id"].is_null());
}

#[tokio::test]
async fn plan_retry_receives_review_findings_as_untrusted_text() {
    let t = T::new().await;
    let repo = repo();
    let folder = t.folder(&repo).await;
    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "goal": "Apply the correction",
                "folder_id": folder,
                "steps": [{ "n": 1, "kind": "agent", "title": "Correct the result" }]
            }),
        )
        .await;
    // The reviewing step schedules a correction by persisting this state.
    let finding = "Validate the missing closing delimiter.";
    t.app
        .db
        .exec(
            "UPDATE mission_nodes SET why=?2, why_code='review_fix' WHERE id=?1",
            (created["nodes"][0]["id"].as_str().unwrap(), finding),
        )
        .unwrap();
    let path = format!(
        "/api/missions/{}",
        created["mission"]["id"].as_str().unwrap()
    );
    t.ok(
        "POST",
        &format!("{path}/start"),
        json!({ "rev": created["mission"]["rev"] }),
    )
    .await;

    let done = t
        .until(&path, |v| {
            matches!(v["mission"]["state"].as_str(), Some("finished" | "paused"))
        })
        .await;
    assert_eq!(done["mission"]["state"], "finished", "{done}");
    let requests = t.f.asked.lock().unwrap();
    assert!(requests.iter().any(|request| {
        request["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|message| {
                message["content"].as_str().is_some_and(|text| {
                    text.contains(&eomara_core::guard::wrap_untrusted(
                        "review_findings",
                        finding,
                    ))
                })
            })
    }));
    assert_eq!(done["nodes"][0]["tainted"], true);
}

#[tokio::test]
async fn plan_validation_rev_polling_and_bola_404() {
    let t = T::new().await;

    // Turbo mode rejected (SR-13)
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "Bad turbo",
                "mode": "turbo",
                "steps": [{ "n": 1, "kind": "agent", "role": "engineer", "title": "Do work" }]
            }),
        )
        .await;
    assert_eq!(s, 400);

    // Cycle rejected (LR-12)
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "Cyclic",
                "mode": "ask",
                "steps": [
                    { "n": 1, "kind": "agent", "role": "engineer", "title": "A", "needs": [2] },
                    { "n": 2, "kind": "agent", "role": "engineer", "title": "B", "needs": [1] }
                ]
            }),
        )
        .await;
    assert_eq!(s, 400);

    // >12 steps rejected (SR-16)
    let too_many: Vec<Value> = (1..=13)
        .map(|n| json!({ "n": n, "kind": "agent", "role": "engineer", "title": format!("S{n}") }))
        .collect();
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({ "goal": "Too many", "mode": "ask", "steps": too_many }),
        )
        .await;
    assert_eq!(s, 400);

    // Unknown kind rejected (RR-12)
    let (s, _) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "goal": "No pilot",
                "mode": "ask",
                "steps": [{ "n": 1, "kind": "pilot", "title": "Click" }]
            }),
        )
        .await;
    assert_eq!(s, 400);

    // Valid Plan created in `ready`
    let (s, created) = t
        .call(
            "POST",
            "/api/missions",
            json!({
                "name": "Two-step Plan",
                "goal": "Run two steps",
                "mode": "ask",
                "steps": [
                    { "n": 1, "kind": "agent", "role": "explorer", "title": "Inspect" },
                    { "n": 2, "kind": "agent", "role": "engineer", "title": "Summarize", "needs": [1] }
                ]
            }),
        )
        .await;
    assert_eq!(s, 201);
    let id = created["mission"]["id"].as_str().unwrap().to_string();
    let mark = created["mark"].as_str().unwrap().to_string();
    assert_eq!(created["mission"]["state"], "ready");
    assert_eq!(created["mission"]["rev"], 1);

    // `?since=MARK` returns 204 when unchanged (LR-17)
    let (s, _) = t
        .call(
            "GET",
            &format!("/api/missions/{id}?since={mark}"),
            Value::Null,
        )
        .await;
    assert_eq!(s, 204);

    // Stale `rev` returns 409 (LR-17)
    let (s, v) = t
        .call(
            "POST",
            &format!("/api/missions/{id}/start"),
            json!({ "rev": 99 }),
        )
        .await;
    assert_eq!((s, v["code"].as_str().unwrap()), (409, "stale_rev"));

    // Another account gets 404 (SR-11)
    let other = client();
    assert_eq!(
        t.as_(
            &other,
            "POST",
            "/api/auth/register",
            json!({ "email": "b@example.test", "password": "test-password-2" })
        )
        .await
        .0,
        201
    );
    assert_eq!(
        t.as_(&other, "GET", &format!("/api/missions/{id}"), Value::Null)
            .await
            .0,
        404
    );
    assert_eq!(
        t.as_(
            &other,
            "DELETE",
            &format!("/api/missions/{id}"),
            Value::Null
        )
        .await
        .0,
        404
    );
}

#[tokio::test]
async fn local_plan_runs_sequentially_without_deadlock_and_propagates_taint_and_locks() {
    let t = T::new().await;
    let d = repo();
    let f = t
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": d.0.to_str().unwrap(), "access": "write", "cloud_allowed": false }),
        )
        .await["folder"]["id"]
        .clone();

    // Create a local-only Knowledge collection and index a file.
    let col = t
        .ok(
            "POST",
            "/api/knowledge",
            json!({ "name": "Rules", "cloud_allowed": false }),
        )
        .await["knowledge"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    t.ok(
        "POST",
        &format!("/api/knowledge/{col}/sources"),
        json!({ "name": "rules.md", "text": "# Sign-in rules\nAlways check user_id and return 404.\n" }),
    )
    .await;

    // Two sequential local agent steps after passages: verifies no LLM turn/lane deadlock (RR-7, LR-13).
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Checked sign-in rules." }));
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Final summary complete." }));

    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "name": "Local chain",
                "goal": "Read rules then summarize",
                "folder_id": f,
                "knowledge_id": col,
                "mode": "auto",
                "steps": [
                    { "n": 1, "kind": "passages", "title": "Find rules", "detail": "sign-in user_id" },
                    { "n": 2, "kind": "agent", "role": "explorer", "title": "Analyze", "needs": [1] },
                    { "n": 3, "kind": "agent", "role": "explorer", "title": "Summarize", "needs": [2] }
                ]
            }),
        )
        .await;
    let id = created["mission"]["id"].as_str().unwrap().to_string();
    t.ok(
        "POST",
        &format!("/api/missions/{id}/start"),
        json!({ "rev": 1 }),
    )
    .await;

    let done = t
        .until(&format!("/api/missions/{id}"), |v| {
            v["mission"]["state"] == "finished"
        })
        .await;
    assert_eq!(done["nodes"][0]["state"], "done");
    assert_eq!(done["nodes"][0]["tainted"], true);
    assert_eq!(done["nodes"][1]["state"], "done");
    assert_eq!(done["nodes"][1]["tainted"], true);
    assert_eq!(done["nodes"][2]["state"], "done");
    assert_eq!(done["nodes"][2]["tainted"], true);

    // Code overview includes the Plan as kind="plan" and excludes its child runs (NF-9).
    let overview = t.ok("GET", "/api/code/overview", Value::Null).await;
    let sessions = overview["sessions"].as_array().unwrap();
    assert!(
        sessions
            .iter()
            .any(|s| s["kind"] == "plan" && s["id"] == id)
    );
    assert!(!sessions.iter().any(|s| s["kind"] == "agent"));

    // Delete finished Plan cleans up cleanly (US-15).
    t.ok("DELETE", &format!("/api/missions/{id}"), Value::Null)
        .await;
    assert_eq!(
        t.call("GET", &format!("/api/missions/{id}"), Value::Null)
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn phase3_restart_recovery_surfaces_interrupted_actions_and_again_restores_tree() {
    let t = T::new().await;
    let d = repo();
    let f = t
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": d.0.to_str().unwrap(), "access": "write" }),
        )
        .await["folder"]["id"]
        .clone();

    let created = t
        .ok(
            "POST",
            "/api/missions",
            json!({
                "name": "Crash test",
                "goal": "Recover after restart",
                "folder_id": f,
                "mode": "ask",
                "steps": [
                    { "n": 1, "kind": "agent", "role": "engineer", "title": "Edit file" },
                    { "n": 2, "kind": "agent", "role": "explorer", "title": "Check", "needs": [1] }
                ]
            }),
        )
        .await;
    let mid = created["mission"]["id"].as_str().unwrap().to_string();
    let n1 = created["nodes"][0]["id"].as_str().unwrap().to_string();
    let n2 = created["nodes"][1]["id"].as_str().unwrap().to_string();

    // Create a real isolated copy and snapshot start_tree, then dirty the copy as if a crash occurred.
    let snap = eomara_core::teams::join::snapshot(&t.app, &d.0, true, false)
        .await
        .unwrap();
    let wt =
        eomara_core::teams::join::copy(&t.app, &d.0, "plan-crash-test", &snap.base, &snap.tree)
            .await
            .unwrap();
    std::fs::write(wt.join("a.txt"), "dirty half-written content\n").unwrap();
    std::fs::write(wt.join("stray.tmp"), "junk\n").unwrap();

    // Simulate a running Plan with a working node and an interrupted unprompted run_step (result IS NULL).
    let uid = t
        .app
        .db
        .text("SELECT id FROM users LIMIT 1", [])
        .unwrap()
        .unwrap();
    let run_id = eomara_core::db::new_id();
    let ts = eomara_core::db::now();
    t.app
        .db
        .exec(
            "UPDATE missions SET state='running', worktree=?2, base=?3, start_tree=?4 WHERE id=?1",
            (&mid, wt.display().to_string(), &snap.base, &snap.tree),
        )
        .unwrap();
    t.app
        .db
        .exec(
            "INSERT INTO runs(id,user_id,agent,model,folder,goal,state,created_at,updated_at,mode,node_id) VALUES(?1,?2,'engineer','test:1b',?3,'Edit file','halted',?4,?4,'ask',?5)",
            (&run_id, &uid, d.0.to_str().unwrap(), &ts, &n1),
        )
        .unwrap();
    t.app
        .db
        .exec(
            "INSERT INTO run_steps(id,run_id,seq,tool,args,action_digest,decision,result,created_at) VALUES(?1,?2,1,'write_file','{\"path\":\"a.txt\"}','dig','auto',NULL,?3)",
            (eomara_core::db::new_id(), &run_id, &ts),
        )
        .unwrap();
    t.app
        .db
        .exec(
            "UPDATE mission_nodes SET state='working', run_id=?2, start_tree=?3 WHERE id=?1",
            (&n1, &run_id, &snap.tree),
        )
        .unwrap();

    // Run Phase 3 restart recovery directly (same function App::build calls).
    eomara_core::missions::after_a_restart(&t.app.db).unwrap();

    let after = t
        .ok("GET", &format!("/api/missions/{mid}"), Value::Null)
        .await;
    assert_eq!(after["mission"]["state"], "paused");
    assert_eq!(after["mission"]["why_code"], "restart");
    assert_eq!(after["nodes"][0]["state"], "stuck");
    assert_eq!(after["nodes"][0]["why_code"], "restart");
    assert_eq!(
        after["nodes"][0]["interrupted_actions"][0]["tool"],
        "write_file"
    );

    // Calling "Again" restores the dirty worktree to `start_tree` and resumes (US-17, LR-20).
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Retried cleanly." }));
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Checked cleanly." }));
    t.ok(
        "POST",
        &format!("/api/missions/{mid}/nodes/1/again"),
        json!({}),
    )
    .await;
    // On Windows, Git may write CRLF, because line ends follow the person's own setting.
    assert_eq!(
        std::fs::read_to_string(wt.join("a.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "one\ntwo\nthree\n"
    );
    assert!(!wt.join("stray.tmp").exists());

    let finished = t
        .until(&format!("/api/missions/{mid}"), |v| {
            v["mission"]["state"] == "finished"
        })
        .await;
    assert_eq!(finished["nodes"][0]["state"], "done");
    assert_eq!(finished["nodes"][1]["state"], "done");
    let _ = n2;
    t.ok("DELETE", &format!("/api/missions/{mid}"), Value::Null)
        .await;
}

#[tokio::test]
async fn phase4_triggers_handle_git_commits_dedup_self_commits_quiet_hours_and_caps() {
    let t = T::new().await;
    let d = repo();
    let f = t
        .ok(
            "POST",
            "/api/workspace/folders",
            json!({ "path": d.0.to_str().unwrap(), "access": "write" }),
        )
        .await["folder"]["id"]
        .clone();

    let (s, tr) = t
        .call(
            "POST",
            "/api/mission-triggers",
            json!({
                "name": "On commit",
                "source": "git_commit",
                "options": { "folder_id": f },
                "pause_seconds": 600,
                "tokens_day": 50000,
                "plan": {
                    "goal": "Inspect new commit",
                    "mode": "plan",
                    "folder_id": f,
                    "steps": [{ "n": 1, "kind": "agent", "role": "explorer", "title": "Inspect" }]
                }
            }),
        )
        .await;
    assert_eq!(s, 201);
    let tid = tr["id"].as_str().unwrap().to_string();

    // First tick fires on HEAD commit, records last_mark, and starts a tainted Plan.
    t.f.replies
        .lock()
        .unwrap()
        .push_back(json!({ "content": "Commit inspected." }));
    let t0 = chrono::Utc::now();
    eomara_core::missions::triggers::tick(&t.app, t0).await;

    let list = t.ok("GET", "/api/mission-triggers", Value::Null).await;
    let fired_id = list["triggers"][0]["last_mission_id"]
        .as_str()
        .expect("trigger should have started a Plan")
        .to_string();
    let m = t
        .until(&format!("/api/missions/{fired_id}"), |v| {
            v["mission"]["state"] == "finished"
        })
        .await;
    assert_eq!(m["mission"]["options"]["tainted"], true);
    assert_eq!(m["nodes"][0]["tainted"], true);

    // Same commit on next tick does NOT fire again (dedup by last_mark).
    eomara_core::missions::triggers::tick(&t.app, t0 + chrono::Duration::seconds(700)).await;
    let count = t.app.db.int("SELECT COUNT(*) FROM missions", []).unwrap();
    assert_eq!(count, 1);

    // A commit made by Eomara AI itself is ignored (prevents self-triggering loop, LR-21, RR-11).
    std::fs::write(d.0.join("a.txt"), "engine change\n").unwrap();
    for args in [
        vec!["add", "a.txt"],
        vec![
            "-c",
            "user.name=Eomara AI",
            "-c",
            "user.email=eomara@localhost",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "automated",
        ],
    ] {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(&d.0)
                .status()
                .unwrap()
                .success()
        );
    }
    eomara_core::missions::triggers::tick(&t.app, t0 + chrono::Duration::seconds(700)).await;
    assert_eq!(
        t.app.db.int("SELECT COUNT(*) FROM missions", []).unwrap(),
        1
    );

    // A human commit inside cooldown window (pause_seconds=600) is skipped with last_error.
    std::fs::write(d.0.join("a.txt"), "human change\n").unwrap();
    for args in [
        vec!["add", "a.txt"],
        vec![
            "-c",
            "user.name=Dev",
            "-c",
            "user.email=dev@example.test",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "human work",
        ],
    ] {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(&d.0)
                .status()
                .unwrap()
                .success()
        );
    }
    eomara_core::missions::triggers::tick(&t.app, t0 + chrono::Duration::seconds(60)).await;
    let list = t.ok("GET", "/api/mission-triggers", Value::Null).await;
    assert!(
        list["triggers"][0]["last_error"]
            .as_str()
            .unwrap_or("")
            .contains("cooldown")
    );

    // Toggle off and delete trigger (US-19).
    t.ok(
        "PATCH",
        &format!("/api/mission-triggers/{tid}"),
        json!({ "enabled": false }),
    )
    .await;
    t.ok(
        "DELETE",
        &format!("/api/mission-triggers/{tid}"),
        Value::Null,
    )
    .await;
    assert_eq!(
        t.call(
            "DELETE",
            &format!("/api/mission-triggers/{tid}"),
            Value::Null
        )
        .await
        .0,
        404
    );
}
